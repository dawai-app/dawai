//! Where a new node goes among those that are there, and how the ends are joined when one is taken out. "How nodes are
//! joined" in plan/tools.md has the rules.
use super::copy::belonging;
use super::{SongDraft, refuse};
use crate::{
    Id, Kind, NodeInfo, Nodes, Part, Record, Records, Refusal, Step, Value, Why, lookup, rules,
};
use std::collections::BTreeSet;

/// Where a new node goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On this track or in this box: an effect last, and a source beside the others. A control can also be in the song.
    /// On the final mix, the kind of effect that a new song has there, such as a limiter, goes after everything else.
    /// In a rack it's last of what's there, and in an empty one last on the rack's track.
    In(Id),
    /// Right after this node, in what holds that. Between two of a rack's own it joins that rack. After a rack it's right after all
    /// that's in there, and not in it.
    After(Id),
}

#[derive(Clone, Debug)]
pub struct AddNode {
    pub place: Place,
    /// What it is, as a node's record has it.
    pub is: String,
    pub name: String,
    /// What the box is called that's put round a node that plays notes, if it isn't in one.
    pub box_name: String,
    /// Its settings, by their ids.
    pub set: Vec<(String, Value)>,
}

/// What was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub node: Id,
    /// The box that was put round it.
    pub around: Option<Id>,
}

/// Where a node goes, and whether it needs a box round it there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub role: Role,
    pub holder: Id,
    pub after: Option<Id>,
    /// The rack it's last in, or comes right after. `holder` is the track that's on.
    pub end_of: Option<Id>,
    /// Whether it goes in that rack.
    pub goes_in: bool,
    pub needs_a_box: bool,
}

/// What sound does with a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// It makes sound.
    Source,
    /// It takes sound and gives it on.
    Effect,
    /// It gives no sound.
    Control,
}

pub(super) fn role(info: &NodeInfo) -> Role {
    match (info.gives_sound, info.takes_sound()) {
        (false, _) => Role::Control,
        (true, true) => Role::Effect,
        (true, false) => Role::Source,
    }
}

/// The node with this id, among all that there are.
pub(super) fn known<'a>(nodes: &'a Nodes, is: &str, on: Id) -> Result<&'a NodeInfo, Refusal> {
    match nodes.get(is) {
        Some(info) => Ok(info),
        None => {
            let names: Vec<_> = nodes.all().iter().map(|node| node.id).collect();
            let fix = format!("It can be one of: {}", names.join(", "));
            let wrong = format!("there's no device called \"{is}\"");
            refuse(wrong, fix, Why::NotAllowed, on)
        }
    }
}

/// The sound cables between the nodes of a track or a box.
pub(super) struct Flow<'a> {
    records: &'a Records,
    holder: Id,
}

impl<'a> Flow<'a> {
    pub fn new(records: &'a Records, holder: Id) -> Flow<'a> {
        Flow { records, holder }
    }

    pub fn info(&self, id: Id) -> Option<&'a NodeInfo> {
        lookup::node(self.records, id)
    }

    fn owner(&self, id: Id) -> Option<Id> {
        self.records.get(id)?.owner()
    }

    pub fn rack_of(&self, id: Id) -> Option<Id> {
        rules::rack_of(self.records, id)
    }

    pub fn nodes(&self) -> impl Iterator<Item = Id> {
        let all = self.records.naming_of(self.holder, Kind::Node);
        all.filter(|id| self.owner(*id) == Some(self.holder))
    }

