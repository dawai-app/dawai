//! Racks: a name round nodes that are next to each other on one track. "Racks" in plan/song-format.md has the rules. None of
//! this touches a cable or a setting, so nothing is heard differently.
use super::joining::{Flow, Role, Spot, role};
use super::{SongDraft, refuse};
use crate::{Id, Kind, NodeInfo, Record, Records, Refusal, Step, Value, Why, lookup, rules};
use std::collections::BTreeSet;

fn is_macro(records: &Records, id: Id) -> bool {
    lookup::node(records, id).is_some_and(|info| info.knob.is_some())
}

/// Itself, or the box it's in that's directly on this track.
fn on_the_track(records: &Records, track: Id, id: Id) -> Option<Id> {
    let up = std::iter::successors(Some(id), |id| records.get(*id)?.owner());
    // In a draft, boxes can be in each other, so it isn't followed for ever.
    let mut up = up.take(records.len() + 1);
    up.find(|id| records.get(*id).and_then(Record::owner) == Some(track))
}

/// What a control moves or triggers that isn't one of these, or in one.
fn moves_outside(records: &Records, track: Id, id: Id, inside: &BTreeSet<Id>) -> Option<Id> {
    let mut ends = records
        .cables_from(id)
        .filter_map(|(_, cable)| cable.get("to")?.id());
    ends.find(|to| on_the_track(records, track, *to).is_none_or(|on| !inside.contains(&on)))
}

/// What's in this rack.
pub(super) fn in_rack(records: &Records, rack: Id) -> Result<Vec<Id>, Refusal> {
    if rack.kind() != Kind::Rack || records.get(rack).is_none() {
        let wrong = format!("there's no rack {rack}");
        return refuse(wrong, "Name a rack that's there", Why::NotThere, rack);
    }
    Ok(records.naming_of(rack, Kind::Node).collect())
}

