//! Another node in a node's place, and another instrument on a track. "Swapping" in plan/song-format.md has the rules.
use super::joining::{AddNode, Added, Flow, Place, Role, known, role};
use super::racks::in_rack;
use super::{SongDraft, refuse};
use crate::value::Field;
use crate::{
    Fact, Id, Kind, NodeInfo, Part, Record, Records, Refusal, Setting, Step, Value, Why, lookup,
    plain_name, rules,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Puts another node in a node's place. It's the same record: only what it is changes, so what fits just stays.
#[derive(Clone, Debug)]
pub struct Swap {
    pub node: Id,
    /// What it is from now on, as a node's record has it.
    pub is: String,
    /// Without one it keeps its name.
    pub name: Option<String>,
    /// What the box is called that's put round a node that plays notes, if it isn't in one.
    pub box_name: String,
    /// Its settings, by their ids, on top of those that stay.
    pub set: Vec<(String, Value)>,
}

/// Puts another source in place of everything on a track that makes sound.
#[derive(Clone, Debug)]
pub struct SwapInstrument {
    pub track: Id,
    pub is: String,
    pub name: String,
    pub box_name: String,
    pub set: Vec<(String, Value)>,
}

/// What came, and what [`Went`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swapped {
    pub added: Added,
    pub sources: Vec<Id>,
    pub effects: Vec<Id>,
    pub controls: Vec<Id>,
}

/// What went with a track's old sound. Everything that was in one of those went too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Went {
    pub sources: Vec<Id>,
    /// Those that only some of the sources went through, and no sound from another track.
    pub effects: Vec<Id>,
    /// Those that moved something, and only things that went.
    pub controls: Vec<Id>,
    /// The effects that stayed of the racks that would have gone whole: another track's sound goes through them.
    pub stayed: Vec<Id>,
}

/// Something that only some of a track's sound triggered, and that hears all of the new one, which has nothing called the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HearsAll {
    pub node: Id,
    pub track: Id,
    /// What those it heard were called.
    pub heard: Vec<String>,
}

/// Something of a node that was swapped, and that the new one has no place for. Or a cable of one that was moved into a box or out
/// of one, and that isn't allowed there, or a cable or a curve that couldn't come along to another track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cleared {
    /// The node or the line of its list whose setting was cleared. Or without a setting, what went: a curve, a line, a cable
    /// or a player.
    pub id: Id,
    pub setting: Option<&'static str>,
}

impl Cleared {
    /// Whether this is there, or set.
    pub(super) fn is_in(&self, records: &Records) -> bool {
        records
            .get(self.id)
            .is_some_and(|record| match self.setting {
                Some(id) => record.at(Field::setting(id)).is_some(),
                None => true,
            })
    }
}

/// What a cable did for the node it goes to.
enum Brought {
    Sound,
    Trigger,
    Moved(&'static str),
}

/// A setting stays if it's called the same and is in the same unit. Otherwise 50 Hz could become 50 semitones.
fn is_same(old: &[Setting], new: &[Setting], id: &str) -> bool {
    let unit = |all: &[Setting]| all.iter().find(|s| s.id == id).map(|s| s.unit);
    unit(old).is_some() && unit(old) == unit(new)
}

fn in_words(role: Role) -> &'static str {
    match role {
        Role::Source => "makes sound",
        Role::Effect => "changes the sound that comes in",
        Role::Control => "gives no sound",
    }
}

/// Where sound from other tracks gets in: the nodes it goes straight into, and the track's own way in.
fn arrivals(records: &Records, flow: &Flow, track: Id) -> Vec<Id> {
    let is_from_elsewhere = |cable: &Record| {
        let from = cable.get("from").and_then(Value::id);
        from.is_some_and(|from| {
            from != track && records.get(from).and_then(Record::owner) != Some(track)
        })
    };
    let mut arrives: Vec<Id> = flow.nodes().collect();
    arrives.retain(|id| {
        flow.coming_into(*id)
            .any(|(_, cable)| is_from_elsewhere(cable))
    });
    arrives.extend(
        records
            .own_node(track, Part::In)
            .filter(|_| flow.comes_in()),
    );
    arrives
}