    /// Where sound goes into something here: a node's sound input, or the way out of the box.
    pub fn input(&self, to: Id) -> Option<&'static str> {
        let info = self.info(to)?;
        let takes = info.takes_sound() || to == self.holder;
        takes.then(|| info.inputs.first().copied()).flatten()
    }

    fn is_sound_into(&self, cable: &Record, to: Id) -> bool {
        let into = cable.get("into").and_then(Value::text);
        let here = to == self.holder || self.owner(to) == Some(self.holder);
        here && into.is_some() && into == self.input(to)
    }

    /// The cables that take its sound on, and where each goes.
    pub fn next(&self, from: Id) -> impl Iterator<Item = (Id, Id)> {
        let cables = self.records.cables_from(from);
        cables.filter_map(|(id, cable)| {
            let to = cable.get("to")?.id()?;
            self.is_sound_into(cable, to).then_some((id, to))
        })
    }

    /// The cables that bring sound into it, wherever they come from.
    pub fn coming_into(&self, to: Id) -> impl Iterator<Item = (Id, &'a Record)> {
        let cables = self.records.naming_of(to, Kind::Cable);
        let cables = cables.filter_map(|id| Some((id, self.records.get(id)?)));
        cables.filter(move |(_, cable)| {
            let goes = cable.get("to").and_then(Value::id) == Some(to);
            goes && self.is_sound_into(cable, to)
        })
    }

    /// Whether sound gets from here to there, not counting what goes through `without`.
    pub fn reaches(&self, from: Id, to: Id, without: Option<Id>) -> bool {
        let (mut all, mut next) = (vec![from], 0);
        while let Some(&at) = all.get(next) {
            next += 1;
            for (_, to) in self.next(at).filter(|(_, to)| Some(*to) != without) {
                if !all.contains(&to) {
                    all.push(to);
                }
            }
        }
        all[1..].contains(&to)
    }

    pub fn is_box(&self) -> bool {
        self.holder.kind() == Kind::Node
    }

    /// Where all sound here ends up: a track's own node, or the way out of the box.
    pub fn end(&self, part: Part) -> Id {
        let own = self.records.own_node(self.holder, part);
        own.filter(|_| !self.is_box()).unwrap_or(self.holder)
    }

    pub fn comes_in(&self) -> bool {
        let cables = self.records.naming_of(self.holder, Kind::Cable);
        let mut cables = cables.filter_map(|id| self.records.get(id)?.get("to")?.id());
        !self.is_box() && cables.any(|to| to == self.holder)
    }

    pub fn sources(&self) -> impl Iterator<Item = Id> {
        self.nodes().filter(|id| {
            self.info(*id)
                .is_some_and(|info| role(info) == Role::Source)
        })
    }

    /// Whether any sound gets here. A box makes none by itself: something in it has to. It ends in a draft too: boxes that are
    /// in each other are on no track, so nobody gets to them from one.
    pub fn sounds(&self, to: Id) -> bool {
        self.sources().any(|id| {
            let is_box = self.info(id).is_some_and(|info| info.holds_nodes);
            let inside = Flow::new(self.records, id);
            self.reaches(id, to, None) && (!is_box || inside.sounds(id))
        })
    }

    /// The rack that all sources here are in, if it's one. What comes in their place goes in there too.
    pub fn rack_of_all_sources(&self) -> Option<Id> {
        let mut racks = self.sources().map(|id| self.rack_of(id));
        let first = racks.next().flatten();
        first.filter(|rack| racks.all(|of| of == Some(*rack)))
    }

    /// The sources here that are switched on and whose sound gets to the end. For the switch of a rack, see [`heard_sources`].
    fn heard(&self) -> impl Iterator<Item = Id> {
        let end = self.end(Part::Out);
        let in_one_rack = self.rack_of_all_sources().is_some();
        self.sources().filter(move |id| {
            let is_on = match in_one_rack {
                true => self.records.value(*id, "on") != Some(false.into()),
                false => rules::is_on(self.records, *id),
            };
            is_on && self.reaches(*id, end, None)
        })
    }

    /// Where a new source goes: into the first node that everything here goes through already.
    pub fn for_a_source(&self) -> Id {
        let end = self.end(Part::Mute);
        let arrives = self.records.own_node(self.holder, Part::In);
        let arrives = arrives.filter(|id| self.reaches(*id, end, None));
        let mut heads: Vec<Id> = self.sources().collect();
        heads.retain(|id| self.reaches(*id, end, None));
        if !heads.is_empty() || self.comes_in() {
            heads.extend(arrives);
            return self.first_shared(&heads, false, end);
        }
        // Without a source, an effect counts as if there were one in front of it, if nothing else is.
        let own = |id: Id| {
            self.records
                .get(id)
                .is_some_and(|node| node.get("own").is_some())
        };
        let effects = self.nodes().filter(|id| {
            let info = self.info(*id);
            let is_effect = info.is_some_and(|n| role(n) == Role::Effect && !n.only_sends_on);
            let from_in = |cable: &Record| cable.get("from").and_then(Value::id) == arrives;
            // What comes round to a Delay is its own sound.
            let round = |cable: &Record| {
                let from = cable.get("from").and_then(Value::id);
                info.is_some_and(|n| n.late_on_purpose)
                    && from.is_some_and(|from| from == *id || self.reaches(*id, from, None))
            };
            is_effect
                && !own(*id)
                && self
                    .coming_into(*id)
                    .all(|(_, cable)| arrives.is_some() && from_in(cable) || round(cable))
        });
        let effects = effects.filter(|id| self.reaches(*id, end, None));
        let effects: Vec<Id> = effects.collect();
        self.first_shared(&effects, true, end)
    }

    /// Where a source goes that comes after these: into the first node that all their sound goes through.
    pub fn for_a_source_after(&self, heads: &[Id]) -> Id {
        // After the mute, what counts is the way out of the track.
        let ends = [Part::Mute, Part::Out].map(|part| self.end(part));
        let is_after = |end: &Id| heads.iter().all(|head| self.reaches(*head, *end, None));
        let end = ends.into_iter().find(is_after);
        end.map_or(ends[0], |end| self.first_shared(heads, false, end))
    }

    /// The first node that all sound from each of these goes through on its way to the end. `themselves`: whether they can
    /// be that node.
    pub fn first_shared(&self, heads: &[Id], themselves: bool, end: Id) -> Id {
        if heads.is_empty() {
            return end; // nothing goes through anything yet
        }
        let is_shared = |at: &Id| {
            heads.iter().all(|head| match at == head {
                true => themselves,
                false => {
                    self.reaches(*head, *at, None)
                        && (*at == end || !self.reaches(*head, end, Some(*at)))
                }
            })
        };
        let shared: Vec<Id> = self.nodes().chain([end]).filter(is_shared).collect();
        // Sound may go round through a Delay, so what comes after a node can lead to it too. The first is the one that nothing
        // gets past.
        let gets_past = |at: Id, other: Id| {
            heads
                .iter()
                .filter(|head| **head != at)
                .any(|head| *head == other || self.reaches(*head, other, Some(at)))
        };
        let is_first = |at: &&Id| {
            shared
                .iter()
                .all(|other| other == *at || !gets_past(**at, *other))
        };
        shared.iter().find(is_first).copied().unwrap_or(end)
    }
}

