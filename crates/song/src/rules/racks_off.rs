//! A rack that's off lets sound through as if each node in it were off. Where sound comes into it, splits and joins again, or
//! where there's a way past it, the same sound would then come out twice, and louder than it went in. So that's refused.
//!
//! Only the rack's own track is looked at. Sound that goes round through a Delay may do so, as always, and what goes back isn't
//! a way past anything. So of two ways that split and join on such a circle, one that goes back isn't noticed.
use super::loops::joins_sound;
use crate::lookup::{is_own, node};
use crate::value::Field;
use crate::{Fact, Id, Kind, Part, Record, Records, Refusal, Value};
use std::collections::{BTreeMap, BTreeSet};

fn is_off(rack: &Record) -> bool {
    rack.get("on").and_then(Value::switch) == Some(false)
}

/// Asked of edits, undo and landing. Not of what's in a file: a song that doesn't open is worse than one that gets louder. So a
/// rack that was like this already doesn't stand in the way of anything else either.
pub(super) fn check(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    let off = || records.of(Kind::Rack).filter(|(_, rack)| is_off(rack));
    if off().next().is_none() || !facts.iter().any(matters) {
        return Ok(());
    }
    for (rack, _) in off() {
        let Some(twice) = twice(records, rack) else {
            continue;
        };
        let mut before = records.clone();
        before.put_back(facts.to_vec());
        let was_off = before.get(rack).is_some_and(is_off);
        if !was_off || self::twice(&before, rack).is_none() {
            return Err(refusal(records, rack, twice));
        }
    }
    Ok(())
}

/// Whether it can make another way for sound, or switch a rack off. Taking something away is never refused for this: it can change
/// which cable goes back, so that two ways count that didn't, but it makes nothing louder.
fn matters(fact: &Fact) -> bool {
    let fields: &[&str] = match fact.id().kind() {
        Kind::Cable => &["from", "to", "into", "tap"],
        Kind::Node => &["rack", "is", "in"],
        Kind::Rack => &["on", "in"],
        _ => return false,
    };
    match fact {
        Fact::Set { field, .. } => fields.iter().any(|name| field.is(name)),
        Fact::Made(..) => true,
        Fact::Gone(..) => false,
    }
}

/// Sound that would come out twice: through one node of the rack, and by a way that isn't through that one.
struct Twice {
    from: Id,
    through: Id,
    to: Id,
    /// What's on the way that isn't through it, with both ends.
    past: Vec<Id>,
    /// All cables on both ways.
    cables: BTreeSet<Id>,
}

/// One cable that takes sound from one thing to another.
#[derive(Clone, Copy)]
struct Way {
    cable: Id,
    from: Id,
    to: Id,
}

/// Where the sound goes on a rack's track, once the rack is off. What's elsewhere is only where sound comes from or goes to.
struct Ways {
    after: BTreeMap<Id, Vec<Way>>,
    before: BTreeMap<Id, Vec<Way>>,
    /// The nodes that are directly on the track.
    here: BTreeSet<Id>,
}

fn twice(records: &Records, rack: Id) -> Option<Twice> {
    let track = records.get(rack)?.owner()?;
    let on_it = records.naming_of(track, Kind::Node);
    let here = on_it.filter(|id| records.get(*id).and_then(Record::owner) == Some(track));
    let here: BTreeSet<Id> = here.collect();
    let is_in = |id: &Id| records.value(*id, "rack") == Some(Value::Id(rack));
    let passes = |id: &Id| node(records, *id).is_some_and(|info| info.takes_sound());
    let is_silent = |id: &Id| is_in(id) && !passes(id);

    let named = [track].into_iter().chain(here.iter().copied());
    let cables = named.flat_map(|id| records.naming_of(id, Kind::Cable));
    let cables: BTreeSet<Id> = cables.collect();
    let elsewhere = |id: Id| records.track_of(id).unwrap_or(id);
    let sounds = |id: &Id| !here.contains(id) || !passes(id);
    let mut has_sound = false;
    let mut all: Vec<Way> = vec![];
    for cable in cables {
        let Some((mut from, mut to)) = joins_sound(records, cable) else {
            continue;
        };
        if !here.contains(&from) && !here.contains(&to) {
            continue;
        }
        has_sound |= sounds(&from);
        if is_silent(&from) || is_silent(&to) {
            continue;
        }
        // Another track's own nodes all have the same sound, and whatever gets there comes out there.
        if !here.contains(&from) && is_own(records, from) {
            from = elsewhere(from);
        }
        if !here.contains(&to) {
            to = elsewhere(to);
        }
        all.push(Way { cable, from, to });
    }
    // Only what some sound gets to, and what's heard outside the rack.
    let mut sources: Vec<Id> = all.iter().map(|way| way.from).filter(sounds).collect();
    // Where nothing sounds yet, it's as if something came in from another track. Else the first thing that does, such as a new
    // track that goes to the final mix, would be what's refused.
    if !has_sound {
        sources.extend(records.own_node(track, Part::In));
    }
    let ways = Ways::new(&all, here.clone());
    let heard = ways.reached(sources, true, None);
    let out = all.iter().map(|way| way.to).filter(|id| !is_in(id));
    let out = ways.reached(out, false, None);
    // And nothing that goes back: a cable on a circle, to what sound gets to first. Each circle has one, and without them
    // sound still gets to all that it got to.
    let goes_back = |way: &Way| {
        here.contains(&way.to)
            && heard.place(way.to) <= heard.place(way.from)
            && ways.reached([way.to], true, None).has(way.from)
    };
    let stays = |way: &Way| heard.has(way.from) && out.has(way.to) && !goes_back(way);
    let left: Vec<Way> = all.iter().copied().filter(stays).collect();
    let ways = Ways::new(&left, here.clone());
    let mut inside = here.iter().filter(|id| is_in(id) && heard.has(**id));
    inside.find_map(|id| ways.past(*id))
}

