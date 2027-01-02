use crate::lookup::{setting, settled};
use crate::places::{Places, place, placed_by};
use crate::sentence::{Before, Sides, full_name, short};
use crate::value::{Field, rounded};
use crate::{Hold, Id, Kind, Nodes, Part, Refusal, Value, Why, lookup, rules};
use std::borrow::Cow;
#[cfg(debug_assertions)]
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use time::Ticks;

#[cfg(debug_assertions)]
thread_local!(static READS: Cell<u64> = const { Cell::new(0) });

/// How many records this thread has been given so far, so a test can tell how much work something is without timing it. Only
/// there in builds for tests: what people get doesn't count.
#[cfg(debug_assertions)]
pub fn reads() -> u64 {
    READS.get()
}

#[inline]
fn count_read() {
    #[cfg(debug_assertions)]
    READS.set(READS.get() + 1);
}

/// One thing in a song: its fields. A setting is a field too, called `set.cutoff`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// In order, so two records that hold the same are equal.
    fields: Vec<(Field, Value)>,
}

impl Record {
    pub fn get(&self, field: &str) -> Option<&Value> {
        let found = self.fields.iter().find(|(f, _)| f.is(field));
        found.map(|(_, value)| value)
    }

    pub fn fields(&self) -> impl Iterator<Item = (Field, &Value)> {
        self.fields.iter().map(|(field, value)| (*field, value))
    }

    /// The record this one belongs to.
    pub fn owner(&self) -> Option<Id> {
        self.get("in").and_then(Value::id)
    }

    pub(crate) fn at(&self, field: Field) -> Option<&Value> {
        let found = self.fields.iter().find(|(f, _)| *f == field);
        found.map(|(_, value)| value)
    }

    pub(crate) fn put(&mut self, field: Field, value: Option<Value>) {
        match (self.fields.binary_search_by_key(&field, |f| f.0), value) {
            (Ok(n), Some(value)) => self.fields[n].1 = value,
            (Ok(n), None) => drop(self.fields.remove(n)),
            (Err(n), Some(value)) => self.fields.insert(n, (field, value)),
            (Err(_), None) => {}
        }
    }

    fn named(&self) -> impl Iterator<Item = Id> {
        self.fields.iter().filter_map(|(_, value)| value.id())
    }
}

/// One small thing a change did, with what was there before, so it can always be turned round.
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Set {
        id: Id,
        field: Field,
        was: Option<Value>,
        now: Option<Value>,
    },
    Made(Id, Record),
    Gone(Id, Record),
}

impl Fact {
    pub fn id(&self) -> Id {
        match self {
            Fact::Set { id, .. } | Fact::Made(id, _) | Fact::Gone(id, _) => *id,
        }
    }

    pub fn reversed(self) -> Fact {
        match self {
            Fact::Set {
                id,
                field,
                was,
                now,
            } => Fact::Set {
                id,
                field,
                was: now,
                now: was,
            },
            Fact::Made(id, record) => Fact::Gone(id, record),
            Fact::Gone(id, record) => Fact::Made(id, record),
        }
    }
}

/// One thing to do in an edit. Fields go by name, such as `at` or `set.cutoff`.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Make {
        id: Id,
        fields: Vec<(Cow<'static, str>, Value)>,
    },
    /// Without a value it clears the field. A setting goes back to its starting value.
    Set {
        id: Id,
        field: Cow<'static, str>,
        to: Option<Value>,
    },
    /// What's in it and what names it goes too.
    Remove(Id),
}

impl Step {
    pub fn make<F: Into<Cow<'static, str>>>(
        id: Id,
        fields: impl IntoIterator<Item = (F, Value)>,
    ) -> Step {
        let fields = fields.into_iter().map(|(name, value)| (name.into(), value));
        Step::Make {
            id,
            fields: fields.collect(),
        }
    }

    pub fn set(id: Id, field: impl Into<Cow<'static, str>>, to: impl Into<Value>) -> Step {
        Step::Set {
            id,
            field: field.into(),
            to: Some(to.into()),
        }
    }

    pub fn clear(id: Id, field: impl Into<Cow<'static, str>>) -> Step {
        Step::Set {
            id,
            field: field.into(),
            to: None,
        }
    }
}

/// Every record of a song, and who names whom. Whatever is done to it, it's always a valid song.
///
/// The song is one of these, and so is the copy that's sounding.
#[derive(Clone, Debug)]
pub struct Records {
    nodes: Arc<Nodes>,
    all: BTreeMap<Id, Record>,
    named_by: HashMap<Id, BTreeSet<Id>>,
    pub(crate) places: Places,
}

/// Whether they hold exactly the same.
impl PartialEq for Records {
    fn eq(&self, other: &Records) -> bool {
        self.all == other.all
    }
}

/// Whether what some facts did leaves the song valid.
pub(crate) type Fits = fn(&Records, &[Fact]) -> Result<(), Refusal>;

/// A name, and the ones to try after it while they're taken: `Filter`, `Filter 2`, `Filter 3`. One that ends in a space and a
/// number under 1,000 is counted on from there: `Bass 2`, `Bass 3`.
pub fn numbered(name: &str) -> impl Iterator<Item = String> {
    let counted = name.rsplit_once(' ').and_then(|(start, end)| {
        let is_number = (1..=3).contains(&end.len()) && end.bytes().all(|c| c.is_ascii_digit());
        Some((start, end.parse::<u32>().ok().filter(|_| is_number)?))
    });
    let (start, last) = counted.unwrap_or((name, 1));
    let start = start.to_string();
    let more = (last + 1..).map(move |n| format!("{start} {n}"));
    std::iter::once(name.to_string()).chain(more)
}