/// What makes the sound that comes out of a track: the sources on it and in its boxes that are switched on, and whose sound
/// gets to the track's end. A box itself isn't one of them. Their levels aren't looked at.
///
/// What's in a rack that's off isn't one of them either, unless all of the track's sources are in that rack. What comes in their
/// place is in there too then, and is heard only once the rack is on, so it's compared with what they'd be then.
pub fn heard_sources(records: &Records, track: Id) -> Vec<Id> {
    let flow = Flow::new(records, track);
    let mut all = vec![];
    for id in flow.heard() {
        match flow.info(id).is_some_and(|info| info.holds_nodes) {
            true => all.extend(Flow::new(records, id).heard()),
            false => all.push(id),
        }
    }
    all
}

/// The effects that are on and that all sound of this source goes through in its Notes box. None for one that's in no box.
pub fn goes_through_in_its_box(records: &Records, source: Id) -> Vec<Id> {
    let holder = records.get(source).and_then(Record::owner);
    let Some(holder) = holder.filter(|holder| holder.kind() == Kind::Node) else {
        return vec![];
    };
    let flow = Flow::new(records, holder);
    let end = flow.end(Part::Out);
    let all = flow.nodes().filter(|id| {
        let is_effect = flow
            .info(*id)
            .is_some_and(|info| role(info) == Role::Effect);
        is_effect
            && rules::is_on(records, *id)
            && flow.reaches(source, *id, None)
            && !flow.reaches(source, end, Some(*id))
    });
    all.collect()
}

