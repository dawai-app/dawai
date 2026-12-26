//! A macro that has `tempo` moves the tempo when it's turned. What the engine plays stays as it is: this works out by itself how far
//! up each such macro is set, and moves the tempo as a hand or a ramp would.
use super::{Goes, TEMPOS, TempoBy};
use crate::Stage;
use crate::taken::{Taker, has_curve};
use song::{Hold, Id, Kind, NodeInfo, Record, Records, Setting, Value, Who};
use std::collections::BTreeMap;
use time::Ticks;
use translator::IsSet;

/// How long it takes when a macro takes the tempo. It can be half up by then, while the song is at its own tempo.
const FIRST: i64 = time::TICKS_PER_QUARTER;

/// What a macro is set to, apart from what cables add. A ramp counts as where it goes, and has the running tick it's there on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SetTo {
    value: f64,
    until: Option<Ticks>,
}

impl SetTo {
    /// Whether nobody has turned it since it was like this.
    fn is_like(&self, was: &SetTo, now: Ticks) -> bool {
        let ends = |one: &SetTo| one.until.filter(|until| *until > now);
        // An edit keeps six digits of what the hand did.
        (self.value - was.value).abs() <= 1e-5 * was.value.abs().max(1.0) && ends(self) == ends(was)
    }
}

/// What the tempo last went by.
#[derive(Clone, Debug, Default)]
pub(crate) struct Macros {
    /// Each macro that counts.
    set: BTreeMap<Id, SetTo>,
    /// Those that move the tempo, and how far.
    tempo: BTreeMap<Id, f64>,
    /// The running tick from which on the tempo is in step with them.
    arrives: Option<Ticks>,
    /// The ramp that the tempo is on by them.
    pub ramp: Option<[(Ticks, f64); 2]>,
}

/// How far up a macro is, from 0 to 1, with what others add to it.
#[derive(Clone, Copy, Debug)]
struct Up {
    to: f64,
    /// When the last ramp that counts for it is over, if one is on its way.
    until: Option<Ticks>,
    turned: bool,
}

/// Someone turned a macro that moves the tempo.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn {
    /// One of those that count now as something else than before.
    node: Id,
    /// How many quarter notes a minute they all add.
    adds: f64,
    /// When the last ramp on them is over, if one is on its way.
    until: Option<Ticks>,
    /// All of them are at 0, or will be then.
    is_down: bool,
}

struct Looks<'a> {
    stage: &'a Stage,
    now: Ticks,
    was: &'a BTreeMap<Id, SetTo>,
    set: BTreeMap<Id, SetTo>,
    /// Those that were asked for.
    up: BTreeMap<Id, Up>,
}

/// A macro, and the setting that says how far up it is.
fn a_macro(records: &Records, id: Id) -> Option<(&Record, &Setting)> {
    let record = records.get(id).filter(|_| id.kind() == Kind::Node)?;
    let info: &NodeInfo = records.nodes().get(record.get("is")?.text()?)?;
    Some((record, info.setting(info.knob?)?))
}

fn number(value: &Value) -> Option<f64> {
    value.number().or(value.whole().map(|n| n as f64))
}

impl Looks<'_> {
    /// Automation and players don't move the tempo, so while one of those has it, it counts as what it was set to before.
    fn is_set_to(&self, id: Id, record: &Record, knob: &str) -> SetTo {
        let still = |value| SetTo { value, until: None };
        if record.get("on").and_then(Value::switch) == Some(false) {
            return still(0.0);
        }
        let sound = self.stage.sound();
        let stored = || {
            let stored = sound.value(id, &format!("set.{knob}"));
            still(stored.as_ref().and_then(number).unwrap_or(0.0))
        };
        let as_before = || self.was.get(&id).copied().unwrap_or_else(stored);
        let line = self.stage.taken.0.get(&(id, knob.to_string()));
        let line = line.map(|line| self.stage.in_force(line));
        if line.is_some_and(|line| matches!(line.by, Taker::Player { .. } | Taker::Left { .. })) {
            return as_before();
        }
        match line.and_then(|line| self.stage.is_set((id, knob), line)) {
            Some(IsSet::Still(value)) => number(&value).map_or_else(stored, still),
            Some(IsSet::Line { to, .. }) => SetTo {
                value: to.1,
                until: Some(to.0),
            },
            Some(IsSet::Loop { .. }) => as_before(),
            None if has_curve(sound, id, knob) => as_before(),
            None => stored(),
        }
    }

    /// The same sum as the engine's. Macros never go round in a circle.
    fn is_up(&mut self, id: Id) -> Option<Up> {
        if let Some(up) = self.up.get(&id) {
            return Some(*up);
        }
        let sound = self.stage.sound();
        let (record, setting) = a_macro(sound, id)?;
        let Hold::Number { low, high } = setting.holds else {
            return None;
        };
        let set = self.is_set_to(id, record, setting.id);
        self.set.insert(id, set);
        let was = self.was.get(&id);
        let mut up = Up {
            to: set.value,
            until: set.until.filter(|until| *until > self.now),
            turned: was.is_some_and(|was| !set.is_like(was, self.now)),
        };
        for cable in sound.naming_of(id, Kind::Cable) {
            let Some(cable) = sound.get(cable) else {
                continue;
            };
            let end = |field| cable.get(field).and_then(Value::id);
            let into = cable.get("into").and_then(Value::text);
            let amount = cable.get("amount").and_then(number);
            if end("to") == Some(id)
                && into == Some(setting.id)
                && let (Some(from), Some(amount)) = (end("from"), amount)
                && let Some(by) = self.is_up(from)
            {
                up.to += by.to * amount;
                up.until = up.until.max(by.until);
                up.turned |= by.turned;
            }
        }
        up.to = (up.to.clamp(low, high) - low) / (high - low);
        self.up.insert(id, up);
        Some(up)
    }
}