/// Where a clip begins and ends on the timeline, if it's there.
fn placed(clip: &Record) -> Option<(Ticks, Ticks)> {
    let time = |field| clip.get(field).and_then(Value::time);
    let (at, long) = (time("at")?, time("for")?);
    Some((at, Ticks(at.0.saturating_add(long.0))))
}

/// Two names are the same to a person if this is: `growl` is Growl.
pub fn plain_name(name: &str) -> String {
    name.replace('\u{a0}', " ").trim().to_lowercase()
}

impl Records {
    /// A new song: itself, the final mix, 120 beats a minute and 4/4, and what a new final mix is given
    /// besides its own nodes.
    ///
    /// Only for a new song. One that's opened is made from its own records, and only has to have what
    /// [`Records::check`] asks for: someone may have taken the rest out.
    pub fn new(nodes: Arc<Nodes>) -> Records {
        let mut records = Records::empty(nodes);
        let zero = || Value::Time(Ticks(0));
        let mut steps = vec![
            Step::make(Id::SONG, [("name", "Untitled".into())]),
            Step::make(
                Id::MAIN,
                [
                    ("name", "Master".into()),
                    ("colour", Value::Whole(1)),
                    ("order", Value::Number(0.0)),
                ],
            ),
            Step::make(
                Id::new(Kind::Tempo, 1),
                [
                    ("at", zero()),
                    ("bpm", Value::Number(120.0)),
                    ("then", "hold".into()),
                ],
            ),
            Step::make(
                Id::new(Kind::Signature, 2),
                [
                    ("at", zero()),
                    ("top", Value::Whole(4)),
                    ("bottom", Value::Whole(4)),
                ],
            ),
        ];
        steps.extend(records.nodes.own_nodes(Id::MAIN, 3));
        records.edit(steps).expect("a new song is valid");
        records.fill_the_final_mix();
        records
    }

    fn empty(nodes: Arc<Nodes>) -> Records {
        Records {
            nodes,
            all: BTreeMap::new(),
            named_by: HashMap::new(),
            places: Places::default(),
        }
    }

    /// Only its tempos and signatures, which name nothing else. For going back through how the bars were, without a copy of the
    /// whole song.
    pub fn only_the_bars(&self) -> Records {
        let mut records = Records::empty(self.nodes.clone());
        for kind in [Kind::Tempo, Kind::Signature] {
            for (id, record) in self.of(kind) {
                records.insert(id, record.clone());
            }
        }
        records
    }

    /// An opened song: exactly these records, if they're valid together. Nothing is added.
    pub(crate) fn from_saved(
        nodes: Arc<Nodes>,
        saved: Vec<(Id, Record)>,
    ) -> Result<Records, Refusal> {
        let mut records = Records::empty(nodes);
        for (id, record) in saved {
            if records.get(id).is_some() {
                return Err(Refusal::new("it's there twice", "Take one out").on(id));
            }
            records.insert(id, record);
        }
        records.take_whole_numbers();
        records.check()?;
        Ok(records)
    }

    /// Some programs write `800` for a number of 800. Where only a number fits, it is one. What a setting holds
    /// is only known once every record is there.
    fn take_whole_numbers(&mut self) {
        let mut numbers = vec![];
        for (id, record) in &self.all {
            for (field, value) in &record.fields {
                let Value::Whole(n) = value else { continue };
                let hold = if field.setting {
                    lookup::setting(self, id.kind(), record, field.name).map(|s| s.holds)
                } else {
                    match id.kind().info().field(field.name).map(|info| info.holds) {
                        Some(hold @ (Hold::ValueOf(_) | Hold::AmountFor { .. })) => {
                            lookup::settled(self, record, hold)
                        }
                        _ => None,
                    }
                };
                if let Some(Hold::Number { .. }) = hold {
                    numbers.push((*id, *field, *n as f64));
                }
            }
        }
        // None of these says what place something has, or names anything.
        for (id, field, x) in numbers {
            let record = self.all.get_mut(&id).expect("it was just there");
            record.put(field, Some(Value::Number(x)));
        }
    }

    /// Goes back to before these facts, without asking whether what's there then is valid: it was once.
    /// Refused if the song isn't as they left it.
    pub(crate) fn go_back(&mut self, facts: &[Fact]) -> Result<(), Refusal> {
        let mut back = facts.iter().rev().map(|fact| fact.clone().reversed());
        let work = |draft: &mut Draft| back.try_for_each(|fact| draft.put(fact));
        self.change_if(work, |_, _| Ok(())).map(drop)
    }

