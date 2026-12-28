//! Saving a rack for other songs, and putting a saved one on a track. What comes along and how it's joined there are as for a
//! copy in its song: [`WholeRack`]. "A saved rack" in plan/song-format.md has the rules.
use super::copy::{belonging, copied};
use super::joining::{Flow, Place, Role, role};
use super::sound::{Copies, in_order, with_these_ids};
use super::whole_racks::{Shape, WholeRack};
use super::{SongDraft, refuse};
use crate::saving::SavedRack;
use crate::{Field, Id, Kind, Nodes, Record, Records, Refusal, Step, Value, Why, lookup};
use std::collections::{BTreeMap, BTreeSet};

/// Something outside a rack that was connected to it, and can't come along when the rack is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StayedBehind {
    pub is: StaysBehind,
    /// The thing outside, whichever way the cable went.
    pub id: Id,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StaysBehind {
    /// Its sound triggers or moves something in the rack, or goes straight into it from another track.
    Sidechain,
    /// One of the two is a control and moves the other.
    Control,
}

impl StaysBehind {
    /// As a message has it.
    pub fn word(self) -> &'static str {
        match self {
            StaysBehind::Sidechain => "sidechain",
            StaysBehind::Control => "control",
        }
    }
}

/// What a rack is to whoever puts it somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RackSort {
    /// Something in it makes sound by itself.
    Instrument,
    Effect,
    /// It only has controls, so it has no place in the sound.
    Control,
}

impl RackSort {
    /// As a message has it.
    pub fn word(self) -> &'static str {
        match self {
            RackSort::Instrument => "instrument",
            RackSort::Effect => "effect",
            RackSort::Control => "control",
        }
    }
}

/// The cable that says where sound comes in from the track, or goes out to it.
fn way(from: Id, to: Id) -> Record {
    let mut cable = Record::default();
    cable.put(Field::own("from"), Some(from.into()));
    cable.put(Field::own("to"), Some(to.into()));
    cable
}

impl SavedRack {
    /// Saves a rack that's in a song, and says what stayed behind: one for each thing outside. `by` is what the agent is called
    /// that saves it, if it's one. The rack comes along as [`copy_rack`](SongDraft::copy_rack) copies it, with its samples.
    ///
    /// A rack that's off is saved on, so nobody finds a silent one.
    pub fn of(
        records: &Records,
        rack: Id,
        by: Option<&str>,
    ) -> Result<(SavedRack, Vec<StayedBehind>), Refusal> {
        let whole = WholeRack::of(records, rack)?;
        let mut all = whole.all.clone();
        for id in &whole.all {
            let fields = records.get(*id).into_iter().flat_map(Record::fields);
            for sample in fields.filter_map(|(_, value)| sample_of(records, value.id()?)) {
                all.extend(belonging(records, sample));
            }
        }
        // They're in the order of the kinds, so this counts each kind from 1.
        let mut last = None;
        let mut next = |kind: Kind| {
            let number = match last {
                Some((of, number)) if of == kind => number + 1,
                _ => 1,
            };
            last = Some((kind, number));
            Id::new(kind, number)
        };
        let new: BTreeMap<Id, Id> = all.iter().map(|id| (*id, next(id.kind()))).collect();
        let on_the_track = whole.inside.iter().chain([&rack]);
        let track = Some(Value::Id(SavedRack::TRACK));
        let mut instead: Vec<_> = on_the_track.map(|id| (*id, "in", track.clone())).collect();
        for id in &all {
            let never = SavedRack::never(id.kind()).iter();
            instead.extend(never.map(|field| (*id, *field, None)));
        }
        let saved = new.iter();
        let saved = saved.map(|(old, id)| (*id, copied(records, *old, &new, &instead)));
        let mut saved: Vec<(Id, Record)> = saved.collect();
        // The cables are the last kind there is here, so these go on from their numbers.
        let shape = whole.shape.of_these(&new);
        let ways_in = shape.first.iter().map(|to| way(SavedRack::TRACK, *to));
        let ways_out = shape.last.iter().map(|from| way(*from, SavedRack::TRACK));
        saved.extend(ways_in.chain(ways_out).map(|way| (next(Kind::Cable), way)));
        let name = records.name(rack).unwrap_or_default();
        let saved = SavedRack::new(name, by, saved);
        Ok((saved, stayed_behind(records, &whole)))
    }
}