impl Stage {
    /// Something was done that can have turned a macro: by a hand, a number, an edit that landed or a ramp. If one that has `tempo`
    /// is set to something else than when this was last asked, it moves the tempo. Ask after each, or the next one that's asked
    /// for has this turn too.
    pub(crate) fn macros_move_the_tempo(&mut self, who: &Who) {
        let has_it = self.a_macro_has_the_tempo();
        let is_hand = |by| matches!(by, TempoBy::Hand { on: true, .. });
        let is_under_a_hand = self.tempo_taken().is_some_and(|taken| is_hand(taken.by));
        if let Some(turn) = self.looks_at_the_macros()
            && !is_under_a_hand
        {
            self.a_macro_moves_the_tempo(turn, who, has_it);
        }
    }

    fn a_macro_has_the_tempo(&self) -> bool {
        let taken = self.tempo_taken();
        taken.is_some_and(|taken| matches!(taken.by, TempoBy::Macro { .. }))
    }

    /// Remembers what the macros are set to, and says whether one that moves the tempo was turned since the last look.
    pub(crate) fn looks_at_the_macros(&mut self) -> Option<Turn> {
        let sound = self.sound();
        let nodes = sound.naming_of(Id::SONG, Kind::Node);
        let with = nodes.filter_map(|id| Some((id, sound.get(id)?.get("tempo")?.number()?)));
        let tempo: BTreeMap<Id, f64> = with.collect();
        let last = &self.clock.tempo.macros;
        if tempo.is_empty() && last.tempo.is_empty() {
            return None;
        }
        let mut looks = Looks {
            stage: self,
            now: self.now().running,
            was: &last.set,
            set: BTreeMap::new(),
            up: BTreeMap::new(),
        };
        // The amount can be tried by ear while a macro has the tempo. One that has just been connected waits for its turn.
        let has_it = self.a_macro_has_the_tempo();
        let is_new = |id: &Id, by: f64| has_it && last.tempo.get(id).is_some_and(|was| *was != by);
        let mut turned = None;
        let (mut adds, mut until, mut is_down) = (0.0, None, true);
        for (id, by) in &tempo {
            let Some(up) = looks.is_up(*id) else {
                continue;
            };
            if turned.is_none() && (up.turned || is_new(id, *by)) {
                turned = Some(*id);
            }
            adds += up.to * by;
            until = until.max(up.until);
            is_down &= up.to == 0.0;
        }
        let set = looks.set;
        let macros = &mut self.clock.tempo.macros;
        (macros.set, macros.tempo) = (set, tempo);
        Some(Turn {
            node: turned?,
            adds,
            until,
            is_down,
        })
    }

    fn a_macro_moves_the_tempo(&mut self, turn: Turn, who: &Who, had_it: bool) {
        let Turn {
            node,
            adds,
            until: ramps_until,
            is_down,
        } = turn;
        let now = self.now();
        if is_down && self.tempo_taken().is_none() {
            return; // the song has it, or it's on its way back there
        }
        self.ends_a_ramp_of_anothers(who);
        if is_down && ramps_until.is_none() {
            self.clock.tempo.macros.ramp = None;
            self.gives_the_tempo_back(who);
            return;
        }
        let ends = ramps_until.unwrap_or(now.running);
        let own = self.time_map().bpm(self.clock.place(ends).song);
        let to = (own + adds).clamp(TEMPOS.0, TEMPOS.1);
        let a_beat = Ticks(now.running.0 + FIRST);
        // Where the tempo is in step with the macros, if it isn't yet.
        let arrives = match had_it {
            true => self
                .clock
                .tempo
                .macros
                .arrives
                .filter(|at| *at > now.running),
            false => Some(a_beat),
        };
        let (goes, arrives) = match (ramps_until, arrives) {
            (Some(until), first) => {
                // It's never quicker than the first turn, or a short ramp would be a step.
                let until = match had_it {
                    true => until,
                    false => until.max(a_beat),
                };
                let goes = match is_down {
                    true => Goes::BackBy(until),
                    false => Goes::Over { to, until },
                };
                (goes, first.map(|_| until))
            }
            (None, Some(at)) if self.is_playing() => {
                let until = at.min(a_beat);
                (Goes::Over { to, until }, Some(until))
            }
            (None, _) => (Goes::By(to), None),
        };
        let ramp = match goes {
            Goes::Over { until, .. } | Goes::BackBy(until) if ramps_until.is_some() => {
                Some([(now.running, self.tempo()), (until, to)])
            }
            _ => None,
        };
        let macros = &mut self.clock.tempo.macros;
        (macros.arrives, macros.ramp) = (arrives, ramp);
        self.takes_the_tempo(TempoBy::Macro { node, to }, who, goes);
    }
}
