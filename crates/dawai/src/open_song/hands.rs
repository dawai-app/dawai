//! Hands on knobs in the windows. What a hand does is heard at once and is one edit when it lets go. Which setting it holds is
//! the stage's to know. Here is which drag it is, and the quick way to the player.
use super::{Moves, OpenSong};
use kit::describe::find;
use song::{Fact, Hold, Id, Kind, Records, Setting, Step, Value, Who};
use speakers::State;
use stage::{Ask, Asked, Landed, Refused};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use translator::{node_id, number};

/// A node and which of its settings.
type Which = (Id, String);

/// The drags that are under way. Each has its own group, and can have many settings.
#[derive(Default)]
pub(super) struct Hands {
    /// The one that has each setting.
    on: BTreeMap<Which, Hand>,
    /// What another one, or an edit by a person, took from a drag. When that lets go it does nothing to these, and the rest of it is
    /// an edit as ever. By setting too: by the drag alone, a wrong knob would lose its change.
    lost: HashSet<(String, Which)>,
    /// The settings that what still rings couldn't be told of, because it hadn't kept up. While the song stands still no plan puts
    /// that right, so they're told again.
    owed: BTreeSet<Which>,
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

    /// A person has set these some other way since. A hand on just one of them has it again once it moves.
    pub(super) fn lose(&mut self, all: &[(Id, String)]) {
        for key in all {
            let group = self.on.remove(key).and_then(|hand| hand.ask.group);
            self.lost.extend(group.map(|group| (group, key.clone())));
        }
    }

    /// Where this drag left what it has besides these. A window names all of it each time. If it didn't, a hand would stay on.
    fn others_of(&self, group: Option<&String>, named: &[Which]) -> Vec<Step> {
        let its = |hand: &Hand| group.is_some() && hand.ask.group.as_ref() == group;
        let others = self.on.iter();
        let others = others.filter(|(which, hand)| its(hand) && !named.contains(which));
        others.map(|(_, hand)| hand.to.clone()).collect()
    }

    /// The hand of this drag is off this setting. Says whether that was its own, or nobody's.
    fn takes_off(&mut self, which: &Which, group: Option<&String>) -> bool {
        let is_lost = group.is_some_and(|g| self.lost.remove(&(g.clone(), which.clone())));
        if let Some(hand) = self.on.get(which) {
            if hand.ask.group.as_ref() != group {
                return false;
            }
            self.on.remove(which);
        }
        !is_lost
    }

    /// This drag is over, so nobody asks any more what it lost.
    fn is_over(&mut self, group: Option<&String>) {
        self.lost.retain(|(lost, _)| Some(lost) != group);
    }
}

/// The settings that the edits in this have set.
pub(super) fn set_in(landed: &Landed) -> Vec<Which> {
    let facts = landed.facts.iter().filter_map(|fact| match fact {
        Fact::Set { id, field, .. } => setting(*id, &field.to_string()),
        _ => None,
    });
    facts.collect()
}

impl OpenSong {
    /// See [`link::Dawai::turns`]. In a drag of several, what someone else has taken stays out until it's over: whoever moves five
    /// knobs isn't reaching for the one that another person holds. A drag of one takes it back. A node that was swapped for one with
    /// another unit stays out too, for as long as it's there: the window may still count in the old one.
    pub(super) fn hand_turns(&mut self, all: Vec<Step>, ask: Ask) -> Result<(), Refused> {
        let is = |wrong: &str| Refused::Stage {
            wrong: wrong.into(),
            fix: "Move a setting of a device that's in the song".into(),
        };
        let (several, group) = (all.len() > 1, ask.group.as_ref());
        let (mut moves, mut gone, mut is_out) = (vec![], None, false);
        // Before anything moves, so that all of it is refused or nothing.
        for to in all {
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
            let which = (*node, setting.to_string());
            let has_lost = |group: &String| {
                let lost = (group.clone(), which.clone());
                self.hands.lost.contains(&lost)
            };
            if several && group.is_some_and(has_lost) {
                is_out = true;
                continue;
            }
            let hand = self.hands.on.get(&which);
            let hand = hand.filter(|hand| hand.ask.group.as_ref() == group);
            let had = hand.is_some();
            let records = self.with_the_node(*node);
            let now_in = unit(records, *node, setting);
            if several && now_in.is_some() && hand.is_some_and(|hand| hand.unit != now_in) {
                // Swapped for one that has it in another unit. Its hand stays as it was, so letting go finds the swap too.
                is_out = true;
                continue;
            }
            match records.value(*node, field) {
                Some(Value::Number(_) | Value::Whole(_)) => {
                    let value = value.clone();
                    moves.push((which, value, to));
                }
                Some(_) if !had => return Err(is("there's no such number to move")),
                // Its device is gone, or was swapped for one without such a number.
                _ => gone = Some("there's no such number to move"),
            }
        }
        let tempo = self.stage.tempo();
        let (mut heard, mut moved) = (vec![], false);
        for (which, value, to) in moves {
            // One that isn't heard yet, because an agent's change that makes it still waits, comes forward when the hand lets go.
            let sounds = (self.stage).turns(which.0, &which.1, value.clone(), &ask.by.who);
            if !sounds && self.stage.song().records().get(which.0).is_none() {
                // A swap of it waited too, so the number is for a node that nobody will hear.
                gone = Some("it's gone from the song");
                continue;
            }
            moved = true;
            let hand = Hand {
                to,
                ask: ask.clone(),
                unit: unit(self.with_the_node(which.0), which.0, &which.1),
            };
            let before = self.hands.on.insert(which.clone(), hand);
            let before = before.and_then(|hand| hand.ask.group);
            if let Some(before) = before.filter(|before| Some(before) != group) {
                self.hands.lost.insert((before, which.clone()));
            }
            if let Some(group) = group {
                self.hands.lost.remove(&(group.clone(), which.clone()));
            }
            if sounds {
                heard.push((which, value));
            }
        }
        if !moved {
            return match gone.filter(|_| !is_out) {
                Some(gone) => Err(is(gone)),
                None => Ok(()),
            };
        }
        self.keep_the_news();
        if !heard.is_empty() {
            self.hears_now(&heard);
            self.hears_a_macros_tempo(tempo);
        }
        Ok(())
    }

