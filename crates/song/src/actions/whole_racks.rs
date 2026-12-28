//! Where a device goes in a rack's sound, and moving and copying a whole rack. "Racks" in plan/song-format.md has the rules.
use super::copy::belonging;
use super::joining::{Flow, Place, Role, Spot, Start, role, start_of};
use super::racks::in_rack;
use super::{SongDraft, refuse};
use crate::{Id, Kind, Part, Record, Records, Refusal, Step, Value, Why};
use std::collections::{BTreeMap, BTreeSet};

type Ids = BTreeSet<Id>;

/// A rack again, with all that's in it.
#[derive(Clone, Debug)]
pub struct CopyRack {
    pub rack: Id,
    /// On a track, or after a node or a rack. Right after the first one is after that rack.
    pub place: Place,
    /// What the copy is called. What's in it keeps its names.
    pub name: String,
}

impl SongDraft<'_> {
    /// Joins a node last in this rack, or right after all of it.
    pub(super) fn join_to_rack(&mut self, node: Id, spot: Spot, rack: Id) -> Result<(), Refusal> {
        let holder = spot.holder;
        let flow = Flow::new(self.records(), holder);
        match spot.role {
            Role::Control => Ok(()),
            Role::Source => {
                let to = match spot.goes_in {
                    true => for_a_source_in(&flow, rack),
                    false => for_a_source_after(&flow, rack),
                };
                self.cable(node, to, holder)
            }
            Role::Effect => match Gap::after_rack(&flow, rack) {
                Some(gap) => self.put_between(gap, &[node], &[node], holder),
                None => self.join(node, Role::Effect, holder, None),
            },
        }
    }

    /// Puts something in this gap: what came through it goes into `first`, and `last` goes where that went.
    fn put_between(
        &mut self,
        gap: Gap,
        first: &[Id],
        last: &[Id],
        holder: Id,
    ) -> Result<(), Refusal> {
        for cable in gap.cables {
            self.step(Step::Remove(cable))?;
        }
        for start in &gap.comes {
            for to in first {
                self.cable_from(start, *to, holder)?;
            }
        }
        for from in last {
            for to in &gap.goes {
                self.cable_from(&[("from", (*from).into())], *to, holder)?;
            }
        }
        Ok(())
    }

    /// Takes away the sound cables between these and the rest of the track, and joins the ends: what came in goes on to wherever
    /// it got to through them.
    fn cut_out(&mut self, inside: &Ids, track: Id) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), track);
        let goes = ways_out(&flow, inside);
        let mut comes = vec![];
        for id in inside {
            for (cable, record) in flow.coming_into(*id) {
                let from = record.get("from").and_then(Value::id);
                if from.is_some_and(|from| !inside.contains(&from)) {
                    comes.push((cable, start_of(record), through(&flow, inside, *id)));
                }
            }
        }
        for (_, start, gets_to) in &comes {
            for (_, _, to) in goes.iter().filter(|(_, last, _)| gets_to.contains(last)) {
                self.cable_from(start, *to, track)?;
            }
        }
        let cables = comes.iter().map(|(cable, ..)| *cable);
        let mut cables = cables.chain(goes.iter().map(|(cable, ..)| *cable));
        cables.try_for_each(|cable| self.step(Step::Remove(cable)))
    }

    /// The track this place is on, if a rack of this shape can go there.
    pub(super) fn place_for_a_rack(&self, place: Place, shape: &Shape) -> Result<Id, Refusal> {
        let records = self.records();
        let (Place::In(on) | Place::After(on)) = place;
        let Some(record) = records.get(on) else {
            let wrong = format!("there's no {on}");
            return refuse(wrong, "Name one that's there", Why::NotThere, on);
        };
        let track = match (place, on.kind()) {
            (Place::In(_), Kind::Track) => Some(on),
            (Place::In(_), Kind::Rack) => {
                let wrong = "no rack is in a rack";
                return refuse(wrong, "Put it after that one", Why::NotAllowed, on);
            }
            (Place::After(_), Kind::Node | Kind::Rack) => record.owner(),
            _ => None,
        };
        let Some(track) = track.filter(|track| track.kind() == Kind::Track) else {
            let wrong = "a rack is directly on a track";
            let fix = "Name a track, or something directly on one that it comes after";
            return refuse(wrong, fix, Why::NotAllowed, on);
        };
        if on.kind() == Kind::Node {
            if shape.role == Role::Control {
                let wrong = "nothing in it gives sound, so it can't come after a device";
                return refuse(wrong, "Name only the track", Why::NotAllowed, on);
            }
            self.can_be_followed(on, track)?;
        }
        if shape.role == Role::Source {
            self.takes_sources(track)?;
        }
        Ok(track)
    }

    /// Joins all of a rack to the sound at this place, as one node would be.
    pub(super) fn join_rack(
        &mut self,
        shape: &Shape,
        place: Place,
        track: Id,
    ) -> Result<(), Refusal> {
        let flow = Flow::new(self.records(), track);
        let (after, rack) = match place {
            Place::After(on) if on.kind() == Kind::Rack => (None, Some(on)),
            Place::After(on) => (Some(on), None),
            Place::In(_) => (None, None),
        };
        if let Some(after) = after {
            let other = flow.rack_of(after);
            let is_between = other.is_some() && {
                let mut goes = flow.next(after);
                goes.any(|(_, to)| flow.rack_of(to) == other)
            };
            if is_between {
                let wrong = "that's inside another rack, and no rack is in a rack";
                return refuse(wrong, "Put it after that rack", Why::NotAllowed, after);
            }
        }
        match shape.role {
            Role::Control => Ok(()),
            Role::Source => {
                let to = match (after, rack) {
                    (Some(node), _) => flow.for_a_source_after(&[node]),
                    (None, Some(rack)) => for_a_source_after(&flow, rack),
                    (None, None) => flow.for_a_source(),
                };
                let mut last = shape.last.iter();
                last.try_for_each(|from| self.cable(*from, to, track))
            }
            Role::Effect => {
                let gap = match (after, rack) {
                    (Some(node), _) => Some(Gap::after_node(&flow, node)),
                    (None, Some(rack)) => Gap::after_rack(&flow, rack),
                    (None, None) => None,
                };
                let gap = gap.unwrap_or_else(|| {
                    let mut last = shape.last.iter();
                    let part = match last.any(|id| self.goes_after_all(*id, &flow)) {
                        true => Part::Out,
                        false => Part::Mute,
                    };
                    Gap::before(&flow, flow.end(part))
                });
                self.put_between(gap, &shape.first, &shape.last, track)
            }
        }
    }

    /// Puts a rack with all that's in it somewhere else, on its own track or on another. The ends are joined where it was. What
    /// can't come to another track is what couldn't with one node, and is in [`crate::Outcome::cleared`].
    ///
    /// Names and levels stay as they are. `move_rack` in `stage` also looks after those.
    pub fn move_rack(&mut self, rack: Id, place: Place) -> Result<(), Refusal> {
        self.whole(|draft| {
            let inside: Ids = in_rack(draft.records(), rack)?.into_iter().collect();
            if let Place::After(on) = place
                && (on == rack || inside.contains(&on))
            {
                return Ok(());
            }
            let (from, shape) = shape_of(draft.records(), rack, &inside)?;
            let track = draft.place_for_a_rack(place, &shape)?;
            draft.cut_out(&inside, from)?;
            if track != from {
                let records = draft.records();
                let all = inside.iter().flat_map(|id| belonging(records, *id));
                let all: Ids = all.collect();
                draft.leave_what_stays_behind(&all, from)?;
                draft.step(Step::set(rack, "in", track))?;
                for node in &inside {
                    draft.put_on(*node, track)?;
                }
            }
            draft.join_rack(&shape, place, track)?;
            if track != from {
                for node in &inside {
                    draft.leave_what_cannot_cross(*node)?;
                }
            }
            Ok(())
        })
    }

    /// Copies a rack with all that's in it, and the cables between those. What copying a node leaves with the first stays there
    /// here too. None of the copy's macros is pinned.
    pub fn copy_rack(&mut self, copy: CopyRack) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let CopyRack { rack, place, name } = copy;
            let WholeRack { all, inside, shape } = WholeRack::of(draft.records(), rack)?;
            let track = draft.place_for_a_rack(place, &shape)?;
            let mut instead = vec![
                (rack, "in", Some(track.into())),
                (rack, "name", Some(name.as_str().into())),
            ];
            for node in &inside {
                instead.push((*node, "in", Some(track.into())));
                // Or they'd lie exactly on the first ones.
                instead.extend([(*node, "x", None), (*node, "y", None)]);
            }
            let new = draft.copies(&all, &instead)?;
            draft.join_rack(&shape.of_these(&new), place, track)?;
            draft.copied.push((rack, new[&rack]));
            Ok(new[&rack])
        })
    }
}

