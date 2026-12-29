//! The settings that a hand, a ramp or a player has taken from the song, and what each is set to since. "Performing" in
//! plan/core.md has the rules.
//!
//! Each has one line here, of whoever took it last. While it's here its curves are off, and giving it back is taking the line
//! out: there's nothing else to keep. What follows from other things is worked out each time it's asked, because it can change
//! by itself: whether a ramp has arrived, whether a turn was undone, and what the setting would go back to.
use crate::turned_on::Returned;
use crate::{Act, EndedByIt, Stage, Told};
use song::{Fact, Hold, Id, Kind, Records, Scale, Setting, Value, Who};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;
use translator::{IsSet, Translator};

mod hand;
mod ramp;
mod waits;
pub(crate) use hand::set_by;
pub(crate) use ramp::{Ramps, can_ramp, units};
pub use waits::Waits;

/// What a setting is, as far as a value for it goes. Another node can take this one's place, and 90 % never becomes 90 dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Means {
    pub unit: &'static str,
    pub holds: Hold,
}

impl Means {
    pub fn of(setting: &Setting) -> Means {
        let (unit, holds) = (setting.unit, setting.holds);
        Means { unit, holds }
    }

    /// Whether what was meant for one is also right for the other. Their ranges can differ.
    pub fn is_like(self, other: Means) -> bool {
        self.unit == other.unit
            && match (self.holds, other.holds) {
                (Hold::Choice(one), Hold::Choice(other)) => one == other,
                (Hold::Switch, Hold::Switch) => true,
                (Hold::Choice(_) | Hold::Switch, _) | (_, Hold::Choice(_) | Hold::Switch) => false,
                _ => true,
            }
    }
}

/// Who has a setting, and what they set it to.
#[derive(Clone, Debug, PartialEq)]
pub enum Taker {
    Hand {
        /// While the hand is on the knob: where it is now.
        on: Option<Value>,
        /// What had the setting before any hand did. It has it again once none of the turns counts.
        before: Option<Box<Line>>,
        /// What its turns since it took the knob became in the song, with where each left it. One counts only while it isn't
        /// undone. One without a number changed nothing in the song, so it always counts.
        edits: Vec<(Option<u64>, Value)>,
    },
    /// By the running clock, evenly on the setting's own scale. After its end it stays there. If it was stopped, both ends are
    /// where it was.
    Ramp {
        cue: u64,
        from: (Ticks, f64),
        to: (Ticks, f64),
    },
    /// This player moves it. What it gives is kept with its loop.
    Player { player: Id },
    /// Where a player left it.
    Left { value: Value },
}

/// One setting that was taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub by: Taker,
    pub who: Who,
    /// Where the song was when it was taken. A hand's moves after that don't change it, nor does letting go.
    pub told_at: Ticks,
    /// What it was then.
    pub(crate) means: Means,
    /// How a ramp goes on it. Its node can be another by the time the ramp is stopped.
    scale: Scale,
    /// A hand that let go, of a setting that nothing else moves. It's only here until its edit has landed, and then what's stored
    /// is the same.
    until_landed: bool,
    /// A hand that let go at a number the song has already, by an edit that still waits. It holds the setting until what sounds has
    /// that number too, so it stays if that edit is cancelled.
    until_heard: bool,
    /// If there are any, it's only here because of these keeps: they wrote automation for a setting that had none and that a hand had
    /// turned. It goes once all of them are undone.
    kept: Vec<u64>,
    /// The swap that put a node there with this setting in another unit, or without it. The line sets nothing then, and only
    /// has the setting again if that swap is undone.
    swapped_by: Option<u64>,
}

impl Line {
    /// A hand is on it, or a ramp hasn't arrived yet, when the running clock says `now`.
    fn is_moving(&self, now: Ticks) -> bool {
        match &self.by {
            Taker::Hand { on, .. } => on.is_some(),
            Taker::Ramp { to, .. } => now < to.0,
            Taker::Player { .. } => true,
            Taker::Left { .. } => false,
        }
    }

    pub(crate) fn is_for(&self, setting: Means) -> bool {
        self.means.is_like(setting)
    }

    /// Nothing for a hand, and for what a player left.
    fn mover(&self, now: Ticks) -> Option<Mover> {
        let who = self.who.clone();
        match &self.by {
            Taker::Ramp { to, .. } => Some(Mover::Ramp {
                who,
                on_its_way: self.is_moving(now).then_some((to.1, to.0)),
            }),
            Taker::Player { player } => Some(Mover::Player {
                player: *player,
                who,
            }),
            Taker::Hand { .. } | Taker::Left { .. } => None,
        }
    }