    /// Puts what a new song's final mix starts with between its level and its way out. The cable that
    /// joined those now goes into it, and one more goes on from it.
    fn fill_the_final_mix(&mut self) {
        let Some((info, name)) = self.nodes.on_a_new_final_mix() else {
            return;
        };
        let own = |part| self.own_node(Id::MAIN, part).expect("it was just made");
        let (level, out) = (own(Part::Level), own(Part::Out));
        let (cable, joined) = self.cables_from(level).next().expect("they're joined up");
        let into = *info.inputs.first().expect("sound goes through it");
        let highest = self.iter().map(|(id, _)| id.number()).max().unwrap_or(0);
        let node = Id::new(Kind::Node, highest + 1);
        let steps = vec![
            Step::make(
                node,
                [
                    ("in", Id::MAIN.into()),
                    ("is", info.id.into()),
                    ("name", name.into()),
                    ("on", true.into()),
                ],
            ),
            Step::set(cable, "to", node),
            Step::set(cable, "into", into),
            Step::make(
                Id::new(Kind::Cable, highest + 2),
                [
                    ("from", node.into()),
                    ("to", out.into()),
                    ("into", joined.get("into").expect("it's to a node").clone()),
                ],
            ),
        ];
        self.edit(steps).expect("a new song is valid");
    }

    pub fn nodes(&self) -> &Arc<Nodes> {
        &self.nodes
    }