impl SongDraft<'_> {
    /// Makes a rack of these nodes, which are next to each other on one track. Controls there that move only what's in it
    /// come along.
    pub fn group(&mut self, nodes: &[Id], name: &str) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let track = draft.can_be_grouped(nodes)?;
            let mut inside: BTreeSet<Id> = nodes.iter().copied().collect();
            draft.are_neighbours(track, &inside)?;
            draft.take_controls_along(track, &mut inside);
            draft.macros_stay_inside(track, &inside)?;
            let rack = draft.new_id(Kind::Rack);
            let fields = [("in", Value::Id(track)), ("name", name.into())];
            draft.step(Step::make(rack, fields))?;
            for node in inside {
                draft.step(Step::set(node, "rack", rack))?;
            }
            Ok(rack)
        })
    }

    /// The track they're all on, if each can be in a new rack.
    fn can_be_grouped(&self, nodes: &[Id]) -> Result<Id, Refusal> {
        let records = self.records();
        let mut track = None;
        for id in nodes.iter().copied() {
            let no = |wrong: &str, fix: &str| refuse(wrong, fix, Why::NotAllowed, id);
            let there = records.get(id).filter(|_| id.kind() == Kind::Node);
            let Some(node) = there else {
                let wrong = format!("there's no device {id}");
                return refuse(wrong, "Name devices that are there", Why::NotThere, id);
            };
            if node.get("own").is_some() {
                let wrong = "it's one of the devices every track has, and those are in no rack";
                return no(wrong, "Leave it out");
            }
            if lookup::node(records, id).is_some_and(|info| info.only_sends_on) {
                let wrong = "a device that sends sound on can't be in a rack";
                return no(wrong, "Leave it out");
            }
            if node.get("rack").is_some() {
                let wrong = "it's in a rack already, and no rack is in a rack";
                return no(wrong, "Ungroup that one first, or leave it out");
            }
            let on = match node.owner() {
                Some(on) if on.kind() == Kind::Track => on,
                Some(on) if on.kind() == Kind::Node => {
                    let wrong = "it's inside a Notes box, and a rack takes the whole box";
                    return no(wrong, "Name the Notes box instead");
                }
                _ => return no("only what's on a track can be in a rack", "Leave it out"),
            };
            if *track.get_or_insert(on) != on {
                let wrong = "a rack is on one track, and this is on another than the first";
                return no(wrong, "Name devices of one track");
            }
        }
        let empty = || Refusal::new("a rack needs something in it", "Name at least one device");
        track.ok_or_else(empty)
    }

    /// Whether no sound goes out of these and comes back through another node.
    fn are_neighbours(&self, track: Id, inside: &BTreeSet<Id>) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), track);
        let mut others = flow.nodes().filter(|id| !inside.contains(id));
        let between = others.find(|other| {
            inside.iter().any(|from| flow.reaches(*from, *other, None))
                && inside.iter().any(|to| flow.reaches(*other, *to, None))
        });
        let Some(between) = between else {
            return Ok(());
        };
        let name = self.records().name(between).unwrap_or("Untitled");
        let wrong =
            format!("the sound goes out to {name} and comes back, so they aren't neighbours");
        let fix = "Take that along too, or group only those on one side of it";
        refuse(wrong, fix, Why::NotAllowed, between)
    }

    /// Adds each control on the track that moves something, and nothing but what's in here. One can move another.
    fn take_controls_along(&self, track: Id, inside: &mut BTreeSet<Id>) {
        let records = self.records();
        let flow = Flow::new(records, track);
        let is_control = |info: &NodeInfo| role(info) == Role::Control;
        let controls = flow.nodes().filter(|id| {
            let node = records.get(*id);
            node.is_some_and(|node| node.get("own").is_none() && node.get("rack").is_none())
                && flow.info(*id).is_some_and(is_control)
                && records.cables_from(*id).next().is_some()
        });
        let mut left: Vec<Id> = controls.filter(|id| !inside.contains(id)).collect();
        loop {
            let before = left.len();
            left.retain(|id| {
                let stays = moves_outside(records, track, *id, inside).is_some();
                if !stays {
                    inside.insert(*id);
                }
                stays
            });
            if left.len() == before {
                return;
            }
        }
    }

    fn macros_stay_inside(&self, track: Id, inside: &BTreeSet<Id>) -> Result<(), Refusal> {
        let records = self.records();
        for id in inside.iter().filter(|id| is_macro(records, **id)) {
            if let Some(outside) = moves_outside(records, track, *id, inside) {
                let name = |id| records.name(id).unwrap_or("Untitled");
                let wrong = format!(
                    "{} also moves {}, outside the rack",
                    name(*id),
                    name(outside)
                );
                let fix = "Leave this macro out, or take along what it moves";
                return refuse(wrong, fix, Why::NotAllowed, *id);
            }
        }
        Ok(())
    }

    fn in_rack(&self, rack: Id) -> Result<Vec<Id>, Refusal> {
        in_rack(self.records(), rack)
    }

    /// Takes only the rack away. What's in it stays on the track as it is, but for a macro that moves nothing. If the rack
    /// is off, each node is switched off by itself, so it sounds the same.
    pub fn ungroup(&mut self, rack: Id) -> Result<(), Refusal> {
        self.whole(|draft| {
            draft.in_rack(rack)?;
            // One that moved only such a macro moves nothing either then.
            loop {
                let records = draft.records();
                let mut inside = records.naming_of(rack, Kind::Node);
                let idle = inside
                    .find(|id| is_macro(records, *id) && records.cables_from(*id).next().is_none());
                drop(inside);
                let Some(idle) = idle else { break };
                draft.step(Step::Remove(idle))?;
            }
            let is_off = draft.is_rack_off(rack);
            for node in draft.in_rack(rack)? {
                draft.leave_the_rack(node)?;
                if is_off && draft.records().value(node, "on") != Some(false.into()) {
                    draft.step(Step::set(node, "on", false))?;
                }
            }
            draft.step(Step::Remove(rack))
        })
    }

    fn is_rack_off(&self, rack: Id) -> bool {
        self.records().value(rack, "on") == Some(false.into())
    }

    /// Switches a whole rack off, or on again. Each node keeps its own switch, which counts while the rack is on.
    pub fn switch_rack(&mut self, rack: Id, on: bool) -> Result<(), Refusal> {
        self.whole(|draft| {
            draft.in_rack(rack)?;
            // Also if it's so already: it may wait still, and then a person who does it hears it at once.
            draft.step(match on {
                true => Step::clear(rack, "on"),
                false => Step::set(rack, "on", false),
            })
        })
    }

    /// Takes a rack out with everything in it. The sound on either side is joined up, as for each of them by itself.
    pub fn take_out_rack(&mut self, rack: Id) -> Result<(), Refusal> {
        self.whole(|draft| {
            for node in draft.in_rack(rack)? {
                draft.take_out(node)?;
            }
            draft.goes_if_empty(rack)
        })
    }

    /// A new macro in this rack, that moves nothing yet.
    pub fn add_macro(&mut self, rack: Id, name: &str) -> Result<Id, Refusal> {
        self.in_rack(rack)?;
        let records = self.records();
        let track = records.get(rack).and_then(Record::owner);
        let mut types = records.nodes().all().iter();
        let is = types.find(|info| info.knob.is_some()).map(|info| info.id);
        let (Some(track), Some(is)) = (track, is) else {
            return refuse("there's no macro", "Use a control", Why::NotThere, rack);
        };
        let node = self.new_id(Kind::Node);
        let fields = [
            ("in", Value::Id(track)),
            ("is", is.into()),
            ("name", name.into()),
            ("on", true.into()),
            ("rack", rack.into()),
        ];
        self.step(Step::make(node, fields))?;
        Ok(node)
    }

    /// It's in no rack any more. That's all that changes.
    pub(crate) fn leave_the_rack(&mut self, node: Id) -> Result<(), Refusal> {
        for field in ["pinned", "rack"] {
            if self.records().value(node, field).is_some() {
                self.step(Step::clear(node, field))?;
            }
        }
        Ok(())
    }

    /// Whether it's off with the rack that it, or the box it's in, is in.
    pub(super) fn is_off_with_its_rack(&self, node: Id) -> bool {
        rules::rack_round(self.records(), node).is_some_and(|rack| self.is_rack_off(rack))
    }

    /// For a node that has come out of a rack that's off, or a copy of one: it's switched off by itself, or it would suddenly be
    /// heard. Not in another rack that's off.
    pub(super) fn stays_off(&mut self, node: Id) -> Result<(), Refusal> {
        let is_off = self.records().value(node, "on") == Some(false.into());
        match is_off || self.is_off_with_its_rack(node) {
            true => Ok(()),
            false => self.step(Step::set(node, "on", false)),
        }
    }

    /// Out of its rack, and where it is in the sound.
    pub(super) fn goes_out_in_place(&mut self, node: Id) -> Result<(), Refusal> {
        let was_off = self.is_off_with_its_rack(node);
        self.leave_the_rack(node)?;
        if was_off {
            self.stays_off(node)?;
        }
        self.leave_the_macros(node)
    }

    /// Once nothing is in this rack any more, it goes too.
    pub(super) fn goes_if_empty(&mut self, rack: Id) -> Result<(), Refusal> {
        let records = self.records();
        let is_empty = records.naming_of(rack, Kind::Node).next().is_none();
        match is_empty && records.get(rack).is_some() {
            true => self.step(Step::Remove(rack)),
            false => Ok(()),
        }
    }

    /// Once a node is joined at this place: it's in the rack there, and in no other. Between two of a rack's own is in that rack.
    pub(super) fn takes_its_rack(&mut self, node: Id, spot: Spot) -> Result<(), Refusal> {
        let records = self.records();
        let rack = match (spot.end_of, spot.after) {
            (Some(rack), _) => Some(rack).filter(|_| spot.goes_in),
            (None, Some(after)) => rules::rack_of(records, after).filter(|rack| {
                let flow = Flow::new(records, spot.holder);
                let mut goes = flow.next(node).filter(|(_, to)| *to != node);
                goes.any(|(_, to)| flow.rack_of(to) == Some(*rack))
            }),
            (None, None) => None,
        };
        if rack == rules::rack_of(records, node) {
            return Ok(());
        }
        self.leave_the_rack(node)?;
        rack.map_or(Ok(()), |rack| self.step(Step::set(node, "rack", rack)))
    }

    /// Takes away each cable by which a rack's macro moves this node, or something in it, if that isn't in the rack any more.
    pub(super) fn leave_the_macros(&mut self, node: Id) -> Result<(), Refusal> {
        for cable in rules::cables_into(self.records(), node) {
            if rules::leads_out(self.records(), cable).is_some() {
                self.leave(cable)?;
            }
        }
        Ok(())
    }

    /// Puts what has come to the track in this rack, but for what sends sound to another track.
    pub(super) fn put_what_came_in(
        &mut self,
        rack: Id,
        track: Id,
        stayed: &BTreeSet<Id>,
    ) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), track);
        let came = flow.nodes().filter(|id| {
            let sends = flow.info(*id).is_some_and(|info| info.only_sends_on);
            !stayed.contains(id) && !sends
        });
        let came: Vec<Id> = came.collect();
        let mut came = came.into_iter();
        came.try_for_each(|id| self.step(Step::set(id, "rack", rack)))
    }
}