impl SavedRack {
    /// Whether it makes sound, and the names of the devices in it, in the order the sound goes. Then come the controls. Macros are only
    /// there if there's nothing else.
    pub fn about(&self, nodes: &Nodes) -> (RackSort, Vec<&str>) {
        let on_the_track = self.records().iter().filter_map(|(id, record)| {
            let info = nodes.get(record.get("is")?.text()?)?;
            let is_on_it = id.kind() == Kind::Node && record.owner() == Some(SavedRack::TRACK);
            is_on_it.then(|| (*id, (role(info), info.knob.is_some(), record)))
        });
        let on_the_track: BTreeMap<Id, _> = on_the_track.collect();
        let sort = match Shape::role(on_the_track.values().map(|(role, ..)| *role)) {
            Role::Source => RackSort::Instrument,
            Role::Effect => RackSort::Effect,
            Role::Control => RackSort::Control,
        };
        let cables = self.records().iter().filter_map(|(id, record)| {
            let end = |field| record.get(field).and_then(Value::id);
            let (from, to) = (end("from")?, end("to")?);
            (id.kind() == Kind::Cable && from != to).then_some((from, to))
        });
        let cables: Vec<(Id, Id)> = cables.collect();
        let mut left = on_the_track.clone();
        left.retain(|_, (role, ..)| *role != Role::Control);
        let mut order = vec![];
        // The first that nothing left goes into. Where it goes round there's none, and then simply the first.
        while let Some(first) = left.keys().next().copied() {
            let waits = |id: &Id| {
                let mut into = cables.iter().filter(|(_, to)| to == id);
                into.any(|(from, _)| left.contains_key(from))
            };
            let next = left.keys().find(|id| !waits(id));
            let next = next.copied().unwrap_or(first);
            left.remove(&next);
            order.push(next);
        }
        let controls = |knobs| {
            let its = on_the_track.iter();
            its.filter(move |(_, (role, knob, _))| *role == Role::Control && *knob == knobs)
                .map(|(id, _)| *id)
        };
        order.extend(controls(false));
        if order.is_empty() {
            order.extend(controls(true));
        }
        let name = |id: &Id| on_the_track[id].2.get("name").and_then(Value::text);
        (sort, order.iter().filter_map(name).collect())
    }
}

/// The sample that this is, or that it's a slice of.
fn sample_of(records: &Records, id: Id) -> Option<Id> {
    match id.kind() {
        Kind::Sample => Some(id),
        _ if records.is_slice(id) => records.get(id)?.owner(),
        _ => None,
    }
}

/// In the order of their ids, each once.
fn stayed_behind(records: &Records, rack: &WholeRack) -> Vec<StayedBehind> {
    let mut found = BTreeSet::new();
    for id in rack.all.iter().filter(|id| id.kind() == Kind::Node) {
        let cables = records.naming_of(*id, Kind::Cable);
        for cable in cables.filter(|cable| !rack.all.contains(cable)) {
            let end = |field| records.get(cable)?.get(field)?.id();
            let (Some(from), Some(to)) = (end("from"), end("to")) else {
                continue;
            };
            let is_control = lookup::node(records, from).is_some_and(|info| !info.gives_sound);
            let outside = if from == *id { to } else { from };
            if is_control {
                found.insert((outside, StaysBehind::Control));
            } else if outside == from && !is_the_tracks_own(records, rack, cable, from, to) {
                found.insert((outside, StaysBehind::Sidechain));
            }
        }
    }
    let told = |(id, is)| StayedBehind {
        is,
        id,
        name: records.name(id).unwrap_or("Untitled").into(),
    };
    found.into_iter().map(told).collect()
}

/// Whether this only brings the track's own sound to the rack. Anywhere else it gets the sound that's there.
fn is_the_tracks_own(records: &Records, rack: &WholeRack, cable: Id, from: Id, to: Id) -> bool {
    let holder = |id| records.get(id).and_then(Record::owner);
    let input = holder(to).and_then(|track| Flow::new(records, track).input(to));
    let into = records.value(cable, "into");
    let is_sound = input.is_some() && into.as_ref().and_then(Value::text) == input;
    rack.inside.contains(&to) && holder(from) == holder(to) && is_sound
}

