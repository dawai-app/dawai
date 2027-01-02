//! What a change did, sorted into the things worth telling.
use super::names::Side::{self, After, Before};
use super::names::Sides;
use crate::kinds::SAMPLE_LISTS;
use crate::value::Field;
use crate::{Fact, Id, Kind, Records, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Did {
    Added,
    Changed,
    Deleted,
    Moved,
}

/// One thing that's told, however many facts it took.
#[derive(Clone, Copy, Debug)]
pub(super) enum Item {
    Made(Id),
    Gone(Id),
    /// One field or setting.
    Field(Id, Field),
    /// It's somewhere else: another time, row, track or place in the patch.
    Moved(Id),
    /// A cable that comes from or goes into something else.
    Rewired(Id),
    /// A node that's now another one.
    Swapped(Id),
    /// Small things that are only counted, by what they're in.
    Small(Small),
}

impl Item {
    pub fn is_a_cable(&self) -> bool {
        match self {
            Item::Made(id) | Item::Gone(id) | Item::Field(id, _) => id.kind() == Kind::Cable,
            Item::Moved(id) | Item::Rewired(id) | Item::Swapped(id) => id.kind() == Kind::Cable,
            Item::Small(_) => false,
        }
    }
}

/// Notes in a clip, points in a curve, or entries in a list. A curve is told with its points.
#[derive(Clone, Copy, Debug)]
pub(super) struct Small {
    pub of: Id,
    pub list: Option<&'static str>,
    pub kind: Kind,
    pub added: usize,
    pub changed: usize,
    pub deleted: usize,
    /// The last one that was changed.
    pub one: Option<Id>,
    /// The first and last tick that a point was touched at.
    pub times: Option<(i64, i64)>,
}

/// What small things are counted by.
type Key = (Id, Option<&'static str>);

pub(super) struct Items<'a> {
    pub sides: Sides<'a>,
    pub all: Vec<Item>,
    is_undo: bool,
    small: HashMap<Key, usize>,
    /// Made or deleted along with something else, so they're only counted.
    along: Vec<Id>,
    /// A node that only sends sound on, and the thing it sent to that was made or deleted with it.
    senders: HashMap<Id, Id>,
}

impl<'a> Items<'a> {
    pub fn new(records: &'a Records, facts: &'a [Fact], is_undo: bool) -> Items<'a> {
        Items::between(Sides::new(records, facts), facts, is_undo)
    }

    pub fn between(sides: Sides<'a>, facts: &'a [Fact], is_undo: bool) -> Items<'a> {
        let mut items = Items {
            sides,
            all: vec![],
            is_undo,
            small: HashMap::new(),
            along: vec![],
            senders: HashMap::new(),
        };
        let mut ids: Vec<Id> = facts.iter().map(Fact::id).collect();
        if ids.len() > 1 {
            let mut seen = HashSet::new();
            ids.retain(|id| seen.insert(*id));
        }
        for cable in ids.iter().filter(|id| id.kind() == Kind::Cable) {
            items.look_for_sender(*cable);
        }
        for id in ids {
            items.add(id);
        }
        items.hide_what_joined();
        if items.all.is_empty() {
            // Two sends into each other went together, so each went along with the other.
            let first = items.along.iter().min().copied();
            items.along.retain(|id| Some(*id) != first);
            items.all.extend(first.map(|id| items.whole(id)));
        }
        if items.all.is_empty() && !is_undo {
            // Someone set it to what it was already, over a change that still waits: that's all there is to tell.
            let same = facts.iter().filter_map(|fact| match fact {
                Fact::Set {
                    id,
                    field,
                    was,
                    now,
                } if was == now => Some(Item::Field(*id, *field)),
                _ => None,
            });
            items.all.extend(same);
        }
        items
    }

    fn add(&mut self, id: Id) {
        let there = [Before, After].map(|side| self.sides.get(side, id).is_some());
        match (id.kind(), there) {
            (_, [false, false]) => {} // made and deleted again
            (Kind::Curve, _) => self.add_curve(id),
            (Kind::Note | Kind::Point | Kind::Entry, _) => self.count(id),
            (_, [true, true]) => self.compare(id),
            _ if self.came_with(id).is_some() => self.along.push(id),
            _ => self.all.push(self.whole(id)),
        }
    }

    fn whole(&self, id: Id) -> Item {
        match self.sides.there(id) {
            After => Item::Made(id),
            Before => Item::Gone(id),
        }
    }

    /// The side something is on, if it was made or deleted.
    fn only_on(&self, id: Id) -> Option<Side> {
        match [Before, After].map(|side| self.sides.get(side, id).is_some()) {
            [false, true] => Some(After),
            [true, false] => Some(Before),
            _ => None,
        }
    }

    fn look_for_sender(&mut self, cable: Id) {
        let Some(side) = self.only_on(cable) else {
            return;
        };
        let end = |field| self.sides.named(side, cable, field);
        if let (Some(from), Some(to)) = (end("from"), end("to"))
            && from != to
            && self.sides.node(side, from).is_some_and(|n| n.only_sends_on)
            && [from, to].iter().all(|id| self.only_on(*id) == Some(side))
        {
            self.senders.insert(from, to);
        }
    }

    /// What this was made or deleted along with: what it's in, or else what it names.
    fn came_with(&self, id: Id) -> Option<Id> {
        let side = self.only_on(id)?;
        let record = self.sides.get(side, id)?;
        let too = |other: &Id| *other != id && self.only_on(*other) == Some(side);
        let named = record.fields().filter(|(field, _)| !field.setting);
        let mut named = named.filter_map(|(_, value)| value.id());
        let owner = record.owner().filter(too);
        owner
            .or_else(|| named.find(too))
            .or_else(|| self.senders.get(&id).copied())
    }

    pub fn came_along_with(&self, id: Id) -> impl Iterator<Item = Id> {
        let whole = |item: &&Item| matches!(item, Item::Made(_) | Item::Gone(_));
        let alone = self.all.iter().filter(whole).take(2).count() == 1;
        let along = self.along.iter().copied();
        along.filter(move |one| alone || self.first_of(*one) == id)
    }

    /// What it all came with in the end. Two sends into each other would go round for ever.
    fn first_of(&self, id: Id) -> Id {
        let (mut at, mut left) = (id, 100);
        while let Some(with) = self.came_with(at).filter(|_| left > 0) {
            (at, left) = (with, left - 1);
        }
        at
    }

    /// Putting a node between two others takes away the cable that joined them, and taking it out
    /// puts one back. That's part of adding or deleting the node.
    fn hide_what_joined(&mut self) {
        let cable = |id: Id| {
            let side = self.only_on(id).filter(|_| id.kind() == Kind::Cable)?;
            let end = |field| self.sides.named(side, id, field);
            let into = self.sides.get(side, id)?.get("into");
            Some((side, end("from")?, end("to")?, into))
        };
        let mut ways: HashMap<Id, Vec<_>> = HashMap::new();
        for (side, from, to, into) in self.along.iter().filter_map(|id| cable(*id)) {
            ways.entry(from).or_default().push((side, to, into));
        }
        // Whether there's now a way through new nodes where the cable was, or there was one through
        // deleted nodes where it is.
        let replaced = |id: Id| {
            let Some((side, from, end, input)) = cable(id) else {
                return false;
            };
            let (mut nodes, mut next) = (vec![from], 0);
            while let Some(at) = nodes.get(next).copied() {
                next += 1;
                for (other, to, into) in ways.get(&at).into_iter().flatten() {
                    if *other == side {
                        continue;
                    }
                    if *to == end && *into == input {
                        return true;
                    }
                    let new = to.kind() == Kind::Node && self.only_on(*to) == Some(*other);
                    if new && !nodes.contains(to) {
                        nodes.push(*to);
                    }
                }
            }
            false
        };
        let told = self.all.iter().filter(|item| !replaced(item.id()));
        self.all = told.copied().collect();
    }

    fn add_curve(&mut self, curve: Id) {
        if self.came_with(curve).is_some() {
            self.along.push(curve);
        } else if self.only_on(curve).is_some() || !self.changed_fields(curve).is_empty() {
            self.small((curve, None), Kind::Point);
        }
    }

    /// Adds something small to what's told about the thing it's in.
    fn count(&mut self, id: Id) {
        let [was, is] = [Before, After].map(|side| self.key(side, id));
        if was == is && self.changed_fields(id).is_empty() {
            return;
        }
        // One that went from one clip to another is one less there and one more here.
        for (key, side) in [(was, Before), (is, After)] {
            let Some(key) = key else { continue };
            // A curve of its own is told with its points. Anything else that's new or gone only
            // says how many it has.
            let whole = self.only_on(key.0) == Some(side);
            if whole && (id.kind() != Kind::Point || self.came_with(key.0).is_some()) {
                if self.only_on(id).is_some() {
                    self.along.push(id);
                }
                continue;
            }
            let at = self.sides.time(side, id, "at").map(|at| at.0);
            let small = self.small(key, id.kind());
            match side {
                Before if was != is => small.deleted += 1,
                After if was != is => small.added += 1,
                Before => {}
                After => {
                    small.changed += 1;
                    small.one = Some(id);
                }
            }
            if let Some(at) = at {
                let (first, last) = small.times.unwrap_or((at, at));
                small.times = Some((first.min(at), last.max(at)));
            }
        }
    }

    fn key(&self, side: Side, id: Id) -> Option<Key> {
        let record = self.sides.get(side, id)?;
        let owner = record.owner()?;
        let name = record.get("list").and_then(Value::text);
        let list = name.and_then(|name| {
            let lists = match self.sides.node(side, owner) {
                Some(node) => &node.lists,
                None => &*SAMPLE_LISTS,
            };
            lists.iter().map(|list| list.id).find(|id| *id == name)
        });
        Some((owner, list))
    }

    fn small(&mut self, key: Key, kind: Kind) -> &mut Small {
        let n = *self.small.entry(key).or_insert_with(|| {
            self.all.push(Item::Small(Small {
                of: key.0,
                list: key.1,
                kind,
                added: 0,
                changed: 0,
                deleted: 0,
                one: None,
                times: None,
            }));
            self.all.len() - 1
        });
        match &mut self.all[n] {
            Item::Small(small) => small,
            other => unreachable!("{other:?} isn't counted"),
        }
    }

    pub fn changed_fields(&self, id: Id) -> Vec<Field> {
        let [was, is] = [Before, After].map(|side| self.sides.get(side, id));
        let (Some(was), Some(is)) = (was, is) else {
            return vec![];
        };
        let gone = was.fields().filter(|(f, _)| is.at(*f).is_none());
        let changed = is.fields().filter(|(f, v)| was.at(*f) != Some(*v));
        gone.chain(changed).map(|(field, _)| field).collect()
    }

    /// Something that was there before and still is.
    fn compare(&mut self, id: Id) {
        let mut fields = self.changed_fields(id);
        if self.moved_with_its_rack(id) {
            fields.retain(|field| !["in", "x", "y"].iter().any(|name| field.is(name)));
        }
        if id.kind() == Kind::Node && fields.iter().any(|field| field.is("rack")) {
            // It leaves its rack when it goes elsewhere, and is pinned nowhere then.
            let moves = fields.iter().any(|field| field.is("in"));
            let hidden = moves || self.told_with_its_rack(id);
            let switched = self.told_with_a_rack_that_is_off(id);
            fields.retain(|field| {
                let is_told = hidden && field.is("rack") || switched && field.is("on");
                !(field.is("pinned") || is_told)
            });
        }
        let mut told_by = |item: Item, by: &[&str], also: &[&str]| {
            let is = |field: &Field, names: &[&str]| names.iter().any(|name| field.is(name));
            if fields.iter().any(|field| is(field, by)) {
                fields.retain(|field| !is(field, by) && !is(field, also));
                self.all.push(item);
            }
        };
        match id.kind() {
            Kind::Clip => {
                // From the timeline to the grid, or back, everything about its place changes.
                let timed = |side| self.sides.time(side, id, "at").is_some();
                let also: &[&str] = match timed(Before) == timed(After) {
                    true => &[],
                    false => &["for", "top", "bottom"],
                };
                told_by(Item::Moved(id), &["in", "at", "row"], also);
            }
            Kind::Node => told_by(Item::Moved(id), &["in", "x", "y"], &[]),
            Kind::Cable => {
                let ends = ["from", "to", "into"];
                // Where it leaves a track goes with which track it is.
                let from = |side| self.sides.named(side, id, "from");
                let also: &[&str] = match from(Before) == from(After) {
                    true => &["amount"],
                    false => &["amount", "tap"],
                };
                told_by(Item::Rewired(id), &ends, also);
            }
            Kind::Rack => told_by(Item::Moved(id), &["in"], &[]),
            Kind::Section | Kind::Tempo | Kind::Signature => {
                told_by(Item::Moved(id), &["at"], &[]);
            }
            _ => {}
        }
        if fields.iter().any(|f| f.is("is")) {
            // Its settings and its name are another node's now.
            fields.retain(|f| f.is("on"));
            self.all.push(Item::Swapped(id));
        }
        // A signature is told as one thing.
        if fields.iter().any(|f| f.is("top")) {
            fields.retain(|f| !f.is("bottom"));
        }
        let fields = fields.into_iter().map(|field| Item::Field(id, field));
        self.all.extend(fields);
    }

    pub fn did(&self, small: &Small) -> Did {
        let whole = self.only_on(small.of);
        match (whole, small.added, small.changed, small.deleted) {
            (Some(After), ..) => Did::Added,
            (Some(Before), ..) => Did::Deleted,
            _ if small.kind != Kind::Note => Did::Changed,
            (_, _, 0, 0) => Did::Added,
            (_, 0, 0, _) => Did::Deleted,
            _ => Did::Changed,
        }
    }

    /// What a new clip was copied from, as far as can be told.
    pub fn copied_from(&self, side: Side, clip: Id) -> Option<Id> {
        let new = side == After && !self.is_undo;
        new.then(|| self.sides.copied_from(clip)).flatten()
    }

    /// If only the rack came or went and not what's in it: how many devices it was put round. Its knobs aren't devices.
    pub fn only_the_rack(&self, side: Side, rack: Id) -> Option<usize> {
        let other = if side == After { Before } else { After };
        let nodes = self.sides.touched().filter(|id| id.kind() == Kind::Node);
        let inside = nodes.filter(|id| self.sides.named(side, *id, "rack") == Some(rack));
        let (stay, go): (Vec<Id>, Vec<Id>) =
            inside.partition(|id| self.sides.get(other, *id).is_some());
        // One that has just been made is empty, and one that's ungrouped can be too.
        let is_a_knob = |id: &&Id| {
            self.sides
                .node(side, **id)
                .is_some_and(|n| n.knob.is_some())
        };
        let devices = stay.iter().filter(|id| !is_a_knob(id)).count();
        (!stay.is_empty() || go.is_empty() && side == Before).then_some(devices)
    }

    /// The samples that new lines of lists on something name, or in what it holds.
    pub fn samples_in(&self, holder: Id) -> Vec<Id> {
        let is_within = |id: Id| {
            let mut owner = self.sides.owner(After, id);
            while let Some(at) = owner.filter(|at| *at != holder && *at != Id::SONG) {
                owner = self.sides.owner(After, at);
            }
            owner == Some(holder)
        };
        let lines = self.along.iter().copied();
        let lines = lines.filter(|id| id.kind() == Kind::Entry && is_within(*id));
        let records = lines.filter_map(|line| self.sides.get(After, line));
        let named = records.flat_map(|line| line.fields().filter_map(|(_, value)| value.id()));
        named.filter(|id| id.kind() == Kind::Sample).collect()
    }

    /// Whether this node came into a rack that's new, or out of one that's gone. That's told with the rack.
    fn told_with_its_rack(&self, node: Id) -> bool {
        [Before, After].into_iter().any(|side| {
            let rack = self.sides.named(side, node, "rack");
            rack.is_some_and(|rack| {
                self.sides.touches(rack)
                    && [Before, After].map(|side| self.sides.get(side, rack).is_some()) != [true; 2]
            })
        })
    }

    /// Whether this node is in a rack that went to another track with all that's in it.
    fn moved_with_its_rack(&self, node: Id) -> bool {
        if node.kind() != Kind::Node {
            return false;
        }
        let [was, is] = [Before, After].map(|side| self.sides.named(side, node, "rack"));
        is.is_some_and(|rack| {
            let [old, new] = [Before, After].map(|side| self.sides.owner(side, rack));
            was == is && self.sides.touches(rack) && old != new
        })
    }

    /// The same for a rack that's off: what was in it is switched off by itself when it's ungrouped.
    fn told_with_a_rack_that_is_off(&self, node: Id) -> bool {
        [(Before, After), (After, Before)]
            .into_iter()
            .any(|(side, other)| {
                let rack = self.sides.named(side, node, "rack");
                rack.is_some_and(|rack| {
                    let was = self.sides.get(side, rack);
                    let is_off = was.is_some_and(|rack| rack.get("on").is_some());
                    is_off && self.sides.get(other, rack).is_none()
                })
            })
    }

    /// How many there are now.
    pub fn how_many(&self, small: &Small) -> usize {
        let all = self.sides.now().naming_of(small.of, small.kind);
        let list_of = |id| self.sides.get(After, id)?.get("list")?.text();
        match small.list {
            Some(list) => all.filter(|id| list_of(*id) == Some(list)).count(),
            None => all.count(),
        }
    }

    /// What an item is about and everything that holds it, from the smallest up to the track.
    pub fn within(&self, item: &Item) -> Vec<Id> {
        let sides = &self.sides;
        let id = item.id();
        let named = |field| sides.named(sides.there(id), id, field);
        let first = match id.kind() {
            // What it goes into, unless that's the final mix, as it is for nearly everything.
            Kind::Cable => named("to").filter(|to| *to != Id::MAIN).or(named("from")),
            Kind::Curve => named("in").or(named("node")),
            _ => None,
        };
        let mut all = vec![];
        let mut next = first.or(Some(id));
        while let Some(at) = next {
            all.push(at);
            next = sides.owner(sides.there(at), at).filter(|o| *o != Id::SONG);
        }
        all
    }
}

impl Item {
    pub fn id(&self) -> Id {
        match *self {
            Item::Made(id) | Item::Gone(id) | Item::Field(id, _) => id,
            Item::Moved(id) | Item::Rewired(id) | Item::Swapped(id) => id,
            Item::Small(small) => small.of,
        }
    }

    pub fn weight(&self) -> usize {
        match self {
            Item::Small(small) if small.kind == Kind::Note => small.weight(),
            _ => 1,
        }
    }

    /// The kind it changed the order of, if that's all it did.
    pub fn reorders(&self) -> Option<Kind> {
        match self {
            Item::Field(id, field) if field.is("order") => Some(id.kind()),
            _ => None,
        }
    }
}

impl Small {
    /// How many to say. Writing a clip again replaces some notes, and those count once.
    pub fn weight(&self) -> usize {
        self.added.max(self.deleted) + self.changed
    }
}
