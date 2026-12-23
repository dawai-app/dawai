//! Everyone who has changed a song, and every agent that has looked at it. A change only has a permanent id, because
//! names can change.
use crate::Who;

/// Someone who works on a song: a person or an agent, which their id tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub who: Who,
    pub name: String,
    /// The names they had before, oldest first. An agent's go on working.
    pub before: Vec<String>,
    /// The oldest change an agent hasn't seen, or the number the next one gets if it has seen them all. 0 for a person.
    pub not_seen: u64,
}

/// The people of one song. It's saved with the song, by
/// [`Saver::save_people`](crate::saving::Saver::save_people).
///
/// ```
/// use song::*;
///
/// let mut people = People::default();
/// people.person(&Who::new("p1"), "Anna")?;
/// let juniper = Who::new("a1");
/// people.agent(&juniper, "Juniper", 415)?;
///
/// // It asks for another name, and the old one goes on working.
/// people.rename_agent(&juniper, "Bassist")?;
/// assert_eq!(people.agent_called("Juniper").unwrap().name, "Bassist");
/// assert!(people.agent(&Who::new("a2"), "Juniper", 420).is_err());
/// # Ok::<(), String>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct People {
    all: Vec<Person>,
    /// One more each time anything changes, so whoever saves them can tell.
    edition: u64,
    /// The last edition that can't wait: with someone new, or another name.
    urgent: u64,
}

/// The same people, whatever happened to them on the way.
impl PartialEq for People {
    fn eq(&self, other: &People) -> bool {
        self.all == other.all
    }
}

impl People {
    pub(crate) fn from_saved(all: Vec<Person>) -> People {
        People {
            all,
            ..People::default()
        }
    }

    /// In the order they came.
    pub fn all(&self) -> &[Person] {
        &self.all
    }

    pub fn get(&self, who: &Who) -> Option<&Person> {
        self.all.iter().find(|person| person.who == *who)
    }

    /// The agent with this name, now or before. Nobody else can take it. Capitals count.
    pub fn agent_called(&self, name: &str) -> Option<&Person> {
        self.all.iter().find(|person| {
            let had = person.name == name || person.before.iter().any(|before| before == name);
            had && person.who.is_agent()
        })
    }

    /// Puts a person in, or gives them this name if they're there. It comes with them from outside the song, so it may be
    /// the name of an agent here, which keeps it. Refused only if this isn't a person's id.
    pub fn person(&mut self, who: &Who, name: &str) -> Result<(), String> {
        if !who.is_person() {
            return Err(format!("{who} isn't a person's id"));
        }
        self.put(who, name, 0);
        Ok(())
    }

    /// Puts an agent in. `next` is the number the next change gets, so everything before its first look counts as seen.
    /// One that's already there keeps what it has seen, and gets this name. Refused, with the reason, if someone else
    /// has it.
    pub fn agent(&mut self, who: &Who, name: &str, next: u64) -> Result<(), String> {
        if !who.is_agent() {
            return Err(format!("{who} isn't an agent's id"));
        }
        self.is_free(who, name)?;
        self.put(who, name, next);
        Ok(())
    }

    /// Gives an agent another name. Its old ones go on working. Refused, with the reason, if someone else has it.
    pub fn rename_agent(&mut self, who: &Who, name: &str) -> Result<(), String> {
        self.is_free(who, name)?;
        if !who.is_agent() || self.get(who).is_none() {
            return Err(format!("there's no agent {who} in this song"));
        }
        self.put(who, name, 0);
        Ok(())
    }

    /// An agent has seen every change before this number. What it has seen once stays seen.
    pub fn has_seen(&mut self, who: &Who, before: u64) {
        let mut all = self.all.iter_mut();
        let person = all.find(|person| person.who == *who);
        if let Some(agent) = person.filter(|person| person.who.is_agent())
            && agent.not_seen < before
        {
            agent.not_seen = before;
            self.edition += 1;
        }
    }

    fn is_free(&self, who: &Who, name: &str) -> Result<(), String> {
        let persons = |person: &&Person| person.who.is_person() && person.name == name;
        let has = self.all.iter().find(persons);
        match has.or(self.agent_called(name)) {
            Some(other) if other.who != *who => {
                Err(format!("someone else in this song has the name {name:?}"))
            }
            _ => Ok(()),
        }
    }

