//! A tempo that someone moves while the song plays: a hand, a ramp, or a macro that's turned (`macros`). It's beside the song, never in it, and stays until it's
//! given back. While it's moved the song's own tempos count for nothing, wherever the song goes.
//!
//! All of it is in the running clock, because that's what it changes: [`Clock`] makes another [`Course`] for each move, and
//! whatever plays the song is handed the same one. No moment changes, because those are kept in running ticks.
use crate::clock::Clock;
use crate::log::{SetBy, WasSet};
use crate::taken::Means;
use crate::{IsSet, Long, Stage};
use song::{Hold, Id, Who};
use time::{Course, Ticks};

pub(crate) mod cue;
mod macros;

/// The tempos a song can have, in quarter notes a minute. A moved one is kept in them too.
pub const TEMPOS: (f64, f64) = (20.0, 400.0);

/// How long a hand's move takes, and the way back, in seconds. A step would be heard in what rings in an echo.
const GLIDE: f64 = 0.040;

/// How long after one move the next can begin, in seconds. In between the newest number counts.
const APART: f64 = 0.010;

/// The most moves that are kept for whoever plays the song. Each is where the song is from then on, so of too many the newest
/// are enough.
const KEPT: usize = 64;

/// How many ticks go by in a second, for each quarter note a minute.
const TICKS: f64 = time::TICKS_PER_QUARTER as f64 / 60.0;

/// What has the tempo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoBy {
    /// Where it has it, and whether it's still on it.
    Hand { to: f64, on: bool },
    /// By the running clock. Then it stays there.
    Ramp {
        /// Nothing if no cue asked for it.
        cue: Option<u64>,
        from: (Ticks, f64),
        to: (Ticks, f64),
    },
    /// This one was turned, and has `tempo`. The tempo is `to` once it's there: over a beat the first time, with a ramp of the
    /// macro when that ends, and otherwise as by hand.
    Macro { node: Id, to: f64 },
}

/// A tempo that isn't the song's.
#[derive(Clone, Debug, PartialEq)]
pub struct TempoTaken {
    pub by: TempoBy,
    pub who: Who,
    /// Where the song was when it was taken.
    pub told_at: Ticks,
}

/// Where the tempo is to go.
#[derive(Clone, Copy, Debug)]
enum Goes {
    By(f64),
    Over {
        to: f64,
        until: Ticks,
    },
    Back,
    /// The same, evenly until this running tick.
    BackBy(Ticks),
}

/// What the clock knows of a moved tempo, besides its course.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tempo {
    /// Nothing once it's given back, also while it's still on its way there.
    has: Option<TempoTaken>,
    /// The newest, if it came too soon after the last one.
    waits: Option<Goes>,
    /// The sample on which the last one began.
    last: Option<i64>,
    /// The running tick from which on the song's own tempos count again.
    back: Option<Ticks>,
    /// What the macros were set to when they were last asked for.
    macros: macros::Macros,
    /// What nobody has taken yet to play by it.
    moves: Vec<Course>,
}

/// The tempo that takes as long as a line from one to the other over as many ticks.
fn between(from: f64, to: f64) -> f64 {
    match (to / from - 1.0).abs() < 1e-6 {
        true => to,
        false => (to - from) / (to / from).ln(),
    }
}

impl Clock {
    fn sends_the_tempo(&mut self, goes: Goes) {
        self.tempo.waits = Some(goes);
        self.tempo_turns();
    }

    /// The sample on which the tempo turns next by itself. It's never before what was played.
    pub fn tempo_turns_on(&self) -> Option<i64> {
        let waits = self.tempo.waits.map(|_| self.can_turn_on());
        let back = self.tempo.back.map(|at| self.place(at).sample);
        let next = waits.into_iter().chain(back).min()?;
        Some(next.max(self.played()))
    }

    /// While the song stands still nobody hears a step, so nothing has to wait.
    fn can_turn_on(&self) -> i64 {
        let last = self.tempo.last.filter(|_| self.playing);
        last.map_or(self.played(), |last| {
            last + (APART * self.rate()).ceil() as i64
        })
    }

    /// Does what's to be done right here.
    pub fn tempo_turns(&mut self) {
        let is_back = |at| self.now().running >= at;
        if self.tempo.back.is_some_and(is_back) {
            self.is_given_back();
        }
        if self.can_turn_on() <= self.played()
            && let Some(goes) = self.tempo.waits.take()
        {
            self.moves_the_tempo(goes);
        }
    }

