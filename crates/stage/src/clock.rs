//! The running clock: how much has been played, and where in the song that is.
use song::{Id, Kind, Records, Value};
#[cfg(test)]
mod tests;

use time::{Line, SignatureChange, TempoChange, Ticks, TimeError, TimeMap};

/// One exact place while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// Ticks played since the stage was made. This never goes back, whatever the song does.
    pub running: Ticks,
    /// Where the song is then.
    pub song: Ticks,
    /// How many samples have been played by then. It's heard on the next one.
    pub sample: i64,
}

/// Turns samples played into the running clock, and that into where the song is.
///
/// It's worked out from where playing last changed course, and never added up. Going round starts each time on the
/// sample nearest to where it should, as the engine does.
#[derive(Clone, Debug)]
pub(crate) struct Clock {
    map: TimeMap,
    rate: f64,
    /// Where it last changed course: a jump, or a new tempo or signature.
    from: Place,
    round: Option<(Ticks, Ticks)>,
    /// Samples played so far.
    played: i64,
    pub playing: bool,
}

/// A stretch played without going back: the first time from where it started, and then each time round.
#[derive(Clone, Copy, Debug)]
struct Pass {
    number: i64,
    /// The song's ticks in it, up to but not including the second.
    from: Ticks,
    to: Ticks,
    running: Ticks,
    /// Samples played when it begins and when it ends.
    begins: i64,
    ends: i64,
}

impl Clock {
    pub fn new(records: &Records, rate: f64) -> Clock {
        Clock {
            map: time_map(records),
            rate,
            from: Place {
                running: Ticks(0),
                song: Ticks(0),
                sample: 0,
            },
            round: None,
            played: 0,
            playing: false,
        }
    }