/// The track it's on, and how it's joined there.
fn shape_of(records: &Records, rack: Id, inside: &Ids) -> Result<(Id, Shape), Refusal> {
    let track = records.get(rack).and_then(Record::owner);
    let track = track.unwrap_or(Id::SONG);
    let shape = Shape::of(&Flow::new(records, track), rack, inside)?;
    Ok((track, shape))
}

/// A rack with everything that comes along, whether it's copied in its song or saved. Whatever isn't in here stays behind:
/// curves, players, and all cables between the rack and the rest.
pub(super) struct WholeRack {
    /// The rack, its nodes with all they hold, and the cables between those.
    pub all: Ids,
    /// The nodes that are directly on the track.
    pub inside: Ids,
    pub shape: Shape,
}

impl WholeRack {
    pub fn of(records: &Records, rack: Id) -> Result<WholeRack, Refusal> {
        let inside: Ids = in_rack(records, rack)?.into_iter().collect();
        let (_, shape) = shape_of(records, rack, &inside)?;
        let all = inside.iter().flat_map(|id| belonging(records, *id));
        let mut all: Ids = all.chain([rack]).collect();
        let nodes = all.iter().filter(|id| id.kind() == Kind::Node);
        let cables = nodes.flat_map(|id| records.cables_from(*id));
        let cables = cables.filter(|(_, cable)| {
            let to = cable.get("to").and_then(Value::id);
            to.is_some_and(|to| all.contains(&to))
        });
        let cables: Vec<Id> = cables.map(|(id, _)| id).collect();
        all.extend(cables);
        Ok(WholeRack { all, inside, shape })
    }
}