    /// The line that says a player has it, which can be under a hand's.
    fn of_a_player(&self) -> Option<&Line> {
        match &self.by {
            Taker::Player { .. } => Some(self),
            Taker::Hand {
                before: Some(before),
                ..
            } => before.of_a_player(),
            _ => None,
        }
    }

    fn of_a_player_mut(&mut self) -> Option<&mut Line> {
        if matches!(self.by, Taker::Player { .. }) {
            return Some(self);
        }
        match &mut self.by {
            Taker::Hand {
                before: Some(before),
                ..
            } => before.of_a_player_mut(),
            _ => None,
        }
    }
}

/// One line of the list of what isn't set by the song now.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingTaken {
    pub node: Id,
    pub setting: String,
    pub line: Line,
    /// By the stage's running clock.
    pub is: IsSet,
    /// A hand is on it, or a ramp hasn't arrived yet.
    pub is_moving: bool,
    /// The node in the song has it in the same unit. If not, a swap of it waits, and the number means nothing to a window, which
    /// shows the new one.
    pub is_in_the_songs_unit: bool,
    /// The node is gone from the song but still heard, because its removal waits, and has it in the unit the song had last.
    pub is_in_the_unit_it_went_with: bool,
    /// It has a curve in the arrangement or in any clip, so its automation is off. Without one, it would go back to what's
    /// stored.
    pub has_curve: bool,
    /// What a file of the song has for it, if that's something else than what it's set to now.
    pub in_a_file: Option<InAFile>,
}

/// What a file of the song has for a setting that was taken from it. A file goes by the song alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InAFile {
    /// Its automation, in the arrangement or in a clip on the timeline.
    Curve,
    /// What's stored.
    Stored,
}

/// A number that's somewhere else than the song has stored, and what has it there.
#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    /// Or a cable, with `amount` for the setting: how far it moves what it goes to.
    pub node: Id,
    pub setting: String,
    /// In its own unit.
    pub is: f32,
    /// Nothing if that isn't known. Then nobody may be told that it's a curve, or somebody's.
    pub by: Option<Mover>,
    /// What an edit that still waits will set it to, whatever has it now. Of several it's the one that lands first.
    pub next: Option<Next>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Next {
    pub edit: u64,
    /// As [`Moving::is`]. Nothing if the edit only makes the node another type.
    pub to: Option<f64>,
}

/// What has a setting, besides hands: [`Stage::settings`] has those.
#[derive(Clone, Debug, PartialEq)]
pub enum Mover {
    /// Automation, in the clip that plays or in the arrangement.
    Curve,
    Ramp {
        who: Who,
        /// The number it goes to, and when it's there by the running clock. Nothing once it has arrived or was stopped.
        on_its_way: Option<(f64, Ticks)>,
    },
    Player {
        player: Id,
        /// Who started it.
        who: Who,
    },
    /// Nothing moves it. It's where it was, because an edit that sets it still waits: [`Moving::next`].
    Waits,
}

/// By node, and which of its settings.
#[derive(Clone, Debug, Default)]
pub(crate) struct Taken(pub(crate) BTreeMap<(Id, String), Line>);

impl Taken {
    /// The settings that a player has, also under a hand.
    pub fn of_players(&self) -> impl Iterator<Item = (&(Id, String), &Line)> {
        let all = self.0.iter();
        all.filter_map(|(which, line)| Some((which, line.of_a_player()?)))
    }

    /// The line that says a player has it, also under a hand's.
    pub fn line_of_a_player(&self, which: &(Id, String)) -> Option<&Line> {
        self.0.get(which)?.of_a_player()
    }

    pub fn meant_by_player(&self, which: &(Id, String)) -> Option<Means> {
        Some(self.line_of_a_player(which)?.means)
    }

    /// No player has it any more, and this is where it was.
    pub fn player_leaves(&mut self, which: &(Id, String), value: Value) {
        if let Some(line) = self.0.get_mut(which).and_then(Line::of_a_player_mut) {
            line.by = Taker::Left { value };
        }
    }
}

/// What the song says of a setting that's there.
pub(crate) fn setting<'a>(records: &'a Records, node: Id, id: &str) -> Option<&'a Setting> {
    let is = records.get(node)?.get("is")?.text()?;
    records.nodes().get(is)?.setting(id)
}

/// How far a cable moves a setting. In [`Moving`] it's named like a setting of the cable.
const AMOUNT: &str = "amount";

