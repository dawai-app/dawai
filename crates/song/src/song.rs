use crate::history::History;
use crate::words::what_it_did;
use crate::{Fact, Id, Kind, Nodes, Records, Refusal, Step, rules};
use std::fmt;
use std::sync::Arc;

/// The permanent id of a person or an agent. Their name is kept elsewhere, because it can change.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Who(Arc<str>);

impl Who {
    pub fn new(id: &str) -> Who {
        Who(id.into())
    }

    pub fn id(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Several changes that are undone as one. It belongs to whoever makes its first change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Group(u64);

/// Who made a change, when, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct By {
    /// If a player made it, whoever started that player.
    pub who: Who,
    pub player: Option<Id>,
    /// Milliseconds since the start of 1970, UTC.
    pub date: i64,
    /// Where the song was.
    pub bar: i64,
    /// What an agent calls it, in its own words.
    pub title: Option<String>,
    pub group: Option<Group>,
}

impl By {
    pub fn new(who: &Who, date: i64, bar: i64) -> By {
        By {
            who: who.clone(),
            player: None,
            date,
            bar,
            title: None,
            group: None,
        }
    }
}

/// The one way a song changes: a list of small facts, done together or not at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Never used twice.
    pub number: u64,
    pub by: By,
    /// One line for a person, such as `Filter: cutoff 800 → 1200`.
    pub did: String,
    /// The changes this undoes, newest first. More than one when it undoes a group.
    pub undoes: Vec<u64>,
    /// In the order they were done.
    pub facts: Vec<Fact>,
}

/// A song and everything that was done to it.
///
/// ```
/// use song::*;
/// use std::sync::Arc;
///
/// let mut song = Song::new(Arc::new(Nodes::new(vec![])));
/// let anna = By::new(&Who::new("p1"), 0, 1);
///
/// let bass = song.new_id(Kind::Track);
/// let fields = [("name", "Bass".into()), ("colour", 4i64.into()), ("order", 3.0.into())];
/// song.edit(vec![Step::make(bass, fields)], anna.clone())?;
/// let change = song.edit(vec![Step::set(bass, "name", "Sub")], anna.clone())?.unwrap();
/// assert_eq!(song.change(change).unwrap().did, r#"Bass: name "Bass" → "Sub""#);
///
/// song.undo(change, anna.clone())?;
/// assert_eq!(song.records().get(bass).unwrap().get("name"), Some(&"Bass".into()));
///
/// let refused = song.edit(vec![Step::set(bass, "colour", 13i64)], anna).unwrap_err();
/// assert_eq!(
///     refused.to_string(),
///     "t3.colour: it can't be 13. It can be a whole number from 1 to 12."
/// );
/// # Ok::<(), Refusal>(())
/// ```
#[derive(Clone, Debug)]
pub struct Song {
    records: Records,
    history: History,
    /// Ids before this are from before the history, so nobody can make them any more.
    first_new: u64,
    next_id: u64,
    next_change: u64,
    next_group: u64,
}

impl Song {
    pub fn new(nodes: Arc<Nodes>) -> Song {
        let records = Records::new(nodes);
        let highest = records.iter().map(|(id, _)| id.number()).max();
        let next = highest.unwrap_or(0) + 1;
        Song {
            records,
            history: History::default(),
            first_new: next,
            next_id: next,
            next_change: 1,
            next_group: 1,
        }
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    /// An id for something about to be made. It's never given out again, even if it isn't used.
    /// A private try takes its ids here too.
    pub fn new_id(&mut self, kind: Kind) -> Id {
        let id = Id::new(kind, self.next_id);
        self.next_id += 1;
        id
    }

    pub fn new_group(&mut self) -> Group {
        self.next_group += 1;
        Group(self.next_group - 1)
    }

    /// Does every step or none, and returns the change's number. `None` if everything was already
    /// as asked, so there's nothing to undo.
    pub fn edit(&mut self, steps: Vec<Step>, by: By) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        for step in &steps {
            if let Step::Make { id, .. } = step {
                self.check_new(*id)?;
            }
        }
        let facts = self.records.edit(steps)?;
        if facts.is_empty() {
            return Ok(None);
        }
        let did = what_it_did(&self.records, &facts);
        Ok(Some(self.log(by, did, vec![], facts)))
    }

