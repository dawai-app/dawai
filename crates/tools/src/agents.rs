//! Who's asking. An agent is only known by the name it passes, never by its connection: those come and go, and one app
//! can have several agents.
//!
//! dawai keeps a list of its own, because a name has to work in every song. A song has its people too, and those go
//! first: it may come from another Mac.
use crate::{Refusal, again, random};
use serde_json::{Map, Value, json};
use song::Who;
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An agent that called within this time is here.
pub const HERE: Duration = Duration::from_secs(10 * 60);

/// How long a `hear` still says that the agent's newest edit was refused.
const UNHEARD: Duration = Duration::from_secs(2 * 60);

/// No agent reads a refusal and calls again this fast: a `hear` that comes this soon after one was sent with the edit.
const AT_ONCE: Duration = Duration::from_secs(1);

/// The longest name, in characters.
const LONGEST: usize = 40;

/// For agents that don't ask for one. After these they're numbered.
const NAMES: [&str; 24] = [
    "Juniper", "Marlow", "Sorrel", "Wren", "Moss", "Fern", "Rowan", "Hazel", "Linden", "Clover",
    "Aster", "Briar", "Heron", "Ember", "Willow", "Finch", "Sage", "Cedar", "Lark", "Thistle",
    "Maple", "Robin", "Laurel", "Alder",
];

/// Someone who works on the song that's open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Someone {
    pub who: Who,
    pub name: String,
    /// The names they had before. An agent's go on working.
    pub before: Vec<String>,
    pub is_person: bool,
}

/// Whoever has to be able to read what's said has it on disk when this returns.
type Keep = Box<dyn Fn(&str) -> io::Result<()> + Send + Sync>;

/// Every agent that ever connected to this dawai.
pub struct Agents {
    all: Mutex<Vec<Agent>>,
    keep: Keep,
}

#[derive(Clone)]
struct Agent {
    who: Who,
    name: String,
    before: Vec<String>,
    /// When it last called, if that was since dawai started.
    called: Option<Instant>,
    edits: Edits,
    /// Whether it was told that the song isn't being saved, and not yet that it is again.
    told_unsaved: bool,
}

/// What's known about an agent's edits since dawai started, so that `hear` can say what it left out. They're numbered in
/// the order they came, and may end in another.
#[derive(Clone, Default)]
struct Edits {
    asked: u64,
    working: Vec<u64>,
    /// The number of the newest that has ended, and when it was refused, if it was.
    ended: u64,
    refused: Option<Instant>,
    /// The number of the newest refused one that a `hear` has said, or that there's nothing to say about.
    told: u64,
    /// Those being worked on that only throw a try away.
    drops: Vec<u64>,
    /// The newest refused ones, for `again`.
    kept: Vec<again::Kept>,
}

impl Edits {
    fn newer_is_working(&self) -> bool {
        self.working.iter().any(|number| *number > self.ended)
    }
}

/// The one that's asking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asker {
    pub who: Who,
    pub name: String,
}

/// How a `look` begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    New,
    /// It has been here before. If that was in the last ten minutes, how long ago.
    Back(Option<Duration>),
}

impl Agents {
    /// `saved` is what `keep` was last given, if it ever was.
    pub fn new(
        saved: Option<&str>,
        keep: impl Fn(&str) -> io::Result<()> + Send + Sync + 'static,
    ) -> Result<Agents, String> {
        Ok(Agents {
            all: Mutex::new(saved.map_or(Ok(vec![]), read)?),
            keep: Box::new(keep),
        })
    }

    /// Whether any agent ever connected.
    pub fn any(&self) -> bool {
        !self.all().is_empty()
    }

    /// What each of them is called, and was before. For a song that knows only their ids.
    pub fn names(&self) -> Vec<Someone> {
        let all = self.all();
        let named = all.iter().map(|agent| Someone {
            who: agent.who.clone(),
            name: agent.name.clone(),
            before: agent.before.clone(),
            is_person: false,
        });
        named.collect()
    }

    /// Those that called in the last ten minutes, with the name dawai's own list has.
    pub(crate) fn here(&self, now: Instant) -> Vec<Asker> {
        let all = self.all();
        let here = all.iter().filter(|agent| agent.lately(now).is_some());
        here.map(Agent::asker).collect()
    }