/// This one, and all in here that its sound gets to without leaving.
fn through(flow: &Flow, inside: &Ids, from: Id) -> Ids {
    let (mut all, mut next) = (Ids::from([from]), vec![from]);
    while let Some(at) = next.pop() {
        for (_, to) in flow.next(at) {
            if inside.contains(&to) && all.insert(to) {
                next.push(to);
            }
        }
    }
    all
}

fn is_a(flow: &Flow, id: Id, what: Role) -> bool {
    flow.info(id).is_some_and(|info| role(info) == what)
}

fn effects(flow: &Flow, inside: &Ids) -> Vec<Id> {
    let effects = inside.iter().copied();
    effects.filter(|id| is_a(flow, *id, Role::Effect)).collect()
}

/// The effects in here that no sound comes to from another in here. What comes round to a Delay is its own sound.
fn begins(flow: &Flow, inside: &Ids) -> Vec<Id> {
    let mut all = effects(flow, inside);
    all.retain(|id| {
        let is_late = flow.info(*id).is_some_and(|info| info.late_on_purpose);
        let after = through(flow, inside, *id);
        let mut comes = flow.coming_into(*id);
        comes.all(|(_, cable)| {
            let from = cable.get("from").and_then(Value::id);
            from.is_none_or(|from| !inside.contains(&from) || is_late && after.contains(&from))
        })
    });
    all
}

fn inside_of(flow: &Flow, rack: Id) -> Ids {
    let all = flow.nodes();
    all.filter(|id| flow.rack_of(*id) == Some(rack)).collect()
}

/// Each cable by which sound goes out of these, with what it comes from and goes to.
fn ways_out(flow: &Flow, inside: &Ids) -> Vec<(Id, Id, Id)> {
    let mut all = vec![];
    for from in inside {
        let out = flow.next(*from).filter(|(_, to)| !inside.contains(to));
        all.extend(out.map(|(cable, to)| (cable, *from, to)));
    }
    all
}

