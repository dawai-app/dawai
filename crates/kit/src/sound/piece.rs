//! The sound of a recording, or of a part of it.
use std::ops::Range;
use std::sync::Arc;

/// Left and right. It points into a recording that others can have pieces of too, so making or cloning one copies nothing.
#[derive(Clone, Debug)]
pub struct Piece {
    whole: Arc<[[f32; 2]]>,
    from: usize,
    len: usize,
    /// How many samples come before its fade.
    plain: usize,
}

impl Piece {
    /// This part of a recording, or what there is of it. Its last `fades` samples go down to nothing, in a straight line.
    pub fn new(whole: Arc<[[f32; 2]]>, part: Range<usize>, fades: usize) -> Piece {
        let from = part.start.min(whole.len());
        let len = part.end.min(whole.len()).saturating_sub(from);
        Piece {
            whole,
            from,
            len,
            plain: len - fades.min(len),
        }
    }

    /// How many samples it has.
    #[allow(clippy::len_without_is_empty)] // nobody asks for that
    pub fn len(&self) -> usize {
        self.len
    }

    /// Nothing past its end, whatever the recording has there.
    pub fn get(&self, i: usize) -> Option<[f32; 2]> {
        if i >= self.len {
            return None;
        }
        let sample = self.whole[self.from + i];
        if i < self.plain {
            return Some(sample);
        }
        let left = 1.0 - (i - self.plain + 1) as f32 / (self.len - self.plain) as f32;
        Some(sample.map(|x| x * left))
    }

    /// So many samples next to each other, just as they are in memory. Nothing where they fade or it ends.
    #[inline]
    pub(crate) fn as_it_is<const N: usize>(&self, first: usize) -> Option<&[[f32; 2]; N]> {
        if first.checked_add(N)? > self.plain {
            return None;
        }
        self.whole[self.from..].get(first..)?.first_chunk()
    }

    /// Whether these are the same part of the same recording. It compares no sound.
    pub fn is(&self, other: &Piece) -> bool {
        let numbers = |piece: &Piece| (piece.from, piece.len, piece.plain);
        Arc::ptr_eq(&self.whole, &other.whole) && numbers(self) == numbers(other)
    }
}

impl From<Arc<[[f32; 2]]>> for Piece {
    fn from(whole: Arc<[[f32; 2]]>) -> Piece {
        let all = 0..whole.len();
        Piece::new(whole, all, 0)
    }
}

impl From<Vec<[f32; 2]>> for Piece {
    fn from(sound: Vec<[f32; 2]>) -> Piece {
        Arc::<[_]>::from(sound).into()
    }
}

impl FromIterator<[f32; 2]> for Piece {
    fn from_iter<I: IntoIterator<Item = [f32; 2]>>(sound: I) -> Piece {
        Arc::<[_]>::from_iter(sound).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Audio, Reader};

    /// How a slice was made when each was a copy: its part of the recording, with its end taken down.
    fn copied(whole: &[[f32; 2]], part: Range<usize>, fades: usize) -> Vec<[f32; 2]> {
        let mut sound = whole[part].to_vec();
        let long = fades.min(sound.len());
        let starts = sound.len() - long;
        for (i, sample) in sound[starts..].iter_mut().enumerate() {
            let left = 1.0 - (i + 1) as f32 / long as f32;
            *sample = sample.map(|x| x * left);
        }
        sound
    }

    fn audio(sound: Piece) -> Audio {
        Audio {
            rate: 48_000.0,
            root: 60.0,
            beats: None,
            loops: None,
            sound,
        }
    }

    /// To the bit, at any speed and place, forwards and backwards, in a loop, and past both of its ends.
    #[test]
    fn a_piece_sounds_just_as_a_copy_of_it_did() {
        let noise = |i: usize| ((i * 7919 % 1009) as f32 / 504.0 - 1.0) * 0.9;
        let whole: Arc<[_]> = (0..2_000).map(|i| [noise(i), -noise(i + 3)]).collect();
        let reader = Reader::new();
        // One is shorter than its fade, one than what's read at a time, one is empty, and one is all of it.
        for (part, fades) in [
            (300..900, 48),
            (0..500, 48),
            (1_500..2_000, 48),
            (700..730, 48),
            (700..710, 0),
            (800..800, 48),
            (0..2_000, 0),
        ] {
            let copy = copied(&whole, part.clone(), fades);
            let piece = Piece::new(whole.clone(), part.clone(), fades);
            let long = copy.len();
            assert_eq!(piece.len(), long);
            for i in 0..long + 3 {
                assert_eq!(piece.get(i), copy.get(i).copied(), "{part:?} at {i}");
            }
            let [piece, copy] = [piece, copy.into()].map(audio);
            for speed in [0.25, 1.0, -1.0, 1.37, -2.9, 7.0] {
                for i in 0..(long + 60) * 3 {
                    let at = i as f64 / 3.0 - 30.0;
                    let (is, was) = (
                        reader.read(&piece, at, speed),
                        reader.read(&copy, at, speed),
                    );
                    assert_eq!(
                        is.map(f32::to_bits),
                        was.map(f32::to_bits),
                        "{part:?} at {at}"
                    );
                    let is = reader.read_held(&piece, at, speed);
                    let was = reader.read_held(&copy, at, speed);
                    assert_eq!(is.map(f32::to_bits), was.map(f32::to_bits), "held, at {at}");
                    if long > 20 {
                        let round = (long / 3, long - 5);
                        let is = reader.read_round(&piece, at, speed, round);
                        let was = reader.read_round(&copy, at, speed, round);
                        assert_eq!(
                            is.map(f32::to_bits),
                            was.map(f32::to_bits),
                            "round, at {at}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_part_past_the_end_is_what_there_is() {
        let whole: Arc<[_]> = vec![[1.0; 2]; 10].into();
        for (part, long) in [(4..99, 6), (20..30, 0)] {
            assert_eq!(Piece::new(whole.clone(), part, 48).len(), long);
        }
    }
}
