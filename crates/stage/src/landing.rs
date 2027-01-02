//! Which changes can land, and what they do to the sounding copy. This is the six rules in "When changes land" in
//! plan/core.md. It knows nothing of time: it's told what's due.
use song::{Change, Fact, Field, Id, Kind, Record, Records, Refusal, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

mod knobs;
#[cfg(test)]
mod tests;

use knobs::Knobs;

/// One thing that can change: a field, or without one, whether the record is there.
type Spot = (Id, Option<Field>);

/// A change that's still to land.
#[derive(Clone, Debug)]
struct Pending {
    /// What it undoes, if it's an undo.
    undoes: Vec<u64>,
    facts: Vec<Fact>,
    /// For each fact, what it was made on.
    on: Vec<On>,
    /// Whether any of it can bring in or start to use a recording. Most changes can't, however large they are.
    /// Worked out once, so `facts` can't get more later.
    uses_recordings: bool,
    clips_gone: HashSet<Id>,
}

fn spot(fact: &Fact) -> Spot {
    match fact {
        Fact::Set { id, field, .. } => (*id, Some(*field)),
        fact => (fact.id(), None),
    }
}

/// What a fact was made on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct On {
    /// The change that had last made or removed that record. Something set on a copy of it that was removed and brought
    /// back isn't set on the one before.
    copy: u64,
    /// The node whose type decides what this means, if that had been changed: the field that says so, and the change that did it.
    /// That has to come first, because another type can have a setting of the same name in another unit.
    needs: Option<(Id, Field, u64)>,
    /// What there was in [`Landing::is`] for this record before the whole change.
    is: Option<(Field, u64)>,
    /// It sets where a trigger's cable comes from. That's undone as a setting is. Where a sound cable comes from isn't: that's set
    /// when a box is put in between others, with cables that belong together.
    is_source: bool,
}

/// The second part of a clip that was cut in two.
#[derive(Clone, Debug)]
struct SecondPart {
    /// The clip that was cut.
    of: Id,
    /// The changes that were waiting on that clip. The part has them already, so it can't be there before they are, also if
    /// the cut is undone and done again.
    on_it: BTreeSet<u64>,
}

/// The sounding copy, and every change that hasn't reached it.
#[derive(Clone, Debug)]
pub(crate) struct Landing {
    sound: Records,
    /// The newest change to land on each thing.
    landed: HashMap<Spot, u64>,
    /// The newest change in the song to make or remove each record.
    there: HashMap<Id, u64>,
    /// The newest change in the song to make a node another type. If the node was removed or brought back since, that one: it
    /// comes back as what it was then.
    is: HashMap<Id, (Field, u64)>,
    pending: BTreeMap<u64, Pending>,
    knobs: Knobs,
    /// The second part of each clip that was cut in two.
    parts: HashMap<Id, SecondPart>,
    /// Those that were cancelled together and couldn't be forgotten, each with what undid it. It only lands together with that, or
    /// after it, so that it's never heard.
    only_with: BTreeMap<u64, u64>,
    /// What each held change needs, as far as that has been worked out.
    looks: HashMap<u64, Look>,
    /// The recordings that are ready to be heard, by file.
    loaded: HashSet<Arc<str>>,
    tried: Tried,
    rounds: Rounds,
    /// How often it was tried whether some changes can land.
    #[cfg(test)]
    tries: usize,
    /// And how many facts all of those had together.
    #[cfg(test)]
    facts: usize,
}

/// Working out what a held change needs. That can take some milliseconds for each, so it's asked for at once and done
/// later. What comes in between doesn't change the answer.
#[derive(Clone, Debug)]
struct Look {
    /// The newest change there was when it was asked for. Those after it aren't looked at.
    newest: u64,
    /// The change itself and those it needs.
    found: Option<BTreeSet<u64>>,
    /// Something has landed or been taken back since. The answer stands until it's asked for again.
    passed: bool,
    /// It was asked for again, and what had been found was kept, so that there's a list at all.
    old: bool,
}

/// How many ways a search for what can land together looks at before it gives up.
const TRIES: usize = 100;
/// How many facts the changes in all of those ways may have together. An edit can have thousands, and 100 tries of many such edits
/// took over a second. In the random sessions of ordinary edits 100 tries have 10,000 at most, so twice that leaves those alone.
/// An edit of 2,500 notes and 500 values has about 3,000. One can be larger than the limit, such as the copy of a long track. Then
/// only the first try is made. When `land` gives up like that, it doesn't look close by either: an agent's change then lands by
/// itself or with all that's due, or stays held. It's a count and not a time, so the same edits always land the same way.
/// All the searches of one `land` together stop at as many too. That's 10 ms or so, and up to 90 changes were seen that each had
/// one. What they don't get to goes first the next time.
const MOST_FACTS: usize = 20_000;

/// What became of the sets that were tried in one `land`, so that none is tried twice: many of the searches in it begin with the
/// same large ones. It only holds until something changes, and is kept for the next `land` if that has to go on.
#[derive(Clone, Debug, Default)]
struct Tried {
    is_on: bool,
    /// How many facts the sets had together. One that was tried before counts as its number of changes.
    facts: usize,
    /// With every recording as it is, and then as if all were loaded.
    sets: [HashMap<BTreeSet<u64>, Result<(), Stop>>; 2],
}

impl Tried {
    fn begins(&mut self) {
        (self.is_on, self.facts) = (true, 0);
    }

    fn forgets(&mut self) {
        self.sets.iter_mut().for_each(HashMap::clear);
    }

    fn is_enough(&self) -> bool {
        self.facts > MOST_FACTS
    }
}

/// How far the searches for what a person's stuck changes need have got. One `land` doesn't always get to all of them, and then
/// another goes on.
#[derive(Clone, Debug, Default)]
struct Rounds {
    /// It didn't get to all of them.
    is_behind: bool,
    /// When each was last looked at, as a count. Those that never were go first, so what a person has just asked for never waits
    /// for a next time. While it's behind, those looked at longest ago come after them, or someone could wait for ever behind
    /// others that stay stuck.
    looked: HashMap<u64, u64>,
    count: u64,
    /// Those for which nothing was found, as things still are.
    in_vain: HashSet<u64>,
}

#[derive(Default)]
struct Search {
    seen: HashSet<BTreeSet<u64>>,
    tries: usize,
    /// How many the sets it has tried have together.
    facts: usize,
    went_back: bool,
    /// Why the first set can't land, if that was tried just before. It isn't tried twice: with large edits that takes long.
    failed: Option<Stop>,
}

pub(crate) struct Looks(HashMap<u64, Look>, Rounds);

/// What became of changes that were cancelled together.
#[derive(Debug)]
pub(crate) struct Forgotten {
    /// As if they had never been.
    pub gone: BTreeSet<u64>,
    /// These land together with what undid them, so that nothing is heard of either.
    pub stay: BTreeSet<u64>,
}

/// What some changes have touched, to see whether another did anything to the same.
#[derive(Default)]
struct Touched {
    any: HashSet<Id>,
    whole: HashSet<Id>,
    fields: HashSet<(Id, Field)>,
}

impl Touched {
    fn adds(&mut self, facts: &[Fact]) {
        for fact in facts {
            let id = fact.id();
            self.any.insert(id);
            match fact {
                Fact::Set { field, .. } => drop(self.fields.insert((id, *field))),
                _ => drop(self.whole.insert(id)),
            }
        }
    }

    /// Whether they're about something that any of these is about.
    fn are_in(&self, facts: &[Fact]) -> bool {
        facts.iter().any(|fact| {
            let id = fact.id();
            match fact {
                Fact::Set { field, .. } => {
                    self.whole.contains(&id) || self.fields.contains(&(id, *field))
                }
                _ => self.any.contains(&id),
            }
        })
    }
}

/// Why some changes can't land together now.
#[derive(Clone, Debug, PartialEq)]
enum Stop {
    /// `by` can only land after `on`, because of what `on` did to this record.
    Needs { by: u64, on: u64, id: Id },
    /// The sounding copy wouldn't be valid.
    Refused(Refusal),
    /// `users` use `samples`, which can't be heard yet.
    Loading {
        users: HashSet<Id>,
        samples: HashSet<Id>,
    },
}

/// What landed, so that it can be taken back.
#[derive(Clone, Debug)]
pub(crate) struct Done {
    pub facts: Vec<Fact>,
    changes: Vec<(u64, Pending)>,
    marks: Vec<(Spot, Option<u64>)>,
}

/// What a change still needs before it can land.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lacks {
    pub changes: Vec<u64>,
    pub files: BTreeSet<Arc<str>>,
}

/// What happens to one record when several changes land as one.
#[derive(Clone, Debug)]
struct Net {
    /// Whether the record that's sounding stays.
    stays: bool,
    made: Option<Record>,
    sets: BTreeMap<Field, Option<Value>>,
}

impl Net {
    fn there(&self) -> bool {
        self.stays || self.made.is_some()
    }
}

/// Everything some changes would do at once. The rules only see where it ends up.
struct Together<'a> {
    landing: &'a Landing,
    nets: BTreeMap<Id, Net>,
    marks: HashMap<Spot, u64>,
}