/// The number the song has stored for a setting, in the unit it's in. Nothing if it doesn't hold a number. For a cable, its amount,
/// in the unit of what it moves.
fn stored(records: &Records, node: Id, id: &str) -> Option<(f32, &'static str)> {
    if node.kind() == Kind::Cable {
        let cable = records.get(node).filter(|_| id == AMOUNT)?;
        let to = setting(records, cable.get("to")?.id()?, cable.get("into")?.text()?)?;
        return Some((cable.get(AMOUNT)?.number()? as f32, to.unit));
    }
    let setting = setting(records, node, id)?;
    if !matches!(setting.holds, Hold::Number { .. } | Hold::Whole { .. }) {
        return None;
    }
    let number = match records.value(node, &format!("set.{id}"))? {
        Value::Number(x) => x as f32,
        Value::Whole(n) => n as f32,
        _ => return None,
    };
    Some((number, setting.unit))
}

/// The curves in the song that move it, playing now or not. One without points is none.
pub(crate) fn curves_of(records: &Records, node: Id, setting: &str) -> impl Iterator<Item = Id> {
    let curves = records.naming_of(node, Kind::Curve);
    curves.filter(move |curve| {
        let of = records.get(*curve).and_then(|curve| curve.get("setting"));
        of.and_then(Value::text) == Some(setting)
            && records.naming_of(*curve, Kind::Point).next().is_some()
    })
}

pub(crate) fn has_curve(records: &Records, node: Id, setting: &str) -> bool {
    curves_of(records, node, setting).next().is_some()
}

/// The same, without what's only in clips of the grid: a file leaves those out.
fn has_curve_in_a_file(records: &Records, node: Id, setting: &str) -> bool {
    curves_of(records, node, setting).any(|curve| {
        let clip = records.get(curve).and_then(|curve| curve.get("in")?.id());
        let is_there = |clip| {
            records
                .get(clip)
                .is_some_and(|clip| clip.get("at").is_some())
        };
        clip.is_none_or(is_there)
    })
}

/// Numbers are the same if they are in the six digits that the song keeps.
fn is_same(one: &Value, other: &Value) -> bool {
    let number = |value: &Value| match value {
        Value::Number(x) => Some(*x),
        Value::Whole(n) => Some(*n as f64),
        _ => None,
    };
    match number(one).zip(number(other)) {
        Some((one, other)) => (one - other).abs() <= other.abs() * 1e-6,
        None => one == other,
    }
}

impl Stage {
    /// Every setting that isn't set by the song now. One whose node is gone, or was swapped for one that has no such setting,
    /// isn't here. It's back as soon as that's undone.
    pub fn settings(&self) -> Vec<SettingTaken> {
        let now = self.now().running;
        let each = self.taken.0.iter().filter_map(|((node, setting), line)| {
            let line = self.in_force(line);
            let is = self.is_set((*node, setting), line)?;
            let is_moving = line.is_moving(now);
            Some(SettingTaken {
                node: *node,
                setting: setting.clone(),
                in_a_file: self.in_a_file((*node, setting), line, &is, is_moving),
                is,
                is_moving,
                is_in_the_songs_unit: self.is_in_the_songs_unit(*node, setting),
                is_in_the_unit_it_went_with: self.is_gone(*node)
                    && self.is_in_the_unit_it_went_with(*node, setting),
                has_curve: has_curve(self.sound(), *node, setting),
                line: line.clone(),
            })
        });
        each.collect()
    }

    /// The settings that sound different now from what a file of the song has. **The one rule for that,** for agents and
    /// windows. Stems leave Master out, and so are its own settings.
    pub fn apart_from_a_file(&self, stems: bool) -> Vec<SettingTaken> {
        let mut all = self.settings();
        let is_on_master = |node| self.song.records().track_of(node) == Some(Id::MAIN);
        all.retain(|one| one.in_a_file.is_some() && !(stems && is_on_master(one.node)));
        all
    }

    /// See [`SettingTaken::in_a_file`]. A file has every edit in it, also one that waits, so this goes by the song and not by what
    /// sounds.
    fn in_a_file(
        &self,
        (node, setting): (Id, &str),
        line: &Line,
        is: &IsSet,
        is_moving: bool,
    ) -> Option<InAFile> {
        let song = self.song.records();
        if !self.is_in_the_songs_unit(node, setting) {
            return None;
        }
        if has_curve_in_a_file(song, node, setting) {
            return Some(InAFile::Curve);
        }
        // What a hand does is an edit once it lets go, so the file has it. Somebody else can set another number after that, and then
        // the hand still holds its own. One that's only here until its edit has landed holds nothing.
        let is_on = matches!(line.by, Taker::Hand { on: Some(_), .. });
        if is_on || line.until_landed {
            return None;
        }
        let now = match is {
            _ if is_moving => None,
            IsSet::Still(value) => Some(value.clone()),
            IsSet::Line { to, .. } => Some(to.1.into()),
            IsSet::Loop { .. } => None,
        };
        let stored = song.value(node, &format!("set.{setting}"));
        let same = now
            .zip(stored)
            .is_some_and(|(now, stored)| is_same(&now, &stored));
        (!same).then_some(InAFile::Stored)
    }

