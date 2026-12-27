//! Copying a track or a node with everything in it. "Copying" in plan/song-format.md has the rules.
use super::joining::{Added, Flow, Place};
use super::{Deed, SongDraft, refuse};
use crate::{Id, Kind, Record, Records, Refusal, Step, Value, Why};
use std::collections::{BTreeMap, BTreeSet};

/// A track again, right after itself.
#[derive(Clone, Debug)]
pub struct CopyTrack {
    pub track: Id,
    /// What the copy is called. [`Records::free_name`] finds one.
    pub name: String,
    /// Without one it gets the first that no other track has.
    pub colour: Option<i64>,
}

/// A node again, with its settings and lists, and what's in it if it holds nodes. It's joined to what's there as a new one is.
#[derive(Clone, Debug)]
pub struct CopyNode {
    pub node: Id,
    pub place: Place,
    pub name: String,
    /// What the box is called that's put round a node that plays notes, if it isn't in one.
    pub box_name: String,
}

/// Everything that belongs to this, itself too, and what belongs to that.
pub(super) fn belonging(records: &Records, id: Id) -> BTreeSet<Id> {
    let (mut all, mut next) = (BTreeSet::from([id]), vec![id]);
    while let Some(id) = next.pop() {
        for of in records.naming(id) {
            if records.get(of).and_then(Record::owner) == Some(id) && all.insert(of) {
                next.push(of);
            }
        }
    }
    all
}

fn end(cable: &Record, field: &str) -> Option<Id> {
    cable.get(field).and_then(Value::id)
}

/// What a copy of a track takes along, and what it leaves with the first one.
struct WithTrack {
    all: BTreeSet<Id>,
    left_out: BTreeSet<Id>,
}

impl WithTrack {
    fn of(records: &Records, track: Id) -> WithTrack {
        let mut all = belonging(records, track);
        let mut left_out = BTreeSet::new();
        for id in all.clone() {
            left_out.extend(records.naming_of(id, Kind::Player));
            // In a clip they belong to that. In the arrangement they belong to nothing.
            for curve in records.naming_of(id, Kind::Curve) {
                all.extend(belonging(records, curve));
            }
        }
        for id in all.clone() {
            for cable in records.naming_of(id, Kind::Cable) {
                let Some(record) = records.get(cable) else {
                    continue;
                };
                let (Some(from), Some(to)) = (end(record, "from"), end(record, "to")) else {
                    continue;
                };
                let takes = match (all.contains(&from), all.contains(&to)) {
                    (true, true) => true,
                    // Its way out and its sends. What it moves or triggers elsewhere would only be moved twice.
                    (true, false) => to.kind() == Kind::Track,
                    // What triggers and moves its nodes, but not the sound that others send to it.
                    (false, _) => to != track && !is_sound(records, record, to),
                };
                if takes {
                    all.insert(cable);
                } else if all.contains(&from) {
                    left_out.insert(cable);
                }
            }
        }
        WithTrack { all, left_out }
    }
}

/// Whether this cable brings sound into this node, and doesn't only trigger or move it.
fn is_sound(records: &Records, cable: &Record, to: Id) -> bool {
    let holder = records.get(to).and_then(Record::owner);
    let input = holder.and_then(|holder| Flow::new(records, holder).input(to));
    input.is_some() && cable.get("into").and_then(Value::text) == input
}

