//! Made-up nodes from the song's own tests, and a simple way to work out what should be sounding.
#![allow(dead_code)] // each test file uses some of it
use song::{Change, Fact, Id, Kind, Records, Song, Step, Value, Who};
use stage::{IsSet, SetBy, Stage, Taker, WasSet};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

pub mod both;
pub mod moments;
pub mod movers;
#[path = "../../../song/tests/common/mod.rs"]
pub mod song_tests;
pub use song_tests::*;

/// A setting by its node's name or number and its own, such as `Filter.cutoff`. The tools have their own way, with far more names.
pub fn finds(records: &Records, names: &[&str]) -> Vec<Result<(Id, String), String>> {
    let find = |name: &&str| {
        let (node, setting) = name.split_once('.')?;
        let mut nodes = records.of(Kind::Node);
        let is_it = |id: Id| records.name(id) == Some(node) || id.to_string() == node;
        let (node, _) = nodes.find(|(id, _)| is_it(*id))?;
        Some((node, setting.to_string()))
    };
    let each = names.iter();
    each.map(|name| find(name).ok_or(format!("There's no {name}")))
        .collect()
}

/// What had each setting besides the song, whose that was, and at what.
pub type Sets = BTreeMap<(Id, String), (SetBy, Who, IsSet)>;

pub fn set_now(stage: &Stage) -> Sets {
    let all = stage.settings().into_iter().map(|one| {
        let by = match one.line.by {
            Taker::Hand { .. } => SetBy::Hand,
            Taker::Ramp { .. } => SetBy::Ramp,
            Taker::Player { player } => SetBy::Player(player),
            Taker::Left { .. } => SetBy::Left,
        };
        ((one.node, one.setting), (by, one.line.who, one.is))
    });
    all.collect()
}

/// The same as it was on this running tick, from the log.
pub fn was_set_at(stage: &Stage, at: Ticks) -> Sets {
    let all = stage.were_set().filter_map(|(node, setting)| {
        assert!(stage.set_goes_back_to(node, setting) <= at);
        let ends_later = |one: &&WasSet| one.until.is_none_or(|until| at < until);
        let mut on_it = stage.was_set(node, setting);
        let one = on_it.find(ends_later).filter(|one| one.from <= at)?;
        let is = (one.by, one.who.clone(), one.is_at(at));
        Some(((node, setting.to_string()), is))
    });
    all.collect()
}

pub type Plain = BTreeMap<Id, BTreeMap<String, Value>>;

pub fn plain(records: &Records) -> Plain {
    let fields = |record: &song::Record| {
        let fields = record.fields().map(|(f, v)| (f.to_string(), v.clone()));
        fields.collect()
    };
    records.iter().map(|(id, r)| (id, fields(r))).collect()
}

/// What sounds once exactly these changes have landed, whatever order they came in. For each record, the newest of them
/// to make or remove it decides, and then everything set on that copy since. `Err` if one of them can't be there yet.
///
/// `gives_back`: the undos that give back what was heard, each fact with the change that had set that ([`GivesBack`]).
pub fn replay<'a>(
    start: &Records,
    landed: impl Iterator<Item = &'a Change>,
    made_on: &BTreeMap<u64, Vec<On>>,
    gives_back: &GivesBack,
) -> Result<Plain, String> {
    let mut of = BTreeMap::<Id, Vec<_>>::new();
    for change in landed {
        for (fact, on) in change.facts.iter().zip(&made_on[&change.number]) {
            of.entry(fact.id())
                .or_default()
                .push((change.number, fact, *on));
        }
    }
    let mut song = plain(start);
    for (id, facts) in of {
        let decides = |f: &(u64, &Fact, On)| !matches!(f.1, Fact::Set { .. });
        let newest = facts.iter().rposition(decides);
        let mut copy = 0;
        if let Some(newest) = newest {
            let (number, fact, _) = facts[newest];
            copy = number;
            song.remove(&id);
            if let Fact::Made(_, record) = fact {
                let fields = record.fields().map(|(f, v)| (f.to_string(), v.clone()));
                song.insert(id, fields.collect());
            }
        }
        let since = &facts[newest.map_or(0, |n| n + 1)..];
        let at_first = song.get(&id).cloned().unwrap_or_default();
        // Even a newer one will do: that has cleared whatever it has no place for.
        let types = since.iter().filter(|(_, fact, _)| {
            matches!(fact, Fact::Set { id, field, .. } if id.kind() == Kind::Node && field.to_string() == "is")
        });
        let newest_type = types.map(|(number, ..)| *number).max().unwrap_or(0);
        for (number, fact, on) in since {
            let Fact::Set { field, now, .. } = fact else {
                unreachable!()
            };
            if newest_type < on.of_type {
                return Err(format!(
                    "#{number}: {id} isn't what that setting is for yet"
                ));
            }
            let record = song.get_mut(&id).filter(|_| copy == on.copy);
            let record = record.ok_or(format!("#{number}: not this copy of {id}"))?;
            let field_is = field.to_string();
            let now = match gives_back.get(&(*number, id, field_is.clone())) {
                None => now.clone(),
                Some(by) => {
                    let mut set = since.iter().rev().filter(|(n, ..)| n == by);
                    let its = set.find_map(|(_, fact, _)| match fact {
                        Fact::Set { field, now, .. } if field.to_string() == field_is => Some(now),
                        _ => None,
                    });
                    its.cloned()
                        .unwrap_or_else(|| at_first.get(&field_is).cloned())
                }
            };
            match now {
                Some(now) => record.insert(field_is, now),
                None => record.remove(&field_is),
            };
        }
    }
    Ok(song)
}