    /// The same for the translator, by node, as a player counts that began when the running clock said `began`.
    pub(crate) fn settings_for(&self, began: Ticks) -> BTreeMap<Id, BTreeMap<String, IsSet>> {
        let mut all = BTreeMap::<Id, BTreeMap<String, IsSet>>::new();
        for ((node, setting), line) in &self.taken.0 {
            let is = match self.is_set((*node, setting), self.in_force(line)) {
                Some(IsSet::Line { from, to }) => IsSet::Line {
                    from: (Ticks(from.0.0 - began.0), from.1),
                    to: (Ticks(to.0.0 - began.0), to.1),
                },
                Some(IsSet::Loop {
                    from,
                    long,
                    before,
                    points,
                }) => IsSet::Loop {
                    from: Ticks(from.0 - began.0),
                    long,
                    before,
                    points,
                },
                Some(still) => still,
                None => continue,
            };
            all.entry(*node).or_default().insert(setting.clone(), is);
        }
        all
    }

    /// The line itself, or what a ramp or a player had left there if all of the hand's turns since are undone.
    pub(crate) fn in_force<'a>(&self, line: &'a Line) -> &'a Line {
        match &line.by {
            Taker::Hand {
                on: None,
                before: Some(before),
                edits,
            } if !edits.iter().any(|(edit, _)| self.counts(*edit)) => before,
            _ => line,
        }
    }

    /// What a line sets its setting to. Nothing if the node that sounds has no such setting, has it in another unit or without that
    /// choice, or if all of a hand's turns are undone. A number past the end of a range is the translator's to keep in it.
    pub(crate) fn is_set(&self, (node, id): (Id, &str), line: &Line) -> Option<IsSet> {
        let setting = setting(self.sound(), node, id)?;
        if setting.unit != line.means.unit || self.has_ended(line) {
            return None;
        }
        // What a player gave was for this kind of setting, also after it left.
        let is_by_player = matches!(line.by, Taker::Player { .. } | Taker::Left { .. });
        if is_by_player && !line.is_for(Means::of(setting)) {
            return None;
        }
        let value = match &line.by {
            Taker::Hand { on: Some(on), .. } => on,
            Taker::Hand {
                on: None, edits, ..
            } => {
                let mut edits = edits.iter().rev();
                &edits.find(|(edit, _)| self.counts(*edit))?.1
            }
            Taker::Ramp { from, to, .. } => {
                return Some(IsSet::Line {
                    from: *from,
                    to: *to,
                });
            }
            Taker::Player { player } => {
                return self.players.sets(*player, &(node, id.to_string()));
            }
            Taker::Left { value } => value,
        };
        let is_there = match (setting.holds, value) {
            (Hold::Choice(all), Value::Text(one)) => all.contains(&&**one),
            _ => true,
        };
        is_there.then(|| IsSet::Still(value.clone()))
    }

    /// Whether it was only here until its edit landed, and that has.
    fn has_ended(&self, line: &Line) -> bool {
        let Taker::Hand {
            on: None, edits, ..
        } = &line.by
        else {
            return false;
        };
        let mut edits = edits.iter().filter_map(|(edit, _)| *edit);
        line.until_landed && !edits.any(|edit| self.queue.contains_key(&edit))
            || !line.kept.is_empty() && !line.kept.iter().any(|keep| self.stands(*keep))
    }

    /// These edits have landed. A node that was swapped for one with a setting in another unit can now have been swapped for a third
    /// one, with the first unit again. What held the first node's setting is nothing to that one, so its line goes. A hand that's
    /// still on the knob stays, and so does a player, which gives its values for any such node. If the first node is back by an
    /// undo, its line counts again.
    pub(crate) fn ends_what_another_node_had(&mut self, landed: &[u64]) {
        let mut taken = std::mem::take(&mut self.taken);
        taken.0.retain(|(node, id), line| {
            let stands = line.swapped_by.filter(|swap| self.stands(*swap));
            if self.unit(*node, id) != Some(line.means.unit) {
                line.swapped_by =
                    stands.or_else(|| self.swap_to_another_unit(landed, *node, id, line));
                return true;
            }
            line.swapped_by = None;
            if stands.is_none() {
                return true;
            }
            match &mut line.by {
                Taker::Hand {
                    on: Some(_),
                    before,
                    edits,
                } => {
                    // What it goes back to was for the first node too.
                    (*before, *edits) = (None, vec![]);
                    (line.until_landed, line.until_heard) = (false, false);
                    line.kept.clear();
                    true
                }
                Taker::Player { .. } => true,
                Taker::Hand { on: None, .. } | Taker::Ramp { .. } | Taker::Left { .. } => false,
            }
        });
        self.taken = taken;
    }

    /// The first of these edits that put a node there which doesn't have this setting in the line's unit.
    fn swap_to_another_unit(&self, landed: &[u64], node: Id, id: &str, line: &Line) -> Option<u64> {
        let nodes = self.song.records().nodes();
        let is_it = |fact: &Fact| match fact {
            Fact::Set {
                id: of,
                field,
                now: Some(is),
                ..
            } if *of == node && field.to_string() == "is" => {
                let new = is.text().and_then(|is| nodes.get(is)?.setting(id));
                new.map(|setting| setting.unit) != Some(line.means.unit)
            }
            _ => false,
        };
        let swaps = landed.iter().copied().filter(|number| {
            let change = self.song.change(*number);
            self.stands(*number) && change.is_some_and(|change| change.facts.iter().any(is_it))
        });
        swaps.min()
    }

    /// The same for a turn, which may have changed nothing in the song.
    pub(crate) fn counts(&self, edit: Option<u64>) -> bool {
        edit.is_none_or(|edit| self.stands(edit))
    }

    /// Whether an edit still counts. It does until its undo has landed. One that was taken back before it landed doesn't.
    fn stands(&self, edit: u64) -> bool {
        let Some(undo) = self.song.undone_by(edit) else {
            return true;
        };
        self.queue.contains_key(&undo) && !self.queue.contains_key(&edit)
    }

    /// What a setting's numbers are in, on the node that sounds. A swapped node keeps its id, so a number from before is only
    /// worth something in the same unit.
    pub(crate) fn unit(&self, node: Id, id: &str) -> Option<&'static str> {
        setting(self.sound(), node, id).map(|setting| setting.unit)
    }

    /// Whether the node that sounds has this setting in the same unit as the one in the song. It may not while a swap waits.
    pub(crate) fn is_in_the_songs_unit(&self, node: Id, id: &str) -> bool {
        let in_song = setting(self.song.records(), node, id).map(|setting| setting.unit);
        in_song.is_some() && in_song == self.unit(node, id)
    }

    /// Whether this node is gone from the song. It can still sound, while its removal waits.
    fn is_gone(&self, node: Id) -> bool {
        self.song.records().get(node).is_none()
    }

    /// Whether a node that's gone from the song, but still sounds, has this setting in the same unit as it had in the song last. A
    /// swap can have waited when it was removed. If its removal doesn't wait any more, it isn't.
    fn is_in_the_unit_it_went_with(&self, node: Id, id: &str) -> bool {
        let edits = self.queue.keys().rev();
        let mut facts = edits
            .filter_map(|number| self.song.change(*number))
            .flat_map(|c| &c.facts);
        let went = facts.find_map(|fact| match fact {
            Fact::Gone(gone, record) if *gone == node => Some(record),
            _ => None,
        });
        let is = went.and_then(|record| record.get("is")?.text());
        let nodes = self.song.records().nodes();
        let setting = is.and_then(|is| nodes.get(is)?.setting(id));
        setting.is_some_and(|setting| self.unit(node, id) == Some(setting.unit))
    }

    /// Where a setting is just before whatever comes next, by the same sum as the sound: before cables move it, in its own unit,
    /// a switch as 0 or 1 and a choice as which one. So what takes it over from there begins without a jump.
    pub fn is_at(&self, node: Id, setting: &str) -> Option<f32> {
        let performed = self.performed(Ticks(0));
        translator::value_before(
            self.sound(),
            &performed,
            (node, setting),
            self.just_before(),
        )
    }

    /// Where each of these is from here on, as a window shows it: right on a step, what comes after it.
    pub fn are_at(&self, all: &[(Id, String)]) -> Vec<Option<f32>> {
        let performed = self.performed(Ticks(0));
        let all = all.iter().map(|(node, setting)| (*node, &**setting));
        // One that knows nothing yet, as for one setting.
        let mut new = Translator::default();
        new.values_before(self.sound(), &performed, all, self.just_after())
    }

    /// The end of the tick before this one, in the song and by the running clock. Where bars have just come round, or the song has
    /// jumped, that's another place in the song than right before this.
    pub(crate) fn just_before(&self) -> (Ticks, Ticks) {
        let running = self.now().running;
        let last = self.clock.place(Ticks(running.0 - 1));
        (Ticks(last.song.0 + 1), running)
    }

    /// The end of this tick. Paused right on a step, what counts is what's heard when it goes on.
    fn just_after(&self) -> (Ticks, Ticks) {
        let now = self.now();
        (Ticks(now.song.0 + 1), Ticks(now.running.0 + 1))
    }

    /// Every number that sounds at another value than the song has stored, and where it is on this tick, by the same sum as
    /// [`Stage::is_at`]. So a hand can begin there, and nothing jumps. A ramp, a player or a curve has it there, or an edit that
    /// sets it still waits. A cable's amount too, if an edit that sets it waits. With each is which of those it is. Those a hand has aren't here: [`Stage::settings`] says where they
    /// are.
    ///
    /// `translator` is the one for what sounds, and has been told of everything that has landed.
    pub fn moving(&self, translator: &mut Translator) -> Vec<Moving> {
        let sound = self.sound();
        let mut all = BTreeMap::<(Id, &str), Option<&Line>>::new();
        for (_, curve) in sound.of(Kind::Curve) {
            let node = curve.get("node").and_then(Value::id);
            let setting = curve.get("setting").and_then(Value::text);
            all.extend(node.zip(setting).map(|one| (one, None)));
        }
        let mut by_hand = BTreeSet::new();
        for ((node, setting), line) in &self.taken.0 {
            let (one, line) = ((*node, setting.as_str()), self.in_force(line));
            if self.is_set(one, line).is_none() {
                continue; // so its curve has it, if there's one
            }
            if matches!(line.by, Taker::Hand { .. }) {
                all.remove(&one);
                by_hand.insert(one);
            } else {
                all.insert(one, Some(line));
            }
        }
        let next = self.just_after();
        let performed = self.performed(Ticks(0));
        let settings = all.keys().copied();
        let values = translator.values_before(sound, &performed, settings, next);
        let waits = self.numbers_that_wait();
        // The song keeps the ends of a range in six digits.
        let differ = |is: f32, stored: f32| (is - stored).abs() > stored.abs() * 1e-6;
        let away = all.iter().zip(values).filter_map(|((one, line), is)| {
            let ((node, id), is) = (*one, is?);
            let (new, unit) = stored(self.song.records(), node, id)?;
            let (heard, heard_in) = stored(sound, node, id)?;
            if unit != heard_in || !differ(is, new) {
                return None;
            }
            let next = waits.get(&(node, id)).copied();
            let by = match (line, next) {
                (Some(line), _) => line.mover(self.now().running),
                (None, _) if differ(is, heard) => Some(Mover::Curve),
                // No curve has it now, so what's stored in what sounds is heard.
                (None, Some(_)) => Some(Mover::Waits),
                (None, None) => return None,
            };
            Some(Moving {
                node,
                setting: id.to_string(),
                is,
                by,
                next,
            })
        });
        // Where nothing else can have it, what's stored in what sounds is heard. That's quick to see, and there can be many.
        let only_wait = waits.iter();
        let only_wait =
            only_wait.filter(|(one, _)| !all.contains_key(*one) && !by_hand.contains(*one));
        let still = only_wait.filter_map(|((node, id), next)| {
            let (new, unit) = stored(self.song.records(), *node, id)?;
            let (is, heard_in) = stored(sound, *node, id)?;
            (unit == heard_in && differ(is, new)).then(|| Moving {
                node: *node,
                setting: id.to_string(),
                is,
                by: Some(Mover::Waits),
                next: Some(*next),
            })
        });
        away.chain(still).collect()
    }

    /// The settings and cables' amounts of what sounds that edits which wait still have to set, each with the one of those that comes first,
    /// and what it sets it to. A node that's swapped can have another number too, without being given one.
    fn numbers_that_wait(&self) -> BTreeMap<(Id, &str), Next> {
        let edits = self.queue.iter().filter(|(_, item)| item.cue.is_none());
        // Of those that land at one moment the newest is heard.
        let mut edits: Vec<(bool, Option<Ticks>, Reverse<u64>)> = edits
            .map(|(number, item)| (item.moment.is_none(), item.moment, Reverse(*number)))
            .collect();
        edits.sort_unstable();
        let mut all = BTreeMap::<(Id, &str), Next>::new();
        // An edit can set the same twice, such as the undo of a drag. The last counts.
        let mut sets = |one, edit, to: Option<f64>| {
            let is = all.entry(one).or_insert(Next { edit, to });
            if is.edit == edit && to.is_some() {
                is.to = to;
            }
        };
        for (_, _, Reverse(edit)) in edits {
            for fact in self
                .landing
                .still_to_do_to(&[Kind::Node, Kind::Cable], edit)
            {
                let Fact::Set {
                    id: node,
                    field,
                    now,
                    ..
                } = fact
                else {
                    continue;
                };
                let field = field.to_string();
                if node.kind() == Kind::Cable {
                    if field == AMOUNT {
                        sets((*node, AMOUNT), edit, now.as_ref().and_then(Value::number));
                    }
                    continue;
                }
                let its = field.strip_prefix("set.");
                if its.is_none() && field != "is" {
                    continue;
                }
                let is = self
                    .sound()
                    .get(*node)
                    .and_then(|node| node.get("is")?.text());
                let Some(is) = is.and_then(|is| self.sound().nodes().get(is)) else {
                    continue; // it isn't there yet
                };
                for setting in &is.settings {
                    if its.is_none_or(|its| its == setting.id) {
                        // Taken back to what it is until someone sets it, it holds nothing.
                        let now = its.and(now.as_ref().or(setting.start.as_ref()));
                        let to = now.and_then(Value::number);
                        sets((*node, setting.id), edit, to);
                    }
                }
            }
        }
        all
    }

    /// From now on this has the setting, in the place of whatever had it. It changes nothing in the song. Says whether there is
    /// such a setting, and one that can be moved.
    pub fn takes(&mut self, node: Id, id: &str, by: Taker, who: &Who) -> bool {
        let setting = setting(self.sound(), node, id).filter(|s| s.can_be_automated());
        let Some((means, scale)) = setting.map(|of| (Means::of(of), of.scale)) else {
            return false;
        };
        if matches!(by, Taker::Hand { .. }) {
            self.a_hand_took(node, id, who);
        }
        let line = Line {
            by,
            who: who.clone(),
            told_at: self.now().song,
            means,
            scale,
            until_landed: false,
            until_heard: false,
            kept: vec![],
            swapped_by: None,
        };
        let which = (node, id.to_string());
        self.taken.0.insert(which.clone(), line);
        self.notes_the_setting(&which);
        true
    }

    /// A player that was started by this one has the setting now. If a hand had it and all of its turns are undone, the hand's line
    /// stays, for a Redo.
    pub(crate) fn a_player_took(
        &mut self,
        which: &(Id, String),
        by: Taker,
        who: &Who,
        means: Means,
    ) {
        let new = Line {
            by,
            who: who.clone(),
            told_at: self.now().song,
            means,
            scale: Scale::Evenly,
            until_landed: false,
            until_heard: false,
            kept: vec![],
            swapped_by: None,
        };
        let has_ended = { self.taken.0.get(which) }.is_some_and(|line| self.has_ended(line));
        match self.taken.0.get_mut(which) {
            Some(Line {
                by: Taker::Hand { before, .. },
                means: of_hand,
                until_landed: false,
                ..
            }) if of_hand.unit == means.unit && !has_ended => *before = Some(Box::new(new)),
            _ => drop(self.taken.0.insert(which.clone(), new)),
        }
    }

    /// Nothing that waits does anything to this setting any more, or it would be pulled away from whoever took it later. Call it
    /// before the hand has the setting, so that whoever had a ramp on it is told how far that got.
    pub(crate) fn a_hand_took(&mut self, node: Id, id: &str, who: &Who) {
        let is_it = |act: &Act| match act {
            Act::GiveBack { node: of, setting }
            | Act::EndRamp { node: of, setting }
            | Act::Ramp {
                node: of, setting, ..
            } => *of == node && setting == id,
            _ => false,
        };
        let mut told = vec![];
        self.queue.retain(|number, item| {
            let Some(cue) = &mut item.cue else {
                return true;
            };
            cue.spares.insert((node, id.to_string()));
            let before = cue.acts.len();
            cue.acts.retain(|act| !is_it(act));
            if cue.acts.len() < before && item.who != *who {
                told.push((item.who.clone(), *number));
            }
            !cue.acts.is_empty()
        });
        let line = self.taken.0.get(&(node, id.to_string()));
        if let Some(Line {
            by: Taker::Ramp { cue, to, .. },
            who: ramps,
            means,
            ..
        }) = line
            && self.now().running < to.0
            && ramps != who
            && let Some(here) = self.is_at(node, id)
        {
            let (setting, by) = (id.to_string(), who.clone());
            // While its node is swapped for one that has this in another unit, the ramp moves nothing. It won't be back.
            let ended = match self.unit(node, id) == Some(means.unit) {
                true => Told::RampTaken {
                    node,
                    setting,
                    by,
                    here: here.into(),
                    there: to.1,
                },
                false => Told::KnobTaken { node, setting, by },
            };
            let (ramps, cue) = (ramps.clone(), *cue);
            self.tell(&ramps, cue, ended);
        }
        for (asked, number) in told {
            let (setting, by) = (id.to_string(), who.clone());
            self.tell(&asked, number, Told::KnobTaken { node, setting, by });
        }
    }

    /// Whose hand is on this knob right now.
    pub fn hand_on(&self, node: Id, setting: &str) -> Option<&Who> {
        let line = self.taken.0.get(&(node, setting.to_string()))?;
        matches!(line.by, Taker::Hand { on: Some(_), .. }).then_some(&line.who)
    }

    /// The knobs that someone else than this one is holding.
    pub(crate) fn hands_of_others(&self, who: &Who) -> BTreeSet<(Id, String)> {
        let all = self.taken.0.iter();
        let held = all.filter(|(_, line)| {
            matches!(line.by, Taker::Hand { on: Some(_), .. }) && line.who != *who
        });
        held.map(|(setting, _)| setting.clone()).collect()
    }

    /// Every setting that has a curve and was taken from it, on this track or in the whole song.
    pub fn with_automation_off(&self, track: Option<Id>) -> Vec<(Id, String)> {
        let sound = self.sound();
        let here = |node: Id| track.is_none() || sound.track_of(node) == track;
        let all = self
            .taken
            .0
            .iter()
            .filter(|(_, line)| !self.has_ended(line));
        let all = all.map(|(which, _)| which);
        let off = all.filter(|(node, setting)| here(*node) && has_curve(sound, *node, setting));
        off.cloned().collect()
    }

    /// The settings a clip has a curve for.
    pub fn moved_by(&self, clip: Id) -> Vec<(Id, String)> {
        let sound = self.sound();
        let curves = sound.naming_of(clip, Kind::Curve).filter(|curve| {
            let mut points = sound.naming_of(*curve, Kind::Point);
            points.next().is_some()
        });
        let of = curves.filter_map(|curve| {
            let curve = sound.get(curve)?;
            let node = curve.get("node")?.id()?;
            Some((node, curve.get("setting")?.text()?.to_string()))
        });
        of.collect()
    }

    /// Takes these out of the list, also one that sets nothing just now, or it would come back with a Redo. Leaves out those
    /// it's told to: a cue's `spares` has every knob that someone else held when it was asked for, or took since. Players that run
    /// leave all the others alone from here on. Gives the ones that were in it, or whose own player stops by it.
    pub(crate) fn gives_back(
        &mut self,
        settings: Vec<(Id, String)>,
        spares: &BTreeSet<(Id, String)>,
        by: &Who,
    ) -> Returned {
        let mut settings = settings;
        settings.retain(|one| !spares.contains(one));
        let stopped = self.players_leave(&settings, by);
        let now = self.now().running;
        let mut ended = vec![];
        settings.retain(|one| {
            let of = |who: &Who, is_player| EndedByIt {
                node: one.0,
                setting: one.1.clone(),
                who: who.clone(),
                is_player,
            };
            let own = stopped.get(one).into_iter().flatten();
            ended.extend(own.map(|who| of(who, true)));
            let line = { self.taken.0.get(one) }.map(|line| self.in_force(line));
            let is_ramp = |line: &&Line| matches!(line.by, Taker::Ramp { .. });
            let ramp = line.filter(is_ramp).filter(|line| line.is_moving(now));
            ended.extend(ramp.map(|line| of(&line.who, false)));
            // One that only says who turned it last goes too, but nobody has to be told.
            let was_over = self.is_over(one);
            let was_there = self.taken.0.remove(one).is_some();
            was_there && !was_over || stopped.contains_key(one)
        });
        Returned { settings, ended }
    }

    /// All automation is turned on, on this track or everywhere. So a setting that a hand had turned and that has none counts as
    /// given back too, and a keep that writes some for it doesn't hold it.
    pub(crate) fn forgets_turns(&mut self, track: Option<Id>, spares: &BTreeSet<(Id, String)>) {
        let sound = self.sound();
        let here = |node: Id| track.is_none() || sound.track_of(node) == track;
        let over = self.taken.0.iter().filter(|(which, line)| {
            here(which.0) && !spares.contains(which) && self.has_ended(line)
        });
        let over: Vec<(Id, String)> = over.map(|(which, _)| which.clone()).collect();
        for which in over {
            self.taken.0.remove(&which);
        }
    }
}
