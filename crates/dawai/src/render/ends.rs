//! Where a render of the whole song, or of a note, ends: once what rings has died away.
/// It has died away once nothing has been louder than this, which is what `measure` calls silent.
const SILENT: f32 = 0.001; // -60 dB

/// For this long. So much silence is given after the last thing that's heard.
const QUIET: usize = 2; // seconds

/// How long a render of the whole song goes on listening after that. **It has to be longer than any gap between two echoes,**
/// or the last ones are missing. Echo's longest is 4 beats at 20 a minute, which is 12 seconds.
const SLOWEST_ECHO_MS: usize = 12_500;

/// A sound that never ends is stopped, and then it fades out over this, so that it doesn't end in a click.
const FADE_MS: usize = 50;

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
        /// How long it's listened to from then on, in case something is heard after all. At least [`QUIET`].
        listens: usize,
        /// [`QUIET`], in samples.
        quiet: usize,
        /// How much silence is given after the last thing that's heard.
        gives: usize,
        /// How many samples it fades out over.
        fade: usize,
    },
}

impl Ends {
    /// Once it's quiet after the last clip, which ends here.
    pub fn once_quiet(clips: usize, most: usize, rate: u32) -> Ends {
        let rate = rate as usize;
        Ends::Quiet {
            clips,
            most,
            since: 0,
            listens: QUIET * rate,
            quiet: QUIET * rate,
            gives: QUIET * rate,
            fade: FADE_MS * rate / 1000,
        }
    }

    /// The same, and it's listened to for as long as the slowest echo can keep silent. Where it ends doesn't change if there's none.
    pub fn once_echoes_are_over(clips: usize, most: usize, rate: u32) -> Ends {
        let mut ends = Ends::once_quiet(clips, most, rate);
        if let Ends::Quiet { listens, .. } = &mut ends {
            *listens = SLOWEST_ECHO_MS * rate as usize / 1000;
        }
        ends
    }

    /// For some bars and what rings after them: it's listened to for as long as the slowest echo can keep silent, and ends as soon
    /// as the last of it is over.
    pub fn once_rung_out(bars: usize, most: usize, rate: u32) -> Ends {
        let mut ends = Ends::once_echoes_are_over(bars, most, rate);
        if let Ends::Quiet { gives, fade, .. } = &mut ends {
            *gives = *fade;
        }
        ends
    }

    /// How far to play, as far as is known now. It's never before [`at`](Ends::at), and what's after that is only given if
    /// something is heard there: see [`HeldBack`].
    pub fn plays_to(&self) -> usize {
        match *self {
            Ends::At(at) => at,
            Ends::Quiet {
                clips,
                most,
                since,
                listens,
                ..
            } => (clips.max(since) + listens).min(clips + most),
        }
    }

    /// How far it can play at the very most.
    pub fn at_most(&self) -> usize {
        match *self {
            Ends::At(at) => at,
            Ends::Quiet { clips, most, .. } => clips + most,
        }
    }

    /// Where it ends, as far as is known now. What's heard before [`plays_to`](Ends::plays_to) can only make that later.
    pub fn at(&self) -> usize {
        match *self {
            Ends::At(at) => at,
            Ends::Quiet {
                clips,
                most,
                since,
                gives,
                ..
            } => (clips.max(since) + gives).min(clips + most),
        }
    }

    /// Where what rings after the last clip is over, as far as is known now. If nothing does, that's where the clip ends.
    pub fn rung_out(&self) -> usize {
        match *self {
            Ends::Quiet { clips, since, .. } if since <= clips => clips,
            _ => self.at(),
        }
    }

    /// Whether it's stopped, though something was still sounding within the last 2 seconds.
    pub fn is_cut(&self) -> bool {
        match *self {
            Ends::At(_) => false,
            Ends::Quiet {
                clips,
                most,
                since,
                quiet,
                ..
            } => since + quiet > clips + most,
        }
    }

    /// The next pieces of everything that's listened to, from this sample on, and not past the end. They're only changed if
    /// it's stopped soon: what died away just before that is faded too, but nobody can hear that.
    pub fn hears(&mut self, from: usize, pieces: &mut [Vec<[f32; 2]>]) {
        let Ends::Quiet {
            clips,
            most,
            since,
            fade,
            ..
        } = self
        else {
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
                if left < *fade {
                    *sample = sample.map(|x| x * left as f32 / *fade as f32);
                }
            }
        }
    }
}

/// What was played past the end as it's known so far. It's given once something is heard after it, and otherwise never.
#[derive(Default)]
pub struct HeldBack(Vec<[f32; 2]>);