fn field(record: &Record, field: Field) -> Option<&Value> {
    let mut fields = record.fields();
    fields.find(|(f, _)| *f == field).map(|(_, value)| value)
}

impl<'a> Together<'a> {
    fn new(landing: &'a Landing) -> Together<'a> {
        Together {
            landing,
            nets: BTreeMap::new(),
            marks: HashMap::new(),
        }
    }

    fn net(&mut self, id: Id) -> &mut Net {
        let stays = self.landing.sound.get(id).is_some();
        self.nets.entry(id).or_insert(Net {
            stays,
            made: None,
            sets: BTreeMap::new(),
        })
    }

    fn mark(&self, spot: Spot) -> u64 {
        let landed = || self.landing.landed.get(&spot);
        let mark = self.marks.get(&spot).or_else(landed);
        mark.copied().unwrap_or(0)
    }

    /// `set` is every change that lands with this one.
    fn add(&mut self, number: u64, change: &Pending, set: &BTreeSet<u64>) -> Result<(), Stop> {
        for (fact, on) in change.facts.iter().zip(&change.on) {
            let id = fact.id();
            // Rule 2: what a later change has already settled is left alone.
            if self.mark((id, None)) > number {
                continue;
            }
            // Rule 3 too: a clip that was cut in two waits for what was waiting on it.
            let newest = |id| self.mark((id, None));
            let waits = self.landing.cut_waits_for(number, fact, newest, set);
            if let Some(on) = waits.into_iter().find(|n| !set.contains(n)) {
                return Err(Stop::Needs { by: number, on, id });
            }
            if let Fact::Set { field, .. } = fact
                && !self
                    .landing
                    .has_it_to_do(number, (id, *field), || self.mark((id, Some(*field))))
            {
                continue;
            }
            // Rule 3: it's for what a node was then.
            if let Some((node, is, by)) = on.needs
                && self.mark((node, Some(is))).max(self.mark((node, None))) < by
            {
                return Err(Stop::Needs {
                    by: number,
                    on: by,
                    id: node,
                });
            }
            match fact {
                Fact::Set { field, now, .. } => {
                    // Rule 3: it's for this copy of the record, and no other.
                    if self.mark((id, None)) != on.copy || !self.net(id).there() {
                        return Err(Stop::Needs {
                            by: number,
                            on: on.copy,
                            id,
                        });
                    }
                    let landing = self.landing;
                    let has_landed = |n| set.contains(&n) || !landing.pending.contains_key(&n);
                    let heard = landing.knobs.heard((id, *field), number, has_landed);
                    let now = heard.unwrap_or_else(|| now.clone());
                    self.net(id).sets.insert(*field, now);
                    self.marks.insert((id, Some(*field)), number);
                }
                Fact::Made(_, record) => {
                    if self.net(id).there() && !set.contains(&on.copy) {
                        return Err(Stop::Needs {
                            by: number,
                            on: on.copy,
                            id,
                        }); // the old one is still to go
                    }
                    let net = self.net(id);
                    (net.stays, net.made) = (false, Some(record.clone()));
                    net.sets.clear();
                    self.marks.insert((id, None), number);
                }
                Fact::Gone(..) => {
                    let net = self.net(id);
                    (net.stays, net.made) = (false, None);
                    net.sets.clear();
                    self.marks.insert((id, None), number);
                }
            }
        }
        Ok(())
    }

    /// What to do to the sounding copy, from what's there now to where it ends up.
    fn facts(&self) -> Vec<Fact> {
        let mut facts = vec![];
        for (id, net) in &self.nets {
            let id = *id;
            let sounding = self.landing.sound.get(id);
            let mut now: BTreeMap<Field, Option<Value>> = BTreeMap::new();
            let mut before = sounding;
            match (sounding, &net.made) {
                _ if net.stays => {}
                (None, None) => continue,
                (Some(old), None) => {
                    facts.push(Fact::Gone(id, old.clone()));
                    continue;
                }
                (None, Some(new)) => {
                    facts.push(Fact::Made(id, new.clone()));
                    before = Some(new);
                }
                // Removed and brought back in one go, so what sounds goes on, with whatever is different.
                (Some(old), Some(new)) => {
                    now.extend(old.fields().map(|(name, _)| (name, None)));
                    now.extend(
                        new.fields()
                            .map(|(name, value)| (name, Some(value.clone()))),
                    );
                }
            }
            now.extend(net.sets.clone());
            for (name, now) in now {
                let was = before.and_then(|record| field(record, name)).cloned();
                if was != now {
                    facts.push(Fact::Set {
                        id,
                        field: name,
                        was,
                        now,
                    });
                }
            }
        }
        facts
    }

    /// What a field would hold once they've landed.
    fn value(&self, id: Id, name: &str) -> Option<Value> {
        let sounding = self.landing.sound.get(id);
        let Some(net) = self.nets.get(&id) else {
            return sounding?.get(name).cloned();
        };
        let set = net.sets.iter().find(|(field, _)| field.to_string() == name);
        if let Some((_, value)) = set {
            return value.clone();
        }
        let record = net.made.as_ref().or(sounding.filter(|_| net.stays));
        record?.get(name).cloned()
    }

    /// Rule 6: the recordings these facts bring in or start to use that can't be heard yet. Only what's still used
    /// once all of them have landed counts.
    fn not_loaded(&self, facts: &[Fact]) -> BTreeMap<Id, Arc<str>> {
        let mut used = BTreeSet::new();
        for fact in facts {
            let id = fact.id();
            let names = match fact {
                Fact::Set { field, now, .. } => vec![(*field, now.as_ref())],
                Fact::Made(_, record) => record.fields().map(|(f, v)| (f, Some(v))).collect(),
                Fact::Gone(..) => continue,
            };
            used.extend((id.kind() == Kind::Sample).then_some(id));
            let named = names.into_iter().filter_map(|(name, value)| {
                let named = value?.id()?;
                let stays = self.value(id, &name.to_string()).as_ref() == value;
                stays.then_some(named)
            });
            used.extend(named);
        }
        let samples = used.into_iter().filter_map(|id| {
            let sample = match id.kind() {
                Kind::Sample => id,
                // A slice is part of a sample. A line of a node's list isn't.
                Kind::Entry => self.value(id, "in")?.id()?,
                _ => return None,
            };
            let file = self
                .value(sample, "file")
                .filter(|_| sample.kind() == Kind::Sample);
            match file? {
                Value::Text(file) => Some((sample, file)),
                _ => None,
            }
        });
        let loaded = &self.landing.loaded;
        samples.filter(|(_, file)| !loaded.contains(file)).collect()
    }
}

/// Whether [`Together::not_loaded`] could give anything for it: it makes or changes a sample, or names one or a line of a list,
/// which can be a slice.
fn can_use_a_recording(fact: &Fact) -> bool {
    let is_one = |value: &Value| {
        let kind = value.id().map(Id::kind);
        kind.is_some_and(|kind| [Kind::Sample, Kind::Entry].contains(&kind))
    };
    let names_one = match fact {
        Fact::Set { now, .. } => now.as_ref().is_some_and(is_one),
        Fact::Made(_, record) => record.fields().any(|(_, value)| is_one(value)),
        Fact::Gone(..) => return false,
    };
    names_one || fact.id().kind() == Kind::Sample
}

/// The field that says what a node is, if this makes it another type.
fn gives_a_type(fact: &Fact) -> Option<Field> {
    match fact {
        Fact::Set { id, field, .. } if id.kind() == Kind::Node => {
            Some(*field).filter(|field| field.to_string() == "is")
        }
        _ => None,
    }
}

fn gives_a_setting(fact: &Fact) -> bool {
    matches!(fact, Fact::Set { id, field, .. } if id.kind() == Kind::Node && field.to_string().starts_with("set."))
}

/// Not a setting, but it's undone as one: how much a cable moves something, where it leaves its track, whether a node or a rack is on, how far
/// a macro moves the tempo, a tempo of the song, or its end.
fn is_as_a_setting(id: Id, field: Field) -> bool {
    match id.kind() {
        Kind::Node => is_for_any_type(id, field),
        Kind::Rack => field.to_string() == "on",
        Kind::Tempo => field.to_string() == "bpm",
        Kind::Song => field.to_string() == "end",
        Kind::Cable => ["amount", "tap"].contains(&field.to_string().as_str()),
        _ => false,
    }
}

/// What means the same for a node of any type: whether it's on, and how far it moves the tempo.
fn is_for_any_type(id: Id, field: Field) -> bool {
    id.kind() == Kind::Node && ["on", "tempo"].contains(&field.to_string().as_str())
}

/// A setting of a node, or what's undone as one. Not one that names something, such as a recording, but for what a trigger's cable
/// comes from.
fn gives_a_value(fact: &Fact, on: &On) -> bool {
    let Fact::Set {
        id,
        field,
        was,
        now,
    } = fact
    else {
        return false;
    };
    let names_none = [was, now].into_iter().flatten().all(|v| v.id().is_none());
    on.is_source || names_none && (gives_a_setting(fact) || is_as_a_setting(*id, *field))
}

/// Whether this is a cable into a trigger.
fn is_a_triggers(records: &Records, id: Id) -> bool {
    let into = || records.get(id)?.get("into")?.text();
    id.kind() == Kind::Cable && into() == Some("trigger")
}

/// As in [`On::is_source`], and not if the same change makes it a trigger's. `song` is with the whole change.
fn sets_a_source(song: &Records, change: &Change, fact: &Fact) -> bool {
    let id = fact.id();
    is_a_triggers(song, id)
        && sets_own(fact, id, "from")
        && !change.facts.iter().any(|fact| sets_own(fact, id, "into"))
}

fn sets_own(fact: &Fact, id: Id, name: &str) -> bool {
    matches!(fact, Fact::Set { id: its, field, .. } if *its == id && field.to_string() == name)
}

fn sets_the_same(fact: &Fact, id: Id, field: Field) -> bool {
    matches!(fact, Fact::Set { id: its, field: of, .. } if (*its, *of) == (id, field))
}

/// The node whose type decides what this fact means: the one that has the setting, or that a cable, a curve with its points or a
/// player is for. `song` is with the whole change. What's removed means the same for any.
fn is_for(song: &Records, fact: &Fact) -> Option<Id> {
    let id = fact.id();
    let named = |id: Id, field: &str| song.get(id)?.get(field)?.id();
    let node = match (id.kind(), fact) {
        (_, Fact::Gone(..)) => None,
        (Kind::Node, _) => gives_a_setting(fact).then_some(id),
        // Without an amount it brings sound or a trigger.
        (Kind::Cable, _) => song.get(id)?.get("amount").and_then(|_| named(id, "to")),
        (Kind::Curve, _) => named(id, "node"),
        (Kind::Point, _) => named(named(id, "in")?, "node"),
        (Kind::Player, Fact::Set { field, .. }) if field.to_string() == "name" => None,
        (Kind::Player, _) => named(id, "on"),
        _ => None,
    };
    node.filter(|node| node.kind() == Kind::Node)
}

/// A number of a node, a name or a colour.
fn changes_no_more_than_a_number(fact: &Fact) -> bool {
    match fact {
        Fact::Set {
            id,
            field,
            was,
            now,
        } => {
            let field = field.to_string();
            let of_node = id.kind() == Kind::Node && field.starts_with("set.");
            let names_none = [was, now].into_iter().flatten().all(|v| v.id().is_none());
            let of_any = ["name", "colour"].contains(&field.as_str());
            // Whatever changes a sample waits for its recording, so it can matter there.
            names_none && (of_node || of_any && id.kind() != Kind::Sample)
        }
        _ => false,
    }
}

/// Whether it's this clip, or in it at any depth.
fn is_in(records: &Records, id: Id, clip: Id) -> bool {
    let owner = |id: &Id| records.get(*id).and_then(Record::owner);
    std::iter::successors(Some(id), owner).any(|id| id == clip)
}

impl Done {
    pub fn numbers(&self) -> impl Iterator<Item = u64> {
        self.changes.iter().map(|(number, _)| *number)
    }
}

impl Landing {
    /// Everything in the song is sounding already.
    pub fn new(sound: Records) -> Landing {
        Landing {
            sound,
            landed: HashMap::new(),
            there: HashMap::new(),
            is: HashMap::new(),
            pending: BTreeMap::new(),
            knobs: Knobs::default(),
            parts: HashMap::new(),
            only_with: BTreeMap::new(),
            looks: HashMap::new(),
            loaded: HashSet::new(),
            tried: Tried::default(),
            rounds: Rounds::default(),
            #[cfg(test)]
            tries: 0,
            #[cfg(test)]
            facts: 0,
        }
    }

