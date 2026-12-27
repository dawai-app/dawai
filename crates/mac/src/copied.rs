//! A copy of what plays, for whoever wants to know how loud it is.
//!
//! The audio thread copies it into a line of a fixed length that was made beforehand, piece by piece, and says of each where
//! it's from. A piece that finds no room is dropped. So whoever has the other end sees every gap, and is told of it.
use crate::voice::Heard;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How far the other end can be behind, in samples: over a second at the usual rates.
const LINE: usize = 1 << 16;
/// The same in pieces. A device that asks for 128 at a time fills the line first.
const PIECES: usize = 1 << 11;

/// So many samples in a row of one player.
#[derive(Clone, Copy, Default)]
struct Piece {
    /// The player's [`number`](Heard::number), and how many samples of it had been heard before these.
    player: u64,
    from: i64,
    long: usize,
}

/// The audio thread's end.
pub(crate) struct Copies {
    line: Producer<[f32; 2]>,
    pieces: Producer<Piece>,
    dropped: Arc<AtomicU64>,
}

/// The other end.
pub(crate) struct Copied {
    line: Consumer<[f32; 2]>,
    pieces: Consumer<Piece>,
    dropped: Arc<AtomicU64>,
    /// How many of those are known.
    known: u64,
    /// The player that was asked for last, and where its song began.
    of: Option<(u64, i64)>,
}

pub(crate) fn copies() -> (Copies, Copied) {
    let (to, line) = touched(LINE);
    let (tells, pieces) = touched(PIECES);
    let dropped = Arc::<AtomicU64>::default();
    let copies = Copies {
        line: to,
        pieces: tells,
        dropped: dropped.clone(),
    };
    let copied = Copied {
        line,
        pieces,
        dropped,
        known: 0,
        of: None,
    };
    (copies, copied)
}

/// A line whose memory was all touched, so the audio thread never meets a new page of it.
fn touched<T: Copy + Default>(long: usize) -> (Producer<T>, Consumer<T>) {
    let (mut to, mut from) = RingBuffer::new(long);
    if let Ok(all) = to.write_chunk(long) {
        all.commit_all();
    }
    if let Ok(all) = from.read_chunk(long) {
        all.commit_all();
    }
    (to, from)
}

impl Copies {
    /// The next samples of this player, `from` how many of it had been heard before. All of them, or none.
    pub fn add(&mut self, player: u64, from: i64, sound: &[[f32; 2]]) {
        let long = sound.len();
        let is_full = self.pieces.slots() == 0;
        let room = self.line.write_chunk_uninit(long).ok();
        let Some(room) = room.filter(|_| !is_full) else {
            self.dropped.fetch_add(1, Relaxed);
            return;
        };
        room.fill_from_iter(sound.iter().copied());
        // After its samples, so whoever sees this has those too. There's room, because it was looked at first.
        let _ = self.pieces.push(Piece { player, from, long });
    }
}

impl Copied {
    /// Hands over what has come of this player by now, from its song's first sample on, and lets go of the rest. `None` says that
    /// what comes after it doesn't follow on from what came before. Without a player it says only that.
    pub fn take(&mut self, of: Option<&Heard>, mut to: impl FnMut(Option<&[[f32; 2]]>)) {
        let of = of.map(|heard| (heard.number(), heard.song_began()));
        if of != self.of || of.is_none() {
            self.of = of;
            to(None);
        }
        while let Ok(Piece { player, from, long }) = self.pieces.pop() {
            let Ok(sound) = self.line.read_chunk(long) else {
                return; // they come before their piece, so they're always there
            };
            let (one, two) = sound.as_slices();
            // What still rang after a pause comes before the song.
            let early = match of {
                Some((number, began)) if number == player => (began - from).max(0) as usize,
                _ => long,
            };
            if early < long {
                let cut = early.min(one.len());
                to(Some(&one[cut..]));
                to(Some(&two[early - cut..]));
            }
            sound.commit_all();
        }
        // Whoever has a piece from after a gap sees it counted here. What came after the gap goes too, and that's little. What's
        // from before it can be old, if nobody has asked for a while.
        let dropped = self.dropped.load(Relaxed);
        if dropped != self.known {
            self.known = dropped;
            to(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes what there is of this player, as samples and gaps.
    fn taken(copied: &mut Copied, of: Option<&Heard>) -> Vec<Option<f32>> {
        let mut all = vec![];
        copied.take(of, |sound| match sound {
            Some(sound) => all.extend(sound.iter().map(|x| Some(x[0]))),
            None => all.push(None),
        });
        all
    }

    fn sound(from: i64, long: i64) -> Vec<[f32; 2]> {
        (from..from + long).map(|n| [n as f32, 0.0]).collect()
    }

    fn samples(from: i64, to: i64) -> Vec<Option<f32>> {
        (from..to).map(|n| Some(n as f32)).collect()
    }

    #[test]
    fn it_comes_whole_from_the_songs_first_sample_on_and_nothing_of_another_player() {
        let (mut copies, mut copied) = copies();
        let heard = Heard::pretend(2);
        copies.add(1, 0, &sound(0, 10));
        copies.add(2, 0, &sound(0, 10));
        let all = taken(&mut copied, Some(&heard));
        assert_eq!((all[0], &all[1..]), (None, &samples(0, 10)[..]));
        copies.add(2, 10, &sound(10, 10));
        assert_eq!(taken(&mut copied, Some(&heard)), samples(10, 20));
        // It was paused, and goes on partway through a piece.
        heard.song_begins(25);
        copies.add(2, 20, &sound(20, 10));
        let all = taken(&mut copied, Some(&heard));
        assert_eq!((all[0], &all[1..]), (None, &samples(25, 30)[..]));
        copies.add(2, 30, &sound(30, 10));
        assert_eq!(taken(&mut copied, None), [None]);
    }

    #[test]
    fn after_a_dropped_piece_it_says_so() {
        let (mut copies, mut copied) = copies();
        let heard = Heard::pretend(1);
        let fits = (LINE / 512) as i64;
        for n in 0..=fits {
            copies.add(1, n * 512, &sound(n * 512, 512));
        }
        let all = taken(&mut copied, Some(&heard));
        assert_eq!((all.len(), all.last()), (LINE + 2, Some(&None)));
        copies.add(1, (fits + 1) * 512, &sound(0, 512));
        let once = taken(&mut copied, Some(&heard));
        assert_eq!(once, samples(0, 512), "it's said once");
        // Many small ones fill the other line first.
        for n in 0..=PIECES as i64 {
            copies.add(1, n, &[[0.0; 2]]);
        }
        assert_eq!(taken(&mut copied, Some(&heard)).last(), Some(&None));
    }
}