    /// The running tick on which a glide to this tempo is over, if it begins here. While the song stands still it's over
    /// already. The place is mostly between two ticks, and on one, sums can put it a little before that. So it's one before both.
    fn glides_until(&self, to: f64) -> Ticks {
        let now = self.now().running;
        if !self.playing {
            return Ticks(now.0 - 2);
        }
        let is = self.course().bpm(self.played(), self.map());
        Ticks(now.0 + (between(is, to) * TICKS * GLIDE).round() as i64)
    }

    fn moves_the_tempo(&mut self, goes: Goes) {
        let (now, played) = (self.now(), self.played());
        let (to, until, back) = match goes {
            Goes::By(to) => (to, self.glides_until(to), None),
            Goes::Over { to, until } => (to, until.max(self.glides_until(to)), None),
            Goes::Back => {
                if !self.course().is_moved() {
                    return;
                }
                if !self.playing {
                    return self.is_given_back();
                }
                // It goes to the tempo the song has where it gets there.
                let there = |until: Ticks| self.map().bpm(self.place(until).song);
                // How long that takes depends on the tempo it ends on, and the other way round.
                let mut until = self.glides_until(self.map().bpm(now.song));
                for _ in 0..2 {
                    until = self.glides_until(there(until));
                }
                // With another tempo just there it can go to and fro. Then it's the longer way, of 126 ms at most.
                let until = until.max(self.glides_until(there(until)));
                let to = there(until);
                (to, until, Some(until))
            }
            Goes::BackBy(until) => {
                let there = |until: Ticks| self.map().bpm(self.place(until).song);
                let until = until.max(self.glides_until(there(until)));
                (there(until), until, Some(until))
            }
        };
        self.tempo.back = back;
        let course = self.course().moves(to, until, played, self.map());
        self.goes_by(course);
    }

    fn is_given_back(&mut self) {
        // A macro went down to 0 on a ramp. Whoever has taken it since still waits for their first move.
        if self.is_on_the_way_down() && self.tempo.waits.is_none() {
            self.tempo.has = None;
        }
        self.tempo.back = None;
        let course = self.course().given_back(self.played(), self.map());
        self.goes_by(course);
    }

    fn goes_by(&mut self, course: Course) {
        self.follows(course);
        let tempo = &mut self.tempo;
        tempo.last = Some(course.began());
        if tempo.moves.len() == KEPT {
            tempo.moves.remove(0);
        }
        tempo.moves.push(course);
    }

    /// The song or its tempos are elsewhere now, so it goes back to another tempo.
    pub(crate) fn goes_back_from_here(&mut self) {
        let Some(until) = self.tempo.back else {
            return;
        };
        self.moves_the_tempo(match self.is_on_the_way_down() {
            true => Goes::BackBy(until),
            false => Goes::Back,
        });
    }

    pub(crate) fn tempo_is_taken(&self) -> bool {
        self.tempo.has.is_some()
    }

    /// Whether a hand is on it, or a ramp isn't there yet.
    pub(crate) fn tempo_is_moving(&self) -> (bool, bool) {
        match self.tempo.has.as_ref().map(|taken| taken.by) {
            Some(TempoBy::Hand { on, .. }) => (on, false),
            Some(TempoBy::Ramp { to, .. }) => (false, self.now().running < to.0),
            Some(TempoBy::Macro { .. }) | None => (false, false),
        }
    }

    fn is_on_the_way_down(&self) -> bool {
        let has = self.tempo.has.as_ref().map(|taken| taken.by);
        self.tempo.back.is_some() && matches!(has, Some(TempoBy::Macro { .. }))
    }
}

impl Stage {
    /// A hand has the tempo here now. It takes it from whatever had it, and it isn't an edit, also once it lets go. What it
    /// says is kept in [`TEMPOS`]. A number that isn't one does nothing.
    pub fn turns_the_tempo(&mut self, to: f64, who: &Who) {
        if to.is_nan() {
            return;
        }
        let to = to.clamp(TEMPOS.0, TEMPOS.1);
        self.a_hand_took_the_tempo(who);
        self.takes_the_tempo(TempoBy::Hand { to, on: true }, who, Goes::By(to));
    }

    /// The hand is off, and the tempo stays where it is.
    pub fn lets_go_of_the_tempo(&mut self, who: &Who) {
        if let Some(taken) = &mut self.clock.tempo.has
            && let TempoBy::Hand { on, .. } = &mut taken.by
            && taken.who == *who
        {
            *on = false;
        }
    }