impl HeldBack {
    /// Hands over all that comes before the end, which is this many samples before the end of this piece.
    pub fn add(&mut self, piece: &[[f32; 2]], past: usize, take: &mut impl FnMut(&[[f32; 2]])) {
        self.0.extend_from_slice(piece);
        let ready = self.0.len().saturating_sub(past);
        if ready > 0 {
            take(&self.0[..ready]);
            self.0.drain(..ready);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RATE;

    const SECOND: usize = RATE as usize;
    const CLIPS: usize = 3 * SECOND + 17;

    /// Renders what `sound` gives for each place and sample, in pieces of at most this many.
    fn rendered<const N: usize>(
        most: usize,
        sound: impl Fn(usize) -> [f32; N],
    ) -> (Vec<Vec<[f32; 2]>>, bool) {
        until(Ends::once_quiet(CLIPS, 30 * SECOND, RATE), most, sound)
    }

    fn until<const N: usize>(
        mut ends: Ends,
        most: usize,
        sound: impl Fn(usize) -> [f32; N],
    ) -> (Vec<Vec<[f32; 2]>>, bool) {
        let sound = &sound;
        let mut all = vec![vec![]; N];
        let mut held: [HeldBack; N] = std::array::from_fn(|_| HeldBack::default());
        let mut done = 0;
        while done < ends.plays_to() {
            let now = most.min(ends.plays_to() - done);
            let piece = |place: usize| (done..done + now).map(move |at| [0.0, sound(at)[place]]);
            let mut pieces: Vec<Vec<_>> = (0..N).map(|place| piece(place).collect()).collect();
            ends.hears(done, &mut pieces);
            done += now;
            let past = done.saturating_sub(ends.at());
            for ((all, held), piece) in all.iter_mut().zip(&mut held).zip(pieces) {
                held.add(&piece, past, &mut |piece| all.extend_from_slice(piece));
            }
        }
        assert!(all.iter().all(|all| all.len() == ends.at()));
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

    /// How long it lasts, whether it's stopped, and where what rings is over.
    fn rung(sound: impl Fn(usize) -> f32) -> (usize, bool, usize) {
        let mut ends = Ends::once_rung_out(CLIPS, 30 * SECOND, RATE);
        let mut done = 0;
        while done < ends.plays_to() {
            let now = 512.min(ends.plays_to() - done);
            let piece = (done..done + now).map(|at| [sound(at); 2]).collect();
            ends.hears(done, &mut [piece]);
            done += now;
        }
        (done, ends.is_cut(), ends.rung_out())
    }

    #[test]
    fn bars_with_a_tail_end_as_soon_as_it_has_died_away() {
        let fade = SECOND / 20;
        let until = |end: usize| move |at: usize| if at < end { 0.5 } else { 0.0 };
        assert_eq!(rung(until(CLIPS)).2, CLIPS);
        assert_eq!(rung(until(CLIPS + 1_000)).2, CLIPS + 1_000 + fade);
        // An echo 12 seconds later is waited for.
        let late = CLIPS + 12 * SECOND;
        let echo = |at: usize| if at < CLIPS || at == late { 0.5 } else { 0.0 };
        assert_eq!(rung(echo).2, late + 1 + fade);
        let most = CLIPS + 30 * SECOND;
        assert_eq!(rung(|_| 0.5), (most, true, most));
        // A click every 0.4 seconds never stops either, though it's silent just before the end.
        let click = |at: usize| if at % (SECOND * 2 / 5) == 0 { 0.5 } else { 0.0 };
        assert!(rung(click).1);
        // One that stops well before that has died away.
        let some = |at: usize| {
            if at < most - 3 * SECOND {
                click(at)
            } else {
                0.0
            }
        };
        assert!(!rung(some).1);
    }

    #[test]
    fn a_song_waits_for_the_slowest_echo_and_ends_no_later_without_one() {
        for rate in [RATE, 44_100] {
            let second = rate as usize;
            let song = || Ends::once_echoes_are_over(CLIPS, 30 * second, rate);
            // Three repeats, 12 seconds apart, and then only something that nobody can hear.
            let echo = |at: usize| match at.checked_sub(CLIPS) {
                Some(since) if since % (12 * second) == 0 && since <= 24 * second => [0.1],
                _ => [0.0005],
            };
            for most in [512, 100_000] {
                let (all, is_cut) = until(song(), most, echo);
                assert!(!is_cut);
                assert_eq!(all[0].len(), CLIPS + 24 * second + 1 + 2 * second);
                let right = all[0].iter().enumerate();
                assert!(right.clone().all(|(at, sample)| sample[1] == echo(at)[0]));
                assert_eq!(right.filter(|(_, sample)| sample[1] == 0.1).count(), 3);
            }
            let plain = || Ends::once_quiet(CLIPS, 30 * second, rate);
            // With nothing that far apart it's the same as before, also when it's stopped.
            for rings in [0, 5, 27, 29, 40] {
                let tail = |at| {
                    [if at < CLIPS + rings * second {
                        0.3
                    } else {
                        0.0
                    }]
                };
                assert!(
                    until(song(), 512, tail) == until(plain(), 512, tail),
                    "{rings} s at {rate}"
                );
            }
        }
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
        let mut ends = Ends::once_quiet(CLIPS, 10 * SECOND, RATE);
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
