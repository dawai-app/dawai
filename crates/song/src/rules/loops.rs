//! Nothing feeds itself, through sound, triggers and controls together, unless the way round goes into the sound input of a
//! Delay. That way it stays inside one Notes box, or outside all of them.
//!
//! What's joined up is nodes. A cable to a track arrives at its first node, and one from a track leaves
//! from its mute or its last node. A box is one thing: a cable from outside to anything in it arrives at
//! the box, and one from anything in it to the outside leaves from the box. What goes into the box to be
//! added up isn't part of that, and nor are the notes it gives to what's in it.
use super::boxes::{holders, is_in};
use crate::lookup::{is_own, node};
use crate::refusal::Round;
use crate::value::Field;
use crate::{Fact, FeedsBack, Id, Kind, Part, Record, Records, Refusal, Value, Why};
use std::collections::{HashMap, HashSet, VecDeque};

/// A cable, and what it really joins.
#[derive(Clone, Copy, Debug)]
struct Joins {
    cable: Id,
    from: Id,
    to: Id,
    /// It takes sound into a Delay, so it may close a loop.
    through: bool,
    /// The box that one of its ends stands for, if the end itself is in there.
    edge: Option<Id>,
}

/// Which cables to follow: all of them, or all but those that take sound into a Delay, or only those with sound.
#[derive(Clone, Copy, PartialEq)]
enum Follow {
    All,
    ButThrough,
    Sound,
}

impl Follow {
    fn follows(self, records: &Records, joins: &Joins) -> bool {
        match self {
            Follow::All => true,
            Follow::ButThrough => !joins.through,
            Follow::Sound => {
                let cable = records.get(joins.cable);
                let text = |field| cable.and_then(|cable| cable.get(field)?.text());
                text("into") != Some("trigger")
                    && cable.is_some_and(|cable| cable.get("amount").is_none())
            }
        }
    }
}

fn named(cable: &Record, field: &str) -> Option<Id> {
    cable.get(field)?.id()
}

/// Nothing for a cable from inside a box to where the box adds things up.
fn joins(records: &Records, cable: Id) -> Option<Joins> {
    let record = records.get(cable)?;
    let boxed = in_a_box(records, named(record, "from")?);
    join(records, cable, record, boxed)
}

fn in_a_box(records: &Records, id: Id) -> bool {
    let owner = || records.get(id)?.owner();
    owner().is_some_and(|of| of.kind() == Kind::Node)
}

/// The same, when it's known whether it comes from inside a box.
fn join(records: &Records, cable: Id, record: &Record, boxed: bool) -> Option<Joins> {
    let own = |track, part| records.own_node(track, part).unwrap_or(track);
    let (mut from, mut to) = (named(record, "from")?, named(record, "to")?);
    if from.kind() == Kind::Track {
        let after = record.get("tap").and_then(Value::text) == Some("after");
        from = own(from, if after { Part::Out } else { Part::Mute });
    }
    if to.kind() == Kind::Track {
        to = own(to, Part::In);
    }
    let ends = (from, to);
    let done = |from, to| {
        let moved = [(ends.0, from), (ends.1, to)].into_iter();
        let edge = moved.filter(|(was, is)| was != is).map(|(_, is)| is).next();
        let through =
            edge.is_none() && record.get("amount").is_none() && takes_sound(records, record, to);
        Some(Joins {
            cable,
            from,
            to,
            through,
            edge,
        })
    };
    if !boxed && !in_a_box(records, to) {
        return done(from, to);
    }
    if from != to && is_in(records, from, to) {
        // To the box it's in. If that moves one of its settings, it moves itself too.
        record.get("amount")?;
        from = to;
    } else if from != to && is_in(records, to, from) {
        to = from;
    } else {
        let outermost = |id, other| {
            let all = holders(records, id).take_while(|above| !is_in(records, other, *above));
            all.last().unwrap_or(id)
        };
        (from, to) = (outermost(from, to), outermost(to, from));
    }
    done(from, to)
}