    /// For a `look`: the agent with this name, or a new one with it, or a new one with a free name. It's on disk before
    /// this returns. `people` are the song's.
    pub(crate) fn come(
        &self,
        me: Option<&str>,
        people: &[Someone],
        now: Instant,
    ) -> Result<(Asker, Came), Refusal> {
        let mut all = self.all();
        let name = match me {
            Some(me) => {
                if let Some((asker, ago)) = self.back(&mut all, me, people, now)? {
                    return Ok((asker, Came::Back(ago)));
                }
                a_name(me, people)?
            }
            None => free_name(&all, people),
        };
        let id = random(8).map_err(|e| {
            Refusal::new(
                format!("dawai couldn't make an id for you: {e}"),
                "Try again",
            )
        })?;
        let agent = Agent {
            who: Who::new(&format!("a{id}")),
            name,
            before: vec![],
            called: Some(now),
            edits: Edits::default(),
            told_unsaved: false,
        };
        let asker = agent.asker();
        let new = all.iter().cloned().chain([agent]).collect();
        self.save(&mut all, new)?;
        Ok((asker, Came::New))
    }

    /// For every other tool: the agent with this name, which has to be there already.
    pub(crate) fn known(
        &self,
        me: &str,
        people: &[Someone],
        now: Instant,
    ) -> Result<Asker, Refusal> {
        let mut all = self.all();
        if let Some((asker, _)) = self.back(&mut all, me, people, now)? {
            return Ok(asker);
        }
        a_name(me, people)?;
        Err(Refusal::new(
            format!("No agent has the name {me:?}"),
            "Pass the name `look` gave you. To take this one, call `look` with it as `me`",
        ))
    }

    /// An edit of this agent's has come. Gives its number, for `ends_edit`.
    pub(crate) fn begins_edit(&self, who: &Who) -> u64 {
        let mut all = self.all();
        let agent = all.iter_mut().find(|agent| agent.who == *who);
        agent.map_or(0, |agent| {
            agent.edits.asked += 1;
            agent.edits.working.push(agent.edits.asked);
            agent.edits.asked
        })
    }

    /// That edit only throws a try away, which changes nothing that's measured: no `hear` says that it was refused.
    pub(crate) fn changes_nothing(&self, who: &Who, number: u64) {
        let mut all = self.all();
        if let Some(agent) = all.iter_mut().find(|agent| agent.who == *who) {
            agent.edits.drops.push(number);
        }
    }

    /// That edit has ended, and `refused` says when if it was refused.
    pub(crate) fn ends_edit(&self, who: &Who, number: u64, refused: Option<Instant>) {
        let mut all = self.all();
        let Some(agent) = all.iter_mut().find(|agent| agent.who == *who) else {
            return;
        };
        let edits = &mut agent.edits;
        edits.working.retain(|working| *working != number);
        let is_drop = edits.drops.contains(&number);
        edits.drops.retain(|drop| *drop != number);
        if number > edits.ended {
            // One before it that's still to be told stays so.
            let none_to_tell = edits.refused.is_none() || edits.told == edits.ended;
            edits.ended = number;
            edits.refused = refused;
            if is_drop && none_to_tell {
                edits.told = number;
            }
        }
    }