/// Which of the nodes that sound leaves from it still leaves from elsewhere, where they all go to the same place. One whose sound
/// also gets to another of them stays only if both went to the same places before. Otherwise it was never heard beside what comes
/// after it, and would now go straight past that, however far that turns it down.
fn ends_of(flow: &Flow, inside: &Ids, leaves: Ids) -> Vec<Id> {
    let goes = |from: Id| -> Ids {
        let its = flow.next(from).map(|(_, to)| to);
        its.filter(|to| !inside.contains(to)).collect()
    };
    let goes_past = |id: Id| {
        let after = through(flow, inside, id);
        let mut others = leaves.iter().filter(|other| **other != id);
        others.any(|other| {
            // Of two that go round through a Delay, only one goes.
            let is_round = through(flow, inside, *other).contains(&id);
            after.contains(other) && (!is_round || id < *other) && goes(id) != goes(*other)
        })
    };
    let ends = leaves.iter().copied().filter(|id| !goes_past(*id));
    ends.collect()
}

/// Where a source goes in a rack: beside those that are there, into the first node that all of them go through. Without any, into
/// the first effect there. So nothing outside comes between it and the rest.
fn for_a_source_in(flow: &Flow, rack: Id) -> Id {
    let end = flow.end(Part::Mute);
    let inside = inside_of(flow, rack);
    let is_heard = |id: &Id| flow.reaches(*id, end, None);
    let sources = inside.iter().copied();
    let sources = sources.filter(|id| is_a(flow, *id, Role::Source) && is_heard(id));
    let sources: Vec<Id> = sources.collect();
    if !sources.is_empty() {
        return flow.first_shared(&sources, false, end);
    }
    let mut first = begins(flow, &inside);
    first.retain(is_heard);
    match first.is_empty() {
        true => flow.for_a_source(),
        false => flow.first_shared(&first, true, end),
    }
}

/// Where a source goes that comes after all of a rack.
fn for_a_source_after(flow: &Flow, rack: Id) -> Id {
    let out = ways_out(flow, &inside_of(flow, rack));
    let heads: Ids = out.into_iter().map(|(_, from, _)| from).collect();
    match heads.is_empty() {
        true => flow.for_a_source(),
        false => flow.for_a_source_after(&Vec::from_iter(heads)),
    }
}

/// A place in the sound that something can be put in: these cables make way.
struct Gap {
    cables: Vec<Id>,
    comes: Vec<Start>,
    goes: Vec<Id>,
}

impl Gap {
    /// Before the end, so that everything goes through it.
    fn before(flow: &Flow, end: Id) -> Gap {
        let comes = flow.coming_into(end);
        let (cables, comes) = comes.map(|(id, cable)| (id, start_of(cable))).unzip();
        Gap {
            cables,
            comes,
            goes: vec![end],
        }
    }

    fn after_node(flow: &Flow, node: Id) -> Gap {
        let (cables, goes) = flow.next(node).unzip();
        Gap {
            cables,
            comes: vec![vec![("from", node.into())]],
            goes,
        }
    }

    /// After all of a rack, or nothing if no sound leaves it. If it leaves from several nodes to different places, all of it together
    /// would be louder there. Then it's after the last of them, on that one's sound alone.
    fn after_rack(flow: &Flow, rack: Id) -> Option<Gap> {
        let inside = inside_of(flow, rack);
        let mut out = ways_out(flow, &inside);
        let leaves: Ids = out.iter().map(|(_, from, _)| *from).collect();
        let goes_to = |from: Id| -> Ids {
            let its = out.iter().filter(|(_, of, _)| *of == from);
            its.map(|(.., to)| *to).collect()
        };
        let first = goes_to(*leaves.first()?);
        if !leaves.iter().all(|from| goes_to(*from) == first) {
            let is_last = |id: &&Id| {
                let after = through(flow, &inside, **id);
                let mut others = leaves.iter().filter(|other| other != id);
                others.all(|other| !after.contains(other))
            };
            let last = leaves.iter().rfind(is_last).or(leaves.last()).copied();
            out.retain(|(_, from, _)| Some(*from) == last);
        }
        let comes: Ids = out.iter().map(|(_, from, _)| *from).collect();
        let goes: Ids = out.iter().map(|(.., to)| *to).collect();
        let comes = comes.into_iter().map(|from| vec![("from", from.into())]);
        Some(Gap {
            cables: out.iter().map(|(cable, ..)| *cable).collect(),
            comes: comes.collect(),
            goes: goes.into_iter().collect(),
        })
    }
}