/// How a rack in a file is joined, by its cables from and to the track.
fn shape_of(nodes: &Nodes, records: &[(Id, Record)]) -> Result<Shape, Refusal> {
    let mut inside = BTreeMap::new();
    for (id, record) in records {
        let is = record.get("is").and_then(Value::text);
        if let Some(info) = is.and_then(|is| nodes.get(is))
            && record.owner() == Some(SavedRack::TRACK)
        {
            inside.insert(*id, role(info));
        }
    }
    let mut shape = Shape {
        role: Shape::role(inside.values().copied()),
        first: vec![],
        last: vec![],
    };
    for (id, record) in records {
        let end = |field| record.get(field).and_then(Value::id);
        let (Some(from), Some(to)) = (end("from"), end("to")) else {
            continue;
        };
        let no = |wrong: &str, fix: &str| refuse(wrong, fix, Why::NotAllowed, *id);
        if from == SavedRack::TRACK {
            if shape.role == Role::Source {
                let wrong = "a rack with an instrument in it takes no sound from the track";
                return no(wrong, "Leave this out");
            }
            if inside.get(&to) != Some(&Role::Effect) {
                let wrong = "sound can only come in at an effect that's directly in the rack";
                return no(wrong, "Name one of those");
            }
            shape.first.push(to);
        } else if to == SavedRack::TRACK {
            if !matches!(inside.get(&from), Some(Role::Source | Role::Effect)) {
                let wrong = "only what gives sound directly in the rack can send it out";
                return no(wrong, "Name one of those");
            }
            shape.last.push(from);
        }
    }
    Ok(shape)
}

/// What makes a sample another one. Its name and where it came from don't: somebody may have renamed it.
const OF_A_SAMPLE: [&str; 5] = ["file", "root", "beats", "loop_from", "loop_to"];

/// If the song has this sample of a file already, with the same slices: what each of them is there.
fn there_already(song: &Records, records: &[(Id, Record)], sample: &(Id, Record)) -> Vec<(Id, Id)> {
    let (sample, record) = sample;
    let at = |slice: &Record| slice.get("set.at").cloned();
    let slices = records.iter();
    let slices = slices.filter(|(_, slice)| slice.owner() == Some(*sample));
    let slices: Vec<_> = slices.map(|(id, slice)| (*id, at(slice))).collect();
    let same = |(there, other): (Id, &Record)| {
        let mut fields = OF_A_SAMPLE.iter();
        if fields.any(|field| record.get(field) != other.get(field)) {
            return None;
        }
        let its = song.naming_of(there, Kind::Entry);
        let its = its.filter(|id| song.is_slice(*id));
        let its: Vec<_> = its.filter_map(|id| Some((id, at(song.get(id)?)))).collect();
        let mut same = vec![(*sample, there)];
        for (id, place) in &slices {
            same.push((*id, its.iter().find(|(_, at)| at == place)?.0));
        }
        (its.len() == slices.len()).then_some(same)
    };
    song.of(Kind::Sample).find_map(same).unwrap_or_default()
}

impl SongDraft<'_> {
    /// Puts a saved rack in the song, called `name`. It goes where a copy of a rack in this song would, and what's in it keeps
    /// its names. A sample that's in the song already isn't added again.
    pub fn put_rack(&mut self, rack: &SavedRack, place: Place, name: &str) -> Result<Id, Refusal> {
        self.put_rack_as(rack.records(), place, name, &mut BTreeMap::new())
    }

    /// `ids` starts empty, and says what became what, as in [`put_records`](Self::put_records).
    pub(crate) fn put_rack_as(
        &mut self,
        records: &[(Id, Record)],
        place: Place,
        name: &str,
        ids: &mut Copies,
    ) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let in_order = in_order(records, "rack")?;
            let shape = shape_of(draft.records().nodes(), records)?;
            let track = draft.place_for_a_rack(place, &shape)?;
            for sample in records.iter().filter(|(id, _)| id.kind() == Kind::Sample) {
                ids.extend(there_already(draft.records(), records, sample));
            }
            // All at once in the order of the kinds, as for a copy. A node's own luck comes from its id.
            let new: BTreeSet<Id> = records.iter().map(|(id, _)| *id).collect();
            let new: BTreeSet<Id> = new.into_iter().filter(|id| !ids.contains_key(id)).collect();
            for id in &new {
                ids.insert(*id, draft.new_id(id.kind()));
            }
            let mut rack = track;
            for (id, record) in in_order.into_iter().filter(|(id, _)| new.contains(id)) {
                let is_a_way = |end| record.get(end) == Some(&SavedRack::TRACK.into());
                if is_a_way("from") || is_a_way("to") {
                    continue;
                }
                let mut fields = with_these_ids(record, track, ids);
                if id.kind() == Kind::Rack {
                    rack = ids[id];
                    fields.push(("name".into(), name.into()));
                }
                draft.step(Step::make(ids[id], fields))?;
            }
            draft.join_rack(&shape.of_these(ids), place, track)?;
            Ok(rack)
        })
    }
}