    /// Someone who's there keeps what they have seen.
    fn put(&mut self, who: &Who, name: &str, not_seen: u64) {
        let name = name.to_string();
        match self.all.iter_mut().find(|person| person.who == *who) {
            Some(person) if person.name == name => return,
            Some(person) => {
                // One that goes back to an old name doesn't have it twice.
                person.before.retain(|before| *before != name);
                let old = std::mem::replace(&mut person.name, name);
                // Without a name that could be read, it was called by its id.
                if old != person.name && old != who.id() {
                    person.before.push(old);
                }
            }
            None => self.all.push(Person {
                who: who.clone(),
                name,
                before: vec![],
                not_seen,
            }),
        }
        self.edition += 1;
        self.urgent = self.edition;
    }

    pub(crate) fn edition(&self) -> u64 {
        self.edition
    }

    /// Whether anything after this edition can't wait.
    pub(crate) fn is_urgent_after(&self, edition: u64) -> bool {
        self.urgent > edition
    }

    /// The newest edition that can't wait.
    pub(crate) fn urgent(&self) -> u64 {
        self.urgent
    }

    /// Those who are only known by their id. Nobody kept their name.
    pub fn unnamed(&self) -> impl Iterator<Item = &Person> {
        self.all
            .iter()
            .filter(|person| person.name == person.who.id())
    }

    /// Whoever changed the song and isn't here gets their id for a name, until they come back. What an agent had seen
    /// isn't known either, so nothing from this number on counts as seen.
    pub(crate) fn add_unknown(&mut self, who: &Who, not_seen: u64) {
        if self.get(who).is_none() {
            self.put(who, who.id(), if who.is_person() { 0 } else { not_seen });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named<'a>(people: &'a People, name: &str) -> Option<&'a str> {
        people.agent_called(name).map(|agent| agent.who.id())
    }

    #[test]
    fn old_names_go_on_working_and_nobody_else_takes_them() {
        let mut people = People::default();
        let [one, two] = ["a1", "a2"].map(Who::new);
        people.agent(&one, "Juniper", 1).unwrap();
        people.agent(&two, "Moss", 1).unwrap();
        people.rename_agent(&one, "Bassist").unwrap();
        for name in ["Juniper", "Bassist"] {
            assert_eq!(named(&people, name), Some("a1"));
            people.rename_agent(&two, name).unwrap_err();
            people.agent(&two, name, 9).unwrap_err();
            people.agent(&Who::new("a3"), name, 9).unwrap_err();
        }
        assert_eq!(people.get(&two).unwrap().name, "Moss");
        // Back to an old one, which it then only has once.
        people.rename_agent(&one, "Juniper").unwrap();
        assert_eq!(people.get(&one).unwrap().before, ["Bassist"]);
        assert_eq!(people.all().len(), 2);
        people.rename_agent(&Who::new("a3"), "Fern").unwrap_err();
    }

    #[test]
    fn a_persons_name_isnt_an_agents() {
        let mut people = People::default();
        let (anna, one) = (Who::new("p1"), Who::new("a1"));
        people.person(&anna, "Anna").unwrap();
        people.agent(&one, "Anna", 1).unwrap_err();
        assert_eq!(named(&people, "Anna"), None);
        // But a person brings theirs along, and the agent keeps its own.
        people.agent(&one, "Juniper", 1).unwrap();
        people.person(&anna, "Juniper").unwrap();
        people.person(&one, "Juniper").unwrap_err();
        people.agent(&anna, "Fern", 1).unwrap_err();
        assert_eq!(named(&people, "Juniper"), Some("a1"));
        assert_eq!(people.get(&anna).unwrap().before, ["Anna"]);
        people.rename_agent(&anna, "Fern").unwrap_err();
    }

    #[test]
    fn what_has_been_seen_stays_seen() {
        let mut people = People::default();
        let one = Who::new("a1");
        let seen = |people: &People| people.get(&Who::new("a1")).unwrap().not_seen;
        people.agent(&one, "Juniper", 5).unwrap();
        for (before, not_seen) in [(3, 5), (9, 9), (7, 9)] {
            people.has_seen(&one, before);
            assert_eq!(seen(&people), not_seen);
        }
        // Coming back isn't a first look.
        people.agent(&one, "Juniper", 50).unwrap();
        assert_eq!(seen(&people), 9);
    }

    /// Only a new name or someone new can't wait. What changes nothing isn't written at all.
    #[test]
    fn it_says_what_cant_wait() {
        let mut people = People::default();
        let one = Who::new("a1");
        people.agent(&one, "Juniper", 5).unwrap();
        let first = people.edition();
        assert!(people.is_urgent_after(0));
        people.has_seen(&one, 6);
        assert!(people.edition() > first && !people.is_urgent_after(first));
        let second = people.edition();
        people.has_seen(&one, 6);
        people.agent(&one, "Juniper", 7).unwrap();
        assert_eq!(people.edition(), second);
        people.rename_agent(&one, "Moss").unwrap();
        assert!(people.is_urgent_after(second));
    }
}
