//! Measures a sound while it's rendered: everything that's listened to at once, a short piece of each at a time.
use super::Sound;
use measure::{Meter, Numbers};
use std::time::{Duration, Instant};

/// A stretch that's cut out of a song begins and ends in the middle of its sound. That would be a click, with its own peak
/// and brightness, so this much of each end is faded. It's only in the numbers: what's rendered isn't changed.
const FADE: f64 = 0.001; // seconds

/// The standard's loudness needs this much sound. Less is given silence after it.
const SHORTEST: f64 = 0.4; // seconds

/// How long it has to have worked before it's said how long all of it takes.
const TRIES: Duration = Duration::from_millis(1_500);

/// A Mac can become busier than it was, so not everything that would just fit is offered.
const SPARE: f64 = 0.8;

#[derive(Debug, PartialEq)]
pub enum Stopped {
    /// Others were first, and what's left of the time isn't enough.
    Busy,
    /// Only about this many seconds of it can be done in one call.
    TooLong(f64),
    CantPlay(String),
}

/// The numbers of the final mix and of each track, and the pitches each track plays. `called` is when an agent asked, and
/// `most` how long that may take. A stretch from the start of the song isn't cut there, so its start isn't faded.
pub fn all(
    sound: &mut dyn Sound,
    is_start: bool,
    called: Instant,
    most: Duration,
) -> Result<(Vec<Numbers>, Vec<Vec<i64>>), Stopped> {
    let waited = called.elapsed();
    let began = Instant::now();
    if waited >= most {
        return Err(Stopped::Busy);
    }
    let (rate, samples) = (sound.rate(), sound.samples());
    let pitches = sound.pitches();
    let mut meters: Vec<Meter> = vec![];
    let new = || Meter::new(rate).map_err(|e| Stopped::CantPlay(e.to_string()));
    let fade = Fade {
        long: (f64::from(rate) * FADE) as usize,
        samples,
        is_start,
    };
    let (mut done, mut faded) = (0, vec![]);
    while let Some(pieces) = sound.piece() {
        while meters.len() < pieces.len() {
            meters.push(new()?);
        }
        let long = pieces.first().map_or(0, Vec::len);
        for (meter, piece) in meters.iter_mut().zip(pieces) {
            match fade.reaches(done, long) {
                false => meter.add(piece),
                true => {
                    faded.clear();
                    let each = piece.iter().zip(done..);
                    faded.extend(each.map(|(sample, at)| sample.map(|x| x * fade.at(at))));
                    meter.add(&faded);
                }
            }
        }
        done += long;
        let pace = Pace {
            done: done as f64 / f64::from(rate),
            all: samples as f64 / f64::from(rate),
            took: began.elapsed(),
        };
        pace.is_in_time(waited, most)?;
    }
    let short = (f64::from(rate) * SHORTEST).ceil() as usize;
    if done < short {
        let silence = vec![[0.0; 2]; short - done];
        meters.iter_mut().for_each(|meter| meter.add(&silence));
    }
    Ok((meters.into_iter().map(Meter::finish).collect(), pitches))
}

struct Fade {
    long: usize,
    samples: usize,
    is_start: bool,
}

impl Fade {
    /// Whether any of these samples is faded.
    fn reaches(&self, from: usize, many: usize) -> bool {
        !self.is_start && from < self.long || from + many + self.long > self.samples
    }

    fn at(&self, at: usize) -> f32 {
        let end = self.samples.saturating_sub(at + 1);
        let near = if self.is_start { end } else { end.min(at) };
        (near as f32 / self.long as f32).min(1.0)
    }
}

/// How quickly it goes. This song on this Mac says best how long it takes: thirty tracks take far longer than three.
struct Pace {
    /// In seconds of sound.
    done: f64,
    all: f64,
    took: Duration,
}