/// Whether this cable goes into the sound input of a Delay.
fn takes_sound(records: &Records, cable: &Record, to: Id) -> bool {
    let into = cable.get("into").and_then(Value::text);
    let delay = node(records, to).filter(|info| info.late_on_purpose);
    // Sound is what a node takes first, if it takes any.
    delay.is_some_and(|info| info.inputs.first().copied() == into)
}

/// Everything that leaves from here.
fn leaving(records: &Records, from: Id) -> Vec<Joins> {
    let mut all = vec![];
    let mut inside = vec![from];
    while let Some(id) = inside.pop() {
        let record = records.get(id);
        let owner = record.and_then(Record::owner);
        let boxed = owner.is_some_and(|of| of.kind() == Kind::Node);
        let own = record.is_some_and(|r| r.get("own").is_some());
        let track = owner.filter(|_| own);
        for id in [Some(id), track].into_iter().flatten() {
            let cables = records.naming_of(id, Kind::Cable);
            let cables = cables.filter_map(|cable| Some((cable, records.get(cable)?)));
            let leave = cables.filter(|(_, record)| named(record, "from") == Some(id));
            let joined = leave.filter_map(|(cable, record)| join(records, cable, record, boxed));
            all.extend(joined.filter(|joins| joins.from == from));
        }
        if id.kind() == Kind::Node {
            inside.extend(records.naming_of(id, Kind::Node));
        }
    }
    all
}

/// Looks for a loop through any of these cables. This is the one rule that may look at every cable.
pub(super) fn check(records: &Records, facts: &[Fact], cables: &[Id]) -> Result<(), Refusal> {
    // Everything these lead to. Coming back to something that's still being followed is a loop.
    let mut finished: HashMap<Id, bool> = HashMap::new();
    // The cables into a Delay that they lead to, or are.
    let mut through: Vec<Joins> = vec![];
    let all: Vec<Joins> = cables.iter().filter_map(|id| joins(records, *id)).collect();
    for start in &all {
        if start.through {
            through.push(*start);
            continue;
        }
        if start.from == start.to {
            return Err(refusal(records, facts, vec![*start]));
        }
        if finished.contains_key(&start.to) {
            continue;
        }
        finished.insert(start.to, false);
        let mut following = vec![(start.to, leaving(records, start.to))];
        let mut path: Vec<Joins> = vec![];
        while let Some((at, left)) = following.last_mut() {
            let Some(next) = left.pop() else {
                finished.insert(*at, true);
                following.pop();
                path.pop();
                continue;
            };
            if next.through {
                through.push(next);
                continue;
            }
            let seen = finished.get(&next.to).copied();
            if seen == Some(true) {
                continue;
            }
            path.push(next);
            if seen == Some(false) {
                let starts = path.iter().position(|j| j.from == next.to).unwrap_or(0);
                // The one that closed it is the last that was changed.
                let when = |j: &&Joins| facts.iter().rposition(|fact| fact.id() == j.cable);
                let closed = path[starts..].iter().max_by_key(when).unwrap_or(&next);
                let path = shortest(records, *closed, Follow::ButThrough);
                return Err(refusal(records, facts, path));
            }
            finished.insert(next.to, false);
            following.push((next.to, leaving(records, next.to)));
        }
    }
    // What goes round now does so through a Delay, so one of those is on it. Looking from each cable instead would take longer
    // than all the rest of opening a large song.
    let mut seen = HashSet::new();
    through.retain(|joins| seen.insert(joins.cable));
    // Many can go into the same Delay, such as a send from every track.
    let mut led = HashMap::new();
    let mut stay = |all: &[Joins]| {
        all.iter().try_for_each(|start| {
            let led = led
                .entry(start.to)
                .or_insert_with(|| Led::from(records, start.to));
            led.stays_on_one_side(records, facts, *start)
        })
    };
    let wrong = stay(&through);
    if wrong.is_err() {
        // Then it's told from what was changed.
        stay(&all)?;
    }
    wrong
}