/// How a rack is joined to what's round it.
pub(super) struct Shape {
    /// With a source in it it's a source, and with only effects it's an effect.
    pub role: Role,
    /// Where sound comes in, if it's an effect.
    pub first: Vec<Id>,
    /// Where sound goes out.
    pub last: Vec<Id>,
}

impl Shape {
    /// The same for a copy.
    pub fn of_these(&self, new: &BTreeMap<Id, Id>) -> Shape {
        let copies = |ids: &[Id]| ids.iter().map(|id| new[id]).collect();
        Shape {
            role: self.role,
            first: copies(&self.first),
            last: copies(&self.last),
        }
    }

    /// With these nodes in it.
    pub fn role(mut roles: impl Iterator<Item = Role> + Clone) -> Role {
        let has_a_source = roles.clone().any(|role| role == Role::Source);
        match has_a_source {
            true => Role::Source,
            false if roles.any(|role| role == Role::Effect) => Role::Effect,
            false => Role::Control,
        }
    }

    fn of(flow: &Flow, rack: Id, inside: &Ids) -> Result<Shape, Refusal> {
        let infos = inside.iter().filter_map(|id| flow.info(*id));
        let role = Shape::role(infos.map(role));
        let out = ways_out(flow, inside).into_iter();
        let mut last: Ids = out.map(|(_, from, _)| from).collect();
        if last.is_empty() {
            let gives = inside.iter().filter(|id| !is_a(flow, **id, Role::Control));
            let ends = gives.filter(|id| flow.next(**id).all(|(_, to)| to == **id));
            last = ends.copied().collect();
        }
        let last = ends_of(flow, inside, last);
        let first = match role {
            Role::Effect => Shape::comes_in(flow, rack, inside)?,
            _ => vec![],
        };
        Ok(Shape { role, first, last })
    }

    /// Where sound comes in. Refused if that's at several places that aren't fed alike: somewhere else each would get all of the
    /// sound, and together they'd be louder.
    fn comes_in(flow: &Flow, rack: Id, inside: &Ids) -> Result<Vec<Id>, Refusal> {
        let fed = |id: &Id| -> Vec<Start> {
            let comes = flow.coming_into(*id);
            let comes = comes.filter(|(_, cable)| {
                let from = cable.get("from").and_then(Value::id);
                from.is_some_and(|from| !inside.contains(&from))
            });
            comes.map(|(_, cable)| start_of(cable)).collect()
        };
        let is_fed_alike = |all: &[Id]| {
            let all: Vec<Vec<Start>> = all.iter().map(fed).collect();
            let within = |a: &[Start], b: &[Start]| a.iter().all(|start| b.contains(start));
            all.first().is_some_and(|first| {
                let mut others = all.iter();
                !first.is_empty() && others.all(|one| within(first, one) && within(one, first))
            })
        };
        let mut first = effects(flow, inside);
        first.retain(|id| !fed(id).is_empty());
        if first.is_empty() {
            first = begins(flow, inside);
        }
        if first.len() > 1 && !is_fed_alike(&first) {
            // What another of them goes into gets the sound from that one.
            let all = first.clone();
            first.retain(|id| {
                let mut others = all.iter().filter(|other| *other != id);
                !others.any(|other| through(flow, inside, *other).contains(id))
            });
        }
        if first.len() == 1 || is_fed_alike(&first) {
            return Ok(first);
        }
        let wrong = "different sounds come into this rack at several places, and anywhere else they'd be added up and louder";
        let fix = "Ungroup it, and move or copy its devices one by one";
        refuse(wrong, fix, Why::NotAllowed, rack)
    }
}