impl Pace {
    fn is_in_time(&self, waited: Duration, most: Duration) -> Result<(), Stopped> {
        if self.took < TRIES || self.done >= self.all {
            return Ok(());
        }
        let (took, most) = (self.took.as_secs_f64(), most.as_secs_f64());
        let needs = took * self.all / self.done;
        if needs > most {
            return Err(Stopped::TooLong(most * SPARE * self.done / took));
        }
        match waited.as_secs_f64() + needs > most {
            true => Err(Stopped::Busy),
            false => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// The same sound in every place, in pieces of this size.
    struct Pretend {
        sound: Vec<[f32; 2]>,
        size: usize,
        done: usize,
        pieces: Vec<Vec<[f32; 2]>>,
    }

    impl Sound for Pretend {
        fn rate(&self) -> u32 {
            RATE
        }
        fn samples(&self) -> usize {
            self.sound.len()
        }
        fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
            let end = (self.done + self.size).min(self.sound.len());
            let piece = &self.sound[self.done..end];
            self.pieces.fill(piece.to_vec());
            self.done = end;
            (!piece.is_empty()).then_some(&self.pieces)
        }
        fn pitches(&self) -> Vec<Vec<i64>> {
            vec![vec![36]]
        }
    }

    fn measured(sound: Vec<[f32; 2]>, size: usize, is_start: bool) -> Vec<Numbers> {
        let mut sound = Pretend {
            sound,
            size,
            done: 0,
            pieces: vec![vec![]; 2],
        };
        let most = Duration::from_secs(45);
        let (numbers, pitches) = all(&mut sound, is_start, Instant::now(), most).unwrap();
        assert_eq!(pitches, [[36]]);
        numbers
    }

    fn tone(samples: usize) -> Vec<[f32; 2]> {
        let at = |i: usize| (i as f32 * 0.013 + 1.5).sin() * 0.89;
        (0..samples).map(|i| [at(i); 2]).collect()
    }

    /// About 99 Hz at -1 dB, and it begins and ends near its highest.
    #[test]
    fn a_loud_tone_cut_out_of_a_song_reads_no_higher_than_it_is() {
        for size in [512, 48, 37, 100_000] {
            let [mix, track] = measured(tone(48_000), size, false)[..] else {
                panic!("both places are measured");
            };
            assert_eq!(mix, track);
            let peak = mix.peak.unwrap();
            assert!((-1.1..=-1.0).contains(&peak), "{peak} with {size}");
        }
        // Cut dead it reads higher: that's what the fade is for.
        let mut dead = Meter::new(RATE).unwrap();
        dead.add(&tone(48_000));
        assert!(dead.finish().peak.unwrap() > -0.9);
    }

    #[test]
    fn what_begins_with_the_song_keeps_its_first_hit() {
        let mut hit = vec![[0.0; 2]; 24_000];
        hit[..20].fill([0.9; 2]);
        let peak = |is_start| measured(hit.clone(), 512, is_start)[0].peak.unwrap();
        assert!(peak(true) > -2.0, "{}", peak(true));
        assert!(peak(false) < -6.0, "{}", peak(false));
    }

    /// Wherever it's cut from.
    #[test]
    fn the_end_is_always_faded() {
        for is_start in [true, false] {
            let mut hit = vec![[0.0; 2]; 24_000];
            hit[23_980..].fill([0.9; 2]);
            let peak = measured(hit, 512, is_start)[0].peak.unwrap();
            assert!(peak < -6.0, "{peak}");
        }
    }

    #[test]
    fn a_very_short_one_still_has_a_loudness() {
        for samples in [2_400, 19_199, 19_200] {
            assert!(measured(tone(samples), 512, false)[1].loudness.is_some());
        }
    }

    #[test]
    fn it_gives_up_as_soon_as_its_clear_it_wont_be_done_in_time() {
        let most = Duration::from_secs(45);
        let after = |waited, done, all, took| {
            let took = Duration::from_secs_f64(took);
            Pace { done, all, took }.is_in_time(Duration::from_secs(waited), most)
        };
        // Ten times as quick as it's played.
        assert_eq!(after(0, 20.0, 400.0, 2.0), Ok(()));
        assert_eq!(after(0, 20.0, 500.0, 2.0), Err(Stopped::TooLong(360.0)));
        // It would fit, if others hadn't been first.
        assert_eq!(after(10, 20.0, 400.0, 2.0), Err(Stopped::Busy));
        assert_eq!(after(40, 20.0, 500.0, 2.0), Err(Stopped::TooLong(360.0)));
        // The first moment says too little, and what's done is done.
        assert_eq!(after(0, 0.1, 500.0, 1.0), Ok(()));
        assert_eq!(after(40, 90.0, 90.0, 9.0), Ok(()));
    }

    #[test]
    fn if_the_time_was_up_before_it_began_nothing_is_rendered() {
        let mut sound = Pretend {
            sound: tone(100),
            size: 10,
            done: 0,
            pieces: vec![vec![]; 2],
        };
        let long_ago = Instant::now() - Duration::from_millis(5);
        let went = all(&mut sound, false, long_ago, Duration::from_millis(1));
        assert_eq!(went.unwrap_err(), Stopped::Busy);
        assert_eq!(sound.done, 0);
    }
}