/// For an undo that gives back what was heard before what it undid, by its number and the setting: the change that had set that, or 0
/// for what the record had when it was made.
pub type GivesBack = BTreeMap<(u64, Id, String), u64>;

fn gives_a_value(fact: &Fact) -> bool {
    let Fact::Set {
        id,
        field,
        was,
        now,
    } = fact
    else {
        return false;
    };
    let field = field.to_string();
    let names_none = [was, now].into_iter().flatten().all(|v| v.id().is_none());
    names_none
        && match id.kind() {
            Kind::Node => field.starts_with("set."),
            Kind::Cable => field == "amount",
            _ => false,
        }
}

/// Whether they do something to the same thing that isn't a value.
fn both_do_more(undo: &Change, other: &Change) -> bool {
    let spot = |fact: &Fact| match fact {
        Fact::Set { id, field, .. } => (*id, Some(*field)),
        fact => (fact.id(), None),
    };
    let mut more = undo.facts.iter().filter(|fact| !gives_a_value(fact));
    more.any(|fact| other.facts.iter().any(|its| spot(its) == spot(fact)))
}

/// Which undos do that, once exactly these have landed. `all` is the song's changes but for those that left the queue unheard, and
/// `early` the undos that landed before what they undid.
///
/// An older change to the same setting still waits, and what the undo gives back in the song is that one's value. Not if a change
/// between what it undid and itself still waited to set the same when it landed. `waited`: for each undo that has landed, what hadn't
/// landed with it or before it.
pub fn gives_back(
    all: &[&Change],
    landed: &BTreeSet<u64>,
    early: &BTreeSet<u64>,
    waited: &BTreeMap<u64, BTreeSet<u64>>,
    made_on: &BTreeMap<u64, Vec<On>>,
) -> GivesBack {
    let still_waited = |n: u64, undo: u64| match waited.get(&undo) {
        Some(waited) => waited.contains(&n),
        None => !landed.contains(&n),
    };
    let mut gives = GivesBack::new();
    // For each of those, the older change that waits.
    let mut waits = BTreeMap::<(u64, Id, String), u64>::new();
    // Every fact that sets a value, by the setting: whose, what it undoes and what it was made on.
    let mut of = BTreeMap::<(Id, String), Vec<(u64, Option<u64>, On)>>::new();
    let by_number: BTreeMap<u64, &Change> = all.iter().map(|c| (c.number, *c)).collect();
    for change in all {
        let undone = change.undoes.iter().flat_map(|n| {
            let facts = by_number.get(n).map_or(0, |c| c.facts.len());
            std::iter::repeat_n(*n, facts)
        });
        let undone = undone.map(Some).chain(std::iter::repeat(None));
        let facts = change.facts.iter().zip(&made_on[&change.number]);
        for ((fact, on), undone) in facts.zip(undone) {
            let Fact::Set { id, field, .. } = fact else {
                continue;
            };
            let field = field.to_string();
            if !gives_a_value(fact) {
                continue;
            }
            let spot = (*id, field);
            let before = of.entry(spot.clone()).or_default();
            if let Some(undone) = undone.filter(|n| {
                landed.contains(&change.number)
                    && landed.contains(n)
                    && !early.contains(&change.number)
            }) {
                // Before what it undid: the newest that has the setting in the song. If that's an undo which gave back what was heard
                // itself, what waited then may still wait.
                let older = { before.iter().rev() }.find(|(n, ..)| *n < undone);
                let gave = |n: u64| gives.get(&(n, spot.0, spot.1.clone())).copied();
                let waiting = older.filter(|(_, _, made_on)| made_on == on);
                let waiting = waiting.and_then(|(n, ..)| match landed.contains(n) {
                    true => waits.get(&(*n, spot.0, spot.1.clone())).copied(),
                    false => Some(*n),
                });
                // An edit is never heard in halves.
                let waiting = waiting.filter(|n| !both_do_more(change, by_number[n]));
                let undone_on = { before.iter() }.find(|(n, ..)| *n == undone);
                let is_same = undone_on.is_some_and(|(_, _, made_on)| made_on == on);
                let mut since = { before.iter() }.map(|(n, ..)| *n);
                let is_over_more = since
                    .any(|n| undone < n && n < change.number && still_waited(n, change.number));
                if let Some(waiting) = waiting.filter(|_| is_same && !is_over_more) {
                    let heard =
                        { before.iter().rev() }.find(|(n, ..)| *n < undone && landed.contains(n));
                    let by = heard.map_or(0, |(n, ..)| gave(*n).unwrap_or(*n));
                    gives.insert((change.number, spot.0, spot.1.clone()), by);
                    waits.insert((change.number, spot.0, spot.1.clone()), waiting);
                } else {
                    // Of a group, the oldest counts.
                    let one = (change.number, spot.0, spot.1.clone());
                    gives.remove(&one);
                    waits.remove(&one);
                }
            }
            before.push((change.number, undone, *on));
        }
    }
    gives
}