/// Those of `all`, which are on this track, that sound from another track goes through. Without them it could suddenly be
/// louder, such as without a limiter. And the controls among `all` that move anything that such sound goes through, also what
/// isn't among `all`, such as an effect after the rack, or that move anything off this track: an LFO can hold another track down.
/// It counts also when they do that through other controls.
fn for_others(records: &Records, track: Id, all: &[Id]) -> (Vec<Id>, Vec<Id>) {
    let flow = Flow::new(records, track);
    let arrives = arrivals(records, &flow, track);
    let is = |id: Id, is: Role| flow.info(id).is_some_and(|info| role(info) == is);
    let through = flow.nodes().filter(|id| {
        let gets_there = |from: &Id| from == id || flow.reaches(*from, *id, None);
        is(*id, Role::Effect) && arrives.iter().any(gets_there)
    });
    let through: Vec<Id> = through.collect();
    let mut controls: Vec<Id> = vec![];
    loop {
        let more = flow.nodes().find(|id| {
            let mut moves = records
                .cables_from(*id)
                .filter_map(|(_, cable)| cable.get("to")?.id());
            is(*id, Role::Control)
                && !controls.contains(id)
                && moves.any(|to| {
                    let is_elsewhere = records.track_of(to) != Some(track);
                    is_elsewhere || through.contains(&to) || controls.contains(&to)
                })
        });
        let Some(more) = more else { break };
        controls.push(more);
    }
    controls.retain(|id| all.contains(id));
    let effects = all.iter().copied().filter(|id| through.contains(id));
    (effects.collect(), controls)
}

/// Everything that sound goes through on its way from here, in boxes and on other tracks too.
fn goes_on_through(records: &Records, from: Id) -> BTreeSet<Id> {
    let arrives = |id: Id| match id.kind() {
        Kind::Track => records.own_node(id, Part::In).unwrap_or(id),
        _ => id,
    };
    let mut next = vec![arrives(from)];
    let mut all = BTreeSet::from([arrives(from)]);
    while let Some(id) = next.pop() {
        // A track's own cables leave from one of its own nodes.
        let node = records.get(id).filter(|node| node.get("own").is_some());
        let track = node.and_then(Record::owner);
        for from in [Some(id), track].into_iter().flatten() {
            for (_, cable) in records.cables_from(from) {
                let is_trigger = cable.get("into").and_then(Value::text) == Some("trigger");
                let to = cable.get("to").and_then(Value::id);
                let Some(to) = to.filter(|_| !is_trigger && cable.get("amount").is_none()) else {
                    continue;
                };
                if all.insert(arrives(to)) {
                    next.push(arrives(to));
                }
            }
        }
    }
    all
}

/// The effect that sound arriving at `at` goes through in this song, and that a change with these facts would take away to put
/// another source in the place of one on its track. Nobody named it then, as when an effect is removed by itself. One that's off
/// doesn't count, nor one that only sends on.
pub fn effect_a_swap_takes(records: &Records, facts: &[Fact], at: Id) -> Option<Id> {
    let info = |node: &Record| records.nodes().get(node.get("is")?.text()?);
    let (mut made, mut gone) = (HashMap::new(), vec![]);
    for fact in facts {
        match fact {
            Fact::Made(id, record) if id.kind() == Kind::Node => {
                made.insert(*id, record);
            }
            Fact::Gone(id, record) if id.kind() == Kind::Node => {
                gone.extend(info(record).map(|info| (*id, info)));
            }
            _ => {}
        }
    }
    // What it makes can be in a box that it makes too, and a later change can have removed both from the newest song.
    let track_of = |id: Id| {
        let up = std::iter::successors(Some(id), |id| made.get(id)?.owner());
        records.track_of(up.take(made.len() + 1).last()?)
    };
    let is_source = |info: &NodeInfo| role(info) == Role::Source;
    let came = made
        .iter()
        .filter(|(_, node)| info(node).is_some_and(is_source));
    let came: BTreeSet<Id> = came.filter_map(|(id, _)| track_of(*id)).collect();
    let went = gone.iter().filter(|(_, info)| is_source(info));
    let went: BTreeSet<Id> = went.filter_map(|(id, _)| records.track_of(*id)).collect();
    if came.is_disjoint(&went) {
        return None;
    }
    let through = goes_on_through(records, at);
    let mut effects = gone.iter().filter(|(id, info)| {
        let track = records.track_of(*id);
        role(info) == Role::Effect
            && !info.only_sends_on
            && track.is_some_and(|track| came.contains(&track) && went.contains(&track))
            && through.contains(id)
            && rules::is_on(records, *id)
    });
    effects.next().map(|(id, _)| *id)
}