/// Everything that something leads to, and by which cables each was reached.
struct Led {
    reached: HashMap<Id, Vec<Joins>>,
    /// Those of them that go across the edge of a Notes box.
    edges: Vec<Joins>,
}

impl Led {
    fn from(records: &Records, first: Id) -> Led {
        let mut reached: HashMap<Id, Vec<Joins>> = HashMap::from([(first, vec![])]);
        let mut left = vec![first];
        let mut edges = vec![];
        while let Some(at) = left.pop() {
            for next in leaving(records, at) {
                edges.extend(next.edge.map(|_| next));
                if !reached.contains_key(&next.to) {
                    left.push(next.to);
                }
                reached.entry(next.to).or_default().push(next);
            }
        }
        Led { reached, edges }
    }

    /// If this cable, which goes to where these begin, is on a loop, no cable on it or on another one through the same nodes
    /// goes across the edge of a Notes box.
    fn stays_on_one_side(
        &self,
        records: &Records,
        facts: &[Fact],
        start: Joins,
    ) -> Result<(), Refusal> {
        let own = start.edge.map(|_| start);
        let mut edges = self.edges.iter().chain(&own).peekable();
        let goes_round = start.from == start.to || self.reached.contains_key(&start.from);
        if edges.peek().is_none() || !goes_round {
            return Ok(());
        }
        // What of that leads back to it.
        let mut leads = HashSet::from([start.from]);
        let mut left = vec![start.from];
        while let Some(at) = left.pop() {
            for by in self.reached.get(&at).into_iter().flatten() {
                if leads.insert(by.from) {
                    left.push(by.from);
                }
            }
        }
        let Some(over) = edges.find(|edge| leads.contains(&edge.to)) else {
            return Ok(());
        };
        let path = shortest(records, *over, Follow::All);
        Err(refusal(records, facts, path))
    }
}

/// The shortest loop with this cable in it, starting with it.
fn shortest(records: &Records, closed: Joins, follow: Follow) -> Vec<Joins> {
    let mut came_by: HashMap<Id, Joins> = HashMap::new();
    let mut next = VecDeque::from([closed.to]);
    while let Some(at) = next.pop_front().filter(|at| *at != closed.from) {
        for joins in leaving(records, at) {
            if follow.follows(records, &joins)
                && joins.to != closed.to
                && !came_by.contains_key(&joins.to)
            {
                came_by.insert(joins.to, joins);
                next.push_back(joins.to);
            }
        }
    }
    let (mut path, mut at) = (vec![], closed.from);
    while let Some(joins) = came_by.get(&at).filter(|_| at != closed.to) {
        path.push(*joins);
        at = joins.from;
    }
    path.push(closed);
    path.reverse();
    path
}

/// Whether this cable, or anything it leads to, is on a way round that isn't allowed.
pub(crate) fn feeds_itself(records: &Records, cable: Id) -> bool {
    check(records, &[], &[cable]).is_err()
}

/// Whether this cable goes across the edge of a Notes box and is on a way round. That's never allowed, not even through a Delay.
pub(crate) fn goes_round_an_edge(records: &Records, cable: Id) -> bool {
    let over = joins(records, cable).filter(|joins| joins.edge.is_some());
    over.is_some_and(|over| {
        let path = shortest(records, over, Follow::All);
        path.last().is_some_and(|last| last.to == over.from)
    })
}

/// What a cable takes sound from and to, as in [`joins`]. Nothing if it only triggers or moves something.
pub(super) fn joins_sound(records: &Records, cable: Id) -> Option<(Id, Id)> {
    let joins = joins(records, cable).filter(|joins| Follow::Sound.follows(records, joins))?;
    Some((joins.from, joins.to))
}