impl SongDraft<'_> {
    /// Makes these again with new ids. What named one of them names its copy, and everything else stays as it is: by the table of
    /// kinds, so a new kind needs nothing here. Only a rack that isn't copied is left behind, because the copy can be anywhere. And no
    /// copy is pinned: two of the same knobs in a row help nobody. `instead` gives other values for some fields, or none to leave one out.
    ///
    /// The ids are in the order of the kinds, so that what decides about something is made before it.
    pub(super) fn copies(
        &mut self,
        all: &BTreeSet<Id>,
        instead: &[(Id, &'static str, Option<Value>)],
    ) -> Result<BTreeMap<Id, Id>, Refusal> {
        let new: BTreeMap<Id, Id> = all.iter().map(|id| (*id, self.new_id(id.kind()))).collect();
        for (old, id) in &new {
            let record = self.records().get(*old);
            let fields = record.into_iter().flat_map(Record::fields);
            let changed = |field: &str| {
                instead
                    .iter()
                    .find(|(of, name, _)| of == old && *name == field)
            };
            let rack = record.and_then(|record| record.get("rack")?.id());
            let leaves_it = rack.is_some_and(|rack| !new.contains_key(&rack));
            let mut made: Vec<(String, Value)> = vec![];
            for (field, value) in fields {
                if field.is("pinned") || leaves_it && field.is("rack") {
                    continue;
                }
                let field = field.to_string();
                if changed(&field).is_none() {
                    let copy = value.id().and_then(|id| new.get(&id));
                    made.push((
                        field,
                        copy.map_or_else(|| value.clone(), |copy| (*copy).into()),
                    ));
                }
            }
            let others = instead.iter().filter(|(of, ..)| of == old);
            made.extend(
                others.filter_map(|(_, name, value)| Some((name.to_string(), value.clone()?))),
            );
            self.step(Step::make(*id, made))?;
        }
        Ok(new)
    }

    /// Copies a track with everything in it, what moves and triggers it, and where it goes. Players stay with the first, and so does
    /// what its sound and its controls do elsewhere: [`crate::Outcome::left_out`]. It gets nothing that other tracks send to the first.
    pub fn copy_track(&mut self, copy: CopyTrack) -> Result<Id, Refusal> {
        self.larger(|draft| {
            let track = copy.track;
            if track.kind() != Kind::Track || draft.records().get(track).is_none() {
                return refuse(
                    format!("there's no track {track}"),
                    "Name a track that's there",
                    Why::NotThere,
                    track,
                );
            }
            if track == Id::MAIN {
                return refuse(
                    "there's only one final mix",
                    "Copy another track, or what's on this one",
                    Why::NotAllowed,
                    track,
                );
            }
            let colour = copy.colour.unwrap_or_else(|| draft.next_colour());
            // First, because it can give the tracks new places.
            let order = draft.order_after(Some(track))?;
            let with = WithTrack::of(draft.records(), track);
            let instead = [
                (track, "name", Some(copy.name.as_str().into())),
                (track, "colour", Some(colour.into())),
                (track, "order", Some(order.into())),
            ];
            let new = draft.copies(&with.all, &instead)?;
            draft.copied.push((track, new[&track]));
            draft.left_out.extend(with.left_out);
            Ok((new[&track], Deed::CopiedTrack(track, new[&track])))
        })
    }

    /// Copies a node to a place where a new one could go, also in a rack. What it was connected to outside, its curves and its players stay with the
    /// first. A copy of one in a rack that's off is off too.
    pub fn copy_node(&mut self, copy: CopyNode) -> Result<Added, Refusal> {
        self.whole(|draft| {
            let node = copy.node;
            let records = draft.records();
            let there = records.get(node).filter(|_| node.kind() == Kind::Node);
            let Some(record) = there else {
                return refuse(
                    format!("there's no device {node}"),
                    "Name a device that's there",
                    Why::NotThere,
                    node,
                );
            };
            if record.get("own").is_some() {
                return refuse(
                    "it's one of the devices every track has",
                    "Add a new one instead, or copy the track",
                    Why::NotAllowed,
                    node,
                );
            }
            let is = record.get("is").and_then(Value::text).unwrap_or_default();
            let spot = draft.spot(is, copy.place)?;
            let mut all = belonging(records, node);
            // Between what's in it, and from there to its way out.
            let inside = all.iter().filter(|id| id.kind() == Kind::Node);
            let cables = inside.flat_map(|id| records.cables_from(*id));
            let cables = cables.filter(|(_, cable)| {
                end(cable, "from") != Some(node)
                    && end(cable, "to").is_some_and(|to| all.contains(&to))
            });
            let cables: Vec<Id> = cables.map(|(id, _)| id).collect();
            all.extend(cables);
            let added = draft.put_there(spot, &copy.box_name, |draft, holder| {
                let instead = [
                    (node, "in", Some(holder.into())),
                    (node, "name", Some(copy.name.as_str().into())),
                    // Or it would lie exactly on the first one.
                    (node, "x", None),
                    (node, "y", None),
                    // Only what's in the song itself can move the tempo.
                    (node, "tempo", None),
                ];
                Ok(draft.copies(&all, &instead)?[&node])
            })?;
            if draft.is_off_with_its_rack(node) {
                draft.stays_off(added.node)?;
            }
            draft.copied.push((node, added.node));
            Ok(added)
        })
    }
}
