use crate::history::History;
use crate::sentence::{Words, cut, what_an_undo_changed, what_changed};
use crate::{Fact, Id, Kind, Nodes, Records, Refusal, Step, Why, rules};
use std::collections::HashMap;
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

/// Several changes by one person that are undone as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The number of its first change. A name can be used again later, for another group.
    pub first: u64,
    /// What whoever made it calls it.
    pub name: Arc<str>,
    /// Which one of the group this is, from 1. A gap means that part of the group is missing.
    pub place: u64,
}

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
}

impl By {
    pub fn new(who: &Who, date: i64, bar: i64) -> By {
        By {
            who: who.clone(),
            player: None,
            date,
            bar,
            title: None,
        }
    }
}

/// The one way a song changes: a list of small facts, done together or not at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Never used twice.
    pub number: u64,
    pub by: By,
    /// An undo is never in one.
    pub group: Option<Group>,
    /// What it did, in dawai's words, to go after a person's name: `changed Bass Cutoff from 400 Hz
    /// to 900 Hz`. [`Change::shown_title`] is the one to show.
    pub title: String,
    /// One for each thing it changed, such as `Bass/Answer: 4 notes → 16`. At most ten, and then how
    /// many more there are.
    pub lines: Vec<String>,
    /// The changes this undoes, newest first. More than one when it undoes a group.
    pub undoes: Vec<u64>,
    /// In the order they were done.
    pub facts: Vec<Fact>,
}

impl Change {
    /// The agent's own title if it gave one, and otherwise dawai's.
    pub fn shown_title(&self) -> &str {
        self.by.title.as_deref().unwrap_or(&self.title)
    }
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
/// assert_eq!(song.change(change).unwrap().title, "renamed Bass to Sub");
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
    next_number: u64,
    /// The group each person's next change with a name goes in: the last change in it so far.
    groups: HashMap<(Who, Arc<str>), Group>,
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
            next_number: 1,
            groups: HashMap::new(),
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

    /// Does every step or none, and returns the change's number. `None` if everything was already
    /// as asked, so there's nothing to undo.
    pub fn edit(&mut self, steps: Vec<Step>, by: By) -> Result<Option<u64>, Refusal> {
        self.edit_in(None, steps, by)
    }

    /// The same, as part of a group. It's this person's own group, even if someone else uses the
    /// same name. Undoing a group ends it, and the name then starts a new one.
    pub fn edit_group(
        &mut self,
        group: &str,
        steps: Vec<Step>,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.edit_in(Some(group.into()), steps, by)
    }

    /// The next number from the one count that changes, cues and landings share. Never given out
    /// again.
    pub fn new_number(&mut self) -> u64 {
        self.next_number += 1;
        self.next_number - 1
    }

    fn edit_in(
        &mut self,
        group: Option<Arc<str>>,
        steps: Vec<Step>,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        for step in &steps {
            if let Step::Make { id, .. } = step {
                self.check_new(*id)?;
            }
        }
        let facts = self.records.edit(steps).map_err(|r| self.with_who(r))?;
        if facts.is_empty() {
            return Ok(None);
        }
        let words = what_changed(&self.records, &facts);
        let number = self.new_number();
        let group = group.map(|name| {
            let key = (by.who.clone(), name.clone());
            let last = self.groups.entry(key).or_insert(Group {
                first: number,
                name,
                place: 0,
            });
            last.place += 1;
            last.clone()
        });
        self.log(number, by, group, words, vec![], facts);
        Ok(Some(number))
    }

    /// Undoes a change by making a new one, and returns its number. If the change is in a group,
    /// this undoes everything in the group that isn't undone yet, and ends the group. Undoing an
    /// undo is a redo.
    ///
    /// Refused if anyone has changed the same thing since, unless that has been undone too, or if
    /// the song wouldn't be valid.
    pub fn undo(&mut self, number: u64, by: By) -> Result<u64, Refusal> {
        let group = self.history.with_its_group(number).to_vec();
        let targets = if group.is_empty() {
            vec![number]
        } else {
            group
        };
        let undo = self.undo_all(&targets, by)?;
        let first = targets[0];
        self.groups.retain(|_, group| group.first != first);
        Ok(undo)
    }

    /// Undoes just this change, and leaves the rest of its group as it is. For cancelling one that
    /// hasn't been heard yet.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<u64, Refusal> {
        self.undo_all(&[number], by)
    }

    fn undo_all(&mut self, targets: &[u64], by: By) -> Result<u64, Refusal> {
        self.check_by(&by)?;
        let mut undoes = vec![];
        let history = &self.history;
        let facts = self.records.change(|draft| {
            undoes = history.undo(draft, targets)?;
            Ok(())
        });
        let facts = facts.map_err(|r| self.with_who(r))?;
        let words = Words {
            title: self.title_of_undoing(&undoes),
            lines: what_an_undo_changed(&self.records, &facts),
        };
        let number = self.new_number();
        self.log(number, by, None, words, undoes, facts);
        Ok(number)
    }

    /// The first change of the group that this person's next change with this name goes in.
    pub fn group(&self, who: &Who, name: &str) -> Option<u64> {
        let group = self.groups.get(&(who.clone(), name.into()));
        group.map(|g| g.first)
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

    fn log(
        &mut self,
        number: u64,
        by: By,
        group: Option<Group>,
        words: Words,
        undoes: Vec<u64>,
        facts: Vec<Fact>,
    ) {
        self.history.add(Change {
            number,
            by,
            group,
            title: words.title,
            lines: words.lines,
            undoes,
            facts,
        });
    }

    /// The rules only know what's in the way. The history knows who made it, and when.
    fn with_who(&self, mut refusal: Refusal) -> Refusal {
        for cause in refusal.causes.iter_mut().filter(|c| c.change.is_none()) {
            let made = cause.id.and_then(|id| self.made_by(id));
            cause.change = made.map(|c| c.number);
            cause.who = made.map(|c| c.by.who.clone());
        }
        refusal
    }

    fn check_by(&self, by: &By) -> Result<(), Refusal> {
        if let Some(player) = by.player
            && (player.kind() != Kind::Player || self.records.get(player).is_none())
        {
            let wrong = format!("there's no player {player}");
            let refusal = Refusal::new(wrong, "Name one that's in the song");
            return Err(refusal.why(Why::NotThere));
        }
        Ok(())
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
    fn title_of_undoing(&self, undoes: &[u64]) -> String {
        let (mut undoes, mut did) = (undoes, "undid");
        loop {
            let Some(change) = undoes.first().and_then(|n| self.change(*n)) else {
                return format!("{did} an earlier change");
            };
            let (number, title) = (change.number, change.shown_title());
            if undoes.len() > 1 {
                let count = undoes.len();
                return cut(&format!(
                    "{did} {count} changes, the last of them #{number}: {title}"
                ));
            }
            if change.undoes.is_empty() {
                return cut(&format!("{did} #{number}: {title}"));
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