/// What was found, in the order it was found in, and the cable that led there.
#[derive(Default)]
struct Found {
    order: Vec<Id>,
    by: BTreeMap<Id, (usize, Option<Way>)>,
}

impl Found {
    fn add(&mut self, id: Id, by: Option<Way>) {
        if !self.has(id) {
            self.by.insert(id, (self.order.len(), by));
            self.order.push(id);
        }
    }

    fn has(&self, id: Id) -> bool {
        self.by.contains_key(&id)
    }

    fn place(&self, id: Id) -> Option<usize> {
        self.by.get(&id).map(|(place, _)| *place)
    }
}

impl Ways {
    fn new(all: &[Way], here: BTreeSet<Id>) -> Ways {
        let mut after: BTreeMap<Id, Vec<Way>> = BTreeMap::new();
        let mut before: BTreeMap<Id, Vec<Way>> = BTreeMap::new();
        for way in all {
            after.entry(way.from).or_default().push(*way);
            before.entry(way.to).or_default().push(*way);
        }
        Ways {
            after,
            before,
            here,
        }
    }

    fn after(&self, id: Id) -> &[Way] {
        self.after.get(&id).map_or(&[], Vec::as_slice)
    }

    fn before(&self, id: Id) -> &[Way] {
        self.before.get(&id).map_or(&[], Vec::as_slice)
    }

    /// These and all that sound gets to from them, or with `on` false all that it comes from. The nearest come first, and of
    /// those the lowest id, so the same song always gives the same order. It goes through nothing elsewhere, nor through `but`.
    fn reached(&self, from: impl IntoIterator<Item = Id>, on: bool, but: Option<Id>) -> Found {
        let mut found = Found::default();
        let from = from.into_iter().filter(|id| Some(*id) != but);
        let mut nearest: BTreeMap<Id, Option<Way>> = from.map(|id| (id, None)).collect();
        while !nearest.is_empty() {
            let mut next = BTreeMap::new();
            for (id, by) in nearest {
                found.add(id, by);
                // Sound that leaves for another track and comes back from there isn't followed.
                if by.is_some() && !self.here.contains(&id) {
                    continue;
                }
                for way in if on { self.after(id) } else { self.before(id) } {
                    let to = if on { way.to } else { way.from };
                    if Some(to) != but {
                        next.entry(to).or_insert(Some(*way));
                    }
                }
            }
            next.retain(|id, _| !found.has(*id));
            nearest = next;
        }
        found
    }

    /// Whether something before this node leads to something after it without going through it, and how.
    fn past(&self, through: Id) -> Option<Twice> {
        let before = self.reached([through], false, None);
        let after = self.reached([through], true, None);
        let found = self.reached(before.order.iter().copied(), true, Some(through));
        let goes_on = |id: &&Id| before.has(**id) || self.here.contains(*id);
        let mut ways = (found.order.iter().filter(goes_on)).flat_map(|id| self.after(*id));
        let last = *ways.find(|way| way.to != through && after.has(way.to))?;
        // Back from there to where the two ways split.
        let (mut first, mut past) = (last, vec![last.to]);
        let mut cables = BTreeSet::from([last.cable]);
        while let Some(way) = found.by.get(&first.from).and_then(|(_, by)| *by) {
            past.push(first.from);
            cables.insert(way.cable);
            first = way;
        }
        past.push(first.from);
        past.reverse();
        cables.extend(self.between(first.from, through));
        cables.extend(self.between(through, last.to));
        Some(Twice {
            from: first.from,
            through,
            to: last.to,
            past,
            cables,
        })
    }

    /// The cables on every way from here to there.
    fn between(&self, from: Id, to: Id) -> BTreeSet<Id> {
        let after = self.reached([from], true, None);
        let before = self.reached([to], false, None);
        let all = self.after.values().flatten();
        let on_it = all.filter(|way| after.has(way.from) && before.has(way.to));
        on_it.map(|way| way.cable).collect()
    }
}

fn refusal(records: &Records, rack: Id, twice: Twice) -> Refusal {
    let name = |id: Id| match records.name(id) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => "Untitled".to_string(),
    };
    let past: Vec<String> = twice.past.iter().map(|id| name(*id)).collect();
    let wrong = format!(
        "with the rack {} off, the sound of {} would get to {} twice, and be too loud: through {}, and also {}",
        name(rack),
        name(twice.from),
        name(twice.to),
        name(twice.through),
        past.join(" > ")
    );
    // Not to switch the device off instead: it would let the sound through as well.
    let through = name(twice.through);
    let fix = format!(
        "Leave the rack on, or take away one of those two ways: without the one through {through}, nothing of {through} is heard"
    );
    let own = |fields: &[&'static str]| fields.iter().map(|f| Field::own(f)).collect::<Vec<_>>();
    let hangs_on = || {
        let cables = twice.cables.iter();
        let cables = cables.map(|cable| (*cable, own(&["from", "to", "tap", "into"])));
        let nodes = [twice.through]
            .into_iter()
            .chain(twice.past.iter().copied());
        let nodes: BTreeSet<Id> = nodes.filter(|id| id.kind() == Kind::Node).collect();
        let nodes = nodes.into_iter().map(|id| (id, own(&["rack", "is"])));
        let all = [(rack, own(&["on"]))].into_iter();
        all.chain(cables).chain(nodes).collect()
    };
    let refusal = Refusal::new(wrong, fix).at(rack, "on");
    refusal.or_hangs_on(hangs_on)
}