    pub fn sound(&self) -> &Records {
        &self.sound
    }

    /// What was tried or looked for before says nothing any more.
    fn changes(&mut self) {
        self.tried.forgets();
        self.rounds.in_vain.clear();
    }

    pub fn has_loaded(&self, file: &str) -> bool {
        self.loaded.contains(file)
    }

    pub fn loads(&mut self, files: impl Iterator<Item = Arc<str>>) {
        self.loaded.extend(files);
        self.changes();
    }

    pub fn loses(&mut self, file: &str) {
        self.loaded.remove(file);
        self.changes();
    }

    pub fn loses_all(&mut self) {
        self.loaded.clear();
        self.changes();
    }

    /// A change the song has just made. They come in the order they were made. `song` is with it.
    pub fn add(&mut self, song: &Records, change: &Change) {
        self.changes();
        let settles = change.facts.iter().enumerate();
        let settles = settles.filter(|(_, fact)| !matches!(fact, Fact::Set { .. }));
        let last: HashMap<Id, usize> = settles.map(|(n, fact)| (fact.id(), n)).collect();
        // For what the change itself makes another type, the rest of it is for that one, whichever comes first in it: an undo of a
        // swap puts the settings back before the type.
        let types = change.facts.iter().filter(|f| gives_a_type(f).is_some());
        let own_types: HashSet<Id> = types.map(Fact::id).collect();
        let (mut facts, mut on) = (vec![], vec![]);
        // What this change finds in `is`, for each one that it changes there.
        let mut were: HashMap<Id, Option<(Field, u64)>> = HashMap::new();
        for (n, fact) in change.facts.iter().enumerate() {
            let id = fact.id();
            // A swap clears what the node before it had, so it's for that one.
            let swaps = gives_a_type(fact).is_some();
            let node = match swaps {
                true => Some(id),
                false => is_for(song, fact).filter(|node| !own_types.contains(node)),
            };
            let needs = match swaps && !change.undoes.is_empty() {
                true => self.needs_of_undone_swap(change, id),
                false => node.and_then(|node| {
                    let (is, by) = self.is.get(&node).copied()?;
                    (by != change.number).then_some((node, is, by))
                }),
            };
            let made_on = On {
                copy: self.there.get(&id).copied().unwrap_or(0),
                needs,
                is: { were.get(&id).copied() }.unwrap_or_else(|| self.is.get(&id).copied()),
                is_source: sets_a_source(song, change, fact),
            };
            let sets = matches!(fact, Fact::Set { .. });
            if !sets || swaps {
                were.entry(id).or_insert(made_on.is);
            }
            if !sets {
                self.there.insert(id, change.number);
                if let Some((_, by)) = self.is.get_mut(&id) {
                    *by = change.number;
                }
            }
            if let Some(field) = gives_a_type(fact) {
                self.is.insert(id, (field, change.number));
            }
            // What's set on something this same change then removes doesn't need it to be there.
            if !sets || last.get(&id).is_none_or(|last| *last < n) {
                facts.push(fact.clone());
                on.push(made_on);
            }
        }
        let uses_recordings = facts.iter().any(can_use_a_recording);
        let gone = facts.iter().filter(|fact| matches!(fact, Fact::Gone(..)));
        let clips_gone = gone.map(Fact::id).filter(|id| id.kind() == Kind::Clip);
        let change_to_land = Pending {
            undoes: change.undoes.clone(),
            clips_gone: clips_gone.collect(),
            facts,
            on,
            uses_recordings,
        };
        self.sets_its_knobs(change.number, &change_to_land);
        self.pending.insert(change.number, change_to_land);
    }

    /// An undo of a swap makes the node what it was just before that, with what it had then. So it needs what the swap needed: the one
    /// before it, which clears what's for an older node. It doesn't need the swap itself. If that was cancelled and is brought back,
    /// it's as if it was made now.
    fn needs_of_undone_swap(&self, undo: &Change, node: Id) -> Option<(Id, Field, u64)> {
        let oldest = undo.undoes.iter().min()?;
        let is_it = |fact: &Fact| fact.id() == node && gives_a_type(fact).is_some();
        let waits = undo.undoes.iter().filter_map(|number| {
            let change = self.pending.get(number)?;
            let mut all = change.facts.iter().zip(&change.on);
            all.find(|(fact, _)| is_it(fact))
                .map(|(_, on)| (number, on.needs))
        });
        match waits.min_by_key(|(number, _)| **number) {
            Some((_, needs)) => needs,
            None => {
                let (is, by) = self.is.get(&node).copied()?;
                (by < *oldest).then_some((node, is, by))
            }
        }
    }

    fn sets_its_knobs(&mut self, number: u64, change: &Pending) {
        let pending = &self.pending;
        let waits = |number| pending.contains_key(&number);
        self.knobs.keep_what_waits(waits);
        let more = change.facts.iter().zip(&change.on);
        let more = more.filter(|(fact, on)| !gives_a_value(fact, on));
        let more: HashSet<Spot> = match change.undoes.is_empty() {
            true => HashSet::new(),
            false => more.map(|(fact, _)| spot(fact)).collect(),
        };
        // It's asked for each knob, and that can be the same one a thousand times.
        let mut known = HashMap::new();
        let whole = |older: u64| {
            *known.entry(older).or_insert_with(|| {
                let mut facts = pending[&older].facts.iter();
                more.is_empty() || !facts.any(|fact| more.contains(&spot(fact)))
            })
        };
        self.knobs.add(
            number,
            &change.facts,
            &change.on,
            &change.undoes,
            waits,
            whole,
        );
    }