    /// Undoes a change by making a new one, and returns its number. If the change is in a group,
    /// everything in that group is undone. Undoing an undo is a redo.
    ///
    /// Refused if anyone has changed the same thing since, unless that has been undone too, or if
    /// the song wouldn't be valid.
    pub fn undo(&mut self, number: u64, by: By) -> Result<u64, Refusal> {
        self.check_by(&by)?;
        let mut undoes = vec![];
        let history = &self.history;
        let facts = self.records.change(|draft| {
            undoes = history.undo(draft, number)?;
            Ok(())
        })?;
        let did = self.what_undoing_did(&undoes);
        Ok(self.log(by, did, undoes, facts))
    }

    pub fn change(&self, number: u64) -> Option<&Change> {
        self.history.change(number)
    }

    /// Every change after this number, oldest first. From 0 it's all of them.
    pub fn since(&self, number: u64) -> impl DoubleEndedIterator<Item = &Change> {
        self.history.since(number)
    }

    /// What everyone else has done after this number.
    pub fn others_since(&self, who: &Who, number: u64) -> impl DoubleEndedIterator<Item = &Change> {
        self.since(number).filter(move |c| c.by.who != *who)
    }

    /// The newest change to touch a field. `None` if it's as it was before the history.
    pub fn last_changed(&self, id: Id, field: &str) -> Option<&Change> {
        let record = self.records.get(id)?;
        let field = rules::field(&self.records, id, record, field).ok()?;
        self.change(self.history.last_changed(id, field))
    }

    /// The change that made this record, or that last brought it back. `None` if it's from before
    /// the history, or isn't there.
    pub fn made_by(&self, id: Id) -> Option<&Change> {
        self.records.get(id)?;
        self.change(self.history.last_there(id))
    }

    /// The change that undid this one, if it's undone now.
    pub fn undone_by(&self, number: u64) -> Option<u64> {
        self.history.undone_by(number)
    }

    fn log(&mut self, by: By, did: String, undoes: Vec<u64>, facts: Vec<Fact>) -> u64 {
        let number = self.next_change;
        self.next_change += 1;
        self.history.add(Change {
            number,
            by,
            did,
            undoes,
            facts,
        });
        number
    }

    fn check_by(&self, by: &By) -> Result<(), Refusal> {
        if let Some(player) = by.player
            && (player.kind() != Kind::Player || self.records.get(player).is_none())
        {
            let wrong = format!("there's no player {player}");
            return Err(Refusal::new(wrong, "Name one that's in the song"));
        }
        let Some(group) = by.group else {
            return Ok(());
        };
        let fix = "Start a new group for your own changes";
        if group.0 >= self.next_group {
            return Err(Refusal::new("there's no such group", fix));
        }
        match self.history.owner(group) {
            Some(owner) if *owner != by.who => {
                let wrong = format!("that group belongs to {owner}");
                Err(Refusal::new(wrong, fix))
            }
            _ => Ok(()),
        }
    }

    /// Ids are never used again, even after an undo.
    fn check_new(&self, id: Id) -> Result<(), Refusal> {
        let wrong = if self.records.get(id).is_some() {
            "it's already there"
        } else if self.history.was_ever_there(id) || id.number() < self.first_new {
            "that id has been used before"
        } else if id.number() >= self.next_id {
            "that id hasn't been given out"
        } else {
            return Ok(());
        };
        Err(Refusal::new(wrong, "Take a new id for it").on(id))
    }

    /// Undoing an undo says what's back, instead of "undid the undoing of the undoing".
    fn what_undoing_did(&self, undoes: &[u64]) -> String {
        let (mut undoes, mut did) = (undoes, "undid");
        loop {
            let Some(change) = undoes.first().and_then(|n| self.change(*n)) else {
                return did.into();
            };
            if undoes.len() > 1 {
                let count = undoes.len();
                return format!("{did} {count} changes, the last of them {}", change.did);
            }
            if change.undoes.is_empty() {
                return format!("{did} change {}: {}", change.number, change.did);
            }
            undoes = &change.undoes;
            did = if did == "undid" {
                "brought back"
            } else {
                "undid"
            };
        }
    }
}