/// The shortest way round for sound with this cable in it, from a Delay on it.
pub(crate) fn feeds_back(records: &Records, cable: Id) -> Option<FeedsBack> {
    let closed = joins(records, cable).filter(|joins| Follow::Sound.follows(records, joins))?;
    let mut path = shortest(records, closed, Follow::Sound);
    if path.last()?.to != closed.from {
        return None;
    }
    let is_delay = |joins: &Joins| node(records, joins.from).is_some_and(|n| n.late_on_purpose);
    let first = path.iter().position(is_delay)?;
    path.rotate_left(first);
    Some(FeedsBack {
        nodes: path.iter().map(|joins| joins.from).collect(),
        way: words(records, &path),
    })
}

fn refusal(records: &Records, facts: &[Fact], path: Vec<Joins>) -> Refusal {
    let closed = path[0].cable;
    let own = |fields: &[&'static str]| fields.iter().map(|f| Field::own(f)).collect::<Vec<_>>();
    // If putting something in a box closed it, the first cable was there before too.
    let changed = facts.iter().any(|fact| fact.id() == closed);
    let others = path.iter().map(|joins| joins.cable);
    let others = others.filter(|cable| *cable != closed || !changed);
    let mut behind: Vec<_> = others.map(|c| (c, own(&["from", "to", "tap"]))).collect();
    // And whatever is in a box, because that makes it part of the box.
    let mut seen = HashSet::new();
    for cable in path.iter().filter_map(|joins| records.get(joins.cable)) {
        for end in ["from", "to"]
            .into_iter()
            .filter_map(|end| named(cable, end))
        {
            let boxes = holders(records, end).skip(1).count();
            let inside = holders(records, end).take(boxes);
            behind.extend(
                inside
                    .filter(|id| seen.insert(*id))
                    .map(|id| (id, own(&["in"]))),
            );
        }
    }
    let round = kind(records, facts, &path);
    let refusal = Refusal::new(round.wrong(&words(records, &path)), round.fix());
    let refusal = refusal.on(closed).why(Why::Loop);
    let refusal = Refusal {
        round: Some(round),
        ..refusal
    };
    let refusal = refusal.about(records, behind);
    refusal.or_hangs_on(|| vec![(closed, own(&["from", "to", "tap"]))])
}

fn kind(records: &Records, facts: &[Fact], path: &[Joins]) -> Round {
    let is_delay = |id: Id| node(records, id).is_some_and(|info| info.late_on_purpose);
    // Where each cable really ends, also in a box.
    let ends = |joins: &Joins| {
        let cable = records.get(joins.cable)?;
        Some([named(cable, "from")?, named(cable, "to")?])
    };
    let on_it = || path.iter().filter_map(ends).flatten();
    let edge = path.iter().find_map(|joins| joins.edge);
    if let Some(notes) = edge.filter(|_| on_it().any(is_delay)) {
        return Round::Across(name(records, notes));
    }
    if let Some(delay) = was_there(records, facts, &path.iter().map(|j| j.from).collect()) {
        return Round::Without(delay);
    }
    if path.iter().any(|joins| is_delay(joins.to)) {
        return Round::OnlyMovesADelay;
    }
    let moves = |joins: &Joins| {
        let cable = records.get(joins.cable);
        cable.is_none_or(|cable| cable.get("amount").is_some())
    };
    // Inside a box, a Delay that's outside is no help.
    match edge.is_some() || path.iter().all(moves) {
        true => Round::Controls,
        false => Round::NeedsADelay,
    }
}

/// The name of a Delay that these facts take off this way round. Or whose place there it was, if what's there now has its
/// name.
fn was_there(records: &Records, facts: &[Fact], path: &HashSet<Id>) -> Option<String> {
    let was_delay = |is: Option<&Value>| {
        let is = is.and_then(Value::text);
        let info = is.and_then(|is| records.nodes().get(is));
        info.is_some_and(|info| info.late_on_purpose)
    };
    let joined = |delay: Id| {
        let cables = facts.iter().filter_map(|fact| match fact {
            Fact::Gone(id, record) if id.kind() == Kind::Cable => Some(record),
            _ => None,
        });
        let mut ends = cables.map(|cable| ["from", "to"].map(|end| named(cable, end)));
        ends.any(|ends| {
            ends.contains(&Some(delay)) && ends.iter().flatten().any(|id| path.contains(id))
        })
    };
    let called = |id: Id, name: Option<&Value>| match name.and_then(Value::text) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => id.to_string(),
    };
    facts.iter().find_map(|fact| match fact {
        Fact::Gone(id, was) if was_delay(was.get("is")) && (path.contains(id) || joined(*id)) => {
            Some(called(*id, was.get("name")))
        }
        Fact::Set { id, field, was, .. }
            if field.is("is") && was_delay(was.as_ref()) && path.contains(id) =>
        {
            // It may have got another name since.
            let renamed = facts.iter().find_map(|fact| match fact {
                Fact::Set {
                    id: of, field, was, ..
                } if of == id && field.is("name") => was.as_ref(),
                _ => None,
            });
            if renamed.is_some() {
                return Some(called(*id, renamed));
            }
            // What's there now is on the way still, by the same name.
            let now = records.get(*id).and_then(|record| record.get("name"));
            Some(format!("a Delay in {}'s place", called(*id, now)))
        }
        _ => None,
    })
}