    /// The next change cuts these clips in two, each with the new clip that's its second part. `song` is with that change.
    pub fn cuts(&mut self, song: &Records, cuts: &[(Id, Id)]) {
        if cuts.is_empty() {
            return;
        }
        let pending = &self.pending;
        self.parts
            .retain(|_, part| part.on_it.iter().any(|number| pending.contains_key(number)));
        for (clip, part) in cuts {
            // What's gone in the song can still be sounding.
            let is_in = |id| is_in(song, id, *clip) || is_in(&self.sound, id, *clip);
            let touches = |fact: &Fact| {
                let owner = match fact {
                    Fact::Made(_, record) | Fact::Gone(_, record) => record.owner(),
                    Fact::Set { .. } => None,
                };
                is_in(fact.id()) || owner.is_some_and(is_in)
            };
            let on_it = self.pending.keys().copied();
            let on_it = on_it.filter(|number| self.still_to_do(*number).any(touches));
            let mut on_it: BTreeSet<u64> = on_it.collect();
            // If it's a second part itself, the new one also has whatever that waits for. The cut that made it can stop waiting
            // for those: once its part has been removed.
            on_it.extend(self.parts.get(clip).iter().flat_map(|part| &part.on_it));
            if !on_it.is_empty() {
                self.parts.insert(*part, SecondPart { of: *clip, on_it });
            }
        }
    }

    /// If this is the second part of a clip that was cut in two, the changes on that clip that are still to be heard.
    fn waits_for(&self, part: Id) -> impl Iterator<Item = u64> {
        let on_it = self.parts.get(&part).into_iter();
        let on_it = on_it.flat_map(|part| &part.on_it).copied();
        on_it.filter(|number| self.pending.contains_key(number) && !self.is_settled(*number))
    }

    /// The changes that have to be heard before this fact of a change, because of a cut: making the second part waits for what
    /// was waiting on the clip. And removing a clip waits as long as a second part that was cut from it does, or the bars up to
    /// then would be silent. Not if the same change removes that part too. Bringing back a clip that still sounds waits in the
    /// same way, because it comes back without those bars. Not if all that the second part waits for is settled by then: it's
    /// heard right after.
    ///
    /// #1290: when nothing waits on the clip and the cut is only for a later bar, a clip that's brought back doesn't wait for it, so
    /// those bars are silent until then. That's rare, and waiting for the cut would hold back edits that are to be heard.
    ///
    /// `newest`: what made or removed a record last, of what has landed or is about to. `set`: what's about to.
    fn cut_waits_for(
        &self,
        number: u64,
        fact: &Fact,
        newest: impl Fn(Id) -> u64,
        set: &BTreeSet<u64>,
    ) -> Vec<u64> {
        let (clip, comes_back) = match fact {
            Fact::Made(id, _) if id.kind() != Kind::Clip => return vec![],
            Fact::Made(clip, _) => (*clip, true),
            Fact::Gone(clip, _) if clip.kind() == Kind::Clip => (*clip, false),
            _ => return vec![],
        };
        let mut waits = vec![];
        if comes_back {
            waits.extend(self.waits_for(clip));
            if self.sound.get(clip).is_none() {
                return waits;
            }
        }
        let goes_too = &self.pending[&number].clips_gone;
        let cut =
            { self.parts.iter() }.filter(|(id, part)| part.of == clip && !goes_too.contains(id));
        for (id, _) in cut {
            let mut on: Vec<u64> = self.waits_for(*id).collect();
            // It was cut after all that it waits for, and before this.
            let Some(last) = on.last() else { continue };
            let from = newest(*id).max(last + 1);
            let older = self.pending.range(..number).rev().map(|(n, _)| *n);
            let mut older = older.take_while(|n| *n >= from);
            if let Some(cut) = older.find(|n| self.makes(*n, *id)) {
                if comes_back {
                    on.retain(|n| !self.is_settled_by(*n, set));
                }
                if !on.is_empty() {
                    waits.extend(on);
                    // A person's brings that forward as well.
                    waits.push(cut);
                }
            }
        }
        waits
    }

    /// Whether nothing is left of this one to hear once these have landed.
    fn is_settled_by(&self, number: u64, set: &BTreeSet<u64>) -> bool {
        let later = set.range(number + 1..);
        let later = later.flat_map(|later| &self.pending[later].facts);
        let spots: HashSet<Spot> = later
            .map(|fact| match fact {
                Fact::Set { id, field, .. } => (*id, Some(*field)),
                fact => (fact.id(), None),
            })
            .collect();
        self.still_to_do(number).all(|fact| {
            spots.contains(&(fact.id(), None))
                || matches!(fact, Fact::Set { id, field, .. } if spots.contains(&(*id, Some(*field))))
        })
    }

    /// The same as things are now.
    fn cut_waits_now(&self, number: u64, fact: &Fact) -> Vec<u64> {
        self.cut_waits_for(number, fact, |id| self.newest_now(id), &[number].into())
    }

    /// Whether this one waits for any of these because of a cut.
    pub fn is_cut_that_waits(&self, number: u64, on: &BTreeSet<u64>) -> bool {
        let facts = self.still_to_do(number);
        let mut waits = facts.flat_map(|fact| self.cut_waits_now(number, fact));
        waits.any(|number| on.contains(&number))
    }

    /// What a change that's still to land would do, less what later ones that landed first have settled. That's what
    /// [`Together::add`] leaves alone.
    pub fn still_to_do(&self, number: u64) -> impl Iterator<Item = &Fact> {
        self.still_to_do_on(number).map(|(fact, _)| fact)
    }

    /// The same, only what it does to things of these kinds. That's asked first, because it's quick and an edit can have thousands of
    /// others.
    pub fn still_to_do_to(
        &self,
        kinds: &'static [Kind],
        number: u64,
    ) -> impl Iterator<Item = &Fact> {
        let facts = self.pending.get(&number).into_iter();
        let facts = facts.flat_map(|change| &change.facts);
        let facts = facts.filter(move |fact| kinds.contains(&fact.id().kind()));
        facts.filter(move |fact| !self.is_left_alone(number, fact))
    }

    fn is_left_alone(&self, number: u64, fact: &Fact) -> bool {
        let newest = |spot: Spot| self.landed.get(&spot).copied().unwrap_or(0);
        newest((fact.id(), None)) > number
            || matches!(fact, Fact::Set { id, field, .. }
                if !self.has_it_to_do(number, (*id, *field), || newest((*id, Some(*field)))))
    }

    /// Whether this one still has to set that, if the record is the one it was made for. `newest`: the newest that has set it.
    fn has_it_to_do(&self, number: u64, what: (Id, Field), newest: impl Fn() -> u64) -> bool {
        let has_landed = |number| !self.pending.contains_key(&number);
        let of_knob = self.knobs.has_something_to_do(what, number, has_landed);
        of_knob.unwrap_or_else(|| newest() <= number)
    }

    /// Each with the change that had last made or removed that record.
    fn still_to_do_on(&self, number: u64) -> impl Iterator<Item = (&Fact, On)> {
        let changes = self.pending.get(&number).into_iter();
        let facts = changes.flat_map(|change| change.facts.iter().zip(change.on.iter().copied()));
        facts.filter(move |(fact, _)| !self.is_left_alone(number, fact))
    }

    pub fn is_settled(&self, number: u64) -> bool {
        self.pending.contains_key(&number) && self.still_to_do(number).next().is_none()
    }

    /// Whether one that's settled right now has something to do again once these others have landed: an undo among them gives back
    /// what was heard before a value that this one waits to set.
    pub fn will_wait_again(&self, number: u64, lands_before: impl Fn(u64) -> bool) -> bool {
        let has_landed = |number| !self.pending.contains_key(&number) || lands_before(number);
        let facts = self.pending.get(&number).into_iter();
        let facts = facts.flat_map(|change| &change.facts);
        let mut facts = facts.filter(|fact| self.newest_now(fact.id()) <= number);
        facts.any(|fact| {
            let Fact::Set { id, field, .. } = fact else {
                return false;
            };
            let of_knob = self
                .knobs
                .has_something_to_do((*id, *field), number, &has_landed);
            of_knob == Some(true)
        })
    }

    fn makes(&self, number: u64, id: Id) -> bool {
        let mut facts = self.pending[&number].facts.iter();
        facts.any(|fact| matches!(fact, Fact::Made(made, _) if *made == id))
    }

    /// A change that's still to land and the newest one, which undid it, are as if they had never been. Only if
    /// nothing in between touched the same things: `since` is every change after the first of the two.
    /// Returns whether it did.
    pub fn forget<'a>(
        &mut self,
        number: u64,
        undo: u64,
        since: impl Iterator<Item = &'a Change>,
    ) -> bool {
        let Some(change) = self.pending.get(&number) else {
            return false;
        };
        let (mut whole, mut fields) = (HashSet::new(), HashSet::new());
        for fact in &change.facts {
            match fact {
                Fact::Set { id, field, .. } => drop(fields.insert((*id, *field))),
                fact => drop(whole.insert(fact.id())),
            }
        }
        let of_fields: HashSet<Id> = fields.iter().map(|(id, _)| *id).collect();
        let touches = |fact: &Fact| {
            let id = fact.id();
            whole.contains(&id)
                || match fact {
                    Fact::Set { field, .. } => fields.contains(&(id, *field)),
                    _ => of_fields.contains(&id),
                }
        };
        let mut facts = since
            .filter(|change| change.number != undo)
            .flat_map(|c| &c.facts);
        let mut others = self.pending.keys().filter(|other| **other != undo);
        if facts.any(touches) || others.any(|other| self.needs_of(*other).any(|by| by == number)) {
            return false;
        }
        self.pass();
        self.never_was(number);
        if let Some(undo_of_it) = self.pending.remove(&undo) {
            let facts = undo_of_it.facts.iter();
            facts.for_each(|fact| self.knobs.never_was(undo, fact));
        }
        true
    }