/// Something that stays, on any track, and was triggered by what goes.
struct Listens {
    to: Id,
    into: &'static str,
    /// Which ones it heard, if that wasn't all of the old sound, and what each was called.
    heard: BTreeMap<Id, String>,
}

/// All that stay and are triggered by something that goes, or by what's in it. They hear the new sound instead: a Follow or a
/// compressor that holds something down would let go of it otherwise. `sources` is all of `gone` that made the sound.
fn listens_to(records: &Records, sources: &[Id], gone: &BTreeSet<Id>) -> Vec<Listens> {
    let goes = move |id: Id| {
        let owner = records.get(id).and_then(Record::owner);
        gone.contains(&id) || owner.is_some_and(|owner| gone.contains(&owner))
    };
    let inside = gone.iter().flat_map(|id| {
        let all = records.naming_of(*id, Kind::Node);
        all.filter(move |id| goes(*id))
    });
    let all: BTreeSet<Id> = gone.iter().copied().chain(inside).collect();
    let mut listens: BTreeMap<Id, Listens> = BTreeMap::new();
    for from in all {
        for (_, cable) in records.cables_from(from) {
            let to = cable.get("to").and_then(Value::id);
            let Some(to) = to.filter(|to| !goes(*to)) else {
                continue;
            };
            let trigger = lookup::node(records, to).and_then(NodeInfo::trigger);
            let Some(into) =
                trigger.filter(|trigger| cable.get("into").and_then(Value::text) == Some(*trigger))
            else {
                continue;
            };
            let one = listens.entry(to).or_insert_with(|| Listens {
                to,
                into,
                heard: BTreeMap::new(),
            });
            let name = records.name(from).unwrap_or_default();
            one.heard.insert(from, name.into());
        }
    }
    let mut listens: Vec<Listens> = listens.into_values().collect();
    for one in &mut listens {
        if sources.iter().all(|id| one.heard.contains_key(id)) {
            one.heard.clear();
        }
    }
    listens
}

/// What makes the sound of a track, and what's only there for that.
struct Instrument {
    sources: Vec<Id>,
    effects: Vec<Id>,
    controls: Vec<Id>,
    /// What stays and got sound from any of those.
    into: Vec<Id>,
}

impl Instrument {
    /// `with`: what else goes, whatever it's for.
    fn of(records: &Records, track: Id, with: &[Id]) -> Instrument {
        let flow = Flow::new(records, track);
        let end = flow.end(Part::Mute);
        let record = |id: Id| records.get(id);
        let is_own = |id: Id| record(id).is_some_and(|node| node.get("own").is_some());
        let sources: Vec<Id> = flow.sources().collect();
        let mut heard = sources.clone();
        heard.retain(|id| flow.reaches(*id, end, None));
        if heard.is_empty() {
            heard = sources.clone();
        }
        let arrives = arrivals(records, &flow, track);
        let goes_too = |id: &Id| {
            let through = |source: &Id| flow.reaches(*source, *id, None);
            let is_effect = flow
                .info(*id)
                .is_some_and(|info| role(info) == Role::Effect);
            is_effect
                && !is_own(*id)
                && sources.iter().any(through)
                && !heard.iter().all(through)
                && !arrives
                    .iter()
                    .any(|from| from == id || flow.reaches(*from, *id, None))
        };
        let effects: Vec<Id> = flow.nodes().filter(goes_too).collect();
        let gone = sources.iter().chain(&effects).chain(with);
        let mut gone: BTreeSet<Id> = gone.copied().collect();
        let mut into = vec![];
        for from in &gone {
            for (_, to) in flow.next(*from) {
                if !gone.contains(&to) && !into.contains(&to) {
                    into.push(to);
                }
            }
        }
        let mut controls = vec![];
        loop {
            // In a draft, boxes can be in each other, so it isn't followed for ever.
            let goes = |id: Id| {
                let up = std::iter::successors(Some(id), |id| record(*id)?.owner());
                up.take(records.len() + 1).any(|id| gone.contains(&id))
            };
            let more = flow.nodes().find(|id| {
                let is_control = flow
                    .info(*id)
                    .is_some_and(|info| role(info) == Role::Control);
                let mut moves = records
                    .cables_from(*id)
                    .filter_map(|(_, cable)| cable.get("to")?.id())
                    .peekable();
                is_control && !gone.contains(id) && moves.peek().is_some() && moves.all(goes)
            });
            let Some(more) = more else { break };
            gone.insert(more);
            controls.push(more);
        }
        Instrument {
            sources,
            effects,
            controls,
            into,
        }
    }
}