    pub fn get(&self, id: Id) -> Option<&Record> {
        count_read();
        self.all.get(&id)
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// Never: a song always has its first records.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (Id, &Record)> {
        let all = self.all.iter().inspect(|_| count_read());
        all.map(|(id, record)| (*id, record))
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = (Id, &Record)> {
        let ids = Id::new(kind, 0)..=Id::new(kind, Id::LAST_NUMBER);
        let all = self.all.range(ids).inspect(|_| count_read());
        all.map(|(id, record)| (*id, record))
    }

    /// Every record that names this one, whether it's in it, cabled to it or uses it.
    pub fn naming(&self, id: Id) -> impl Iterator<Item = Id> {
        let named = self.named_by.get(&id).into_iter().flatten();
        named.inspect(|_| count_read()).copied()
    }

    /// Those of one kind, such as the notes in a clip.
    pub fn naming_of(&self, id: Id, kind: Kind) -> impl Iterator<Item = Id> {
        let ids = Id::new(kind, 0)..=Id::new(kind, Id::LAST_NUMBER);
        let named = self.named_by.get(&id).into_iter();
        let named = named.flat_map(move |by| by.range(ids.clone()));
        named.inspect(|_| count_read()).copied()
    }

    /// What it's called, for the kinds that have a name.
    pub fn name(&self, id: Id) -> Option<&str> {
        self.get(id)?.get("name")?.text()
    }

    /// Where the song ends, for playing, exporting and measuring: where a person or an agent has set it, or else where the last
    /// clip on the timeline does. Nothing if there's neither. **Whoever needs the song's end asks this.**
    pub fn ends_at(&self) -> Option<Ticks> {
        self.set_end().or_else(|| self.last_clip_ends())
    }

    /// The end that somebody has set. Nothing on the timeline plays after it: see [`Records::plays_at`].
    pub fn set_end(&self) -> Option<Ticks> {
        self.get(Id::SONG)?.get("end")?.time()
    }

    /// Where the last clip on the timeline ends, wherever the song does.
    pub fn last_clip_ends(&self) -> Option<Ticks> {
        let clips = self.of(Kind::Clip);
        clips.filter_map(|(_, clip)| Some(placed(clip)?.1)).max()
    }

    /// From where to where a clip on the timeline plays: up to its own end, or the song's if that's set earlier. Nothing for one
    /// in the grid, and for one that begins after the song's end.
    pub fn plays_at(&self, clip: Id) -> Option<(Ticks, Ticks)> {
        let (from, to) = placed(self.get(clip)?)?;
        let to = self.set_end().map_or(to, |end| end.min(to));
        (from < to).then_some((from, to))
    }

    /// Whether a clip is on the timeline, and nothing of it is heard there because the song ends before it.
    pub fn is_after_the_end(&self, clip: Id) -> bool {
        let placed = self.get(clip).and_then(placed);
        let end = self.set_end();
        placed.zip(end).is_some_and(|((from, _), end)| from >= end)
    }

    /// What a field holds, or for a setting nobody has set, its starting value.
    pub fn value(&self, id: Id, field: &str) -> Option<Value> {
        let record = self.get(id)?;
        record.get(field).cloned().or_else(|| {
            let name = field.strip_prefix("set.")?;
            lookup::setting(self, id.kind(), record, name)?
                .start
                .clone()
        })
    }

    /// What removing this would take, itself first: what's in it, what names it, and so on, and then
    /// any node that only sends sound on and is left with nowhere to send it. A node with a removed
    /// slice in one of its settings isn't here: it stays, and the setting is emptied.
    pub fn taken_with(&self, id: Id) -> Vec<Id> {
        let mut all = self.removed_with(id);
        let (mut seen, mut next) = (all.iter().copied().collect::<HashSet<_>>(), 0);
        while let Some(id) = all.get(next) {
            next += 1;
            let sender = self.get(*id).and_then(cable_from);
            if let Some(sender) = sender.filter(|s| !seen.contains(s))
                && self.has_nowhere_to_send(sender, &seen)
            {
                let more = self.removed_with(sender).into_iter();
                all.extend(more.filter(|id| seen.insert(*id)));
            }
        }
        all
    }

    /// Itself first, then what goes with it when it's removed.
    fn removed_with(&self, asked: Id) -> Vec<Id> {
        self.follow(asked, |id, by| {
            if id.kind().info().kept_while_used {
                // It takes only what's in it. Anything else that uses it keeps it here.
                self.all[&by].owner() == Some(id)
            } else if self.is_slice(id) {
                // The lines of a list that play it. But a sample doesn't go while a slice of it is used.
                asked == id && by.kind() == Kind::Entry
            } else {
                true
            }
        })
    }

    /// Itself first, then everything that names it, what names that, and so on.
    pub(crate) fn hanging_from(&self, id: Id) -> Vec<Id> {
        self.follow(id, |_, _| true)
    }

    fn follow(&self, id: Id, wanted: impl Fn(Id, Id) -> bool) -> Vec<Id> {
        let (mut all, mut seen, mut next) = (vec![id], HashSet::from([id]), 0);
        while let Some(&id) = all.get(next) {
            next += 1;
            all.extend(
                self.naming(id)
                    .filter(|by| wanted(id, *by) && seen.insert(*by)),
            );
        }
        all
    }

    /// Whether it's a slice of a sample, and not a line of a node's list.
    pub fn is_slice(&self, id: Id) -> bool {
        let owner = || self.get(id)?.owner();
        id.kind() == Kind::Entry && owner().is_some_and(|of| of.kind() == Kind::Sample)
    }

    /// One of the nodes a track always has.
    pub fn own_node(&self, track: Id, part: Part) -> Option<Id> {
        self.places.own(track, part).next()
    }

    /// The last node on the final mix, between its level and its way out, of the kind a new song is given
    /// there, such as a limiter. With it comes the setting that makes it louder, as
    /// [`Nodes::with_final_mix`] says. Nothing if there's none on the one way the sound takes there: where
    /// two or more cables go into a node's sound, there's no one way.
    ///
    /// It finds the node also when it's switched off, or when something moves that setting. Whoever asks
    /// looks at that.
    pub fn final_mix_louder(&self) -> Option<(Id, &'static str)> {
        let wanted = self.nodes.final_mix()?;
        let level = self.own_node(Id::MAIN, Part::Level)?;
        let mut at = self.own_node(Id::MAIN, Part::Out)?;
        let mut seen = HashSet::new();
        while seen.insert(at) && at != level {
            // Only what goes into its own sound, and not into its trigger or a setting.
            let sound = lookup::node(self, at)?.inputs.first().copied()?;
            let mut into = self.naming_of(at, Kind::Cable).filter_map(|cable| {
                let cable = self.get(cable)?;
                let here = cable.get("to")?.id()? == at && cable.get("into")?.text()? == sound;
                here.then(|| cable_from(cable))?
            });
            let (from, None) = (into.next()?, into.next()) else {
                return None;
            };
            if self.get(from)?.get("is")?.text()? == wanted.is {
                return Some((from, wanted.louder));
            }
            at = from;
        }
        None
    }

    pub(crate) fn cables_from(&self, id: Id) -> impl Iterator<Item = (Id, &Record)> {
        let cables = self.naming_of(id, Kind::Cable).map(|c| (c, &self.all[&c]));
        cables.filter(move |(_, cable)| cable_from(cable) == Some(id))
    }

    /// Whether this only sends sound on, and has no cable out except these.
    fn has_nowhere_to_send(&self, id: Id, except: &HashSet<Id>) -> bool {
        let only_sends_on = lookup::node(self, id).is_some_and(|n| n.only_sends_on);
        only_sends_on
            && self
                .cables_from(id)
                .all(|(cable, _)| except.contains(&cable))
    }

    /// Whether a track's sound reaches no other track: neither its own cables nor those of the
    /// nodes in it go to one. The final mix always goes out.
    pub fn goes_nowhere(&self, track: Id) -> bool {
        !self.leaves(track, |_, _, _| true)
            && track != Id::MAIN
            && track.kind() == Kind::Track
            && self.get(track).is_some()
    }

    /// The other tracks that a track's sound goes to, and whether it goes there after its mute and level. If that isn't
    /// certain it says `false`.
    pub fn goes_to(&self, track: Id) -> Vec<(Id, bool)> {
        let is_after = |cable: &Record| {
            let tap = cable.get("tap").and_then(Value::text);
            cable_from(cable) == Some(track) && tap == Some("after")
        };
        let mut all = vec![];
        self.leaves(track, |from, cable, to| {
            let after = match from == track {
                true => is_after(cable),
                // Through a send: what goes into that.
                false => {
                    let cables = self.naming_of(from, Kind::Cable).map(|c| &self.all[&c]);
                    let mut into = cables.filter(|c| cable_from(c) != Some(from)).peekable();
                    into.peek().is_some() && into.all(is_after)
                }
            };
            all.push((to, after));
            false
        });
        all
    }

    /// Goes through each cable from a track, or from a node in it, to another track, until `ends` says yes. It's given
    /// where the cable starts, the cable and the other track.
    fn leaves(&self, track: Id, mut ends: impl FnMut(Id, &Record, Id) -> bool) -> bool {
        let (mut from, mut next) = (vec![track], 0);
        while let Some(&id) = from.get(next) {
            next += 1;
            for (_, cable) in self.cables_from(id) {
                let to = cable.get("to").and_then(Value::id);
                let to = to.filter(|to| to.kind() == Kind::Track && *to != track);
                if to.is_some_and(|to| ends(id, cable, to)) {
                    return true;
                }
            }
            let inside = self.naming_of(id, Kind::Node);
            from.extend(inside.filter(|node| self.all[node].owner() == Some(id)));
        }
        false
    }

    /// The tracks that went somewhere, and don't any more because of these facts.
    pub fn left_going_nowhere(&self, facts: &[Fact]) -> Vec<Id> {
        // A cable that's gone or turned, or a node that went to another track with its cables.
        let could = facts.iter().filter(|fact| match fact {
            Fact::Gone(id, _) => id.kind() == Kind::Cable,
            Fact::Set { id, field, .. } => match id.kind() {
                Kind::Cable => field.is("from") || field.is("to"),
                Kind::Node => field.is("in"),
                _ => false,
            },
            Fact::Made(..) => false,
        });
        let mut could = could.map(Fact::id).peekable();
        if could.peek().is_none() {
            return vec![];
        }
        let sides = Sides::new(self, facts);
        let from = could.filter_map(|id| match id.kind() {
            Kind::Cable => sides.named(Before, id, "from"),
            _ => Some(id),
        });
        let mut tracks: Vec<Id> = from.filter_map(|id| sides.track(Before, id)).collect();
        tracks.sort();
        tracks.dedup();
        tracks.retain(|track| self.goes_nowhere(*track) && sides.went_somewhere(*track));
        tracks
    }

    /// Does what a change did, all or nothing. For the sounding copy: the song itself changes
    /// through [`Song::edit`](crate::Song::edit). Each fact has to start from what's there now.
    pub fn apply(&mut self, facts: Vec<Fact>) -> Result<(), Refusal> {
        self.land(facts)?;
        Ok(())
    }

    /// Does again what was done before, or goes back over it: for a file, and for whoever looks at how things were. It isn't asked
    /// what's only asked of something new, so a song from before there was such a rule still opens.
    pub fn apply_again(&mut self, facts: Vec<Fact>) -> Result<(), Refusal> {
        let work = |draft: &mut Draft| facts.into_iter().try_for_each(|fact| draft.put(fact));
        self.change_if(work, rules::check_again).map(drop)
    }

    fn land(&mut self, facts: Vec<Fact>) -> Result<Vec<Fact>, Refusal> {
        let done = self.change(|draft| facts.into_iter().try_for_each(|fact| draft.put(fact)));
        done.map_err(|refusal| refusal.or_what_decides(self))
    }

    /// Whether [`Records::apply`] would work, and if not, why not and what's in the way. Everything is
    /// left as it was. The causes are what to look for in the changes that are still waiting: something
    /// that has the place, that's still used, that isn't there yet, or that decides what's allowed.
    pub fn would_apply(&mut self, facts: &[Fact]) -> Result<(), Refusal> {
        let done = self.land(facts.to_vec())?;
        self.put_back(done);
        Ok(())
    }

    /// Does every step or none, and says what it did.
    pub(crate) fn edit(&mut self, steps: Vec<Step>) -> Result<Vec<Fact>, Refusal> {
        self.edit_if(steps, rules::check_edit)
    }

    /// These, once such steps are done. The rules aren't looked at, so it's only for working out what comes next in an
    /// edit that isn't whole yet: its later steps can be about what the first ones make.
    pub fn with(mut self, steps: Vec<Step>) -> Result<Records, Refusal> {
        self.in_a_draft(|draft| draft.steps(steps))?;
        Ok(self)
    }

    pub(crate) fn edit_if(&mut self, steps: Vec<Step>, fits: Fits) -> Result<Vec<Fact>, Refusal> {
        self.change_if(|draft| draft.steps(steps), fits)
    }

    /// The only way records change: `work` does something, then the rules look at all of it once.
    /// If either refuses, everything is put back.
    pub(crate) fn change(
        &mut self,
        work: impl FnOnce(&mut Draft) -> Result<(), Refusal>,
    ) -> Result<Vec<Fact>, Refusal> {
        self.change_if(work, rules::check)
    }

    pub(crate) fn change_if(
        &mut self,
        work: impl FnOnce(&mut Draft) -> Result<(), Refusal>,
        fits: Fits,
    ) -> Result<Vec<Fact>, Refusal> {
        let mut draft = Draft {
            records: self,
            facts: Vec::new(),
        };
        let result = work(&mut draft);
        let facts = draft.facts;
        match result.and_then(|()| fits(self, &facts)) {
            Ok(()) => Ok(facts),
            Err(mut refusal) => {
                // Named only once all is put back: until then nobody has looked at what's in there, and working out a
                // name from it could go wrong in ways of its own.
                self.put_back(facts.clone());
                refusal.name = refusal.id.and_then(|id| {
                    let there = full_name(self, &[], id, refusal.field.as_deref());
                    there.or_else(|| self.name_it_would_have(id, &facts))
                });
                Err(refusal)
            }
        }
    }

    /// What something would have been called that these facts made, and that's gone again. Only from names, because nothing
    /// else in the facts can be relied on.
    fn name_it_would_have(&self, id: Id, facts: &[Fact]) -> Option<String> {
        let made = |id| {
            facts.iter().find_map(|fact| match fact {
                Fact::Made(new, record) if *new == id => Some(record),
                _ => None,
            })
        };
        let get = |id| self.get(id).or_else(|| made(id));
        let record = made(id)?;
        let name = record.get("name")?.text()?;
        // New boxes can be in each other, so it isn't followed for ever.
        let up = std::iter::successors(record.owner(), |id| get(*id)?.owner());
        let mut up = up.take(facts.len() + self.all.len() + 1);
        let on = up.find(|id| [Kind::Track, Kind::Song].contains(&id.kind()));
        let track = on.filter(|id| id.kind() == Kind::Track);
        let track = track.and_then(|track| get(track)?.get("name")?.text());
        // Nobody has looked at how long they are.
        let (name, track) = (short(name), track.map(short));
        match (id.kind(), track) {
            (Kind::Clip, Some(track)) => Some(format!("\"{name}\" on {track}")),
            (Kind::Node, Some(track)) => Some(format!("{track} {name}")),
            (Kind::Node, None) if on.is_none() => None,
            (Kind::Node | Kind::Track, None) => Some(name),
            _ => None,
        }
    }

    /// Does this without looking whether the song is valid after it: for a draft, which is put back. A refusal here names
    /// nothing, because names can only be worked out from a song that's valid.
    pub(crate) fn in_a_draft(
        &mut self,
        work: impl FnOnce(&mut Draft) -> Result<(), Refusal>,
    ) -> Result<Vec<Fact>, Refusal> {
        let mut draft = Draft {
            records: self,
            facts: vec![],
        };
        let done = work(&mut draft);
        let facts = draft.facts;
        match done {
            Ok(()) => Ok(facts),
            Err(refusal) => {
                self.put_back(facts);
                Err(refusal)
            }
        }
    }

    /// What an edit does last, after all of its steps: a node that only sends sound on, and has nowhere left to, goes too.
    pub(crate) fn end_draft(&mut self, facts: Vec<Fact>) -> Vec<Fact> {
        let mut draft = Draft {
            records: self,
            facts,
        };
        // It only removes what's there, so it has nothing to refuse.
        let _ = draft.remove_what_sends_nowhere();
        draft.facts
    }

    /// The track something is on, in a box or not.
    pub fn track_of(&self, id: Id) -> Option<Id> {
        let up = std::iter::successors(Some(id), |id| self.get(*id)?.owner());
        // In a draft, boxes can be in each other, so it isn't followed for ever.
        let mut up = up.take(self.all.len() + 1);
        up.find(|id| id.kind() == Kind::Track)
    }

    /// This name, or with the next free number if it's taken: `Filter 2`, and after `Bass 2` that's `Bass 3`. Everything on a
    /// track shares its names, also what's in a box there. So do the tracks, macros, rows, samples and players of the song.
    /// `on` is anything on that track, or the song.
    pub fn free_name(&self, on: Id, name: &str) -> String {
        let on = self.track_of(on);
        let alone = [Kind::Track, Kind::Row, Kind::Sample, Kind::Player];
        let kinds = alone
            .into_iter()
            .chain([Kind::Node, Kind::Clip, Kind::Rack]);
        let all = kinds.flat_map(|kind| self.of(kind));
        let there = all.filter(|(id, _)| {
            let its = self.track_of(*id).filter(|_| !alone.contains(&id.kind()));
            its == on
        });
        let taken: HashSet<String> = there
            .filter_map(|(id, _)| Some(plain_name(self.name(id)?)))
            .collect();
        let free = numbered(name).find(|name| !taken.contains(&plain_name(name)));
        free.expect("the numbers never run out")
    }

    /// What a person calls something, with where it is, as in [`Cause::name`](crate::Cause::name). With a setting, such as
    /// `set.cutoff`, it's what that's called. The song has to be valid, so not in a draft.
    pub fn full_name(&self, id: Id, field: Option<&str>) -> Option<String> {
        full_name(self, &[], id, field)
    }

    pub(crate) fn put_back(&mut self, facts: Vec<Fact>) {
        for fact in facts.into_iter().rev() {
            self.put(&fact.reversed());
        }
    }

    /// Does what [`put_back`](Records::put_back) has just undone.
    pub(crate) fn put_again(&mut self, facts: &[Fact]) {
        facts.iter().for_each(|fact| self.put(fact));
    }

    /// Puts back the second of these, and then the first, which was done before it. Gives the facts that do both in one go,
    /// with only what's different in the end. What the second is about comes first.
    pub(crate) fn as_one(&mut self, first: Vec<Fact>, second: Vec<Fact>) -> Vec<Fact> {
        let mut seen = HashSet::new();
        let ids = second.iter().chain(&first).map(Fact::id);
        let ids = ids.filter(|id| seen.insert(*id));
        let after: Vec<_> = ids.map(|id| (id, self.get(id).cloned())).collect();
        self.put_back(second);
        self.put_back(first);
        let mut facts = vec![];
        for (id, after) in after {
            match (self.get(id), after) {
                (None, None) => {}
                (None, Some(made)) => facts.push(Fact::Made(id, made)),
                (Some(gone), None) => facts.push(Fact::Gone(id, gone.clone())),
                (Some(before), Some(after)) => {
                    let new = after.fields().map(|(field, _)| field);
                    let new = new.filter(|field| before.at(*field).is_none());
                    let fields = before.fields().map(|(field, _)| field).chain(new);
                    let sets = fields.map(|field| Fact::Set {
                        id,
                        field,
                        was: before.at(field).cloned(),
                        now: after.at(field).cloned(),
                    });
                    let differs =
                        |set: &Fact| !matches!(set, Fact::Set { was, now, .. } if was == now);
                    facts.extend(sets.filter(differs));
                }
            }
        }
        facts
    }

    /// What makes these the same as those, each thing once. All but what the song is called.
    pub(crate) fn to_become(&self, those: &Records) -> Vec<Fact> {
        let gone = self.all.iter().rev();
        let gone = gone.filter(|(id, _)| !those.all.contains_key(id));
        let mut facts: Vec<Fact> = gone
            .map(|(id, record)| Fact::Gone(*id, record.clone()))
            .collect();
        for (id, after) in &those.all {
            let Some(before) = self.all.get(id) else {
                facts.push(Fact::Made(*id, after.clone()));
                continue;
            };
            if before == after {
                continue;
            }
            let new = after.fields().map(|(field, _)| field);
            let new = new.filter(|field| before.at(*field).is_none());
            for field in before.fields().map(|(field, _)| field).chain(new) {
                let (was, now) = (before.at(field).cloned(), after.at(field).cloned());
                let is_its_name = *id == Id::SONG && field == Field::own("name");
                if was != now && !is_its_name {
                    let id = *id;
                    facts.push(Fact::Set {
                        id,
                        field,
                        was,
                        now,
                    });
                }
            }
        }
        facts
    }

    /// Checks the whole song from nothing, instead of only what changed.
    pub fn check(&self) -> Result<(), Refusal> {
        rules::check_all(self)
    }

    /// Whether what's kept about who names whom, and which places are taken, is the same as working it
    /// out again.
    #[doc(hidden)]
    pub fn lookups_are_right(&self) -> bool {
        let mut places = Places::default();
        for (id, record) in &self.all {
            if let Some(place) = place(&self.nodes, *id, record) {
                places.add(*id, place);
            }
        }
        let mut named_by: HashMap<Id, BTreeSet<Id>> = HashMap::new();
        for (id, record) in &self.all {
            for named in record.named() {
                named_by.entry(named).or_default().insert(*id);
            }
        }
        named_by == self.named_by && places == self.places
    }

    fn put(&mut self, fact: &Fact) {
        match fact {
            Fact::Set {
                id,
                field,
                was,
                now,
            } => {
                let record = self.all.get_mut(id).expect("it was looked up");
                let moves = placed_by(id.kind()).contains(field);
                if let Some(old) = moves.then(|| place(&self.nodes, *id, record)).flatten() {
                    self.places.remove(*id, old);
                }
                record.put(*field, now.clone());
                if let Some(new) = moves.then(|| place(&self.nodes, *id, record)).flatten() {
                    self.places.add(*id, new);
                }
                // It may still name the same record in another field.
                if let Some(old) = was.as_ref().and_then(Value::id)
                    && record.named().all(|named| named != old)
                {
                    self.unname(old, *id);
                }
                if let Some(new) = now.as_ref().and_then(Value::id) {
                    self.named_by.entry(new).or_default().insert(*id);
                }
            }
            Fact::Made(id, record) => self.insert(*id, record.clone()),
            Fact::Gone(id, record) => {
                self.all.remove(id);
                if let Some(place) = place(&self.nodes, *id, record) {
                    self.places.remove(*id, place);
                }
                for named in record.named() {
                    self.unname(named, *id);
                }
            }
        }
    }

    fn insert(&mut self, id: Id, record: Record) {
        for named in record.named() {
            self.named_by.entry(named).or_default().insert(id);
        }
        if let Some(place) = place(&self.nodes, id, &record) {
            self.places.add(id, place);
        }
        self.all.insert(id, record);
    }

    fn unname(&mut self, named: Id, by: Id) {
        if let Some(all) = self.named_by.get_mut(&named) {
            all.remove(&by);
            if all.is_empty() {
                self.named_by.remove(&named);
            }
        }
    }
}

/// Where a cable starts. Nothing else has a `from` that names a record.
fn cable_from(record: &Record) -> Option<Id> {
    record.get("from")?.id()
}

/// A change being made: what it has done so far.
pub(crate) struct Draft<'a> {
    pub records: &'a mut Records,
    pub facts: Vec<Fact>,
}

