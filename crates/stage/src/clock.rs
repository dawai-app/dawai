//! The running clock: how much has been played, and where in the song that is.
use crate::looping::Kept;
use crate::moved_bars::MovedLoops;
use crate::tempo::Tempo;
use song::{Id, Kind, Records, Value};
#[cfg(test)]
mod tests;

use time::{Course, Line, SignatureChange, TempoChange, Ticks, TimeError, TimeMap};

/// One exact place while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// Ticks played since the stage was made. It never goes back, whatever the song does. Only what was played ahead and
    /// nobody heard is taken off again: see [`Stage::was_heard_to`](crate::Stage::was_heard_to).
    pub running: Ticks,
    /// Where the song is then.
    pub song: Ticks,
    /// How many samples have been played by then. It's heard on the next one.
    pub sample: i64,
}

/// Turns samples played into the running clock, and that into where the song is. What plays the song gets the same course, so
/// both are always on the same tick.
#[derive(Clone, Debug)]
pub(crate) struct Clock {
    map: TimeMap,
    /// From where it last changed course: a jump, or a new tempo.
    course: Course,
    /// Samples played so far.
    played: i64,
    /// Where in the song it last began to play or jumped to.
    pub went_to: Ticks,
    pub playing: bool,
    /// The bars that go round, or did. See `looping`.
    pub kept: Option<Kept>,
    /// What edits did to it by moving its bars. See `moved_bars`.
    pub moved_loops: MovedLoops,
    /// Whether someone has moved the tempo, and what's still to come of that. See `tempo`.
    pub tempo: Tempo,
}

impl Clock {
    pub fn new(records: &Records, rate: f64) -> Clock {
        let map = time_map(records);
        Clock {
            course: Course::begin(Ticks(0), None, (0, Ticks(0)), &map, rate),
            map,
            played: 0,
            went_to: Ticks(0),
            playing: false,
            kept: None,
            moved_loops: MovedLoops::default(),
            tempo: Tempo::default(),
        }
    }

    pub fn map(&self) -> &TimeMap {
        &self.map
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    pub fn rate(&self) -> f64 {
        self.course.rate()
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
        self.begin(to, round, self.first_tick(self.played));
        self.went_to = to;
    }

    /// The same place, but with another tempo from the last sample played on.
    pub fn follows(&mut self, course: Course) {
        self.course = course;
    }

    /// It begins again on this tick, and this running tick. How many samples have been played only goes on. A moved tempo
    /// stays as it is.
    pub fn begin(&mut self, song: Ticks, round: Option<(Ticks, Ticks)>, running: Ticks) {
        let round = round.filter(|(from, end)| from < end);
        let began = (self.played, running);
        let course = Course::begin(song, round, began, &self.map, self.rate());
        self.course = course.as_fast_as(&self.course, &self.map);
        self.goes_back_from_here();
    }

    /// It goes round another stretch from now on, or none. The song stays where it is, on the same part of a tick.
    pub fn go_round(&mut self, round: Option<(Ticks, Ticks)>) {
        let round = round.filter(|(from, end)| from < end);
        self.course = self.course.go_round(round, self.played, &self.map);
        self.goes_back_from_here();
    }

    pub fn round(&self) -> Option<(Ticks, Ticks)> {
        self.course.round()
    }

    /// The tempo or a signature is different from here on. The song stays where it is, on the same part of a tick.
    pub fn use_map(&mut self, map: TimeMap, from: Place) {
        if !map.has_the_tempo_of(&self.map) {
            self.course = self.course.go_on(from.sample, &self.map, &map);
        }
        self.map = map;
        self.goes_back_from_here();
    }

    /// The same, but the music that plays is this many ticks further on in the song now, and the song goes along. What went round
    /// doesn't any more, until it's asked to.
    pub fn goes_along(&mut self, by: i64, map: TimeMap, from: Place) {
        self.course = (self.course).goes_along(by, from.sample, &self.map, &map);
        // Bars before it that are gone take the song's end along too, and it's still from before that.
        self.went_to = Ticks(self.went_to.0 + by.min(0));
        self.map = map;
        self.goes_back_from_here();
    }

    /// The first running tick that's heard on this sample or later. A block plays the ticks from its own first one up
    /// to the next block's, so every tick is in exactly one.
    pub fn first_tick(&self, sample: i64) -> Ticks {
        self.course.running_tick(sample, &self.map)
    }

    /// Where the song is at a running tick, and the sample that's heard on.
    pub fn place(&self, running: Ticks) -> Place {
        let (sample, song) = self.course.place_of(running, &self.map);
        Place {
            running,
            song,
            sample,
        }
    }

    /// The next running tick, from this one on, where `find` finds a place in the song. It's given a stretch of the
    /// song that's played without going back. `None` if going round never comes to one.
    pub fn find(
        &self,
        running: Ticks,
        find: impl Fn(Ticks, Ticks) -> Option<Ticks>,
    ) -> Option<Ticks> {
        let first = self.course.pass_of(running);
        // The rest of this pass, and then one whole time round: after that it's all the same.
        for pass in [Some(first), self.course.after(&first)]
            .into_iter()
            .flatten()
        {
            let start = pass.ticks.0.max(Ticks(running.0 - pass.running));
            if let Some(found) = find(start, pass.ticks.1).filter(|at| *at < pass.ticks.1) {
                return Some(Ticks(found.0 + pass.running));
            }
        }
        None
    }

    /// When it next goes back, if it does.
    pub fn next_round(&self, running: Ticks) -> Option<Ticks> {
        let next = self.course.after(&self.course.pass_of(running))?;
        Some(Ticks(next.ticks.0.0 + next.running))
    }

    /// The next line. One exactly here is its own answer. If the stretch that goes round has no such line in it, each
    /// time it goes back counts as one.
    pub fn next_line(&self, line: Line, running: Ticks) -> Ticks {
        let found = self.find(running, |from, _| Some(self.map.next(line, from)));
        found
            .or_else(|| self.next_round(running))
            .unwrap_or(running)
    }

    /// The stretches of the song played from one running tick to another. Going round many times gives each once.
    pub fn stretches(&self, from: Ticks, to: Ticks) -> Vec<(Ticks, Ticks)> {
        let mut next = Some(self.course.pass_of(from));
        let mut all = vec![];
        for _ in 0..3 {
            let Some(pass) = next else { break };
            let start = pass.ticks.0.max(Ticks(from.0 - pass.running));
            let end = pass.ticks.1.min(Ticks(to.0.saturating_sub(pass.running)));
            if start < end {
                all.push((start, end));
            }
            next = self.course.after(&pass);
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