impl SongDraft<'_> {
    /// Puts another node in this one's place, and keeps what still fits. What doesn't is in [`crate::Outcome::cleared`].
    pub fn swap(&mut self, swap: Swap) -> Result<Added, Refusal> {
        self.whole(|draft| draft.swap_in(swap))
    }

    fn swap_in(&mut self, swap: Swap) -> Result<Added, Refusal> {
        let node = swap.node;
        let nodes = self.records().nodes().clone();
        let there = self
            .records()
            .get(node)
            .filter(|_| node.kind() == Kind::Node);
        let is = there.and_then(|record| nodes.get(record.get("is")?.text()?));
        let (Some(record), Some(old)) = (there, is) else {
            return refuse(
                format!("there's no device {node}"),
                "Name a device that's there",
                Why::NotThere,
                node,
            );
        };
        let new = known(&nodes, &swap.is, node)?;
        let holder = record.owner().unwrap_or(Id::SONG);
        let is_own = record.get("own").is_some();
        let in_a_box = holder.kind() == Kind::Node;
        let is_no = |wrong: String, fix: &str| refuse(wrong, fix, Why::NotAllowed, node);
        if is_own {
            let wrong = "it's one of the devices every track has".into();
            return is_no(wrong, "Change its settings instead");
        }
        if old.only_sends_on || new.only_sends_on {
            let wrong = "a device that sends sound on can't be swapped".into();
            return is_no(
                wrong,
                "Take it out, or send the track to another track instead",
            );
        }
        let gets_a_box = new.plays_notes && !in_a_box && role(new) != Role::Control;
        if role(new) == Role::Source || gets_a_box {
            self.takes_sources(holder)?;
        }
        if old.holds_nodes != new.holds_nodes {
            let wrong = "one holds other devices, and the other can't".into();
            return is_no(wrong, "Swap what's in it, or the track's whole instrument");
        }
        if role(old) != role(new) {
            let [was, now] = [old, new].map(|info| in_words(role(info)));
            let wrong = format!("the one that's there {was}, and the new one {now}");
            return is_no(wrong, "Take the old one out and add the new one");
        }
        if in_a_box && new.runs_once {
            let wrong =
                "it can't be in a Notes box, because it runs once and not for each note".into();
            return is_no(
                wrong,
                "Choose one that can be in a Notes box, or add this one to the track",
            );
        }
        if new.plays_notes && !in_a_box && role(new) == Role::Control {
            let wrong =
                "it follows notes, so it has to be in the Notes box with the notes it follows";
            return is_no(wrong.into(), "Add it in a Notes box instead");
        }

        // What each cable did is only known while it's still the old node.
        let cables = self.records().naming_of(node, Kind::Cable);
        let brings = cables.filter_map(|id| {
            let cable = self.records().get(id)?;
            let into = cable.get("into")?.text()?;
            let is_into = cable.get("to")?.id()? == node;
            let brought = if old.takes_sound() && old.inputs.first() == Some(&into) {
                Brought::Sound
            } else if old.trigger() == Some(into) {
                Brought::Trigger
            } else {
                Brought::Moved(old.setting(into)?.id)
            };
            is_into.then_some((id, brought))
        });
        let brings: Vec<_> = brings.collect();
        let moves_the_tempo = record.get("tempo").is_some();
        self.step(Step::set(node, "is", swap.is.as_str()))?;
        if moves_the_tempo && new.knob.is_none() {
            self.step(Step::clear(node, "tempo"))?;
        }
        if self.records().value(node, "pinned").is_some() && new.knob.is_none() {
            self.step(Step::clear(node, "pinned"))?;
        }
        self.keep_settings(node, &old.settings, &new.settings)?;
        self.keep_lists(node, old, new)?;
        for (cable, brought) in brings {
            let into = match brought {
                Brought::Sound => new.inputs.first().copied(),
                Brought::Trigger => new.trigger(),
                Brought::Moved(id) => is_same(&old.settings, &new.settings, id).then_some(id),
            };
            match into {
                Some(into) => self.step(Step::set(cable, "into", into))?,
                None => self.leave(cable)?,
            }
        }
        self.keep_what_moves_it(node, old, new)?;
        if let Some(name) = swap.name {
            self.step(Step::set(node, "name", name.as_str()))?;
        }
        self.set_all(node, swap.set)?;
        let around = match new.plays_notes && !new.holds_nodes && !in_a_box {
            true => Some(self.put_in_a_box(node, holder, &swap.box_name)?),
            false => None,
        };
        // Only now is it where it stays.
        let cables: Vec<Id> = self.records().naming_of(node, Kind::Cable).collect();
        for cable in cables {
            if !self.fits(cable) {
                self.leave(cable)?;
            }
        }
        Ok(Added { node, around })
    }

    /// Of a node or a line of its list: what's set stays if the new settings have it and it may be that there.
    fn keep_settings(&mut self, id: Id, old: &[Setting], new: &[Setting]) -> Result<(), Refusal> {
        let record = self.records().get(id);
        let fields = record.into_iter().flat_map(Record::fields);
        let set: Vec<Field> = fields.map(|(field, _)| field).collect();
        for field in set.into_iter().filter(|field| field.setting) {
            let stays =
                is_same(old, new, field.name) && rules::setting_fits(self.records(), id, field);
            if !stays {
                self.step(Step::clear(id, field.to_string()))?;
                self.cleared.push(Cleared {
                    id,
                    setting: Some(field.name),
                });
            }
        }
        Ok(())
    }

    fn keep_lists(&mut self, node: Id, old: &NodeInfo, new: &NodeInfo) -> Result<(), Refusal> {
        let lines: Vec<Id> = self.records().naming_of(node, Kind::Entry).collect();
        for line in lines {
            let list = self.records().value(line, "list");
            let list = list.as_ref().and_then(Value::text).unwrap_or_default();
            match (old.list(list), new.list(list)) {
                (Some(old), Some(new)) => self.keep_settings(line, &old.values, &new.values)?,
                _ => self.leave(line)?,
            }
        }
        Ok(())
    }

    /// Curves and players. A curve goes whole if one of its points can't stay.
    fn keep_what_moves_it(
        &mut self,
        node: Id,
        old: &NodeInfo,
        new: &NodeInfo,
    ) -> Result<(), Refusal> {
        let records = self.records();
        let all = [Kind::Curve, Kind::Player].into_iter();
        let all = all.flat_map(|kind| records.naming_of(node, kind));
        let goes = all.filter(|id| {
            let setting = records.value(*id, "setting");
            let setting = setting.as_ref().and_then(Value::text).unwrap_or_default();
            let mut points = records.naming_of(*id, Kind::Point);
            !(is_same(&old.settings, &new.settings, setting)
                && self.fits(*id)
                && points.all(|point| self.fits(point)))
        });
        let goes: Vec<Id> = goes.collect();
        goes.into_iter().try_for_each(|id| self.leave(id))
    }

    /// A node that plays notes and stands outside gets a box round it, as when it's added. What it gave now comes from the box.
    fn put_in_a_box(&mut self, node: Id, holder: Id, name: &str) -> Result<Id, Refusal> {
        let around = self.make_box(holder, name)?;
        for place in ["x", "y"] {
            let at = self.records().get(node).and_then(|node| node.get(place));
            if let Some(at) = at.cloned() {
                self.step(Step::set(around, place, at))?;
                self.step(Step::clear(node, place))?;
            }
        }
        // The whole box is in the rack now.
        if let Some(rack) = self.records().value(node, "rack") {
            self.step(Step::set(around, "rack", rack))?;
            self.leave_the_rack(node)?;
        }
        let gives = self.records().cables_from(node).map(|(id, _)| id);
        for cable in gives.collect::<Vec<_>>() {
            self.step(Step::set(cable, "from", around))?;
        }
        self.step(Step::set(node, "in", around))?;
        self.join(node, Role::Source, around, None)?;
        self.boxes.push((around, node));
        Ok(around)
    }

    /// Whether it's allowed by itself. Something in a draft can hang on boxes that are in each other, which the rules on one
    /// record would follow for ever. The whole edit is refused then, so it doesn't matter here.
    pub(super) fn fits(&self, id: Id) -> bool {
        let records = self.records();
        let fields = records.get(id).into_iter().flat_map(Record::fields);
        let named = fields.filter_map(|(_, value)| value.id());
        let mut nodes = named.filter(|id| id.kind() == Kind::Node);
        !nodes.all(|id| self.is_somewhere(id)) || rules::fits(records, id)
    }

    /// Whether it's on a track or in the song, in a box or not, and not only in boxes that are in each other.
    pub(super) fn is_somewhere(&self, id: Id) -> bool {
        let records = self.records();
        let up = std::iter::successors(Some(id), |id| records.get(*id)?.owner());
        let mut up = up.take(records.len() + 1);
        up.any(|id| [Kind::Track, Kind::Song].contains(&id.kind()))
    }

    /// Takes it away, and tells it.
    pub(super) fn leave(&mut self, id: Id) -> Result<(), Refusal> {
        self.step(Step::Remove(id))?;
        self.cleared.push(Cleared { id, setting: None });
        Ok(())
    }

    /// Takes away everything on a track that makes sound, with what's only there for that, and puts one new source in its place.
    /// It goes into whatever that sound went into, so the track's effects stay.
    pub fn swap_instrument(&mut self, swap: SwapInstrument) -> Result<Swapped, Refusal> {
        self.whole(|draft| draft.swap_instrument_in(swap))
    }

    fn swap_instrument_in(&mut self, swap: SwapInstrument) -> Result<Swapped, Refusal> {
        let track = swap.track;
        self.is_a_track(track)?;
        let nodes = self.records().nodes().clone();
        if role(known(&nodes, &swap.is, track)?) != Role::Source {
            return refuse(
                "an instrument has to make sound by itself",
                "Name a device that does, or add this one beside it",
                Why::NotAllowed,
                track,
            );
        }
        let (added, went) = self.replace_sound(track, |draft| {
            draft.add_node_in(AddNode {
                place: Place::In(track),
                is: swap.is,
                name: swap.name,
                box_name: swap.box_name,
                set: swap.set,
            })
        })?;
        Ok(Swapped {
            added,
            sources: went.sources,
            effects: went.effects,
            controls: went.controls,
        })
    }

    /// The same, but what comes is made by `add`, which finds a track that has no sound of its own. Whatever it joins to what
    /// was on the track before, goes into what the old sound went into instead.
    pub fn replace_sound<T, E: From<Refusal>>(
        &mut self,
        track: Id,
        add: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<(T, Went), E> {
        self.replaces(track, false, add)
    }

    /// The same, and every rack with some of the old sound in it goes with all that's in it. So `add` can bring a rack of its own.
    /// Only what sound from another track goes through stays there, with the controls that move it, and those that move
    /// something off this track. The new sound doesn't go through what stays: it goes where the old racks led.
    pub fn replace_sound_and_racks<T, E: From<Refusal>>(
        &mut self,
        track: Id,
        add: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<(T, Went), E> {
        self.replaces(track, true, add)
    }

    fn replaces<T, E: From<Refusal>>(
        &mut self,
        track: Id,
        and_racks: bool,
        add: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<(T, Went), E> {
        self.whole_or(|draft| {
            draft.is_a_track(track)?;
            let mut in_racks = vec![];
            if and_racks {
                let records = draft.records();
                let flow = Flow::new(records, track);
                let racks = flow.sources().filter_map(|id| rules::rack_of(records, id));
                for rack in racks.collect::<BTreeSet<Id>>() {
                    in_racks.extend(in_rack(records, rack)?);
                }
            }
            // As if the racks went whole, which also says where the new sound goes.
            let mut old = Instrument::of(draft.records(), track, &in_racks);
            let (kept, moves_it) = for_others(draft.records(), track, &in_racks);
            if !kept.is_empty() || !moves_it.is_empty() {
                in_racks.retain(|id| !kept.contains(id) && !moves_it.contains(id));
                let into = old.into;
                old = Instrument::of(draft.records(), track, &in_racks);
                old.into = into;
            }
            let Instrument {
                sources,
                effects,
                controls,
                into,
            } = old;
            let gone = sources.iter().chain(&effects).chain(&controls);
            let gone: BTreeSet<Id> = gone.chain(&in_racks).copied().collect();
            let listens = listens_to(draft.records(), &sources, &gone);
            let rack_of = |id: &Id| rules::rack_of(draft.records(), *id);
            let went = sources.iter().chain(&effects).chain(&controls);
            let mut racks: BTreeSet<Id> = went.clone().filter_map(rack_of).collect();
            // The new sound goes in the rack that all of the old one was in.
            let rack = Flow::new(draft.records(), track).rack_of_all_sources();
            let rack = rack.filter(|_| !and_racks);
            for id in went {
                draft.step(Step::Remove(*id))?;
            }
            if and_racks {
                for id in in_racks {
                    if draft.records().get(id).is_some() {
                        draft.take_out(id)?;
                    }
                }
                // Before the new one comes, which can then have the same name.
                for rack in std::mem::take(&mut racks) {
                    draft.goes_if_empty(rack)?;
                }
            }
            let stayed: BTreeSet<Id> = Flow::new(draft.records(), track).nodes().collect();
            let made = add(draft)?;
            draft.send_into(track, &stayed, &into)?;
            draft.is_heard_by(track, &stayed, &listens)?;
            if let Some(rack) = rack {
                draft.put_what_came_in(rack, track, &stayed)?;
            }
            for rack in racks {
                draft.goes_if_empty(rack)?;
            }
            let went = Went {
                sources,
                effects,
                controls,
                stayed: kept,
            };
            Ok((made, went))
        })
    }

    /// What came triggers these too. One that heard only some of the old sound hears what's called the same in the new one, such
    /// as the Kick of another drum kit, if all that it heard is there. Otherwise it hears all of the new sound.
    fn is_heard_by(
        &mut self,
        track: Id,
        stayed: &BTreeSet<Id>,
        listens: &[Listens],
    ) -> Result<(), Refusal> {
        let records = self.records();
        let flow = Flow::new(records, track);
        let new = flow.nodes().filter(|id| !stayed.contains(id));
        let new = new.filter(|id| flow.info(*id).is_some_and(|info| info.gives_sound));
        let new: Vec<Id> = new.collect();
        let is_head = |id: &Id| {
            let mut next = flow.next(*id);
            next.any(|(_, to)| to == track || stayed.contains(&to))
        };
        let heads: Vec<Id> = new.iter().copied().filter(is_head).collect();
        // All that there is to hear for each, and what it heard if that's told.
        let mut joins: Vec<(Id, &'static str, Vec<Id>, Vec<String>)> = vec![];
        for Listens { to, into, heard } in listens {
            let called = |name: &String| {
                let mut all = new.iter().copied();
                let is_it = |its: &str| plain_name(its) == plain_name(name);
                all.find(|id| records.name(*id).is_some_and(is_it))
            };
            // Two that it heard can have had the same name.
            let same: Option<BTreeSet<Id>> = heard.values().map(called).collect();
            joins.push(match same {
                Some(same) if !same.is_empty() => (*to, *into, same.into_iter().collect(), vec![]),
                _ => (*to, *into, heads.clone(), heard.values().cloned().collect()),
            });
        }
        let can_follow = !joins.is_empty() && self.can_follow();
        for (to, into, all, heard) in joins {
            let mut hears = false;
            for from in all {
                let cable = self.new_id(Kind::Cable);
                let ends = [("from", Value::Id(from)), ("to", to.into())];
                let into = [("into", Value::from(into))];
                self.step(Step::make(cable, ends.into_iter().chain(into)))?;
                // Without any it's lost, which the outcome tells.
                let goes_round = can_follow && rules::feeds_itself(self.records(), cable);
                match self.fits(cable) && !goes_round {
                    true => hears = true,
                    false => self.step(Step::Remove(cable))?,
                }
            }
            if hears && !heard.is_empty() {
                let node = to;
                self.hears_all.push(HearsAll { node, track, heard });
            }
        }
        Ok(())
    }

    /// Where new nodes were joined by themselves is right for a track that had nothing. Here it's known where the sound goes.
    fn send_into(&mut self, track: Id, stayed: &BTreeSet<Id>, into: &[Id]) -> Result<(), Refusal> {
        if into.is_empty() {
            return Ok(());
        }
        let flow = Flow::new(self.records(), track);
        let new = flow.nodes().filter(|id| !stayed.contains(id));
        let heads = new.filter_map(|id| {
            let joined = flow.next(id);
            let joined = joined.filter(|(_, to)| *to == track || stayed.contains(to));
            let joined: Vec<Id> = joined.map(|(cable, _)| cable).collect();
            (!joined.is_empty()).then_some((id, joined))
        });
        let heads: Vec<(Id, Vec<Id>)> = heads.collect();
        for (head, joined) in heads {
            for cable in joined {
                self.step(Step::Remove(cable))?;
            }
            for to in into {
                self.cable(head, *to, track)?;
            }
        }
        Ok(())
    }
}