    /// What a `hear` that answers now says first, if an edit of this agent's isn't in it. That one was refused is said
    /// once: this counts as telling it.
    pub(crate) fn unheard(&self, who: &Who, now: Instant) -> Option<&'static str> {
        let mut all = self.all();
        let edits = &mut all.iter_mut().find(|agent| agent.who == *who)?.edits;
        let was_refused = edits
            .refused
            .is_some_and(|then| now.saturating_duration_since(then) <= UNHEARD);
        if was_refused && edits.told != edits.ended && !edits.newer_is_working() {
            edits.told = edits.ended;
            Some("Your last edit was refused, so it isn't in this.")
        } else if !edits.working.is_empty() {
            Some("An edit of yours isn't done yet, so it isn't in this.")
        } else {
            None
        }
    }

    /// Whether the agent's newest edit was refused since a call that came at `came` was sent, so that it can't have known.
    pub(crate) fn refused_since(&self, who: &Who, came: Instant) -> bool {
        let all = self.all();
        let edits = all.iter().find(|agent| agent.who == *who);
        edits.is_some_and(|agent| {
            let edits = &agent.edits;
            let lately = edits.refused.is_some_and(|then| then + AT_ONCE > came);
            lately && !edits.newer_is_working()
        })
    }

    /// Keeps a refused edit, and gives its refusal with how to go on from it. See [`again::keep`].
    pub(crate) fn keeps_edit(
        &self,
        who: &Who,
        number: u64,
        me: &str,
        edit: again::Refused,
        no: Refusal,
    ) -> Refusal {
        let mut all = self.all();
        match all.iter_mut().find(|agent| agent.who == *who) {
            Some(agent) => again::keep(&mut agent.edits.kept, number, me, edit, no),
            None => no,
        }
    }

    /// The edit that `sent` asks for with `again`. See [`again::mended`].
    pub(crate) fn mended(
        &self,
        who: &Who,
        song: u64,
        sent: &Map<String, Value>,
    ) -> Result<Map<String, Value>, Refusal> {
        let mut all = self.all();
        let agent = all.iter_mut().find(|agent| agent.who == *who);
        let mut none = vec![];
        let kept = agent.map_or(&mut none, |agent| &mut agent.edits.kept);
        again::mended(kept, song, sent)
    }

    /// As if its newest refusal had been two seconds earlier.
    #[cfg(test)]
    pub(crate) fn a_while_passes(&self, who: &Who) {
        let mut all = self.all();
        if let Some(agent) = all.iter_mut().find(|agent| agent.who == *who) {
            let then = agent.edits.refused.map(|then| then - 2 * AT_ONCE);
            agent.edits.refused = then;
        }
    }

    /// What this agent has to be told about saving, if anything. `why` is why the song can't be saved, if it can't.
    pub(crate) fn about_saving(&self, who: &Who, why: Option<&str>) -> Option<String> {
        let all = self.all();
        let told = all.iter().find(|agent| agent.who == *who)?.told_unsaved;
        match why {
            Some(why) if !told => Some(format!(
                "The song isn't being saved right now. {why} What's changed meanwhile is lost if dawai stops, so tell \
                 the person."
            )),
            None if told => Some("The song is being saved again.".into()),
            _ => None,
        }
    }

    /// That has reached it: `failing` is what it was told.
    pub(crate) fn told_about_saving(&self, who: &Who, failing: bool) {
        let mut all = self.all();
        if let Some(agent) = all.iter_mut().find(|agent| agent.who == *who) {
            agent.told_unsaved = failing;
        }
    }

    /// Finds the one with this name and notes that it called. Gives how long ago it called before this. One that's in the
    /// song has the name it has there: it may have got another on another Mac.
    fn back(
        &self,
        all: &mut Vec<Agent>,
        me: &str,
        people: &[Someone],
        now: Instant,
    ) -> Result<Option<(Asker, Option<Duration>)>, Refusal> {
        let me = me.trim();
        let song = by_name(people.iter().filter(|one| !one.is_person), me, |one| {
            (&one.name, &one.before)
        });
        let who = match song {
            Some(song) => song.who.clone(),
            None => match by_name(all.iter(), me, |agent| (&agent.name, &agent.before)) {
                Some(agent) => agent.who.clone(),
                None => return Ok(None),
            },
        };
        let song = people.iter().find(|one| one.who == who);
        if let Some(song) = song {
            let was_there = all.iter().any(|agent| agent.who == who);
            let learnt = self.learn(all, song);
            // One that's on disk already comes in, also with a full disk. Its new names are tried again next time.
            if !was_there {
                learnt?;
            }
        }
        let agent = all.iter_mut().find(|agent| agent.who == who);
        let agent = agent.expect("it's on the list, or has just joined it");
        let ago = agent.lately(now);
        agent.called = Some(now);
        let mut asker = agent.asker();
        if let Some(song) = song {
            asker.name.clone_from(&song.name);
        }
        Ok(Some((asker, ago)))
    }

    /// Takes in an agent that's in the song, or the names it has there and lacks here. So those work in other songs too.
    /// A name that another agent on the list has stays with that one.
    fn learn(&self, all: &mut Vec<Agent>, song: &Someone) -> Result<(), Refusal> {
        let mut new = all.clone();
        match new.iter().position(|agent| agent.who == song.who) {
            Some(at) => {
                for name in song.before.iter().chain([&song.name]) {
                    let is_there = |one: &Agent| has(&one.name, &one.before, |old| same(old, name));
                    if !new.iter().any(is_there) {
                        new[at].before.push(name.clone());
                    }
                }
                if new[at].before.len() == all[at].before.len() {
                    return Ok(());
                }
            }
            None => new.push(Agent {
                who: song.who.clone(),
                name: song.name.clone(),
                before: song.before.clone(),
                called: None,
                edits: Edits::default(),
                told_unsaved: false,
            }),
        }
        self.save(all, new)
    }

    /// On disk first. If that fails, the list stays as it was.
    fn save(&self, all: &mut Vec<Agent>, new: Vec<Agent>) -> Result<(), Refusal> {
        (self.keep)(&written(&new)).map_err(|e| {
            Refusal::new(
                format!("dawai couldn't save your name: {e}"),
                "Try again. If it goes on, tell the person: the disk may be full",
            )
        })?;
        *all = new;
        Ok(())
    }

    /// A fault while it was held can't have left it half changed.
    fn all(&self) -> MutexGuard<'_, Vec<Agent>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Agent {
    fn asker(&self) -> Asker {
        Asker {
            who: self.who.clone(),
            name: self.name.clone(),
        }
    }

    /// How long ago it called, if that's in the last ten minutes.
    fn lately(&self, now: Instant) -> Option<Duration> {
        let ago = now.saturating_duration_since(self.called?);
        (ago < HERE).then_some(ago)
    }
}