    /// Whether it does nothing but give values.
    pub fn only_gives_values(&self, number: u64) -> bool {
        let change = &self.pending[&number];
        let mut facts = change.facts.iter().zip(&change.on);
        facts.all(|(fact, on)| gives_a_value(fact, on))
    }

    /// Whether it still has to set what an older change waits to set too. Undone before either is heard, the song has the older one's
    /// value again, and that isn't to be heard yet.
    pub fn is_over_another(&self, number: u64) -> bool {
        let values = self.still_to_do_on(number);
        let mut values = values.filter(|(fact, on)| gives_a_value(fact, on));
        values.any(|(fact, _)| {
            let Fact::Set { id, field, .. } = fact else {
                return false;
            };
            let mut older = self.pending.range(..number);
            older.any(|(older, _)| {
                self.still_to_do(*older)
                    .any(|fact| sets_the_same(fact, *id, *field))
            })
        })
    }

    /// The changes this one waits for because they made a node what it's for.
    fn needs_of(&self, number: u64) -> impl Iterator<Item = u64> {
        let on = self.pending[&number].on.iter();
        on.filter_map(|on| on.needs).map(|(_, _, by)| by)
    }

    /// It's gone, and what's made from here on is made on what there was before it.
    fn never_was(&mut self, number: u64) {
        let Some(change) = self.pending.remove(&number) else {
            return;
        };
        for (fact, on) in change.facts.iter().zip(&change.on).rev() {
            self.knobs.never_was(number, fact);
            let sets = matches!(fact, Fact::Set { .. });
            if !sets {
                self.there.insert(fact.id(), on.copy);
            }
            if !sets || gives_a_type(fact).is_some() {
                match on.is {
                    Some(is) => self.is.insert(fact.id(), is),
                    None => self.is.remove(&fact.id()),
                };
            }
        }
    }

