//! Where a render of the whole song, or of a note, ends: once what rings has died away.
use crate::RATE;

/// It has died away once nothing has been louder than this, which is what `measure` calls silent.
const SILENT: f32 = 0.001; // -60 dB

/// For this long. **It has to be longer than any gap between two echoes,** or the render ends in the gap.
const QUIET: usize = 2 * RATE as usize;

/// A sound that never ends is stopped, and then it fades out over this, so that it doesn't end in a click.
const FADE: usize = RATE as usize / 20;

/// Counted in samples from the start of the render, so it's the same however large the pieces are.
pub enum Ends {
    /// Exactly here.
    At(usize),
    Quiet {
        /// Where the last clip ends.
        clips: usize,
        /// How long after that it's stopped at the latest.
        most: usize,
        /// The first moment from which nothing has been heard, up to now.
        since: usize,
    },
}

impl Ends {
    /// Once it's quiet after the last clip, which ends here.
    pub fn once_quiet(clips: usize, most: usize) -> Ends {
        let since = 0;
        Ends::Quiet { clips, most, since }
    }

    /// Where it ends, as far as is known now. What's heard before then can only make that later.
    pub fn at(&self) -> usize {
        match *self {
            Ends::At(at) => at,
            Ends::Quiet { clips, most, since } => (clips.max(since) + QUIET).min(clips + most),
        }
    }

    /// Whether it's stopped, though something was still sounding within the last 2 seconds.
    pub fn is_cut(&self) -> bool {
        match *self {
            Ends::At(_) => false,
            Ends::Quiet { clips, most, since } => since + QUIET > clips + most,
        }
    }

    /// The next pieces of everything that's listened to, from this sample on, and not past the end. They're only changed if
    /// it's stopped soon: what died away just before that is faded too, but nobody can hear that.
    pub fn hears(&mut self, from: usize, pieces: &mut [Vec<[f32; 2]>]) {
        let Ends::Quiet { clips, most, since } = self else {
            return;
        };
        let is_loud = |sample: &[f32; 2]| sample.iter().any(|x| x.abs() > SILENT);
        let last = |piece: &Vec<[f32; 2]>| piece.iter().rposition(is_loud);
        if let Some(last) = pieces.iter().filter_map(last).max() {
            *since = from + last + 1;
        }
        let stops = *clips + *most;
        for piece in pieces {
            for (at, sample) in (from..).zip(piece) {
                let left = stops - 1 - at;
                if left < FADE {
                    *sample = sample.map(|x| x * left as f32 / FADE as f32);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = RATE as usize;
    const CLIPS: usize = 3 * SECOND + 17;

    /// Renders what `sound` gives for each place and sample, in pieces of at most this many.
    fn rendered<const N: usize>(
        most: usize,
        sound: impl Fn(usize) -> [f32; N],
    ) -> (Vec<Vec<[f32; 2]>>, bool) {
        let sound = &sound;
        let mut ends = Ends::once_quiet(CLIPS, 30 * SECOND);
        let mut all = vec![vec![]; N];
        let mut done = 0;
        while done < ends.at() {
            let now = most.min(ends.at() - done);
            let piece = |place: usize| (done..done + now).map(move |at| [0.0, sound(at)[place]]);
            let mut pieces: Vec<Vec<_>> = (0..N).map(|place| piece(place).collect()).collect();
            ends.hears(done, &mut pieces);
            for (all, piece) in all.iter_mut().zip(pieces) {
                all.extend(piece);
            }
            done += now;
        }
        assert_eq!(done, ends.at());
        (all, ends.is_cut())
    }

    /// How long that is with one place, for pieces of any size.
    fn long(sound: impl Fn(usize) -> f32) -> (usize, bool) {
        let [first, rest @ ..] = [512, 7, 4_801, 100_000].map(|most| {
            let (all, is_cut) = rendered(most, |at| [sound(at)]);
            (all[0].clone(), is_cut)
        });
        assert!(rest.iter().all(|other| *other == first));
        (first.0.len(), first.1)
    }

    #[test]
    fn it_ends_two_seconds_after_the_last_thing_that_is_heard() {
        assert_eq!(long(|_| 0.0), (CLIPS + 2 * SECOND, false));
        // Over before the last clip is.
        let early = |at| if at < CLIPS - 5 { 0.5 } else { 0.0 };
        assert_eq!(long(early), (CLIPS + 2 * SECOND, false));
        // A tail of 3 seconds, which is still faintly there after that.
        let tail = |at| match at {
            _ if at < CLIPS + 3 * SECOND => -0.0011,
            _ => 0.0009,
        };
        assert_eq!(long(tail), (CLIPS + 5 * SECOND, false));
        // Echoes a second and three quarters apart.
        let gap = SECOND * 7 / 4;
        let echo = |at: usize| {
            let since = at.saturating_sub(CLIPS);
            if since % gap == 0 && since <= 4 * gap {
                0.1
            } else {
                0.0
            }
        };
        assert_eq!(long(echo), (CLIPS + 4 * gap + 1 + 2 * SECOND, false));
    }

    #[test]
    fn what_never_ends_is_faded_out_after_half_a_minute() {
        let (all, is_cut) = rendered(512, |_| [0.5]);
        assert!(is_cut);
        assert_eq!(all[0].len(), CLIPS + 30 * SECOND);
        let right: Vec<f32> = all[0].iter().map(|sample| sample[1]).collect();
        let (before, fade) = right.split_at(right.len() - SECOND / 20);
        assert!(before.iter().all(|x| *x == 0.5));
        assert!(fade[0] > 0.499 && fade.is_sorted_by(|a, b| a > b));
        assert_eq!(fade.last(), Some(&0.0));
        assert_eq!(long(|_| 0.5), (CLIPS + 30 * SECOND, true));
    }

    #[test]
    fn a_note_can_be_given_less_time_to_ring() {
        let mut ends = Ends::once_quiet(CLIPS, 10 * SECOND);
        assert_eq!(ends.at(), CLIPS + 2 * SECOND);
        let mut pieces = [vec![[0.5; 2]; CLIPS + 10 * SECOND]];
        ends.hears(0, &mut pieces);
        assert_eq!((ends.at(), ends.is_cut()), (CLIPS + 10 * SECOND, true));
        assert_eq!(pieces[0].last(), Some(&[0.0; 2]));
    }

    #[test]
    fn it_goes_on_while_any_of_the_places_still_sounds() {
        let until = CLIPS + 5 * SECOND;
        let (all, is_cut) = rendered(512, |at| [0.0, if at < until { 0.1 } else { 0.0 }]);
        assert!(!is_cut);
        assert_eq!([all[0].len(), all[1].len()], [until + 2 * SECOND; 2]);
    }
}
