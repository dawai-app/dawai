//! Hands on knobs in the windows. What a hand does is heard at once and is one edit when it lets go. Which setting it holds is
//! the stage's to know. Here is which drag it is, and the quick way to the player.
use super::{Moves, OpenSong};
use kit::describe::find;
use mac::State;
use song::{Fact, Hold, Id, Kind, Records, Setting, Step, Value, Who};
use stage::{Ask, Asked, Landed, Refused};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use translator::{node_id, number};

/// The drags that are under way. Each has its own group.
#[derive(Default)]
pub(super) struct Hands {
    /// The one that has each setting.
    on: BTreeMap<(Id, String), Hand>,
    /// Those that another one, or an edit by a person, took their setting from. They do nothing when they let go.
    lost: HashSet<String>,
    /// The settings that what still rings couldn't be told of, because it hadn't kept up. While the song stands still no plan puts
    /// that right, so they're told again.
    owed: BTreeSet<(Id, String)>,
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
    Some(about(records, node, setting)?.unit)
}

/// What the song says of this setting, if the node has it.
fn about<'a>(records: &'a Records, node: Id, setting: &str) -> Option<&'a Setting> {
    let is = records.get(node)?.get("is")?.text()?;
    records.nodes().get(is)?.setting(setting)
}

/// The nearest number to this one that such a setting may have.
fn nearest(holds: Hold, value: &Value) -> Value {
    match (holds, value) {
        (Hold::Number { low, high }, Value::Number(x)) => x.clamp(low, high).into(),
        (Hold::Number { low, high }, Value::Whole(n)) => (*n as f64).clamp(low, high).into(),
        (Hold::Whole { low, high }, Value::Number(x)) => (x.round() as i64).clamp(low, high).into(),
        (Hold::Whole { low, high }, Value::Whole(n)) => (*n).clamp(low, high).into(),
        _ => value.clone(),
    }
}

/// Which setting of a node this field is, if it's one.
fn setting(id: Id, field: &str) -> Option<(Id, String)> {
    let setting = field.strip_prefix("set.")?;
    (id.kind() == Kind::Node).then(|| (id, setting.to_string()))
}