    /// The same as [`Landing::forget`] for many that the newest change undid together, and that change is still to be added.
    /// Those that something else has touched since stay, with the part of the undo that's about them. `since` is every change
    /// after the first of them, `facts_of` how many facts one has in the song, and `song` is with the undo.
    pub fn forget_all<'a>(
        &mut self,
        song: &Records,
        numbers: &BTreeSet<u64>,
        undo: &Change,
        facts_of: impl Fn(u64) -> usize,
        since: impl Iterator<Item = &'a Change>,
    ) -> Forgotten {
        let mut gone = numbers.clone();
        gone.retain(|number| self.pending.contains_key(number));
        let is_others = |c: &&Change| c.number != undo.number && !numbers.contains(&c.number);
        let mut others: Vec<&Change> = since.filter(is_others).collect();
        // The newest first: only what came after one counts for it. One that stays has touched things too.
        let (mut touched, mut stay) = (Touched::default(), BTreeSet::new());
        let stays = self.pending.keys().filter(|number| !gone.contains(number));
        let mut needed: HashSet<u64> = stays.flat_map(|number| self.needs_of(*number)).collect();
        for number in gone.iter().rev() {
            while let Some(newer) = others.pop_if(|other| other.number > *number) {
                touched.adds(&newer.facts);
            }
            let facts = &self.pending[number].facts;
            if needed.contains(number) || touched.are_in(facts) {
                touched.adds(facts);
                needed.extend(self.needs_of(*number));
                stay.insert(*number);
            }
        }
        gone.retain(|number| !stay.contains(number));
        // An undo has the facts of each, one change after the other.
        let mut facts = undo.facts.iter();
        let mut left = vec![];
        for undone in &undo.undoes {
            let own = facts.by_ref().take(facts_of(*undone));
            left.extend(own.filter(|_| stay.contains(undone)).cloned());
        }
        self.pass();
        for number in gone.iter().rev() {
            self.never_was(*number);
        }
        self.only_with
            .retain(|number, _| self.pending.contains_key(number));
        if !stay.is_empty() {
            let undo = Change {
                facts: left,
                ..undo.clone()
            };
            self.add(song, &undo);
            let with_it = stay.iter().map(|number| (*number, undo.number));
            self.only_with.extend(with_it);
        }
        Forgotten { gone, stay }
    }

    /// What undid this one, if that has to land with it and isn't in the set.
    fn lacks_its_undo(&self, number: u64, set: &BTreeSet<u64>) -> Option<Stop> {
        let on = self.only_with.get(&number).copied();
        let on = on.filter(|on| self.pending.contains_key(on) && !set.contains(on))?;
        let id = self.pending[&number].facts.first()?.id();
        Some(Stop::Needs { by: number, on, id })
    }

    /// What makes or removes each record last if these land now, for the records where that's one of these.
    fn newest_of(&self, set: &BTreeSet<u64>) -> HashMap<Id, u64> {
        let mut newest = HashMap::new();
        for number in set {
            for fact in &self.pending[number].facts {
                let id = fact.id();
                if !matches!(fact, Fact::Set { .. }) && self.newest_now(id) < *number {
                    newest.insert(id, *number);
                }
            }
        }
        newest
    }

    /// What made or removed it last, of what has landed.
    fn newest_now(&self, id: Id) -> u64 {
        self.landed.get(&(id, None)).copied().unwrap_or(0)
    }

    fn together(&self, set: &BTreeSet<u64>) -> Result<Together<'_>, Stop> {
        if let Some(stop) = { set.iter() }.find_map(|number| self.lacks_its_undo(*number, set)) {
            return Err(stop);
        }
        let mut together = Together::new(self);
        // The newest to make or remove something decides, so what those before it did to that doesn't matter.
        let newest = self.newest_of(set).into_iter();
        together.marks = newest.map(|(id, number)| ((id, None), number)).collect();
        for number in set {
            together.add(*number, &self.pending[number], set)?;
        }
        Ok(together)
    }

    /// Lands all of them at once, or none.
    fn try_land(&mut self, set: &BTreeSet<u64>, unloaded_too: bool) -> Result<Done, Stop> {
        #[cfg(test)]
        {
            self.tries += 1;
            self.facts += self.size(set);
        }
        let together = self.together(set)?;
        let facts = together.facts();
        let (mut users, mut samples) = (HashSet::new(), HashSet::new());
        for fact in facts.iter().filter(|_| !unloaded_too) {
            let missing = together.not_loaded(std::slice::from_ref(fact));
            users.extend((!missing.is_empty()).then_some(fact.id()));
            samples.extend(missing.into_keys());
        }
        if !users.is_empty() {
            return Err(Stop::Loading { users, samples });
        }
        let marks = together.marks;
        if !facts.is_empty() {
            self.sound.apply(facts.clone()).map_err(Stop::Refused)?;
        }
        let before = marks.into_iter().map(|(spot, number)| {
            let before = self.landed.insert(spot, number);
            (spot, before)
        });
        let marks = before.collect();
        let changes = set.iter().map(|number| {
            let change = self.pending.remove(number);
            (*number, change.expect("it's pending"))
        });
        let changes = changes.collect();
        Ok(Done {
            facts,
            changes,
            marks,
        })
    }

    /// As if it had never landed. The last to land goes first.
    pub fn take_back(&mut self, done: Done) {
        self.pass();
        self.put_back(done);
    }

    fn pass(&mut self) {
        self.changes();
        self.looks
            .retain(|number, _| self.pending.contains_key(number));
        self.looks.values_mut().for_each(|look| look.passed = true);
    }

    fn put_back(&mut self, done: Done) {
        let facts = done.facts.into_iter().rev().map(Fact::reversed).collect();
        self.sound
            .apply_again(facts)
            .expect("it was valid before this landed");
        for (spot, before) in done.marks {
            match before {
                Some(number) => self.landed.insert(spot, number),
                None => self.landed.remove(&spot),
            };
        }
        self.pending.extend(done.changes);
    }

    /// How many facts these changes have together.
    fn size(&self, set: &BTreeSet<u64>) -> usize {
        let each = set.iter().map(|number| self.pending[number].facts.len());
        each.sum()
    }

    fn would(&mut self, set: &BTreeSet<u64>, unloaded_too: bool) -> Result<(), Stop> {
        let which = usize::from(unloaded_too);
        if let Some(said) = self.tried.sets[which].get(set).cloned() {
            #[cfg(debug_assertions)]
            self.still_says(set, unloaded_too, &said);
            self.tried.facts += set.len();
            return said;
        }
        let said = self.would_now(set, unloaded_too);
        if self.tried.is_on {
            self.tried.facts += self.size(set);
            self.tried.sets[which].insert(set.clone(), said.clone());
        }
        said
    }

    fn would_now(&mut self, set: &BTreeSet<u64>, unloaded_too: bool) -> Result<(), Stop> {
        let done = self.try_land(set, unloaded_too)?;
        self.put_back(done);
        Ok(())
    }

    /// A few changes that can land with this one, none of which can be left out. `None` if there are none in `pool`.
    fn needed(
        &mut self,
        number: u64,
        pool: &BTreeSet<u64>,
        unloaded_too: bool,
    ) -> Option<BTreeSet<u64>> {
        let mut found = self.close_by(number, pool, unloaded_too);
        // What it would need if every recording were loaded may need none of those that aren't.
        if found.is_none() && !unloaded_too {
            let set = self.needed(number, pool, true)?;
            found = self.would(&set, false).is_ok().then_some(set);
        }
        if found.is_none() {
            let all = pool.iter().chain([&number]).copied().collect();
            let tried = &mut Search::default();
            found = self.without_what_cannot(Some(number), all, unloaded_too, tried);
        }
        let mut set = found?;
        self.leave_out_what_it_can(number, &mut set, unloaded_too);
        Some(set)
    }

    /// The quick part of that: it only looks at what refuses this one, and at what changes the same things again.
    fn close_by(
        &mut self,
        number: u64,
        pool: &BTreeSet<u64>,
        unloaded_too: bool,
    ) -> Option<BTreeSet<u64>> {
        let mut found = None;
        if !unloaded_too {
            let to_come = self.files_to_come();
            let ready = |n: &&u64| to_come.get(n).is_none_or(BTreeSet::is_empty);
            let ready = pool.iter().filter(ready).copied().collect();
            found = self.follow_refusals(number, &ready, unloaded_too);
        }
        // One that needs a recording by itself may still take away the need for it.
        found = found.or_else(|| self.follow_refusals(number, pool, unloaded_too));
        // A later one can change the same things again, so that together they need less than this one alone.
        found.or_else(|| {
            let ids = self.pending[&number].facts.iter().map(Fact::id).collect();
            let again = pool.iter().filter(|n| self.touches(**n, &ids));
            let pairs = again.map(|n| BTreeSet::from([number, *n]));
            let mut pairs = pairs.collect::<Vec<_>>().into_iter();
            pairs.find(|pair| self.would(pair, unloaded_too).is_ok())
        })
    }

    /// Whatever refuses says what's in the way, and so which changes to look at.
    fn follow_refusals(
        &mut self,
        number: u64,
        pool: &BTreeSet<u64>,
        unloaded_too: bool,
    ) -> Option<BTreeSet<u64>> {
        let mut set = BTreeSet::from([number]);
        let mut would = self.would(&set, unloaded_too);
        while let Err(stop) = would {
            let more = self.could_help(&stop, &set, pool);
            if more.is_empty() {
                return None;
            }
            // Often one of them is enough, and then the others can wait.
            let one_is_all = more.len() == 1;
            let mut last = None;
            let one = more.iter().find(|one| {
                let with = set.iter().chain([*one]).copied().collect();
                last.insert(self.would(&with, unloaded_too)).is_ok()
            });
            match one {
                Some(one) => drop(set.insert(*one)),
                None => set.extend(more),
            }
            // It's not tried twice: each try takes a while.
            would = match last {
                Some(last) if one_is_all || last.is_ok() => last,
                _ => self.would(&set, unloaded_too),
            };
        }
        Some(set)
    }

    /// Everything there is, less what can't come. It's how a recording that a later change takes away again stops
    /// mattering, whatever else is waiting for its own reasons. If leaving one thing out leads nowhere, it goes back
    /// and leaves out another, up to `TRIES` in all: looking at every way could take for ever. Until it
    /// first goes back, only real choices count: many can be waiting that have nothing to do with it. It also gives up before
    /// it has gone through more than `MOST_FACTS`, but it always tries everything there is once. What isn't found stays held.
    fn without_what_cannot(
        &mut self,
        number: Option<u64>,
        mut set: BTreeSet<u64>,
        unloaded_too: bool,
        search: &mut Search,
    ) -> Option<BTreeSet<u64>> {
        while !set.is_empty() && search.tries < TRIES && search.seen.insert(set.clone()) {
            let before = search.facts;
            search.facts += self.size(&set);
            if before > 0 && search.facts > MOST_FACTS {
                return None;
            }
            let stop = match search.failed.take() {
                Some(stop) => {
                    #[cfg(debug_assertions)]
                    self.still_says(&set, unloaded_too, &Err(stop.clone()));
                    stop
                }
                None => match self.would(&set, unloaded_too) {
                    Ok(()) => return Some(set),
                    Err(stop) => stop,
                },
            };
            let choices = self.to_leave_out(&stop, &set, number);
            if let [only] = &choices[..] {
                search.tries += usize::from(search.went_back);
                set.retain(|n| !only.contains(n));
                continue;
            }
            search.tries += 1;
            for leave in choices {
                if search.tries >= TRIES {
                    return None;
                }
                let less = { set.iter() }
                    .filter(|n| !leave.contains(n))
                    .copied()
                    .collect();
                let found = self.without_what_cannot(number, less, unloaded_too, search);
                if found.is_some() {
                    return found;
                }
                search.went_back = true;
            }
            return None;
        }
        None
    }

    /// Makes a try after all that was left out, to see that it says the same.
    #[cfg(debug_assertions)]
    fn still_says(&mut self, set: &BTreeSet<u64>, unloaded_too: bool, said: &Result<(), Stop>) {
        #[cfg(test)]
        let counted = (self.tries, self.facts);
        let now = self.would_now(set, unloaded_too);
        assert_eq!(now, *said, "it was tried just before");
        #[cfg(test)]
        {
            (self.tries, self.facts) = counted;
        }
    }

    /// What could be left out for the others to land, the likeliest first. Never `number`.
    fn to_leave_out(&self, stop: &Stop, set: &BTreeSet<u64>, number: Option<u64>) -> Vec<Vec<u64>> {
        let others = || set.iter().rev().copied().filter(|n| Some(*n) != number);
        let each_of = |ids: &HashSet<Id>| -> Vec<Vec<u64>> {
            let touching = others().filter(|n| self.touches(*n, ids));
            touching.map(|n| vec![n]).collect()
        };
        match stop {
            // Whatever else was made on that same copy of the record, or for what that made a node, can't land either.
            Stop::Needs { by, on, id } => {
                let of_set = self.newest_of(set);
                let newest = |id| {
                    of_set
                        .get(&id)
                        .copied()
                        .unwrap_or_else(|| self.newest_now(id))
                };
                let too = |n: &u64| {
                    // As in `Together::add`: what a later one of the set settles isn't done, so it needs nothing. A clip that's
                    // removed and brought back can stay in, or its undo would have nothing to undo.
                    let mut left =
                        { self.still_to_do_on(*n) }.filter(|(f, _)| newest(f.id()) <= *n);
                    n == by
                        || left.any(|(fact, of)| {
                            of.needs.is_some_and(|(_, _, by)| by == *on)
                                || matches!(fact, Fact::Set { .. })
                                    && fact.id() == *id
                                    && of.copy == *on
                                || self.cut_waits_for(*n, fact, newest, set).contains(on)
                        })
                };
                let all: Vec<u64> = others().filter(too).collect();
                if Some(*by) == number {
                    vec![]
                } else {
                    vec![all]
                }
            }
            // What brings the recording in goes before what only uses it, which may be fine with the one before.
            Stop::Loading { users, samples } => {
                let bring: Vec<u64> = others().filter(|n| self.brings(*n, samples)).collect();
                let bring = (!bring.is_empty()).then_some(bring);
                bring.into_iter().chain(each_of(users)).collect()
            }
            Stop::Refused(refusal) => {
                let mut choices = each_of(&refusal.id.into_iter().collect());
                let causes = refusal.causes.iter().filter_map(|c| c.id).collect();
                choices.extend(each_of(&causes));
                choices
            }
        }
    }

    fn could_help(&self, stop: &Stop, set: &BTreeSet<u64>, pool: &BTreeSet<u64>) -> Vec<u64> {
        let others = pool.iter().filter(|number| !set.contains(number));
        match stop {
            Stop::Needs { on, .. } => others.filter(|n| *n == on).copied().collect(),
            // Later ones can have put another recording there, or nothing.
            Stop::Loading { users, .. } => others
                .filter(|n| self.touches(**n, users))
                .copied()
                .collect(),
            Stop::Refused(refusal) => {
                let causes = refusal.causes.iter().filter_map(|c| c.id).collect();
                others
                    .filter(|n| self.touches(**n, &causes))
                    .copied()
                    .collect()
            }
        }
    }

    /// Whether a change makes one of these samples, or gives it another recording.
    fn brings(&self, number: u64, samples: &HashSet<Id>) -> bool {
        let facts = &self.pending[&number].facts;
        facts.iter().any(|fact| {
            let brings = match fact {
                Fact::Made(..) => true,
                Fact::Set { field, .. } => field.to_string() == "file",
                Fact::Gone(..) => false,
            };
            brings && samples.contains(&fact.id())
        })
    }

    fn touches(&self, number: u64, ids: &HashSet<Id>) -> bool {
        let facts = &self.pending[&number].facts;
        facts.iter().any(|fact| ids.contains(&fact.id()))
    }

    /// Takes out big pieces first, so a long list doesn't take long.
    fn leave_out_what_it_can(&mut self, number: u64, set: &mut BTreeSet<u64>, unloaded_too: bool) {
        let mut size = set.len() / 2;
        while size > 0 {
            let before = set.len();
            let others: Vec<u64> = set.iter().copied().filter(|n| *n != number).collect();
            for piece in others.chunks(size) {
                let less = set.iter().filter(|n| !piece.contains(n)).copied().collect();
                if self.would(&less, unloaded_too).is_ok() {
                    *set = less;
                }
            }
            // Leaving one out can make room to leave out another.
            if size > 1 || set.len() == before {
                size /= 2;
            }
        }
    }

    /// What's kept of the work on what's held, to put back after looking ahead.
    pub fn looks(&self) -> Looks {
        Looks(self.looks.clone(), self.rounds.clone())
    }

    pub fn put_looks_back(&mut self, looks: Looks) {
        (self.looks, self.rounds) = (looks.0, looks.1);
    }

    /// The changes that only a recording can help. Each does something nothing else that's waiting touches, and that is making
    /// a sample whose recording isn't loaded, or naming what only another of these changes makes. Whatever lands with
    /// them, that would still be missing.
    fn only_loading_helps(&self) -> BTreeSet<u64> {
        let mut on_each: HashMap<Id, usize> = HashMap::new();
        for fact in self.pending.values().flat_map(|change| &change.facts) {
            *on_each.entry(fact.id()).or_default() += 1;
        }
        let is_there = |id: Id| self.sound.get(id).is_some();
        let needs_loading = |id: Id, record: &Record| {
            let file = record.get("file").filter(|_| id.kind() == Kind::Sample);
            let is_to_come = matches!(file, Some(Value::Text(file)) if !self.loaded.contains(file));
            is_to_come && !is_there(id)
        };
        let (mut found, mut missing) = (BTreeSet::new(), HashSet::new());
        loop {
            let before = found.len();
            for number in self.pending.keys() {
                if found.contains(number) {
                    continue;
                }
                let is_missing =
                    |value: &Value| value.id().is_some_and(|named| missing.contains(&named));
                let mut alone = { self.still_to_do(*number) }.filter(|f| on_each[&f.id()] == 1);
                let is_stuck = alone.any(|fact| match fact {
                    Fact::Set { now, .. } => now.as_ref().is_some_and(is_missing),
                    Fact::Made(id, record) => {
                        needs_loading(*id, record) || record.fields().any(|(_, v)| is_missing(v))
                    }
                    Fact::Gone(..) => false,
                });
                if is_stuck {
                    let made = self.still_to_do(*number).filter_map(|fact| match fact {
                        Fact::Made(id, _) => Some(*id),
                        _ => None,
                    });
                    let made: Vec<Id> = made
                        .filter(|id| on_each[id] == 1 && !is_there(*id))
                        .collect();
                    missing.extend(made);
                    found.insert(*number);
                }
            }
            if found.len() == before {
                return found;
            }
        }
    }

    /// Whether the last `land` didn't get to all that a person has stuck. Another one goes on with the rest.
    pub fn is_behind(&self) -> bool {
        self.rounds.is_behind
    }

    /// So that all of it is looked at again.
    pub fn looks_from_the_start(&mut self) {
        self.changes();
    }

    /// The first of a person's that something can be found for, with what it needs. All of them take too long when many are stuck,
    /// so it stops after `MOST_FACTS` in all, but never before it has looked at one. `is_all` if these are all that's due.
    fn first_that_can(
        &mut self,
        mut persons: Vec<u64>,
        pool: &BTreeSet<u64>,
        is_all: bool,
    ) -> Option<(u64, BTreeSet<u64>)> {
        let rounds = &self.rounds;
        persons.retain(|number| !rounds.in_vain.contains(number));
        persons.sort_by_key(|number| {
            let looked = rounds.looked.get(number);
            (looked.is_some(), looked.filter(|_| rounds.is_behind))
        });
        for (n, number) in persons.into_iter().enumerate() {
            if n > 0 && self.tried.is_enough() {
                self.rounds.is_behind = true;
                return None;
            }
            self.rounds.count += 1;
            self.rounds.looked.insert(number, self.rounds.count);
            if let Some(set) = self.needed(number, pool, false) {
                return Some((number, set));
            }
            self.rounds.in_vain.insert(number);
        }
        if is_all {
            self.rounds.is_behind = false;
        }
        None
    }

    /// Lands what's due, all together if it can, or else in parts. A person's brings forward what it needs.
    /// Returns what landed, and what came forward for which. `is_all` if nothing else is due. If it takes long to find what a
    /// person's stuck changes need, some are left for the next time: see [`Landing::is_behind`].
    pub fn land(
        &mut self,
        due: &BTreeSet<u64>,
        is_all: bool,
        is_person: impl Fn(u64) -> bool,
    ) -> (Vec<Done>, Vec<(u64, u64)>) {
        let (mut left, mut done, mut forward) = (due.clone(), vec![], vec![]);
        let mut out: Option<BTreeSet<u64>> = None;
        self.tried.begins();
        let pending = &self.pending;
        self.rounds
            .looked
            .retain(|number, _| pending.contains_key(number));
        while !left.is_empty() {
            // All at once first: what one of them takes away, another may need or bring back.
            let stop = match self.try_land(&left, false) {
                Ok(landed) => {
                    done.push(landed);
                    left.clear();
                    break;
                }
                Err(stop) => stop,
            };
            // Many can be waiting for a recording each, and looking for what would help them all takes very long.
            if out.is_none() {
                let only_loading = out.insert(self.only_loading_helps());
                let before = left.len();
                left.retain(|number| !only_loading.contains(number));
                if left.len() < before {
                    continue;
                }
            }
            // What lands by itself isn't under the limit, so looking for that doesn't count.
            let facts = self.tried.facts;
            let (alone, stuck): (BTreeSet<u64>, BTreeSet<u64>) = { left.iter() }
                .copied()
                .partition(|number| self.would(&[*number].into(), false).is_ok());
            self.tried.facts = facts;
            // What can't land by itself looks for others while they're still there to land with. A person's can also
            // have what isn't due, once nothing that's due is left to help.
            // One long search for any of what's due that fits. Mostly it finds at once that there's nothing.
            // It begins with all of them, and those have just failed: nothing has landed since, and `left` is the same.
            let search = &mut Search {
                failed: Some(stop),
                ..Search::default()
            };
            let any = self.without_what_cannot(None, left.clone(), false, search);
            let some = stuck.iter().filter(|_| any.is_some());
            // Without this a larger part of them lands together, but at the same moment.
            let mut found = { some }.find_map(|number| {
                if self.tried.is_enough() {
                    return None;
                }
                let mut set = self.close_by(*number, &left, false)?;
                self.leave_out_what_it_can(*number, &mut set, false);
                Some((*number, set))
            });
            found = found.or_else(|| {
                let first = *alone.first()?;
                Some((first, [first].into()))
            });
            found = found.or_else(|| {
                let set = any?;
                Some((*set.first()?, set))
            });
            if found.is_none() {
                let can_help = |n: &&u64| out.as_ref().is_none_or(|out| !out.contains(n));
                let everything: BTreeSet<u64> =
                    self.pending.keys().filter(can_help).copied().collect();
                let persons = stuck.iter().copied().filter(|number| is_person(*number));
                found = self.first_that_can(persons.collect(), &everything, is_all);
            }
            let Some((number, set)) = found else {
                break;
            };
            let landed = self.try_land(&set, false);
            done.push(landed.expect("it was just tried"));
            self.changes();
            forward.extend(set.difference(&left).map(|other| (*other, number)));
            left = left.difference(&set).copied().collect();
        }
        if left.is_empty() && is_all {
            self.rounds = Rounds::default();
        }
        self.tried.is_on = false;
        if !self.rounds.is_behind {
            self.tried = Tried::default();
        }
        if !done.is_empty() {
            self.pass();
        }
        (done, forward)
    }

    /// Whether it lands by itself and can't make a difference to anything that's held: it only changes a number, a
    /// name or the like. That's most of what people do, and it should take no time however much is held.
    pub fn is_simple(&mut self, number: u64) -> bool {
        let mut facts = self.pending[&number].facts.iter();
        facts.all(changes_no_more_than_a_number)
            && !self.lets_a_swap_land(number)
            && !self.lets_a_cut_land(number)
            && self.would(&[number].into(), false).is_ok()
    }

    /// Whether it takes away a setting of a node that another change is still to make another type. That one may have no place for
    /// the setting, and wait until it's gone.
    fn lets_a_swap_land(&self, number: u64) -> bool {
        let facts = self.pending[&number].facts.iter();
        let mut cleared = facts.filter_map(|fact| match fact {
            Fact::Set { id, now: None, .. } if gives_a_setting(fact) => Some(*id),
            _ => None,
        });
        cleared.any(|node| {
            let mut waiting = self.pending.values().flat_map(|change| &change.facts);
            waiting.any(|fact| fact.id() == node && gives_a_type(fact).is_some())
        })
    }

    /// Whether the second part of a clip that was cut waits for this one, or for an older one that this one settles.
    fn lets_a_cut_land(&self, number: u64) -> bool {
        let sets = |number: u64| {
            let facts = self.pending.get(&number).into_iter();
            facts
                .flat_map(|change| &change.facts)
                .filter_map(|fact| match fact {
                    Fact::Set { id, field, .. } => Some((*id, *field)),
                    _ => None,
                })
        };
        // Many parts can wait for the same one, as when a bar is cleared on every track.
        let waited_for: BTreeSet<u64> = self
            .parts
            .values()
            .flat_map(|part| &part.on_it)
            .copied()
            .collect();
        waited_for.iter().any(|on| {
            *on == number || *on < number && sets(*on).any(|spot| sets(number).any(|s| s == spot))
        })
    }

    /// Asks what has to happen before this one can land, as things are now. With `keep`, what was found before stands
    /// for the time being, less what has gone.
    pub fn ask(&mut self, number: u64, keep: bool) {
        let before = self.looks.remove(&number);
        if let Some(look) = before.as_ref().filter(|look| !look.passed) {
            self.looks.insert(number, look.clone());
            return;
        }
        let found = before.and_then(|look| look.found).filter(|_| keep);
        let look = Look {
            newest: self.pending.keys().next_back().copied().unwrap_or(number),
            old: found.is_some(),
            found,
            passed: false,
        };
        self.looks.insert(number, look);
    }

    /// Forgets all that was worked out of what's held, so that it's worked out again, by the same changes as before.
    pub fn forget_what_was_found(&mut self) {
        for look in self.looks.values_mut() {
            (look.found, look.passed, look.old) = (None, false, false);
        }
    }

    pub fn has_found(&self, number: u64) -> bool {
        let look = self.looks.get(&number);
        look.is_some_and(|look| look.found.is_some())
    }

    /// Whether something has landed or been taken back since this was asked for.
    pub fn has_passed(&self, number: u64) -> bool {
        self.looks.get(&number).is_some_and(|look| look.passed)
    }

    /// Whether the answer is only one that was kept. If so, it's forgotten, and has to be worked out again.
    pub fn forget_old(&mut self, number: u64) -> bool {
        let look = self.looks.get_mut(&number).filter(|look| look.old);
        let is_old = look.is_some();
        if let Some(look) = look {
            (look.found, look.old) = (None, false);
        }
        is_old
    }

    /// Rule 5: what has to happen before this one can land. This is what can take some milliseconds.
    pub fn lacks(&mut self, number: u64) -> Lacks {
        if !self.looks.contains_key(&number) {
            self.ask(number, false);
        }
        let look = &self.looks[&number];
        let (found, newest) = (look.found.clone(), look.newest);
        let set = found.unwrap_or_else(|| {
            let then: BTreeSet<u64> = self.pending.range(..=newest).map(|(n, _)| *n).collect();
            // When a simple one lands, nobody is asked again. So it mustn't decide which of two that help is named.
            let mut but_simple = then.clone();
            but_simple.retain(|n| *n == number || !self.is_simple(*n));
            let mut set = self.needed(number, &but_simple, true);
            if set.is_none() && but_simple.len() < then.len() {
                set = self.needed(number, &then, true);
            }
            // Everything waiting always fits, because that's the song.
            let set = set.or_else(|| {
                let everything = self.pending.keys().copied().collect();
                self.needed(number, &everything, true)
            });
            set.expect("everything together is the song")
        });
        let set: BTreeSet<u64> = { set.into_iter() }
            .filter(|n| self.pending.contains_key(n))
            .collect();
        if let Some(look) = self.looks.get_mut(&number) {
            look.found = Some(set.clone());
        }
        let files = match self.together(&set) {
            Ok(together) => together
                .not_loaded(&together.facts())
                .into_values()
                .collect(),
            Err(_) => BTreeSet::new(),
        };
        let changes = set.into_iter().filter(|n| *n != number).collect();
        Lacks { changes, files }
    }

    /// The recordings each change brings in or starts to use that can't be heard yet, with those before it landed and
    /// none of those after it.
    pub fn files_to_come(&self) -> BTreeMap<u64, BTreeSet<Arc<str>>> {
        let files = self.files_of(|change| change.uses_recordings);
        debug_assert!(
            files == self.files_of(|_| true),
            "asking all of them says more"
        );
        files
    }

    /// The same, with nothing for the changes that aren't asked. What comes after the last that is makes no difference.
    fn files_of(&self, asks: impl Fn(&Pending) -> bool) -> BTreeMap<u64, BTreeSet<Arc<str>>> {
        let mut asked = self.pending.iter().filter(|(_, change)| asks(change));
        let last = asked.next_back().map(|(number, _)| *number);
        let mut so_far = BTreeSet::new();
        let mut together = Together::new(self);
        let mut files = BTreeMap::new();
        for (number, change) in &self.pending {
            let mut own = BTreeSet::new();
            if Some(*number) <= last {
                so_far.insert(*number);
                let added = together.add(*number, change, &so_far);
                debug_assert!(added.is_ok(), "they were made in this order");
                if asks(change) {
                    own = together.not_loaded(&change.facts).into_values().collect();
                }
            }
            files.insert(*number, own);
        }
        files
    }

    /// Of these fields, those that a change still waits to set to what the song has. A person who sets them to that has to be
    /// heard at once. Not those of something that isn't there yet, or that a swap which waits makes another type: what's heard is
    /// another thing then, and setting it would bring all of that forward. The same goes for a trigger whose new source isn't there yet.
    pub fn waits_for_the_same(&self, song: &Records, fields: &[(Id, &str)]) -> Vec<(Id, Field)> {
        let mut same = vec![];
        if fields.is_empty() {
            return same;
        }
        for (number, change) in &self.pending {
            for (fact, on) in change.facts.iter().zip(&change.on) {
                let Fact::Set { id, field, now, .. } = fact else {
                    continue;
                };
                let name = match fields.iter().any(|(of, _)| of == id) {
                    true => field.to_string(),
                    false => continue,
                };
                let is_the_songs = || {
                    song.get(*id)
                        .is_some_and(|has| has.get(&name) == now.as_ref())
                };
                let waits =
                    |number: Option<u64>| number.is_some_and(|n| self.pending.contains_key(&n));
                let is_it_that_sounds = || {
                    let node = is_for(song, fact).and_then(|node| self.is.get(&node));
                    // For where it's taken too: the two go together.
                    let source = song.value(*id, "from").and_then(|from| from.id());
                    let source = source.filter(|_| is_a_triggers(song, *id));
                    !waits(self.there.get(id).copied())
                        && !waits(node.map(|(_, by)| *by))
                        && !waits(source.and_then(|source| self.there.get(&source).copied()))
                };
                if fields.contains(&(*id, &name))
                    && gives_a_value(fact, on)
                    && is_the_songs()
                    && is_it_that_sounds()
                    && !self.is_left_alone(*number, fact)
                    && !same.contains(&(*id, *field))
                {
                    same.push((*id, *field));
                }
            }
        }
        same
    }

    /// The changes from before this one that are still to land, and that were made to set one of the same fields to the same.
    pub fn were_to_set_the_same(&self, facts: &[Fact], before: u64) -> Vec<u64> {
        let is_same = |fact: &Fact| {
            facts.iter().any(|one| match (one, fact) {
                (
                    Fact::Set { id, field, now, .. },
                    Fact::Set {
                        id: its,
                        field: of,
                        now: to,
                        ..
                    },
                ) => (id, field, now) == (its, of, to),
                _ => false,
            })
        };
        let older = self.pending.range(..before);
        let older = older.filter(|(_, change)| change.facts.iter().any(is_same));
        older.map(|(number, _)| *number).collect()
    }

    /// Changes that are still to land, from before this one, that these facts gave the value they were made for. Or that
    /// they made or removed the same thing as.
    pub fn heard_early(&self, facts: &[Fact], before: u64) -> Vec<u64> {
        let mut now: HashMap<Spot, &Value> = HashMap::new();
        let (mut made, mut gone) = (HashSet::new(), HashSet::new());
        for fact in facts {
            match fact {
                Fact::Set {
                    id,
                    field,
                    now: Some(value),
                    ..
                } => {
                    now.insert((*id, Some(*field)), value);
                }
                Fact::Made(id, record) => {
                    made.insert(*id);
                    now.extend(record.fields().map(|(f, value)| ((*id, Some(f)), value)));
                }
                Fact::Gone(id, _) => drop(gone.insert(*id)),
                Fact::Set { .. } => {}
            }
        }
        let gives = |fact: &Fact| match fact {
            Fact::Set {
                id,
                field,
                now: Some(value),
                ..
            } => now.get(&(*id, Some(*field))) == Some(&value),
            Fact::Set { .. } => false,
            Fact::Made(id, _) => made.contains(id),
            Fact::Gone(id, _) => gone.contains(id),
        };
        let early = self.pending.range(..before);
        let early = early.filter(|(_, change)| change.facts.iter().any(gives));
        early.map(|(number, _)| *number).collect()
    }
}
