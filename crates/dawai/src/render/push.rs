//! How far to turn up the limiter on the final mix to reach a loudness. **Every number it gives has been rendered:** it
//! guesses, plays the bars with that push, measures them and guesses again.
use super::{Render, What};
use crate::{Off, RATE};
use measure::Meter;
use song::{Hold, Id, Records, Step};
use std::time::Instant;

/// How near counts as reached.
const NEAR: f64 = 0.1; // LUFS
/// How many tries it gets.
const RENDERS: usize = 8;

/// Whether the loudness was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Reached,
    /// No push reaches it: the range ends before it, or it falls between two tenths.
    CantReach,
    /// The tries ran out first. It might be reachable.
    NotFound,
}

/// What [`Render::find_push`] found.
#[derive(Clone, Debug, PartialEq)]
pub enum Push {
    /// This push, and what the bars measured with it. If it didn't get there, it's the closest that was tried.
    Found {
        push: f64,
        loudness: f64,
        how: Reach,
    },
    /// There's no loudness to start from, such as when it's silent.
    Nothing,
    /// There was no time for another try. That says nothing about whether the loudness can be reached.
    OutOfTime,
    /// These nodes went wrong on the way, so what was measured isn't the song.
    Broke(Vec<Off>),
}

impl Render {
    /// How far to turn `limiter` up or down for these bars to measure `aim`. `limiter` is what
    /// [`Records::final_mix_louder`] gives, `now` is how loud the bars are as the song is, and it takes no longer than
    /// until `done_by`, as far as it can tell from the last try. The song isn't changed.
    ///
    /// A push is rounded to 0.1 dB before it's tried, and stays in the setting's own range.
    ///
    /// Whoever calls this first refuses a limiter that's off, or whose push something moves: every try
    /// would sound the same then, and the answer would mean nothing.
    pub fn find_push(
        &self,
        (limiter, setting): (Id, &str),
        aim: f64,
        now: Option<f64>,
        done_by: Instant,
    ) -> Result<Push, String> {
        let Some(now) = now else {
            return Ok(Push::Nothing);
        };
        let field = format!("set.{setting}");
        let gone = || format!("{limiter} has no {setting}");
        let is = self.song.value(limiter, "is");
        let is = is.as_ref().and_then(song::Value::text).ok_or_else(gone)?;
        let info = self.song.nodes().get(is).and_then(|n| n.setting(setting));
        let Some(Hold::Number { low, high }) = info.map(|s| s.holds) else {
            return Err(gone());
        };
        let stored = self.song.value(limiter, &field);
        let stored = stored.and_then(|x| x.number()).ok_or_else(gone)?;
        // The ends of the range, in tenths.
        let (low, high) = ((low * 10.0).ceil() / 10.0, (high * 10.0).floor() / 10.0);

        // The loudest push known to be too quiet, the quietest known to be too loud, and the last two tries.
        let (mut below, mut above) = (None, None);
        let mut last = (stored, now);
        match now < aim {
            true => below = Some(stored),
            false => above = Some(stored),
        }
        let mut guess = stored + (aim - now);
        let mut tried: Vec<f64> = vec![];
        let mut closest: Option<(f64, f64)> = None;
        let mut took = std::time::Duration::ZERO;
        while tried.len() < RENDERS {
            // Adding 0 turns -0 into 0, so nobody is told "-0 dB".
            let mut push = ((guess * 10.0).round() / 10.0).clamp(low, high) + 0.0;
            if tried.contains(&push) {
                // There can still be some left between what's too quiet and what's too loud.
                let left = below.zip(above).and_then(|(b, a)| middle(b, a));
                let Some(left) = left else {
                    break;
                };
                push = left;
            }
            let started = Instant::now();
            if started + took >= done_by {
                return Ok(Push::OutOfTime);
            }
            let song = self.song.clone();
            let song = song.with(vec![Step::set(limiter, field.clone(), push)]);
            let (loudness, off) = self.loudness_of(song.map_err(|no| no.to_string())?)?;
            took = started.elapsed();
            if !off.is_empty() {
                return Ok(Push::Broke(off));
            }
            tried.push(push);

            // With no loudness it's too quiet to measure.
            let heard = loudness.unwrap_or(f64::NEG_INFINITY);
            if let Some(heard) = loudness {
                let nearer = closest.is_none_or(|(_, c)| (heard - aim).abs() < (c - aim).abs());
                if nearer {
                    closest = Some((push, heard));
                }
                if (heard - aim).abs() <= NEAR {
                    break;
                }
            }
            match heard < aim {
                true => below = Some(push),
                false => above = Some(push),
            }
            // How much louder it got for each dB. A limiter gives less than it's pushed, and never more.
            let slope = (heard - last.1) / (push - last.0);
            let slope = if slope.is_finite() {
                slope.clamp(0.15, 1.0)
            } else {
                1.0
            };
            guess = if heard.is_finite() {
                last = (push, heard);
                push + (aim - heard) / slope
            } else {
                high
            };
            if let (Some(below), Some(above)) = (below, above)
                && !(below < guess && guess < above)
            {
                guess = (below + above) / 2.0;
            }
        }
        let known = match (below, above) {
            // Two tenths next to each other, with the aim between them.
            (Some(below), Some(above)) => above - below < 0.15,
            (Some(_), None) => tried.contains(&high),
            (None, _) => tried.contains(&low),
        };
        Ok(match closest {
            Some((push, loudness)) => Push::Found {
                push,
                loudness,
                how: if (loudness - aim).abs() <= NEAR {
                    Reach::Reached
                } else if known {
                    Reach::CantReach
                } else {
                    Reach::NotFound
                },
            },
            None => Push::Nothing,
        })
    }

    /// How loud the bars are in this copy of the song, and what went wrong on the way. It's the final mix as it leaves,
    /// whatever comes after the limiter.
    fn loudness_of(&self, song: Records) -> Result<(Option<f64>, Vec<Off>), String> {
        let what = match self.what {
            What::Bars { from, to, .. } => What::Bars {
                from,
                to,
                tracks: vec![],
                only_these: false,
            },
            ref other => other.clone(),
        };
        let render = Render {
            song,
            recordings: self.recordings.clone(),
            what,
        };
        let mut rendering = render.begin()?;
        let mut meter = Meter::new(RATE).map_err(|e| e.to_string())?;
        while let Some([mix, ..]) = rendering.next() {
            meter.add(mix);
        }
        Ok((meter.finish().loudness, rendering.finish().off))
    }
}

/// The tenth in the middle of those strictly between these two. Nothing, if there's none.
fn middle(below: f64, above: f64) -> Option<f64> {
    // In whole tenths, with room for how they're kept.
    let first = (below * 10.0 + 1e-6).floor() + 1.0;
    let last = (above * 10.0 - 1e-6).ceil() - 1.0;
    (first <= last).then(|| ((first + last) / 2.0).floor() / 10.0)
}

#[test]
fn every_tenth_between_is_tried_before_it_gives_up() {
    assert_eq!(middle(5.0, 6.0), Some(5.5));
    assert_eq!(middle(5.9, 6.0), None);
    assert_eq!(middle(5.8, 6.0), Some(5.9));
    assert_eq!(middle(5.13, 5.2), None);
    assert_eq!(middle(-0.2, 0.0), Some(-0.1));
}
