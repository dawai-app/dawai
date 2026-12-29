//! Where a render ends: at its last sample, or for a note and for bars with a tail, once what rings has died away.
/// It has died away once nothing has been louder than this, which is what `measure` calls silent.
const SILENT: f32 = 0.001; // -60 dB

/// For this long. So much silence is given after the last thing that's heard.
const QUIET: usize = 2; // seconds

/// How long a render goes on listening for a tail after that. **It has to be longer than any gap between two echoes,**
/// or the last ones are missing. Echo's longest is 4 beats at 20 a minute, which is 12 seconds.
const SLOWEST_ECHO_MS: usize = 12_500;

/// A sound that never ends is stopped, and then it fades out over this, so that it doesn't end in a click.
const FADE_MS: usize = 50;

/// The whole song is cut where it ends, whatever still sounds there. So its last few milliseconds fade out.
const SONG_FADE_MS: usize = 5;

/// Counted in samples from the start of the render, so it's the same however large the pieces are.
pub enum Ends {
    /// Exactly here, faded out over so many samples before that.
    At { at: usize, fade: usize },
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
    /// Exactly here, and nothing is faded.
    pub fn at_once(at: usize) -> Ends {
        Ends::At { at, fade: 0 }
    }

    /// The whole song, which ends here.
    pub fn faded(at: usize, rate: u32) -> Ends {
        let fade = SONG_FADE_MS * rate as usize / 1000;
        Ends::At { at, fade }
    }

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

    /// For some bars and what rings after them: it's listened to for as long as the slowest echo can keep silent, and ends as soon
    /// as the last of it is over.
    pub fn once_rung_out(bars: usize, most: usize, rate: u32) -> Ends {
        let mut ends = Ends::once_quiet(bars, most, rate);
        if let Ends::Quiet {
            listens,
            gives,
            fade,
            ..
        } = &mut ends
        {
            (*listens, *gives) = (SLOWEST_ECHO_MS * rate as usize / 1000, *fade);
        }
        ends
    }

    /// How far to play, as far as is known now. It's never before [`at`](Ends::at).
    pub fn plays_to(&self) -> usize {
        match *self {
            Ends::At { at, .. } => at,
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
            Ends::At { at, .. } => at,
            Ends::Quiet { clips, most, .. } => clips + most,
        }
    }

    /// Where it ends, as far as is known now. What's heard before [`plays_to`](Ends::plays_to) can only make that later.
    pub fn at(&self) -> usize {
        match *self {
            Ends::At { at, .. } => at,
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
            Ends::At { .. } => false,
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
    /// it's stopped soon: what died away just before that is faded too, but nobody can hear that. All of them fade alike, so
    /// what adds up still does.
    pub fn hears(&mut self, from: usize, pieces: &mut [Vec<[f32; 2]>]) {
        let (clips, most, since, fade) = match self {
            Ends::At { at, fade } => return fades(from, pieces, *at, *fade),
            Ends::Quiet {
                clips,
                most,
                since,
                fade,
                ..
            } => (clips, most, since, fade),
        };
        let is_loud = |sample: &[f32; 2]| sample.iter().any(|x| x.abs() > SILENT);
        let last = |piece: &Vec<[f32; 2]>| piece.iter().rposition(is_loud);
        if let Some(last) = pieces.iter().filter_map(last).max() {
            *since = from + last + 1;
        }
        fades(from, pieces, *clips + *most, *fade);
    }
}

/// The last so many samples before `stops` go down evenly to nothing. The others stay as they are.
fn fades(from: usize, pieces: &mut [Vec<[f32; 2]>], stops: usize, fade: usize) {
    for piece in pieces {
        for (at, sample) in (from..).zip(piece) {
            let left = stops - 1 - at;
            if left < fade {
                *sample = sample.map(|x| x * left as f32 / fade as f32);
            }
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
        let mut done = 0;
        while done < ends.plays_to() {
            let now = most.min(ends.plays_to() - done);
            let piece = |place: usize| (done..done + now).map(move |at| [0.0, sound(at)[place]]);
            let mut pieces: Vec<Vec<_>> = (0..N).map(|place| piece(place).collect()).collect();
            ends.hears(done, &mut pieces);
            done += now;
            for (all, piece) in all.iter_mut().zip(pieces) {
                all.extend(piece);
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

    /// However large the pieces are, and for each place alike.
    #[test]
    fn the_whole_song_ends_right_there_and_only_its_last_5_ms_fade() {
        for (rate, fade) in [(RATE, 240), (44_100, 220)] {
            for most in [7, 512, 100_000] {
                let (all, is_cut) = until(Ends::faded(CLIPS, rate), most, |_| [0.5, -0.25]);
                assert!(!is_cut);
                for (all, is) in all.iter().zip([0.5, -0.25]) {
                    assert_eq!(all.len(), CLIPS);
                    let (before, last) = all.split_at(CLIPS - fade);
                    assert!(before.iter().all(|sample| sample[1] == is));
                    let right = |n: usize| is * (fade - 1 - n) as f32 / fade as f32;
                    assert!(
                        last.iter()
                            .enumerate()
                            .all(|(n, sample)| sample[1] == right(n))
                    );
                }
            }
        }
        // One that's shorter than that, and one with nothing in it.
        let (all, _) = until(Ends::faded(100, RATE), 512, |_| [0.5]);
        assert_eq!((all[0].len(), all[0][99]), (100, [0.0; 2]));
        assert_eq!(until(Ends::faded(0, RATE), 512, |_| [0.5]).0[0].len(), 0);
        let (all, _) = until(Ends::at_once(CLIPS), 512, |_| [0.5]);
        assert!(all[0].len() == CLIPS && all[0].iter().all(|sample| sample[1] == 0.5));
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