/// Whether this is a valid song, by looking at all of it.
pub fn check(song: &Plain, start: &Records) -> Result<(), String> {
    let mut steps = vec![];
    let there = plain(start);
    let named = song.values().flat_map(|fields| fields.values());
    if let Some(id) = named
        .filter_map(Value::id)
        .find(|id| !song.contains_key(id))
    {
        return Err(format!("there's no {id}"));
    }
    // A sample's slices are checked against its lists, so samples go first.
    let ids = song.keys().filter(|id| id.kind() == Kind::Sample);
    let ids = ids.chain(song.keys().filter(|id| id.kind() != Kind::Sample));
    for id in ids {
        let fields = song[id].iter();
        match there.get(id) {
            Some(old) => {
                let gone = old.keys().filter(|name| !song[id].contains_key(*name));
                steps.extend(gone.map(|name| Step::clear(*id, name.clone())));
                steps.extend(fields.map(|(name, v)| Step::set(*id, name.clone(), v.clone())));
            }
            None => steps.push(Step::make(*id, fields.map(|(f, v)| (f.clone(), v.clone())))),
        }
    }
    // Such as the first tempo, once another is at the start.
    let gone = there.keys().filter(|id| !song.contains_key(id));
    steps.extend(gone.map(|id| Step::Remove(*id)));
    let made = start.clone().with(steps).map_err(|r| r.to_string())?;
    // A step turns a whole number into the number that's meant there. What sounds is taken as it is, so a point's value that was
    // right for another setting is wrong here.
    let differs = plain(&made)
        .into_iter()
        .find(|(id, fields)| song.get(id) != Some(fields));
    if let Some((id, fields)) = differs {
        return Err(format!("{id} would have to be {fields:?}"));
    }
    made.check().map_err(|refusal| refusal.to_string())
}

/// The files that have to be loaded to go from one to the other: of each sample that's new or different, and of each
/// that something new or different plays, whole or a slice of it.
pub fn files_for(before: &Plain, after: &Plain) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    for (id, record) in after {
        let old = before.get(id);
        if old != Some(record) && id.kind() == Kind::Sample {
            used.insert(*id);
        }
        let new = record.iter();
        let new = new.filter(|(name, value)| old.and_then(|r| r.get(*name)) != Some(*value));
        used.extend(new.filter_map(|(_, value)| value.id()));
    }
    let file = |id: Id| {
        let sample = match id.kind() {
            Kind::Entry => after.get(&id)?.get("in")?.id()?,
            _ => id,
        };
        let of_sample = after.get(&sample).filter(|_| sample.kind() == Kind::Sample);
        Some(of_sample?.get("file")?.text()?.to_string())
    };
    used.into_iter().filter_map(file).collect()
}