    pub fn map(&self) -> &TimeMap {
        &self.map
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn played(&self) -> i64 {
        self.played
    }

    /// The first tick that hasn't been played.
    pub fn now(&self) -> Place {
        self.place(self.first_tick(self.played))
    }

    pub fn played_to(&mut self, sample: i64) {
        self.played = self.played.max(sample);
    }

    pub fn jump(&mut self, to: Ticks, round: Option<(Ticks, Ticks)>) {
        self.from = Place {
            running: self.first_tick(self.played),
            song: to,
            sample: self.played,
        };
        self.round = round.filter(|(from, end)| from < end);
    }

    pub fn round(&self) -> Option<(Ticks, Ticks)> {
        self.round
    }

    /// The tempo or a signature is different from here on.
    pub fn use_map(&mut self, map: TimeMap, from: Place) {
        self.map = map;
        self.from = from;
    }

    fn sample_in_song(&self, tick: Ticks) -> i64 {
        self.map.seconds(tick).nearest_sample(self.rate)
    }

    fn exact(&self, tick: Ticks) -> f64 {
        self.map.seconds(tick).0 * self.rate
    }

    /// The stretch that goes round, if playing ever gets to its end.
    fn goes_round(&self) -> Option<(Ticks, Ticks)> {
        self.round.filter(|(_, end)| self.from.song < *end)
    }

    fn pass(&self, number: i64) -> Pass {
        let Place {
            running,
            song,
            sample,
        } = self.from;
        let Some((from, to)) = self.goes_round() else {
            return Pass {
                number: 0,
                from: song,
                to: Ticks(i64::MAX),
                running,
                begins: sample,
                ends: i64::MAX,
            };
        };
        let first = self.exact(to) - self.exact(song);
        let long = self.exact(to) - self.exact(from);
        let ends = |times: i64| sample + (first + times as f64 * long).round() as i64;
        if number == 0 {
            return Pass {
                number,
                from: song,
                to,
                running,
                begins: sample,
                ends: ends(0),
            };
        }
        Pass {
            number,
            from,
            to,
            running: Ticks(running.0 + (to.0 - song.0) + (number - 1) * (to.0 - from.0)),
            begins: ends(number - 1),
            ends: ends(number),
        }
    }

    /// The pass this many samples, or this running tick, falls in.
    fn pass_at(&self, sample: i64) -> Pass {
        let Some((from, to)) = self.goes_round() else {
            return self.pass(0);
        };
        let long = self.exact(to) - self.exact(from);
        let after = (sample - self.pass(0).ends) as f64;
        // Rounding can put it one out either way.
        let guess = ((after / long).floor() as i64).max(-1);
        let near = (guess..=guess + 2).map(|n| self.pass(n.max(0)));
        let mut near = near.filter(|pass| sample < pass.ends);
        near.next().unwrap_or_else(|| self.pass(guess + 3))
    }

    fn pass_of(&self, running: Ticks) -> Pass {
        let first = self.pass(0);
        let end = first.to.0.saturating_sub(first.from.0);
        let after = running.0 - first.running.0;
        match self.goes_round() {
            Some((from, to)) if after >= end => self.pass(1 + (after - end) / (to.0 - from.0)),
            _ => first,
        }
    }

    /// The first running tick that's heard on this sample or later. A block plays the ticks from its own first one up
    /// to the next block's, so every tick is in exactly one.
    pub fn first_tick(&self, sample: i64) -> Ticks {
        let sample = sample.max(self.from.sample);
        let pass = self.pass_at(sample);
        let tick = if sample == pass.begins {
            pass.from // a pass begins on a tick, not a sample
        } else {
            let in_song = self.sample_in_song(pass.from) + (sample - pass.begins);
            let tick = self.map.first_tick(in_song, self.rate);
            tick.clamp(pass.from, pass.to)
        };
        Ticks(pass.running.0 + (tick.0 - pass.from.0))
    }

    /// Where the song is at a running tick, and the sample that's heard on.
    pub fn place(&self, running: Ticks) -> Place {
        let pass = self.pass_of(running);
        let song = Ticks(pass.from.0 + (running.0 - pass.running.0));
        let sample = pass.begins + self.sample_in_song(song) - self.sample_in_song(pass.from);
        Place {
            running,
            song,
            // A time round that's a sample short plays its last tick on its last sample.
            sample: sample.min(pass.ends - 1),
        }
    }

    /// The next running tick, from this one on, where `find` finds a place in the song. It's given a stretch of the
    /// song that's played without going back. `None` if going round never comes to one.
    pub fn find(
        &self,
        running: Ticks,
        find: impl Fn(Ticks, Ticks) -> Option<Ticks>,
    ) -> Option<Ticks> {
        let first = self.pass_of(running);
        // The rest of this pass, and then one whole time round: after that it's all the same.
        for number in first.number..=first.number + 1 {
            let pass = self.pass(number);
            let start = Ticks(pass.from.0 + (running.0 - pass.running.0).max(0));
            if let Some(found) = find(start, pass.to).filter(|at| *at < pass.to) {
                return Some(Ticks(pass.running.0 + (found.0 - pass.from.0)));
            }
            if self.goes_round().is_none() {
                break;
            }
        }
        None
    }

    /// When it next goes back, if it does.
    pub fn next_round(&self, running: Ticks) -> Option<Ticks> {
        self.goes_round()?;
        Some(self.pass(self.pass_of(running).number + 1).running)
    }

    /// The next line. One exactly here is its own answer. If the stretch that goes round has no such line in it, each
    /// time it goes back counts as one.
    pub fn next_line(&self, line: Line, running: Ticks) -> Ticks {
        let found = self.find(running, |from, _| Some(self.map.next(line, from)));
        found
            .or_else(|| self.next_round(running))
            .unwrap_or(running)
    }

    /// TRIAL: every pass there is from one running tick to another: from, to, how much to add to a place in the song to
    /// get the running tick, and whether it goes back to begin.
    pub fn passes(&self, from: Ticks, to: Ticks) -> Vec<(i64, i64, i64, bool)> {
        let mut number = self.pass_of(from).number;
        let mut all = vec![];
        loop {
            let pass = self.pass(number);
            let end = pass.running.0.saturating_add(pass.to.0 - pass.from.0);
            let (start, stop) = (pass.running.0.max(from.0), end.min(to.0));
            if start >= to.0 {
                return all;
            }
            if start < stop {
                let back = number > 0 && pass.running.0 >= from.0;
                all.push((start, stop, pass.running.0 - pass.from.0, back));
            }
            if self.goes_round().is_none() {
                return all;
            }
            number += 1;
        }
    }

    /// TRIAL: whether the song has just gone back at this running tick.
    pub fn goes_back_at(&self, running: Ticks) -> bool {
        let pass = self.pass_of(running);
        pass.number > 0 && pass.running == running
    }

    /// The stretches of the song played from one running tick to another. Going round many times gives each once.
    pub fn stretches(&self, from: Ticks, to: Ticks) -> Vec<(Ticks, Ticks)> {
        let first = self.pass_of(from).number;
        let mut all = vec![];
        for number in [first, first + 1, first + 2] {
            let pass = self.pass(number);
            let start = pass.from.0 + (from.0 - pass.running.0).max(0);
            let end = pass
                .to
                .0
                .min(pass.from.0.saturating_add(to.0 - pass.running.0));
            if start < end {
                all.push((Ticks(start), Ticks(end)));
            }
            if self.goes_round().is_none() {
                break;
            }
        }
        all
    }
}

/// The tempos and signatures of a song. A song always has one of each at its start.
pub fn time_map(records: &Records) -> TimeMap {
    try_time_map(records).expect("a valid song has a valid tempo and signature")
}

/// The same for records that no rule has looked at yet, such as an edit that's half done.
pub fn try_time_map(records: &Records) -> Result<TimeMap, TimeError> {
    let at = |id: Id| records.value(id, "at").and_then(|v| v.time());
    let whole = |id: Id, field| {
        let value = records.value(id, field).and_then(|v| v.whole());
        value.and_then(|n| u32::try_from(n).ok())
    };
    let signatures = records.of(Kind::Signature).filter_map(|(id, _)| {
        Some(SignatureChange {
            at: at(id)?,
            top: whole(id, "top")?,
            bottom: whole(id, "bottom")?,
        })
    });
    let tempos = records.of(Kind::Tempo).filter_map(|(id, record)| {
        Some(TempoChange {
            at: at(id)?,
            bpm: record.get("bpm")?.number()?,
            glides: record.get("then").and_then(Value::text) == Some("line"),
        })
    });
    let (signatures, tempos): (Vec<_>, Vec<_>) = (signatures.collect(), tempos.collect());
    TimeMap::new(&signatures, &tempos)
}