    /// See [`link::Dawai::lets_go`]. If a node was swapped under the hand for one that has the setting in another unit, what the
    /// hand did before that is no edit, and the new node keeps its own value. The old one is held where the hand left it for as long
    /// as it's heard (#1335).
    ///
    /// Letting go never makes a jump by itself (#1206, #1228). So a number outside the range becomes the nearest one inside it: a
    /// node that was swapped in can have a smaller range. If the node is gone from the song, or the new one has no such setting,
    /// there's nothing to edit, and the hand keeps the setting where it left it. It does so too if the edit is refused.
    ///
    /// What's recorded is one edit, and the rest of the drag another.
    pub(super) fn hand_lets_go(
        &mut self,
        mut all: Vec<Step>,
        ask: Ask,
    ) -> Result<Option<Asked>, Refused> {
        let group = ask.group.clone();
        all.extend((self.hands).others_of(group.as_ref(), &set_by(&all)));
        let is_one = all.len() == 1;
        let (mut steps, mut recorded) = (vec![], vec![]);
        for mut to in all {
            let Step::Set { id, field, .. } = &to else {
                steps.push(to);
                continue;
            };
            let setting = field.strip_prefix("set.").unwrap_or(field).to_string();
            let which = (*id, setting);
            let now_in = unit(self.with_the_node(which.0), which.0, &which.1);
            let hand = self.hands.on.get(&which);
            let is_swapped = now_in.is_some() && hand.is_some_and(|hand| hand.unit != now_in);
            if !self.hands.takes_off(&which, group.as_ref()) {
                continue;
            }
            if is_swapped {
                // Someone else's hand can still be on the node that sounds, if this one came for the new node only.
                if let Some(who) = self.stage.hand_on(which.0, &which.1).cloned() {
                    self.holds_still(&[which], &who);
                }
                continue;
            }
            let of = about(self.stage.song().records(), which.0, &which.1);
            let Some(holds) = of.map(|of| of.holds) else {
                // One that nobody can have any more doesn't keep the others from their edit.
                if !self.stays_with(&which, &to, &ask) && is_one {
                    steps.push(to);
                }
                continue;
            };
            if let Step::Set { to: Some(to), .. } = &mut to {
                *to = nearest(holds, to);
                if self.stage.records_the_hand_on(which.0, &which.1) {
                    recorded.push((which, to.clone()));
                    continue;
                }
            }
            steps.push(to);
        }
        self.hands.is_over(group.as_ref());
        let (mut asked, mut wrong) = (None, None);
        if !recorded.is_empty() {
            match self.hands_let_go_recorded(&recorded, &ask) {
                Ok(went) => {
                    recorded.retain(|(which, _)| !went.held.contains(which));
                    let rest = recorded.into_iter();
                    let rest = rest.map(|((id, of), to)| Step::set(id, format!("set.{of}"), to));
                    steps.extend(rest);
                    asked = went.asked;
                }
                Err(refused) => wrong = Some(refused),
            }
        }
        if !steps.is_empty() {
            let (all, who) = (set_by(&steps), ask.by.who.clone());
            match self.edit(steps, ask) {
                Ok(edit) => asked = edit.or(asked),
                Err(refused) => {
                    self.holds_still(&all, &who);
                    wrong = wrong.or(Some(refused));
                }
            }
        }
        match wrong {
            Some(wrong) => Err(wrong),
            None => Ok(asked),
        }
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
    fn stays_with(&mut self, which: &Which, to: &Step, ask: &Ask) -> bool {
        let Step::Set {
            to: Some(value), ..
        } = to
        else {
            return false;
        };
        let (node, setting) = which;
        if (self.stage).turns(*node, setting, value.clone(), &ask.by.who) {
            self.hears_now(&[(which.clone(), value.clone())]);
        }
        self.holds_still(std::slice::from_ref(which), &ask.by.who)
    }

    /// The hand is off these without an edit, and what it was heard to do stays. Says whether it had any of them.
    pub(super) fn holds_still(&mut self, all: &[Which], who: &Who) -> bool {
        let mut had = false;
        for (node, setting) in all {
            if self.stage.hand_on(*node, setting) == Some(who) {
                self.stage.holds(*node, setting);
                had = true;
            }
        }
        if !had {
            return false;
        }
        self.keep_the_news();
        // The plans that come after this have it as well.
        self.sounds_different(self.stage.now().running);
        self.hand_over();
        true
    }

    /// See [`link::Dawai::gives_up`]. What somebody else has taken since is left alone.
    pub(super) fn hand_gives_up(&mut self, all: &[(Id, String)], ask: &Ask) {
        let bare = |field: &String| field.strip_prefix("set.").unwrap_or(field).to_string();
        let named = all.iter().map(|(node, field)| (*node, bare(field)));
        let mut all: Vec<Which> = named.collect();
        let group = ask.group.as_ref();
        all.extend(set_by(&self.hands.others_of(group, &all)));
        all.retain(|which| {
            let had = self.hands.on.contains_key(which);
            self.hands.takes_off(which, group) && had
        });
        self.hands.is_over(group);
        if !all.is_empty() {
            self.gives_up_on(&all);
        }
    }

    /// Every hand lets go where it is, for when the song is about to close. Each drag is one edit. One that's still down begins again.
    pub(crate) fn all_let_go(&mut self) {
        while let Some(Hand { to, ask, .. }) = self.hands.on.values().next().cloned() {
            // The rest of its drag goes with it. If it's refused there's nothing to keep.
            let _ = self.hand_lets_go(vec![to], ask);
        }
        self.records_no_more();
    }

    /// A turned macro can have moved the tempo from what it `was`. The player goes by that at once, and so does what rings.
    fn hears_a_macros_tempo(&mut self, was: f64) {
        self.follows_the_tempo(None);
        self.what_rings_goes_by(was, true);
    }

    fn gives_up_on(&mut self, all: &[Which]) {
        let tempo = self.stage.tempo();
        for (node, setting) in all {
            self.stage.gives_up(*node, setting);
        }
        self.sounds_different(self.stage.now().running);
        self.hand_over();
        self.what_rings_hears(all);
        self.what_rings_goes_by(tempo, true);
    }

    /// While the song stands still, a person has moved these settings, or put them back, and still plays with what rings.
    pub(super) fn what_rings_hears(&mut self, all: &[(Id, String)]) {
        if !all.is_empty() && self.is_told_to_what_rings(all) {
            self.rings_for_longer();
        }
    }

    /// What still rings hears these settings at once, by the same quick way as in a song that plays, and slides there. The next
    /// plan says the same. A node that's new or was swapped since isn't there before that. Says whether anything can ring.
    ///
    /// Every edit that lands comes here, an agent's too. That doesn't keep the device open: an agent that works all night would
    /// keep it from ever closing.
    pub(super) fn is_told_to_what_rings(&mut self, all: &[(Id, String)]) -> bool {
        if self.stage.is_playing() {
            return false;
        }
        let Some(heard) = &mut self.heard else {
            return false; // nothing rings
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
        true
    }

    /// Someone still plays with what rings, so the device stays open for another minute.
    pub(super) fn rings_for_longer(&self) {
        if let Moves::Speakers(speakers) = &self.moves
            && self.heard.is_some()
            && !self.stage.is_playing()
        {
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
            self.is_told_to_what_rings(&owed.into_iter().collect::<Vec<_>>());
            self.tells_what_rings_the_tempo_again();
        }
    }

    /// The same as [`what_rings_hears`](Self::what_rings_hears), after something that a person did: for what they `set` themselves,
    /// and for what landed. If a curve had a setting and they typed what's stored already, it's theirs now and nothing landed.
    pub(super) fn what_rings_follows(&mut self, set: Vec<(Id, String)>, landed: Option<&Landed>) {
        let mut all = set;
        if let Some(landed) = landed {
            all.extend(set_in(landed));
            all.extend(landed.settings.iter().cloned());
        }
        all.sort();
        all.dedup();
        self.what_rings_hears(&all);
    }

    /// The player has these with its next block, and so do the plans that are on their way to it. If it can't, or there's no room to
    /// ask it for all of them, it gets another plan, as after an edit, and that has the rest.
    pub(super) fn hears_now(&mut self, all: &[(Which, Value)]) {
        if !self.stage.is_playing() {
            let all: Vec<Which> = all.iter().map(|(which, _)| which.clone()).collect();
            return self.what_rings_hears(&all);
        }
        let sound = self.stage.sound();
        let mut told = true;
        for ((node, setting), value) in all {
            let is = sound.get(*node).and_then(|node| node.get("is"));
            let of = is.and_then(|is| find(is.text()?)?.setting(setting));
            let x = of.and_then(|of| number(of, value));
            told &= match (&mut self.heard, x) {
                (Some(heard), Some(x)) => heard.remote.turn(node_id(*node), setting, x).is_ok(),
                _ => false,
            };
        }
        if !told {
            self.sounds_different(self.stage.now().running);
            self.hand_over();
        }
    }
}