impl SongDraft<'_> {
    /// Adds a node and joins it to what's there.
    pub fn add_node(&mut self, add: AddNode) -> Result<Added, Refusal> {
        self.whole(|draft| draft.add_node_in(add))
    }

    /// Whether something that makes sound, or a Notes box, can be put here, on a track or in a box. Not on the final mix: no
    /// clip can be there, so nothing would ever play it. Everything that puts one somewhere asks this. It's no rule of the
    /// song's own: one that has such a thing already still opens, and it can be set, connected and taken out.
    pub fn takes_sources(&self, holder: Id) -> Result<(), Refusal> {
        if self.records().track_of(holder) != Some(Id::MAIN) {
            return Ok(());
        }
        let wrong = "Master plays what the tracks send to it";
        let no = Refusal::new(wrong, "Add a new track instead").why(Why::NotAllowed);
        Err(Refusal {
            name: self.records().name(Id::MAIN).map(String::from),
            ..no.on(Id::MAIN)
        })
    }

    /// Where a node of this type goes, if it can be there.
    pub(super) fn spot(&self, is: &str, place: Place) -> Result<Spot, Refusal> {
        let records = self.records();
        let on = match place {
            Place::In(id) | Place::After(id) => id,
        };
        if records.get(on).is_none() {
            return refuse(
                format!("there's no {on}"),
                "Name one that's there",
                Why::NotThere,
                on,
            );
        }
        let info = known(records.nodes(), is, on)?;
        let (role, sends) = (role(info), info.only_sends_on);
        // A box takes notes too, but none is put round it.
        let plays_notes = info.plays_notes && !info.holds_nodes;
        let end_of = Some(on).filter(|on| on.kind() == Kind::Rack);
        let track = end_of.and_then(|rack| records.get(rack)?.owner());
        let (holder, after) = match place {
            // What's in a rack is on its track.
            _ if track.is_some() => (track.unwrap_or(on), None),
            Place::In(holder) => (holder, None),
            Place::After(node) => {
                let owner = records.get(node).and_then(Record::owner);
                match owner.filter(|_| node.kind() == Kind::Node) {
                    Some(owner) => (owner, Some(node)),
                    None => {
                        return refuse(
                            format!("{node} isn't a device"),
                            "Name a device",
                            Why::NotAllowed,
                            node,
                        );
                    }
                }
            }
        };
        let is_box = lookup::node(records, holder).is_some_and(|node| node.holds_nodes);
        if !(is_box || holder.kind() == Kind::Track || role == Role::Control && holder == Id::SONG)
        {
            let fix = "Put it on a track, or in a Notes box";
            return refuse(
                format!("no device can be in {holder}"),
                fix,
                Why::NotAllowed,
                holder,
            );
        }
        if place == Place::After(on) {
            if role == Role::Control {
                let wrong = "it gives no sound, so it can't come after another";
                return refuse(
                    wrong,
                    "Leave out what it comes after, and connect it to a setting",
                    Why::NotAllowed,
                    on,
                );
            }
            self.can_be_followed(on, holder)?;
        }
        if sends {
            let wrong = "a device that sends sound on is silent until it goes to another track";
            return refuse(
                wrong,
                "Send the track to another track instead",
                Why::NotAllowed,
                holder,
            );
        }
        if plays_notes && !is_box && role == Role::Control {
            let wrong =
                "it follows notes, so it has to be in the Notes box with the notes it follows";
            return refuse(wrong, "Put it in a Notes box", Why::NotAllowed, holder);
        }
        let needs_a_box = plays_notes && !is_box;
        if role == Role::Source || needs_a_box {
            self.takes_sources(holder)?;
        }
        Ok(Spot {
            role,
            holder,
            after,
            end_of,
            goes_in: place == Place::In(on),
            needs_a_box,
        })
    }

    /// Whether something can come right after this in the sound of what holds it.
    pub(super) fn can_be_followed(&self, after: Id, holder: Id) -> Result<(), Refusal> {
        let info = lookup::node(self.records(), after);
        let (wrong, fix) = if info.is_some_and(|node| !node.gives_sound) {
            (
                "that gives no sound, so nothing can come after it",
                "Name a device that sound goes through",
            )
        } else if info.is_some_and(|node| node.only_sends_on) {
            (
                "that sends the sound to another track, so nothing here comes after it",
                "Put it on the track it goes to",
            )
        } else if self.own(holder, Part::Out) == Some(after) {
            (
                "that's where the sound leaves the track, so nothing comes after it",
                "Put it after the track's level",
            )
        } else {
            return Ok(());
        };
        refuse(wrong, fix, Why::NotAllowed, after)
    }

    pub(super) fn add_node_in(&mut self, add: AddNode) -> Result<Added, Refusal> {
        let spot = self.spot(&add.is, add.place)?;
        self.put_there(spot, &add.box_name, |draft, holder| {
            let node = draft.new_id(Kind::Node);
            draft.make_node(node, holder, &add.is, &add.name)?;
            draft.set_all(node, add.set)?;
            Ok(node)
        })
    }

    /// Makes a node there with `make`, which is told what it's in, and joins it to what's there. With a box round it, if it needs
    /// one.
    pub(super) fn put_there(
        &mut self,
        spot: Spot,
        box_name: &str,
        make: impl FnOnce(&mut Self, Id) -> Result<Id, Refusal>,
    ) -> Result<Added, Refusal> {
        if !spot.needs_a_box {
            let node = make(self, spot.holder)?;
            self.join_at(node, spot)?;
            return Ok(Added { node, around: None });
        }
        let around = self.make_box(spot.holder, box_name)?;
        let role = Role::Source;
        self.join_at(around, Spot { role, ..spot })?;
        let node = make(self, around)?;
        self.join(node, spot.role, around, None)?;
        self.boxes.push((around, node));
        Ok(Added {
            node,
            around: Some(around),
        })
    }

    /// A box that holds nodes, with nothing in it and joined to nothing.
    pub(super) fn make_box(&mut self, holder: Id, name: &str) -> Result<Id, Refusal> {
        let mut boxes = self.records().nodes().all().iter();
        let Some(is) = boxes.find(|node| node.holds_nodes).map(|node| node.id) else {
            return refuse(
                "there's no Notes box for it to be in",
                "Choose another device",
                Why::NotThere,
                holder,
            );
        };
        let around = self.new_id(Kind::Node);
        self.make_node(around, holder, is, name)?;
        Ok(around)
    }

    pub(super) fn set_all(&mut self, node: Id, set: Vec<(String, Value)>) -> Result<(), Refusal> {
        let mut set = set.into_iter();
        set.try_for_each(|(setting, to)| self.step(Step::set(node, format!("set.{setting}"), to)))
    }

    /// Joins it to the sound at this place, and puts it in the rack there or takes it out of its own.
    fn join_at(&mut self, node: Id, spot: Spot) -> Result<(), Refusal> {
        match spot.end_of {
            Some(rack) => self.join_to_rack(node, spot, rack)?,
            None => self.join(node, spot.role, spot.holder, spot.after)?,
        }
        self.takes_its_rack(node, spot)
    }

    pub(super) fn join(
        &mut self,
        node: Id,
        role: Role,
        holder: Id,
        after: Option<Id>,
    ) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), holder);
        match (role, after) {
            (Role::Control, _) => Ok(()),
            (Role::Source, None) => {
                let to = flow.for_a_source();
                self.cable(node, to, holder)
            }
            (Role::Source, Some(after)) => {
                let to = flow.for_a_source_after(&[after]);
                self.cable(node, to, holder)
            }
            (Role::Effect, None) => {
                let end = flow.end(match self.goes_after_all(node, &flow) {
                    true => Part::Out,
                    false => Part::Mute,
                });
                let (input, end_input) = (flow.input(node), flow.input(end));
                let all: Vec<Id> = flow.coming_into(end).map(|(cable, _)| cable).collect();
                // Only some tests have tracks without a mute.
                debug_assert!(
                    input.is_some() && (end_input.is_some() || end.kind() == Kind::Track)
                );
                for cable in all {
                    self.turn(cable, node, input)?;
                }
                self.cable(node, end, holder)
            }
            (Role::Effect, Some(after)) => {
                let all: Vec<Id> = flow.next(after).map(|(cable, _)| cable).collect();
                for cable in all {
                    self.step(Step::set(cable, "from", node))?;
                }
                self.cable(after, node, holder)
            }
        }
    }

    /// Whether this is of the kind that a new song has last on its final mix, such as a limiter, and goes there. Then all that
    /// comes to the way out goes through it, by one cable or more. Without any there's nothing to come after.
    pub(super) fn goes_after_all(&self, node: Id, flow: &Flow) -> bool {
        let records = self.records();
        let is = records.get(node).and_then(|node| node.get("is")?.text());
        let is_it = is.is_some() && is == records.nodes().final_mix_is();
        let out = flow.end(Part::Out);
        flow.holder == Id::MAIN && is_it && flow.coming_into(out).next().is_some()
    }

    /// The same cable, into another node.
    fn turn(&mut self, cable: Id, to: Id, input: Option<&'static str>) -> Result<(), Refusal> {
        self.step(Step::set(cable, "to", to))?;
        match input {
            Some(input) => self.step(Step::set(cable, "into", input)),
            None => Ok(()),
        }
    }

    pub(super) fn cable(&mut self, from: Id, to: Id, holder: Id) -> Result<(), Refusal> {
        let id = self.new_id(Kind::Cable);
        self.cable_as(id, from, to, holder)
    }

    /// The same, with an id that was given out before.
    pub(super) fn cable_as(&mut self, id: Id, from: Id, to: Id, holder: Id) -> Result<(), Refusal> {
        let input = Flow::new(self.records(), holder).input(to);
        let ends = [("from", Value::Id(from)), ("to", to.into())];
        let into = input.map(|input| ("into", Value::from(input)));
        self.step(Step::make(id, ends.into_iter().chain(into)))
    }

    /// Takes a node out and joins the ends: whatever sound came into it goes on to where it went. A cable that's there already
    /// isn't made again. A rack that has nothing left in it goes too.
    pub fn take_out(&mut self, node: Id) -> Result<(), Refusal> {
        self.whole(|draft| {
            let rack = rules::rack_of(draft.records(), node);
            draft.join_the_ends(node)?;
            draft.step(Step::Remove(node))?;
            rack.map_or(Ok(()), |rack| draft.goes_if_empty(rack))
        })
    }

    /// Puts a node somewhere else: in the sound of what it's in, into a Notes box or out of one, or, if it's an effect or a Notes
    /// box, on another track. The ends are joined where it was. Its settings, its curves and its players stay, and so does what
    /// triggers and moves it. When it goes into a box or out of one, a cable that isn't allowed any more is taken away, and is in
    /// [`crate::Outcome::cleared`]. So is what can't come to another track: see `leave_what_stays_behind`. And so are the cables
    /// from the macros of a rack that it isn't in any more: [`Place`] says when it is. If that rack is off, it's switched off itself.
    ///
    /// It keeps its name and its levels. `move_node` in `stage` also looks after those, so windows and agents go through that.
    pub fn move_node(&mut self, node: Id, place: Place) -> Result<(), Refusal> {
        self.whole(|draft| {
            let records = draft.records();
            let record = records.get(node).filter(|_| node.kind() == Kind::Node);
            let Some(record) = record else {
                let wrong = format!("there's no device {node}");
                return refuse(wrong, "Name a device that's there", Why::NotThere, node);
            };
            let is_no = |wrong: &str, fix: &str| refuse(wrong, fix, Why::NotAllowed, node);
            if record.get("own").is_some() {
                let wrong =
                    "it's one of the devices every track has, and those stay where they are";
                return is_no(wrong, "Move the others round it");
            }
            if place == Place::After(node) {
                return Ok(());
            }
            let is = record.get("is").and_then(Value::text).unwrap_or_default();
            let info = known(records.nodes(), is, node)?;
            let (Place::In(on) | Place::After(on)) = place;
            if rules::rack_of(records, node) == Some(on) && role(info) != Role::Control {
                let gives = |id| lookup::node(records, id).is_some_and(|info| info.gives_sound);
                let mut all = records.naming_of(on, Kind::Node);
                let is_alone = !all.any(|id| id != node && gives(id));
                drop(all);
                if is_alone {
                    // It's all the sound of the rack, so in the sound it's there already.
                    return match place {
                        Place::In(_) => Ok(()),
                        Place::After(_) => draft.goes_out_in_place(node),
                    };
                }
            }
            let track = records.track_of(node);
            // What isn't there is refused below.
            let leaves = records.get(on).is_some() && track != records.track_of(on);
            if leaves {
                if track.is_none() {
                    let wrong = "it's in the song itself, and can't go on a track";
                    return is_no(wrong, "Connect it to what it should move");
                }
                match role(info) {
                    Role::Control => {
                        let wrong = "a control can't move to another track";
                        return is_no(wrong, "Copy it there, and take this one out");
                    }
                    Role::Source if !info.holds_nodes => {
                        let wrong = "only an effect or a whole Notes box can move to another track";
                        let fix =
                            "Move the Notes box it's in, or copy it there and take this one out";
                        return is_no(wrong, fix);
                    }
                    Role::Source | Role::Effect => {}
                }
            }
            let spot = draft.spot(is, place)?;
            let from = record.owner().unwrap_or(spot.holder);
            let crosses = from != spot.holder;
            if crosses {
                let into_a_box = spot.holder.kind() == Kind::Node;
                if into_a_box && info.holds_nodes {
                    let wrong = "it holds other devices, so it can't go in a Notes box";
                    return is_no(wrong, "Move what's in it instead");
                }
                if into_a_box && info.runs_once {
                    let wrong = "it runs once and not for each note, so it can't go in a Notes box";
                    return is_no(wrong, "Leave it on the track");
                }
                if spot.needs_a_box {
                    let wrong = "it plays the notes, so it stays in a Notes box";
                    return is_no(wrong, "Move the whole box, or move it to another Notes box");
                }
            } else if spot.role == Role::Control
                && rules::rack_of(records, node) == spot.end_of.filter(|_| spot.goes_in)
            {
                let wrong = "it gives no sound, so it has no place in the order of the sound";
                return is_no(wrong, "Connect it to what it should move");
            }
            let was_off = draft.is_off_with_its_rack(node);
            draft.join_the_ends(node)?;
            let flow = Flow::new(draft.records(), from);
            // What a Delay gives back to itself goes along with it.
            let comes = flow.coming_into(node);
            let comes = comes.filter(|(_, cable)| cable.get("from") != Some(&node.into()));
            let goes = flow.next(node).filter(|(_, to)| *to != node);
            let sound = comes.map(|(id, _)| id).chain(goes.map(|(id, _)| id));
            for cable in sound.collect::<Vec<_>>() {
                draft.step(Step::Remove(cable))?;
            }
            if let Some(track) = track.filter(|_| leaves) {
                let all = belonging(draft.records(), node);
                draft.leave_what_stays_behind(&all, track)?;
            }
            if crosses {
                draft.put_across(node, spot.holder)?;
            }
            draft.join_at(node, spot)?;
            if crosses {
                draft.leave_what_cannot_cross(node)?;
            }
            if was_off {
                draft.stays_off(node)?;
            }
            draft.leave_the_macros(node)
        })
    }

    /// Takes away what can't come along when `all` of a node or a rack leaves this track. That's its curves in clips there, and
    /// what triggers or moves it from there. Any other sound between it and what isn't in it goes as well: with it, one
    /// track's sound would be heard on another. What a macro or a third track does to it stays, and so does what it triggers.
    /// The sound it had its place in is joined up and gone already.
    pub(super) fn leave_what_stays_behind(
        &mut self,
        all: &BTreeSet<Id>,
        track: Id,
    ) -> Result<(), Refusal> {
        let records = self.records();
        let nodes = || all.iter().filter(|id| id.kind() == Kind::Node);
        let curves = nodes().flat_map(|id| records.naming_of(*id, Kind::Curve));
        let in_clips = curves.filter(|id| records.get(*id).and_then(Record::owner).is_some());
        let mut stays: BTreeSet<Id> = in_clips.collect();
        for id in nodes().flat_map(|id| records.naming_of(*id, Kind::Cable)) {
            let Some(cable) = records.get(id) else {
                continue;
            };
            let end = |field| cable.get(field).and_then(Value::id);
            let (Some(from), Some(to)) = (end("from"), end("to")) else {
                continue;
            };
            let comes = !all.contains(&from);
            if !comes && all.contains(&to) {
                continue;
            }
            let trigger = lookup::node(records, to).and_then(NodeInfo::trigger);
            let sets_off = trigger.is_some() && trigger == cable.get("into").and_then(Value::text);
            let is_sound = cable.get("amount").is_none() && !sets_off;
            if is_sound || comes && records.track_of(from) == Some(track) {
                stays.insert(id);
            }
        }
        stays.into_iter().try_for_each(|id| self.leave(id))
    }

    /// Only its record: it isn't joined there yet.
    fn put_across(&mut self, node: Id, holder: Id) -> Result<(), Refusal> {
        self.put_on(node, holder)?;
        // A rack stays with what it was on.
        self.leave_the_rack(node)?;
        // It may have given sound to something in there already. Joined as well, it'd be twice as loud.
        let flow = Flow::new(self.records(), holder);
        let goes = flow.next(node).filter(|(_, to)| *to != node);
        for cable in goes.map(|(id, _)| id).collect::<Vec<_>>() {
            self.step(Step::Remove(cable))?;
        }
        Ok(())
    }

    pub(super) fn put_on(&mut self, node: Id, holder: Id) -> Result<(), Refusal> {
        self.step(Step::set(node, "in", holder))?;
        // Where it lay is a place in what it was in.
        for at in ["x", "y"] {
            if self.records().value(node, at).is_some() {
                self.step(Step::clear(node, at))?;
            }
        }
        Ok(())
    }

    /// Takes away each cable of a node that has come into a box or out of one, if it isn't allowed any more: by itself, or because
    /// sound or a control would go round across the edge of the box.
    pub(super) fn leave_what_cannot_cross(&mut self, node: Id) -> Result<(), Refusal> {
        let can_follow = self.can_follow();
        let cables: Vec<Id> = self.records().naming_of(node, Kind::Cable).collect();
        for cable in cables {
            let goes_round = can_follow && rules::goes_round_an_edge(self.records(), cable);
            if goes_round || !self.fits(cable) {
                self.leave(cable)?;
            }
        }
        Ok(())
    }

    /// Whether a way round can be looked for. Boxes that are in each other would be followed for ever. The whole edit is refused
    /// then.
    pub(super) fn can_follow(&self) -> bool {
        let mut nodes = self.records().of(Kind::Node);
        nodes.all(|(id, _)| self.is_somewhere(id))
    }

    /// Whatever sound comes into it goes on to where it goes as well. A cable that's there already isn't made again.
    pub(super) fn join_the_ends(&mut self, node: Id) -> Result<(), Refusal> {
        let records = self.records();
        let holder = records.get(node).and_then(Record::owner);
        if let Some(holder) = holder.filter(|_| node.kind() == Kind::Node) {
            let flow = Flow::new(records, holder);
            let goes: Vec<Id> = flow.next(node).map(|(_, to)| to).collect();
            let comes = flow.coming_into(node);
            let comes: Vec<Start> = comes.map(|(_, cable)| start_of(cable)).collect();
            for start in &comes {
                for to in &goes {
                    self.cable_from(start, *to, holder)?;
                }
            }
        }
        Ok(())
    }

    /// A sound cable that starts as `start` says, unless there's one already.
    pub(super) fn cable_from(
        &mut self,
        start: &[(&'static str, Value)],
        to: Id,
        holder: Id,
    ) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), holder);
        let input = flow.input(to);
        let mut comes = flow.coming_into(to);
        if comes.any(|(_, cable)| start_of(cable) == start) {
            return Ok(());
        }
        drop(comes);
        let id = self.new_id(Kind::Cable);
        let into = input.map(|input| ("into", Value::from(input)));
        let ends = start.iter().cloned().chain([("to", to.into())]).chain(into);
        self.step(Step::make(id, ends.collect::<Vec<_>>()))
    }
}

/// What a cable comes from, and where it leaves that if it's a track.
pub(super) type Start = Vec<(&'static str, Value)>;

pub(super) fn start_of(cable: &Record) -> Start {
    let start = ["from", "tap"].into_iter();
    let start = start.filter_map(|end| Some((end, cable.get(end)?.clone())));
    start.collect()
}
