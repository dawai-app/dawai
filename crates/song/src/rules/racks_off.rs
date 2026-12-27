//! A rack that's off lets sound through as if each node in it were off. Where sound comes into it, splits and joins again, or
//! where there's a way past it, the same sound would then come out twice, and louder than it went in. So that's refused.
//!
//! Only the rack's own track is looked at. Sound that goes round through a Delay may do so, as always: no way here goes through
//! one thing twice.
use super::loops::joins_sound;
use crate::lookup::{is_own, node};
use crate::value::Field;
use crate::{Fact, Id, Kind, Record, Records, Refusal, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// So many steps are looked at where nodes lead to each other in circles. Nobody gets near it by hand. Past it, it's refused.
const MOST_STEPS: usize = 20_000;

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

/// Whether it can make another way for sound, or switch a rack off.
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
    let mut all: Vec<Way> = vec![];
    for cable in cables {
        let Some((mut from, mut to)) = joins_sound(records, cable) else {
            continue;
        };
        if is_silent(&from) || is_silent(&to) || !here.contains(&from) && !here.contains(&to) {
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
    let sounds = |id: &Id| !here.contains(id) || !passes(id);
    let ways = Ways::new(&all, here.clone());
    let heard = ways.reached(all.iter().map(|way| way.from).filter(sounds), true);
    let out = ways.reached(all.iter().map(|way| way.to).filter(|id| !is_in(id)), false);
    all.retain(|way| heard.contains(&way.from) && out.contains(&way.to));
    let ways = Ways::new(&all, here.clone());
    let mut inside = here.iter().filter(|id| is_in(id) && heard.contains(id));
    inside.find_map(|id| ways.past(*id))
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

    /// These and all that sound gets to from them, or with `on` false all that it comes from. It goes through nothing elsewhere.
    fn reached(&self, from: impl Iterator<Item = Id>, on: bool) -> BTreeSet<Id> {
        let mut left: Vec<Id> = from.collect();
        let mut found: BTreeSet<Id> = left.iter().copied().collect();
        while let Some(at) = left.pop() {
            let ways = if on { self.after(at) } else { self.before(at) };
            for way in ways {
                let next = if on { way.to } else { way.from };
                if found.insert(next) && self.here.contains(&next) {
                    left.push(next);
                }
            }
        }
        found
    }

    /// A way that sound can go besides the one through this node, from something before it to something after it.
    fn past(&self, through: Id) -> Option<Twice> {
        // What it leads to and that leads to it again, through a Delay. Mostly that's only the node itself.
        let after = self.reached([through].into_iter(), true);
        let mut round = self.reached([through].into_iter(), false);
        round.retain(|id| after.contains(id) && self.here.contains(id));
        let comes_in = |id: &Id| {
            let mut before = self.before(*id).iter();
            before.any(|way| !round.contains(&way.from))
        };
        let first = round.iter().copied().filter(comes_in);
        let mut left: Vec<Vec<Id>> = first.map(|id| vec![id]).collect();
        let mut steps = 0;
        while let Some(line) = left.pop() {
            let (first, last) = (*line.first()?, *line.last()?);
            let mut leaves = self
                .after(last)
                .iter()
                .filter(|way| !round.contains(&way.to));
            if line.contains(&through)
                && leaves.next().is_some()
                && let Some(twice) = self.past_a_line(&line, through, &round)
            {
                return Some(twice);
            }
            for way in self.after(last) {
                if !round.contains(&way.to) || line.contains(&way.to) {
                    continue;
                }
                steps += 1;
                if steps > MOST_STEPS {
                    return Some(Twice {
                        from: first,
                        through,
                        to: way.to,
                        past: vec![first, way.to],
                        cables: BTreeSet::from([way.cable]),
                    });
                }
                left.push([&line[..], &[way.to]].concat());
            }
        }
        None
    }

    /// The same for sound that goes along this line, where everything in `round` leads to everything else in it.
    fn past_a_line(&self, line: &[Id], through: Id, round: &BTreeSet<Id>) -> Option<Twice> {
        let at = line.iter().position(|id| *id == through)?;
        let (first, last) = (*line.first()?, *line.last()?);
        let outside = |ways: &[Way], on: bool| {
            let ends = ways.iter().map(|way| if on { way.to } else { way.from });
            let ends = ends.filter(|id| !round.contains(id));
            // Sound that leaves for another track and comes back from there isn't followed.
            let (here, away): (Vec<Id>, Vec<Id>) = ends.partition(|id| self.here.contains(id));
            let mut all = self.reached(here.into_iter(), on);
            all.extend(away);
            all
        };
        let mut starts = outside(self.before(first), false);
        let mut ends = outside(self.after(last), true);
        starts.extend(&line[..at]);
        ends.extend(&line[at + 1..]);
        // From all of those at once, by the fewest cables.
        let mut came: BTreeMap<Id, Way> = BTreeMap::new();
        let mut left: VecDeque<Id> = starts.iter().copied().collect();
        while let Some(at) = left.pop_front() {
            for way in self.after(at) {
                // What's elsewhere can be both, such as a track that sends sound here and gets it back.
                let is_end = ends.contains(&way.to);
                let is_known = starts.contains(&way.to) && !is_end || came.contains_key(&way.to);
                if way.to == through || is_known {
                    continue;
                }
                came.insert(way.to, *way);
                if is_end {
                    return Some(self.told(through, *way, &came, &starts));
                }
                left.push_back(way.to);
            }
        }
        None
    }

    /// Goes back from the last cable of the way that isn't through it.
    fn told(
        &self,
        through: Id,
        last: Way,
        came: &BTreeMap<Id, Way>,
        starts: &BTreeSet<Id>,
    ) -> Twice {
        let (mut past, mut cables) = (vec![last.to], BTreeSet::new());
        let mut way = last;
        loop {
            cables.insert(way.cable);
            past.push(way.from);
            match came.get(&way.from).filter(|_| !starts.contains(&way.from)) {
                Some(before) => way = *before,
                None => break,
            }
        }
        past.reverse();
        cables.extend(self.between(way.from, through));
        cables.extend(self.between(through, last.to));
        Twice {
            from: way.from,
            through,
            to: last.to,
            past,
            cables,
        }
    }

    /// The cables on every way from here to there.
    fn between(&self, from: Id, to: Id) -> BTreeSet<Id> {
        let after = self.reached([from].into_iter(), true);
        let before = self.reached([to].into_iter(), false);
        let all = self.after.values().flatten();
        let on_it = all.filter(|way| after.contains(&way.from) && before.contains(&way.to));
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
    let fix = "Leave the rack on, or take away one of those two ways";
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
