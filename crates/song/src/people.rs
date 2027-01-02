//! Everyone who has changed a song, and every agent that has looked at it. A change only has a permanent id, because
//! names can change.
use crate::Who;

/// Someone who works on a song: a person or an agent, which their id tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub who: Who,
    pub name: String,
    /// The names an agent had before, oldest first. They go on working. Always empty for a person: whoever changes their name
    /// may not want the old one passed on, and nobody looks a person up by it.
    pub before: Vec<String>,
    /// The oldest change an agent hasn't seen, or the number the next one gets if it has seen them all. 0 if that isn't known,
    /// and for a person.
    pub not_seen: u64,
    /// Up to this change it isn't known what an agent has seen, so there only what it's shown again counts. 0 if it's all known,
    /// which is usual, and for a person.
    pub unknown_up_to: u64,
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
/// people.agent(&juniper, "Juniper")?;
///
/// // It asks for another name, and the old one goes on working.
/// people.rename_agent(&juniper, "Bassist")?;
/// assert_eq!(people.agent_called("Juniper").unwrap().name, "Bassist");
/// assert!(people.agent(&Who::new("a2"), "Juniper").is_err());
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
    pub(crate) fn from_saved(mut all: Vec<Person>) -> People {
        // An older dawai kept a person's too.
        for person in all.iter_mut().filter(|person| person.who.is_person()) {
            person.before.clear();
        }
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
        self.put(who, name);
        Ok(())
    }

    /// Puts dawai itself in, and gives its id: it gives a song its folder's name, when somebody has renamed that in Finder. It's
    /// neither a person nor an agent, so nobody's undo takes it for their own. Its name isn't its id, or it'd count as unknown.
    pub fn dawai(&mut self) -> Who {
        let who = Who::new("d1");
        self.put(&who, "dawai");
        who
    }

    /// Puts an agent in. What it has seen isn't known until [`People::has_seen`] says so. One that's already there keeps what
    /// it has seen, and gets this name. Refused, with the reason, if someone else
    /// has it.
    pub fn agent(&mut self, who: &Who, name: &str) -> Result<(), String> {
        if !who.is_agent() {
            return Err(format!("{who} isn't an agent's id"));
        }
        self.is_free(who, name)?;
        self.put(who, name);
        Ok(())
    }

    /// Gives an agent another name. Its old ones go on working. Refused, with the reason, if someone else has it.
    pub fn rename_agent(&mut self, who: &Who, name: &str) -> Result<(), String> {
        self.is_free(who, name)?;
        if !who.is_agent() || self.get(who).is_none() {
            return Err(format!("there's no agent {who} in this song"));
        }
        self.put(who, name);
        Ok(())
    }

    /// An agent has seen every change before this number, but for those up to `unknown_up_to`: of these it isn't known.
    /// Neither number goes back.
    pub fn has_seen(&mut self, who: &Who, before: u64, unknown_up_to: u64) {
        let mut all = self.all.iter_mut();
        let person = all.find(|person| person.who == *who);
        if let Some(agent) = person.filter(|person| person.who.is_agent())
            && (agent.not_seen < before || agent.unknown_up_to < unknown_up_to)
        {
            agent.not_seen = agent.not_seen.max(before);
            agent.unknown_up_to = agent.unknown_up_to.max(unknown_up_to);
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
    fn put(&mut self, who: &Who, name: &str) {
        let name = name.to_string();
        match self.all.iter_mut().find(|person| person.who == *who) {
            Some(person) if person.name == name => return,
            Some(person) => {
                // One that goes back to an old name doesn't have it twice.
                person.before.retain(|before| *before != name);
                let old = std::mem::replace(&mut person.name, name);
                // Without a name that could be read, it was called by its id.
                if who.is_agent() && old != who.id() {
                    person.before.push(old);
                }
            }
            None => self.all.push(Person {
                who: who.clone(),
                name,
                before: vec![],
                not_seen: 0,
                unknown_up_to: 0,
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
    /// isn't known either.
    pub(crate) fn add_unknown(&mut self, who: &Who) {
        if self.get(who).is_none() {
            self.put(who, who.id());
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
        people.agent(&one, "Juniper").unwrap();
        people.agent(&two, "Moss").unwrap();
        people.rename_agent(&one, "Bassist").unwrap();
        for name in ["Juniper", "Bassist"] {
            assert_eq!(named(&people, name), Some("a1"));
            people.rename_agent(&two, name).unwrap_err();
            people.agent(&two, name).unwrap_err();
            people.agent(&Who::new("a3"), name).unwrap_err();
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
        people.agent(&one, "Anna").unwrap_err();
        assert_eq!(named(&people, "Anna"), None);
        // But a person brings theirs along, and the agent keeps its own.
        people.agent(&one, "Juniper").unwrap();
        people.person(&anna, "Juniper").unwrap();
        people.person(&one, "Juniper").unwrap_err();
        people.agent(&anna, "Fern").unwrap_err();
        assert_eq!(named(&people, "Juniper"), Some("a1"));
        assert!(people.get(&anna).unwrap().before.is_empty());
        people.rename_agent(&anna, "Fern").unwrap_err();
    }

    #[test]
    fn what_has_been_seen_stays_seen() {
        let mut people = People::default();
        let one = Who::new("a1");
        let seen = |people: &People| {
            let one = people.get(&Who::new("a1")).unwrap();
            (one.not_seen, one.unknown_up_to)
        };
        people.agent(&one, "Juniper").unwrap();
        for (before, unknown, now) in [
            (5, 0, (5, 0)),
            (3, 0, (5, 0)),
            (9, 8, (9, 8)),
            (7, 0, (9, 8)),
            (7, 8, (9, 8)),
        ] {
            people.has_seen(&one, before, unknown);
            assert_eq!(seen(&people), now);
        }
        // Coming back isn't a first look.
        people.agent(&one, "Juniper").unwrap();
        assert_eq!(seen(&people), (9, 8));
    }

    /// Only a new name or someone new can't wait. What changes nothing isn't written at all.
    #[test]
    fn it_says_what_cant_wait() {
        let mut people = People::default();
        let one = Who::new("a1");
        people.agent(&one, "Juniper").unwrap();
        let first = people.edition();
        assert!(people.is_urgent_after(0));
        people.has_seen(&one, 6, 0);
        assert!(people.edition() > first && !people.is_urgent_after(first));
        let second = people.edition();
        people.has_seen(&one, 6, 0);
        people.agent(&one, "Juniper").unwrap();
        assert_eq!(people.edition(), second);
        people.rename_agent(&one, "Moss").unwrap();
        assert!(people.is_urgent_after(second));
    }
}