/// Capitals only matter if that tells two apart.
fn by_name<'a, T>(
    all: impl Iterator<Item = &'a T> + Clone,
    me: &str,
    names: impl Fn(&'a T) -> (&'a String, &'a Vec<String>),
) -> Option<&'a T> {
    let find = |is: &dyn Fn(&str) -> bool| {
        all.clone().find(|one| {
            let (name, before) = names(one);
            has(name, before, is)
        })
    };
    find(&|name| name == me).or_else(|| find(&|name| same(name, me)))
}

fn has(name: &str, before: &[String], is: impl Fn(&str) -> bool) -> bool {
    is(name) || before.iter().any(|name| is(name))
}

/// Capitals don't matter.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A name that an agent asks for, if it can have it. It's known that no agent has it.
fn a_name(me: &str, people: &[Someone]) -> Result<String, Refusal> {
    let me = me.trim();
    let other = "Pass another name to `look`, or call it without `me` to be given one";
    if me.is_empty() || me.chars().count() > LONGEST || me.chars().any(char::is_control) {
        let wrong = format!("A name has 1 to {LONGEST} characters, on one line");
        return Err(Refusal::new(wrong, other));
    }
    let mut persons = people.iter().filter(|one| one.is_person);
    if persons.any(|one| same(&one.name, me)) {
        return Err(Refusal::new(format!("{me:?} is a person's name"), other));
    }
    if same(me, "You") {
        let wrong = "\"You\" is what dawai's window calls the person";
        return Err(Refusal::new(wrong, other));
    }
    Ok(me.into())
}

fn free_name(all: &[Agent], people: &[Someone]) -> String {
    let taken = |name: &str| {
        let is = |other: &str| same(other, name);
        all.iter().any(|one| has(&one.name, &one.before, is))
            || people.iter().any(|one| has(&one.name, &one.before, is))
    };
    let numbered = (2..).flat_map(|n| NAMES.iter().map(move |name| format!("{name} {n}")));
    let mut names = NAMES.iter().map(|name| name.to_string()).chain(numbered);
    names.find(|name| !taken(name)).expect("they never run out")
}

fn written(all: &[Agent]) -> String {
    let agents = all
        .iter()
        .map(|agent| json!({"id": agent.who.id(), "name": agent.name, "before": agent.before}));
    format!("{:#}\n", json!({"agents": agents.collect::<Vec<_>>()}))
}

fn read(saved: &str) -> Result<Vec<Agent>, String> {
    let saved: Value = serde_json::from_str(saved).map_err(|e| format!("it isn't JSON: {e}"))?;
    let all = saved["agents"]
        .as_array()
        .ok_or("it has no list of agents")?;
    let read = all.iter().map(|agent| {
        let name = agent["name"].as_str()?.to_string();
        let before = agent["before"].as_array()?.iter();
        Some(Agent {
            who: Who::new(agent["id"].as_str()?),
            name,
            before: before
                .map(|name| Some(name.as_str()?.into()))
                .collect::<Option<_>>()?,
            called: None,
            edits: Edits::default(),
            told_unsaved: false,
        })
    });
    read.collect::<Option<_>>()
        .ok_or_else(|| "an agent in it has no id or name".into())
}

#[cfg(test)]
mod tests;
