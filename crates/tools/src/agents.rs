//! Who's asking. An agent is only known by the name it passes, never by its connection: those come and go, and one app
//! can have several agents.
//!
//! dawai keeps a list of its own, because a name has to work in every song. A song has its people too, and those go
//! first: it may come from another Mac.
use crate::{Refusal, random};
use serde_json::{Value, json};
use song::Who;
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An agent that called within this time is here.
const HERE: Duration = Duration::from_secs(10 * 60);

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

    /// The names of those that called in the last ten minutes.
    pub(crate) fn here(&self, now: Instant) -> Vec<String> {
        let all = self.all();
        let here = all.iter().filter(|agent| agent.lately(now).is_some());
        here.map(|agent| agent.name.clone()).collect()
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
                if let Some((at, ago)) = self.back(&mut all, me, people, now)? {
                    return Ok((all[at].asker(), Came::Back(ago)));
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
        };
        let asker = agent.asker();
        self.add(&mut all, agent)?;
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
        if let Some((at, _)) = self.back(&mut all, me, people, now)? {
            return Ok(all[at].asker());
        }
        a_name(me, people)?;
        Err(Refusal::new(
            format!("No agent has the name {me:?}"),
            "Pass the name `look` gave you. To take this one, call `look` with it as `me`",
        ))
    }

    /// Finds the one with this name and notes that it called. One that's only in the song joins the list. Gives its place
    /// there, and how long ago it called before this.
    fn back(
        &self,
        all: &mut Vec<Agent>,
        me: &str,
        people: &[Someone],
        now: Instant,
    ) -> Result<Option<(usize, Option<Duration>)>, Refusal> {
        let me = me.trim();
        let in_song = || people.iter().filter(|one| !one.is_person);
        let song = in_song().find(|one| has(&one.name, &one.before, |name| name == me));
        let song = song
            .or_else(|| in_song().find(|one| has(&one.name, &one.before, |name| same(name, me))));
        let place = |all: &[Agent], is: &dyn Fn(&Agent) -> bool| all.iter().position(is);
        let at = match song {
            Some(song) => match place(all, &|agent| agent.who == song.who) {
                Some(at) => at,
                None => {
                    let agent = Agent {
                        who: song.who.clone(),
                        name: song.name.clone(),
                        before: song.before.clone(),
                        called: None,
                    };
                    self.add(all, agent)?;
                    all.len() - 1
                }
            },
            None => {
                let exact = place(all, &|agent| {
                    has(&agent.name, &agent.before, |name| name == me)
                });
                let about = || {
                    place(all, &|agent| {
                        has(&agent.name, &agent.before, |name| same(name, me))
                    })
                };
                let Some(at) = exact.or_else(about) else {
                    return Ok(None);
                };
                at
            }
        };
        let ago = all[at].lately(now);
        all[at].called = Some(now);
        Ok(Some((at, ago)))
    }

    /// On disk first. If that fails, it isn't on the list either.
    fn add(&self, all: &mut Vec<Agent>, agent: Agent) -> Result<(), Refusal> {
        all.push(agent);
        (self.keep)(&written(all)).map_err(|e| {
            all.pop();
            Refusal::new(
                format!("dawai couldn't save your name: {e}"),
                "Try again. If it goes on, tell the person: the disk may be full",
            )
        })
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
        })
    });
    read.collect::<Option<_>>()
        .ok_or_else(|| "an agent in it has no id or name".into())
}

#[cfg(test)]
mod tests;
