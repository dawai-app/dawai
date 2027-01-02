//! How far to turn up the limiter on the final mix to reach a loudness. **Every number it gives has been rendered:** it
//! guesses, plays the bars with that push, measures them and guesses again.
use super::{Render, What};
use crate::Off;
use crate::measuring::Listened;
use song::{Hold, Records, Step};
use std::time::Instant;
use time::Ticks;
use tools::{Find, Push, Reach};

/// How near counts as reached.
const NEAR: f64 = 0.1; // LUFS
/// A loudness, if it's loud enough to have one, and what went wrong on the way.
type Measured = (Option<f64>, Vec<Off>);
/// How many tries it gets.
const RENDERS: usize = 8;

impl Render {
    /// How far to turn the limiter up or down for these bars to measure the aim. The song isn't changed.
    ///
    /// A push is rounded to 0.1 dB before it's tried, and stays in the setting's own range.
    ///
    /// Whoever calls this first refuses a limiter that's off, or whose push something moves: every try
    /// would sound the same then, and the answer would mean nothing.
    pub fn find_push(&self, find: &Find) -> Result<Push, String> {
        self.find_push_while(find, &|_, _| true)
    }

    /// The same, and it says which try it's at, from 1, and how far that is, from 0 to 1. Once that gives false it stops, within
    /// a moment, and there's no push.
    pub(crate) fn find_push_while(
        &self,
        find: &Find,
        goes_on: &dyn Fn(usize, f64) -> bool,
    ) -> Result<Push, String> {
        let &Find {
            limiter: (limiter, setting),
            aim,
            now,
            done_by,
            is_wanted,
        } = find;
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
        // What's set was heard just now. If that's near enough, there's nothing to change.
        if (now - aim).abs() <= NEAR {
            return Ok(Push::Found {
                push: stored,
                loudness: now,
                how: Reach::Reached,
            });
        }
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
            if !is_wanted() || started + took >= done_by {
                return Ok(Push::OutOfTime);
            }
            let song = self.song.clone();
            let song = song.with(vec![Step::set(limiter, field.clone(), push)]);
            let song = song.map_err(|no| no.to_string())?;
            let nth = tried.len() + 1;
            let Some((loudness, off)) = self.loudness_of(song, &|done| goes_on(nth, done))? else {
                return Ok(Push::OutOfTime);
            };
            took = started.elapsed();
            if !off.is_empty() {
                return Ok(Push::Broke(off.iter().map(|off| off.node).collect()));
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
    /// whatever comes after the limiter. Nothing if it was stopped: `goes_on` is asked before each piece, with how far it is.
    pub(crate) fn loudness_of(
        &self,
        song: Records,
        goes_on: &dyn Fn(f64) -> bool,
    ) -> Result<Option<Measured>, String> {
        let what = match self.what {
            What::Bars { from, to, .. } => What::Bars {
                from,
                to,
                tracks: vec![],
                only_these: false,
                launched: vec![],
                given: None,
            },
            ref other => other.clone(),
        };
        let render = Render {
            song,
            recordings: self.recordings.clone(),
            what,
            rate: crate::RATE,
            before_levels: false,
        };
        let from = match render.what {
            What::Bars { from, .. } => from,
            _ => Ticks(0),
        };
        let mut listened = Listened::new(render.begin()?, goes_on);
        // As `hear` measures it, so that this and what's said of the song as it is differ only by the push.
        let loudness = tools::loudness(&mut listened, from)?;
        Ok(listened.off().map(|off| (loudness, off)))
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