/// The settings of nodes that these steps set.
pub(super) fn set_by(steps: &[Step]) -> Vec<(Id, String)> {
    let set = steps.iter().filter_map(|step| match step {
        Step::Set { id, field, .. } => setting(*id, field),
        _ => None,
    });
    set.collect()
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
            fix: "Move a setting of a device that's in the song".into(),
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
        let there = self.with_the_node(*node).value(*node, field);
        if !matches!(there, Some(Value::Number(_) | Value::Whole(_))) {
            return Err(is("there's no such number to move"));
        }
        let (node, setting, value) = (*node, setting.to_string(), value.clone());
        // One that isn't heard yet, because an agent's change that makes it still waits, comes forward when the hand lets go.
        let tempo = self.stage.tempo();
        let sounds = (self.stage).turns(node, &setting, value.clone(), &ask.by.who);
        if !sounds && self.stage.song().records().get(node).is_none() {
            // A swap of it waited too, so the number is for a node that nobody will hear.
            return Err(is("it's gone from the song"));
        }
        self.keep_the_news();
        let group = ask.group.clone();
        let unit = unit(self.with_the_node(node), node, &setting);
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
            self.hears_a_macros_tempo(tempo);
        }
        Ok(())
    }

    /// See [`link::Dawai::lets_go`]. If the node was swapped under the hand for one that has the setting in another unit, what the
    /// hand did before that is no edit, and the new node keeps its own value. The old one is held where the hand left it for as long
    /// as it's heard (#1335).
    ///
    /// Letting go never makes a jump by itself (#1206, #1228). So a number outside the range becomes the nearest one inside it: a
    /// node that was swapped in can have a smaller range. If the node is gone from the song, or the new one has no such setting,
    /// there's nothing to edit, and the hand keeps the setting where it left it. It does so too if the edit is refused.
    pub(super) fn hand_lets_go(
        &mut self,
        mut to: Step,
        ask: Ask,
    ) -> Result<Option<Asked>, Refused> {
        let Step::Set { id, field, .. } = &to else {
            return self.edit(vec![to], ask);
        };
        let setting = field.strip_prefix("set.").unwrap_or(field).to_string();
        let node = *id;
        let now_in = unit(self.with_the_node(node), node, &setting);
        let hand = self.hands.on.get(&(node, setting.clone()));
        let is_swapped = now_in.is_some() && hand.is_some_and(|hand| hand.unit != now_in);
        if !self.takes_off(node, &setting, &ask) {
            return Ok(None);
        }
        if is_swapped {
            // Someone else's hand can still be on the node that sounds, if this one came for the new node only.
            if let Some(who) = self.stage.hand_on(node, &setting).cloned() {
                self.holds_still(node, &setting, &who);
            }
            return Ok(None);
        }
        let holds = about(self.stage.song().records(), node, &setting).map(|of| of.holds);
        if holds.is_none() && self.stays_with(node, &setting, &to, &ask) {
            return Ok(None);
        }
        if let (Some(holds), Step::Set { to: Some(to), .. }) = (holds, &mut to) {
            *to = nearest(holds, to);
            let to = to.clone();
            if let Some(went) = self.hand_lets_go_recorded(node, &setting, &to, &ask) {
                return went;
            }
        }
        let who = ask.by.who.clone();
        let went = self.edit(vec![to], ask);
        if went.is_err() {
            self.holds_still(node, &setting, &who);
        }
        went
    }

    /// The song as it will be, if this is in it. If not, what sounds: it's still heard until its removal lands.
    fn with_the_node(&self, node: Id) -> &Records {
        let song = self.stage.song().records();
        match song.get(node) {
            Some(_) => song,
            None => self.stage.sound(),
        }
    }

    /// The hand lets go of something that isn't in the song any more, and holds it there. Says whether it has it, or did when that
    /// went.
    fn stays_with(&mut self, node: Id, setting: &str, to: &Step, ask: &Ask) -> bool {
        let Step::Set {
            to: Some(value), ..
        } = to
        else {
            return false;
        };
        if self.stage.turns(node, setting, value.clone(), &ask.by.who) {
            self.hears_now(node, setting, value);
        }
        self.holds_still(node, setting, &ask.by.who)
    }

    /// The hand is off without an edit, and what it was heard to do stays. Says whether it had the setting.
    pub(super) fn holds_still(&mut self, node: Id, setting: &str, who: &Who) -> bool {
        if self.stage.hand_on(node, setting) != Some(who) {
            return false;
        }
        self.stage.holds(node, setting);
        self.keep_the_news();
        // The plans that come after this have it as well.
        self.sounds_different(self.stage.now().running);
        self.hand_over();
        true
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
        self.records_no_more();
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

    /// A turned macro can have moved the tempo from what it `was`. The player goes by that at once, and so does what rings.
    fn hears_a_macros_tempo(&mut self, was: f64) {
        self.follows_the_tempo(None);
        self.what_rings_goes_by(was);
    }

    fn gives_up_on(&mut self, node: Id, setting: &str) {
        let tempo = self.stage.tempo();
        self.stage.gives_up(node, setting);
        self.sounds_different(self.stage.now().running);
        self.hand_over();
        self.what_rings_hears(&[(node, setting.to_string())]);
        self.what_rings_goes_by(tempo);
    }

    /// While the song stands still, a person has moved these settings, or put them back. What still rings hears it at once, by the
    /// same quick way as in a song that plays, and slides there. The next Play brings a plan that says the same.
    ///
    /// Whatever else is changed meanwhile waits for that plan, so a node that's new or was swapped since isn't there yet.
    pub(super) fn what_rings_hears(&mut self, all: &[(Id, String)]) {
        if self.stage.is_playing() || all.is_empty() {
            return;
        }
        let Some(heard) = &mut self.heard else {
            return; // nothing rings
        };
        let sound = self.stage.sound();
        for ((node, setting), is) in all.iter().zip(self.stage.are_at(all)) {
            let kind = sound.get(*node).and_then(|node| node.get("is")?.text());
            // The number would mean something else to another kind of node: 90 % would be 90 dB.
            let is = is.filter(|_| kind.is_some() && heard.remote.kind_of(node_id(*node)) == kind);
            // There is such a setting then, and it's in range. So if it isn't taken, there's no room.
            let told = is.is_none_or(|is| heard.remote.turn(node_id(*node), setting, is).is_ok());
            if !told {
                self.hands.owed.insert((*node, setting.clone()));
            }
        }
        self.rings_for_longer();
    }

    /// Someone still plays with what rings, so the device stays open for another minute.
    pub(super) fn rings_for_longer(&self) {
        if let Moves::Speakers(speakers) = &self.moves {
            speakers.rest();
        }
    }

    /// Whether some of that has to be told again, and can be. Play brings a plan with everything in it. On a device that's closed or
    /// has another rate nothing rings, and nothing is taken in.
    pub(super) fn owes_what_rings(&self) -> bool {
        let Some(heard) = (self.heard.as_ref()).filter(|_| !self.stage.is_playing()) else {
            return false;
        };
        if self.hands.owed.is_empty() && !heard.told.owes_what_rings {
            return false;
        }
        match &self.moves {
            Moves::Speakers(speakers) => {
                matches!(speakers.state(), Some(State::Playing(device)) if device.rate == heard.rate)
            }
            _ => true,
        }
    }

    /// Tells it, each at the value it has by now.
    pub(super) fn tells_what_rings_again(&mut self) {
        if self.owes_what_rings() {
            let owed = std::mem::take(&mut self.hands.owed);
            self.what_rings_hears(&owed.into_iter().collect::<Vec<_>>());
            self.tells_what_rings_the_tempo_again();
        }
    }

    /// The same as [`what_rings_hears`](Self::what_rings_hears), after something that a person did: for what they `set` themselves,
    /// and for what landed. If a curve had a setting and they typed what's stored already, it's theirs now and nothing landed.
    pub(super) fn what_rings_follows(&mut self, set: Vec<(Id, String)>, landed: Option<&Landed>) {
        let mut all = set;
        if let Some(landed) = landed {
            let facts = landed.facts.iter().filter_map(|fact| match fact {
                Fact::Set { id, field, .. } => setting(*id, &field.to_string()),
                _ => None,
            });
            all.extend(facts.chain(landed.settings.iter().cloned()));
        }
        all.sort();
        all.dedup();
        self.what_rings_hears(&all);
    }

    /// The player has it with its next block, and so do the plans that are on their way to it. If it can't, it gets another plan,
    /// as after an edit.
    pub(super) fn hears_now(&mut self, node: Id, setting: &str, value: &Value) {
        if !self.stage.is_playing() {
            return self.what_rings_hears(&[(node, setting.to_string())]);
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
