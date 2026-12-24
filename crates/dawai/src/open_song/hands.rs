//! Hands on knobs in the windows. What a hand does is heard at once and is one edit when it lets go. Which setting it holds is
//! the stage's to know. Here is which drag it is, and the quick way to the player.
use super::OpenSong;
use kit::describe::find;
use song::{Id, Records, Step, Value};
use stage::{Ask, Asked, Refused};
use std::collections::{BTreeMap, HashSet};
use translator::{node_id, number};

/// The drags that are under way. Each has its own group.
#[derive(Default)]
pub(super) struct Hands {
    /// The one that has each setting.
    on: BTreeMap<(Id, String), Hand>,
    /// Those that another one, or an edit by a person, took their setting from. They do nothing when they let go.
    lost: HashSet<String>,
}

#[derive(Clone)]
struct Hand {
    /// Where it has the setting now.
    to: Step,
    ask: Ask,
    /// What that number is in. A swapped node keeps its id, and 30 % of one would be 30 dB of the next.
    unit: Option<&'static str>,
}

/// What a setting's numbers are in, on the node that's in the song now. The windows show that one, also before it's heard.
fn unit(records: &Records, node: Id, setting: &str) -> Option<&'static str> {
    let is = records.get(node)?.get("is")?.text()?;
    Some(records.nodes().get(is)?.setting(setting)?.unit)
}

impl Hands {
    /// The settings in these steps that a hand is on.
    pub(super) fn under(&self, steps: &[Step]) -> Vec<(Id, String)> {
        let set = steps.iter().filter_map(|step| match step {
            Step::Set { id, field, .. } => Some((*id, field.strip_prefix("set.")?.to_string())),
            _ => None,
        });
        set.filter(|key| self.on.contains_key(key)).collect()
    }

    /// A person has set these some other way since. The hands on them have them again once they move.
    pub(super) fn lose(&mut self, all: &[(Id, String)]) {
        for key in all {
            let hand = self.on.remove(key);
            self.lost.extend(hand.and_then(|hand| hand.ask.group));
        }
    }
}

impl OpenSong {
    /// See [`link::Dawai::turns`].
    pub(super) fn hand_turns(&mut self, to: Step, ask: Ask) -> Result<(), Refused> {
        let is = |wrong: &str| Refused::Stage {
            wrong: wrong.into(),
            fix: "Move a setting of a node that's in the song".into(),
        };
        let Step::Set {
            id: node,
            field,
            to: Some(value),
        } = &to
        else {
            return Err(is("a hand can only move a setting"));
        };
        let Some(setting) = field.strip_prefix("set.") else {
            return Err(is("a hand can only move a setting"));
        };
        let there = self.stage.song().records().value(*node, field);
        if !matches!(there, Some(Value::Number(_) | Value::Whole(_))) {
            return Err(is("there's no such number to move"));
        }
        let (node, setting, value) = (*node, setting.to_string(), value.clone());
        // One that isn't heard yet, because an agent's change that makes it still waits, comes forward when the hand lets go.
        let sounds = (self.stage).turns(node, &setting, value.clone(), &ask.by.who);
        self.keep_the_news();
        let group = ask.group.clone();
        let unit = unit(self.stage.song().records(), node, &setting);
        let hand = Hand { to, ask, unit };
        let before = (self.hands.on).insert((node, setting.clone()), hand);
        let before = before.and_then(|hand| hand.ask.group);
        if let Some(before) = before.filter(|before| Some(before) != group.as_ref()) {
            self.hands.lost.insert(before);
        }
        if let Some(group) = group {
            self.hands.lost.remove(&group);
        }
        if sounds {
            self.hears_now(node, &setting, &value);
        }
        Ok(())
    }

    /// See [`link::Dawai::lets_go`]. If the node was swapped under the hand for one that has the setting in another unit, what the
    /// hand did before that is left out, and the new node keeps its own value.
    pub(super) fn hand_lets_go(&mut self, to: Step, ask: Ask) -> Result<Option<Asked>, Refused> {
        let Step::Set { id, field, .. } = &to else {
            return self.edit(vec![to], ask);
        };
        let setting = field.strip_prefix("set.").unwrap_or(field).to_string();
        let node = *id;
        let now_in = unit(self.stage.song().records(), node, &setting);
        let hand = self.hands.on.get(&(node, setting.clone()));
        let is_swapped = now_in.is_some() && hand.is_some_and(|hand| hand.unit != now_in);
        if !self.takes_off(node, &setting, &ask) {
            return Ok(None);
        }
        if is_swapped {
            self.gives_up_on(node, &setting);
            return Ok(None);
        }
        let went = self.edit(vec![to], ask);
        if went.is_err() {
            self.gives_up_on(node, &setting);
        }
        went
    }

    /// See [`link::Dawai::gives_up`].
    pub(super) fn hand_gives_up(&mut self, node: Id, field: &str, ask: &Ask) {
        let setting = field.strip_prefix("set.").unwrap_or(field);
        let had = self.hands.on.contains_key(&(node, setting.to_string()));
        if self.takes_off(node, setting, ask) && had {
            self.gives_up_on(node, setting);
        }
    }

    /// Every hand lets go where it is, for when the song is about to close. One that's still down begins again.
    pub(crate) fn all_let_go(&mut self) {
        for Hand { to, ask, .. } in self.hands.on.values().cloned().collect::<Vec<_>>() {
            // If it's refused there's nothing to keep.
            let _ = self.hand_lets_go(to, ask);
        }
    }

    /// The hand of this drag is off. Says whether the setting was its own, or nobody's.
    fn takes_off(&mut self, node: Id, setting: &str, ask: &Ask) -> bool {
        let key = (node, setting.to_string());
        let is_lost = ask
            .group
            .as_ref()
            .is_some_and(|g| self.hands.lost.remove(g));
        if let Some(hand) = self.hands.on.get(&key) {
            if hand.ask.group != ask.group {
                return false;
            }
            self.hands.on.remove(&key);
        }
        !is_lost
    }

    fn gives_up_on(&mut self, node: Id, setting: &str) {
        self.stage.gives_up(node, setting);
        self.sounds_different(self.stage.now().running);
        self.hand_over();
    }

    /// The player has it with its next block, and so do the plans that are on their way to it. If it can't, it gets another plan,
    /// as after an edit.
    fn hears_now(&mut self, node: Id, setting: &str, value: &Value) {
        if !self.stage.is_playing() {
            return; // the next Play begins with it
        }
        let is = self.stage.sound().get(node).and_then(|node| node.get("is"));
        let of = is.and_then(|is| find(is.text()?)?.setting(setting));
        let x = of.and_then(|of| number(of, value));
        let told = match (&mut self.heard, x) {
            (Some(heard), Some(x)) => heard.remote.turn(node_id(node), setting, x).is_ok(),
            _ => false,
        };
        if !told {
            self.sounds_different(self.stage.now().running);
            self.hand_over();
        }
    }
}