/// `Energy > Dirt > Energy`. Where the path comes to a track or leaves it as a whole, the track's name
/// stands for its own nodes.
fn words(records: &Records, path: &[Joins]) -> String {
    let count = path.len();
    let end = |n: usize, field| records.get(path[n].cable).and_then(|c| named(c, field));
    let track = |n, field| end(n, field).filter(|id| id.kind() == Kind::Track);
    let own: Vec<bool> = path.iter().map(|j| is_own(records, j.from)).collect();
    let mut called: Vec<Option<Id>> = (0..count).map(|n| track(n, "from")).collect();
    // Twice round, because it may start in the middle of a track.
    for n in 0..count * 2 {
        let (n, before) = (n % count, (n + count - 1) % count);
        if own[n] && called[n].is_none() {
            called[n] = track(before, "to").or(called[before].filter(|_| own[before]));
        }
    }
    for n in (0..count * 2).rev() {
        let (n, after) = (n % count, (n + 1) % count);
        if own[n] && called[n].is_none() && own[after] {
            called[n] = called[after];
        }
    }
    let named = |n: usize| called[n].unwrap_or(path[n].from);
    let mut on_it: Vec<Id> = (0..count).map(named).collect();
    if count == 1 {
        // It may be in the box that it moves.
        on_it = end(0, "from").into_iter().chain([path[0].to]).collect();
    }
    on_it.dedup();
    if on_it.len() > 1 && on_it.first() == on_it.last() {
        on_it.pop();
    }
    on_it.push(on_it[0]);
    // Where only a setting of a Delay is moved, that's what's wrong.
    let moved = |id: Id| {
        let into = path.iter().filter(|joins| joins.to == id && !joins.through);
        let is_delay = node(records, id).is_some_and(|info| info.late_on_purpose);
        let cable = into
            .filter(|_| is_delay)
            .find_map(|joins| records.get(joins.cable));
        cable.and_then(|cable| cable.get("into")?.text())
    };
    let names = on_it.into_iter().enumerate().map(|(i, id)| {
        let name = name(records, id);
        match moved(id).filter(|_| i > 0) {
            Some(setting) => format!("{name}.{setting}"),
            None => name,
        }
    });
    names.collect::<Vec<_>>().join(" > ")
}

fn name(records: &Records, id: Id) -> String {
    match records.name(id) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => id.to_string(),
    }
}