/// What a fact was made on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    /// The last change before it to make or remove that record.
    pub copy: u64,
    /// For a setting: the last change before it to make that copy of the node another type. 0 if none did.
    pub of_type: u64,
    /// For a cable with an amount, a curve, its points, a player or another swap: the node that it's for, and the last change
    /// before it to make that another type.
    pub node: Option<(Id, u64)>,
}

/// The node that a cable with an amount, a curve, a point or a player is for.
fn node_of(song: &Plain, id: Id) -> Option<Id> {
    let record = song.get(&id)?;
    let named = |field: &str| record.get(field)?.id();
    let node = match id.kind() {
        Kind::Cable if record.contains_key("amount") => named("to"),
        Kind::Curve => named("node"),
        Kind::Point => node_of(song, named("in")?),
        Kind::Player => named("on"),
        _ => None,
    };
    node.filter(|id| id.kind() == Kind::Node)
}

/// For each fact of each change, what it was made on. What was cancelled never was, so `gone` is left out.
pub fn made_on(start: &Records, song: &Song, gone: &BTreeSet<u64>) -> BTreeMap<u64, Vec<On>> {
    // What each change found, and the last one to say what each node is. Bringing a node back says that too.
    let (mut whole, mut said) = (plain(start), BTreeMap::<Id, u64>::new());
    let mut copies: BTreeMap<Id, u64> = BTreeMap::new();
    let mut types: BTreeMap<Id, u64> = BTreeMap::new();
    let each = song.since(0).filter_map(|change| {
        for fact in &change.facts {
            match fact {
                Fact::Set { id, field, now, .. } => {
                    let record = whole.get_mut(id).expect("it's there");
                    match now {
                        Some(now) => record.insert(field.to_string(), now.clone()),
                        None => record.remove(&field.to_string()),
                    };
                }
                Fact::Made(id, record) => {
                    let fields = record.fields().map(|(f, v)| (f.to_string(), v.clone()));
                    whole.insert(*id, fields.collect());
                }
                Fact::Gone(id, _) => drop(whole.remove(id)),
            }
        }
        if gone.contains(&change.number) {
            return None;
        }
        let is_swap = |fact: &Fact| {
            let of_node = fact.id().kind() == Kind::Node;
            matches!(fact, Fact::Set { field, .. } if of_node && field.to_string() == "is")
        };
        let nodes: Vec<_> = { change.facts.iter() }
            .map(|fact| {
                let is_name = |field: &song::Field| field.to_string() == "name";
                let node = match fact {
                    Fact::Gone(..) => None,
                    fact if is_swap(fact) => change.undoes.is_empty().then_some(fact.id()),
                    Fact::Set { id, field, .. } if id.kind() == Kind::Player && is_name(field) => {
                        None
                    }
                    fact => node_of(&whole, fact.id()),
                }?;
                Some((node, *said.get(&node)?))
            })
            .collect();
        for fact in &change.facts {
            let was_said = said.contains_key(&fact.id());
            if is_swap(fact) || was_said && !matches!(fact, Fact::Set { .. }) {
                said.insert(fact.id(), change.number);
            }
        }
        let on = change.facts.iter().zip(nodes).map(|(fact, node)| {
            let last = |of: &BTreeMap<Id, u64>| of.get(&fact.id()).copied().unwrap_or(0);
            let copy = last(&copies);
            let mut of_type = 0;
            match fact {
                Fact::Set { id, field, .. } if id.kind() == Kind::Node => {
                    match field.to_string().as_str() {
                        "is" => drop(types.insert(*id, change.number)),
                        field if field.starts_with("set.") => of_type = last(&types),
                        _ => {}
                    }
                }
                Fact::Set { .. } => {}
                Fact::Made(id, _) | Fact::Gone(id, _) => {
                    copies.insert(*id, change.number);
                    types.remove(id);
                }
            }
            On {
                copy,
                of_type,
                node,
            }
        });
        Some((change.number, on.collect()))
    });
    each.collect()
}