    /// The tempo goes from where it is to another one, evenly by the running clock, and stays there. It takes at least
    /// as long as a hand's move. While the song stands still it waits. Says no if someone else has a hand on it.
    pub fn ramps_the_tempo(&mut self, to: f64, over: Long, who: &Who) -> bool {
        self.begins_a_tempo_ramp(to, over, who, None)
    }

    fn begins_a_tempo_ramp(&mut self, to: f64, over: Long, who: &Who, cue: Option<u64>) -> bool {
        if to.is_nan() || self.is_under_anothers_hand(who) {
            return false;
        }
        let to = to.clamp(TEMPOS.0, TEMPOS.1);
        let now = self.now();
        let until = Ticks(now.running.0 + self.long(over, now.song).0);
        let until = until.max(self.clock.glides_until(to));
        let by = TempoBy::Ramp {
            cue,
            from: (now.running, self.tempo()),
            to: (until, to),
        };
        self.takes_the_tempo(by, who, Goes::Over { to, until });
        true
    }

    fn takes_the_tempo(&mut self, by: TempoBy, who: &Who, goes: Goes) {
        self.clock.tempo.has = Some(TempoTaken {
            by,
            who: who.clone(),
            told_at: self.now().song,
        });
        self.clock.sends_the_tempo(goes);
        self.notes_the_tempo();
    }

    /// Only whoever's hand is on it can do anything but take it with their own.
    pub(crate) fn is_under_anothers_hand(&self, who: &Who) -> bool {
        self.clock.tempo.has.as_ref().is_some_and(|taken| {
            matches!(taken.by, TempoBy::Hand { on: true, .. }) && taken.who != *who
        })
    }

    /// The song's own tempos count again, after a short glide. Says no if nothing else had it, or if someone else has a hand on
    /// it: [`tempo_taken`](Self::tempo_taken) says which.
    pub fn gives_the_tempo_back(&mut self, who: &Who) -> bool {
        if self.is_under_anothers_hand(who) {
            return false;
        }
        let had = self.clock.tempo.has.take().is_some();
        if had {
            self.clock.sends_the_tempo(Goes::Back);
            self.notes_the_tempo();
        }
        had
    }

    /// What has the tempo. Nothing if it's the song's, or on its way back to that.
    pub fn tempo_taken(&self) -> Option<&TempoTaken> {
        self.clock.tempo.has.as_ref()
    }

    /// The tempo right here, in quarter notes a minute, the song's or a moved one.
    pub fn tempo(&self) -> f64 {
        self.course().bpm(self.played(), self.time_map())
    }

    /// The course from each move of the tempo on that nobody has taken yet, in order: those that began before this sample, or
    /// all. What plays the song has to go by each of them, unless it's handed a newer course with something that landed.
    pub fn take_moves(&mut self, before: Option<i64>) -> Vec<Course> {
        let moves = &mut self.clock.tempo.moves;
        let count = before.map_or(moves.len(), |before| {
            moves.partition_point(|course| course.began() < before)
        });
        moves.drain(..count).collect()
    }

    /// The course the song would have if it began again here, on this running tick: with the tempo as it is.
    pub fn course_from(&self, at: Ticks, running: Ticks) -> Course {
        let mut clock = self.clock.clone();
        clock.begin(at, clock.round_from(at), running);
        *clock.course()
    }

    /// For the record.
    pub(crate) fn tempo_is_set(&self) -> Option<WasSet> {
        let taken = self.clock.tempo.has.as_ref()?;
        let (by, is) = match taken.by {
            TempoBy::Hand { to, .. } => (SetBy::Hand, IsSet::Still(to.into())),
            TempoBy::Ramp { from, to, .. } => (SetBy::Ramp, IsSet::Line { from, to }),
            // Whoever turned it did.
            TempoBy::Macro { to, .. } => match self.clock.tempo.macros.ramp {
                Some([from, to]) => (SetBy::Ramp, IsSet::Line { from, to }),
                None => (SetBy::Hand, IsSet::Still(to.into())),
            },
        };
        Some(WasSet {
            by,
            who: taken.who.clone(),
            is,
            places: vec![],
            from: self.now().running,
            until: None,
            after: self.song.next_number() - 1,
            means: Means {
                unit: "BPM",
                holds: Hold::Number {
                    low: TEMPOS.0,
                    high: TEMPOS.1,
                },
            },
        })
    }
}