impl Draft<'_> {
    pub fn put(&mut self, fact: Fact) -> Result<(), Refusal> {
        let there = self.records.get(fact.id());
        let fits = match &fact {
            Fact::Set { field, was, .. } => there.is_some_and(|r| r.at(*field) == was.as_ref()),
            Fact::Made(..) => there.is_none(),
            Fact::Gone(_, record) => there == Some(record),
        };
        if !fits {
            let fix = "Make the change again from what's there now";
            let refusal = Refusal::new("it isn't as this change expects", fix);
            let (id, field) = match &fact {
                Fact::Set { id, field, .. } => (*id, Some(*field)),
                fact => (fact.id(), None),
            };
            let why = match (&fact, there) {
                (_, None) => Why::NotThere,
                (Fact::Made(..), _) => Why::InTheWay,
                _ => Why::ChangedSince,
            };
            let refusal = refusal
                .why(why)
                .about(self.records, vec![(id, field.into_iter().collect())]);
            return Err(match field {
                Some(field) => refusal.at(id, field),
                None => refusal.on(id),
            });
        }
        self.records.put(&fact);
        self.facts.push(fact);
        Ok(())
    }

    /// All steps of an edit, and what goes along at its end.
    fn steps(&mut self, steps: Vec<Step>) -> Result<(), Refusal> {
        let mut made = HashSet::new();
        for step in steps {
            if let Step::Make { id, .. } = &step
                && !made.insert(*id)
            {
                let refusal = Refusal::new(
                    "this edit makes it twice",
                    "Take a new id for each new record",
                );
                return Err(refusal.on(*id));
            }
            self.step(step)?;
        }
        self.remove_what_sends_nowhere()
    }

    pub fn step(&mut self, step: Step) -> Result<(), Refusal> {
        match step {
            Step::Make { id, fields } => self.make(id, fields),
            Step::Set { id, field, to } => self.set(id, &field, to),
            Step::Remove(id) => self.remove(id),
        }
    }

    fn make(&mut self, id: Id, fields: Vec<(Cow<str>, Value)>) -> Result<(), Refusal> {
        if self.records.get(id).is_some() {
            return Err(Refusal::new("it's already there", "Take a new id for it").on(id));
        }
        let mut record = Record::default();
        // What a node is decides which settings it has, so settings come last.
        let (settings, own): (Vec<_>, Vec<_>) = fields
            .into_iter()
            .partition(|(name, _)| name.starts_with("set."));
        for (name, value) in own.into_iter().chain(settings) {
            let field = rules::field(self.records, id, &record, &name)?;
            if record.at(field).is_some() {
                return Err(Refusal::new("it's given twice", "Give it once").at(id, name));
            }
            let value = self.tidy(id, field, value);
            record.put(field, Some(value));
        }
        // Only now is it all there: what a point's value may be hangs on its curve.
        let whole = record.fields().filter_map(|(field, value)| {
            let number = self.as_number(id, &record, field, value)?;
            Some((field, self.tidy(id, field, number)))
        });
        for (field, number) in whole.collect::<Vec<_>>() {
            record.put(field, Some(number));
        }
        self.put(Fact::Made(id, record))
    }

    fn set(&mut self, id: Id, name: &str, to: Option<Value>) -> Result<(), Refusal> {
        let record = self.there(id)?;
        // Something that's stored can always be cleared, even if the node has just become another
        // and no longer has it.
        let stored = record.fields().map(|(field, _)| field).find(|f| f.is(name));
        let field = match stored {
            Some(field) => field,
            None => rules::field(self.records, id, record, name)?,
        };
        let was = record.at(field).cloned();
        let now = to.map(|value| {
            let number = self.as_number(id, record, field, &value);
            self.tidy(id, field, number.unwrap_or(value))
        });
        if was == now {
            return Ok(());
        }
        self.put(Fact::Set {
            id,
            field,
            was,
            now,
        })
    }

    fn remove(&mut self, asked: Id) -> Result<(), Refusal> {
        self.there(asked)?;
        // The other way round, so that bringing it back makes each thing before what's in it.
        for id in self.records.removed_with(asked).into_iter().rev() {
            if id == asked && self.records.is_slice(id) {
                self.empty_what_plays(id)?;
            }
            let record = self.records.all[&id].clone();
            self.put(Fact::Gone(id, record))?;
        }
        Ok(())
    }

    /// A node with this slice in a setting stays, with nothing chosen there.
    fn empty_what_plays(&mut self, slice: Id) -> Result<(), Refusal> {
        let nodes: Vec<Id> = self.records.naming_of(slice, Kind::Node).collect();
        for id in nodes {
            let settings = self.records.all[&id].fields();
            let plays = settings.filter(|(_, value)| **value == Value::Id(slice));
            for field in plays.map(|(field, _)| field).collect::<Vec<_>>() {
                self.put(Fact::Set {
                    id,
                    field,
                    was: Some(slice.into()),
                    now: None,
                })?;
            }
        }
        Ok(())
    }

    /// Looks at the end of the edit, so that replacing a cable with another keeps what sent it.
    fn remove_what_sends_nowhere(&mut self) -> Result<(), Refusal> {
        let mut next = 0;
        while let Some(fact) = self.facts.get(next) {
            next += 1;
            let Fact::Gone(_, record) = fact else {
                continue;
            };
            if let Some(sender) = cable_from(record)
                && self.records.has_nowhere_to_send(sender, &HashSet::new())
            {
                self.remove(sender)?;
            }
        }
        Ok(())
    }

    fn there(&self, id: Id) -> Result<&Record, Refusal> {
        let fix = "Look at the song again for what's there";
        let missing = || {
            Refusal::new(format!("there's no {id}"), fix)
                .on(id)
                .why(Why::NotThere)
        };
        self.records.get(id).ok_or_else(missing)
    }

    /// A whole number, where a number goes, is that number. Many programs write 800.0 as 800.
    fn as_number(&self, id: Id, record: &Record, field: Field, value: &Value) -> Option<Value> {
        let Value::Whole(n) = value else { return None };
        let kind = id.kind();
        let hold = match field.setting {
            true => setting(self.records, kind, record, field.name)?.holds,
            false => kind.info().field(field.name)?.holds,
        };
        let takes = matches!(
            settled(self.records, record, hold)?,
            Hold::Number { .. } | Hold::Order
        );
        takes.then_some(Value::Number(*n as f64))
    }

    /// Rounds what the format says is rounded. An order isn't.
    fn tidy(&self, id: Id, field: Field, value: Value) -> Value {
        let own = id.kind().info().field(field.name).map(|f| f.holds);
        match value {
            Value::Number(x) if !field.setting && own == Some(Hold::Order) => {
                Value::Number(x + 0.0) // -0 becomes 0
            }
            Value::Number(x) => Value::Number(rounded(x)),
            value => value,
        }
    }
}
