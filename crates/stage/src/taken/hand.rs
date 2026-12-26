//! A person's hand on a setting: it takes it, moves it, and lets go. What it did is one edit then, and [`Stage::edit`] is told
//! of that by itself, so a typed value or a click on a switch is a turn too.
use super::{Line, Taker, has_curve, setting};
use crate::Stage;
use song::{Id, Step, Value, Who};

/// The settings of nodes that these steps set.
pub(crate) fn set_by(steps: &[Step]) -> Vec<(Id, String)> {
    let set = steps.iter().filter_map(|step| match step {
        Step::Set { id, field, .. } => Some((*id, field.strip_prefix("set.")?.to_string())),
        _ => None,
    });
    set.collect()
}

impl Stage {
    /// A hand is on this setting, and it's here now. It's no edit yet. It takes the setting from whatever had it, also from
    /// another hand. Says whether there is such a setting in what sounds.
    ///
    /// The number is for the node that's in the song, which is the one that windows show. While a swap waits, another one sounds.
    /// If that has the setting in another unit, nothing is heard of it yet. One that's gone from the song, but still heard because
    /// its removal waits, hears the hand too, if it has the setting in the unit that the song had last.
    pub fn turns(&mut self, node: Id, id: &str, to: Value, who: &Who) -> bool {
        let key = (node, id.to_string());
        let is_heard = match self.is_gone(node) {
            true => self.is_in_the_unit_it_went_with(node, id),
            false => self.is_in_the_songs_unit(node, id),
        };
        if !is_heard {
            return false;
        }
        let was_on = self.hand_on(node, id) == Some(who);
        let unit = setting(self.sound(), node, id).map(|setting| setting.unit);
        let over = self.is_over(&key);
        let line = self.taken.0.get(&key);
        let line = line.filter(|line| Some(line.means.unit) == unit && !over);
        // A turn before this one can still be waiting to land. That's no hold.
        let until_landed = line.is_some_and(|line| line.until_landed);
        let until_heard = line.is_some_and(|line| line.until_heard);
        let kept = line.map_or(vec![], |line| line.kept.clone());
        // The same hand, still on it since it took it.
        let is_held =
            |line: &&Line| matches!(line.by, Taker::Hand { on: Some(_), .. }) && line.who == *who;
        let took_it_at = line.filter(is_held).map(|line| line.told_at);
        let (before, edits) = match line {
            // What had it before any hand is kept once, whoever's hand comes next. If all turns are undone, that has it now.
            Some(
                line @ Line {
                    by: Taker::Hand { before, edits, .. },
                    ..
                },
            ) => {
                let has = self.in_force(line);
                let before = before.as_deref().map(|before| match has == before {
                    true => self.stopped(&key, before),
                    false => before.clone(),
                });
                (before.map(Box::new), edits.clone())
            }
            Some(line) => (Some(Box::new(self.stopped(&key, line))), vec![]),
            None => (None, vec![]),
        };
        let by = Taker::Hand {
            on: Some(to),
            before,
            edits,
        };
        let is_there = self.takes(node, id, by, who);
        if let Some(line) = self.taken.0.get_mut(&key).filter(|_| is_there) {
            line.until_landed = until_landed;
            line.until_heard = until_heard;
            line.kept = kept;
            line.told_at = took_it_at.unwrap_or(line.told_at);
        }
        if is_there {
            self.is_recorded_from_here(&key, was_on);
            self.macros_move_the_tempo(who);
        }
        is_there
    }

    /// The hand is off, and this is the edit it made, if anything in the song is different by it. It keeps the setting if
    /// something else would move it. If not, what's stored is what's heard, once that has landed.
    pub fn lets_go(&mut self, node: Id, id: &str, edit: Option<u64>) {
        let which = (node, id.to_string());
        let hand = self.hand_on(node, id).cloned();
        if !self.is_in_the_songs_unit(node, id) {
            // The edit is for a node that isn't heard yet. What this hand did to the one before it was no edit, and that one stays
            // there until the swap lands.
            return self.holds(node, id);
        }
        let stored = self.song.records().value(node, &format!("set.{id}"));
        self.takes_the_hand_off(node, id, edit, stored);
        self.notes_the_setting(&which);
        if hand.is_some() && edit.is_some() && self.is_over(&which) {
            self.notes_what_a_hand_left(&which);
        }
        if let Some(who) = hand {
            self.macros_move_the_tempo(&who);
        }
    }

    /// The hand is off, and the song can't have what it did to the node that sounds: that's gone from the song, or was swapped for
    /// one that has no such setting or has it in another unit, or the edit was refused. The hand keeps the setting where it is. So
    /// nothing jumps while the removal or the swap waits, nor when that's cancelled or undone. A node in another unit never hears
    /// it.
    pub fn holds(&mut self, node: Id, id: &str) {
        let hand = self.hand_on(node, id).cloned();
        self.takes_the_hand_off(node, id, None, None);
        self.notes_the_setting(&(node, id.to_string()));
        if let Some(who) = hand {
            self.macros_move_the_tempo(&who);
        }
    }

    /// `stored` is what the song has by its edit. Nothing if the hand holds it without one.
    pub(crate) fn takes_the_hand_off(
        &mut self,
        node: Id,
        id: &str,
        edit: Option<u64>,
        stored: Option<Value>,
    ) {
        let key = (node, id.to_string());
        let holds = [self.sound(), self.song.records()].map(|song| has_curve(song, node, id));
        let has_player = self.player_for(&key).is_some();
        // The song has this number already, by an edit that still waits. Until that lands, what sounds has another one.
        let field = format!("set.{id}");
        let waits = edit.is_none() && self.sound().value(node, &field) != stored;
        let Some(mut line) = self.taken.0.remove(&key) else {
            return;
        };
        let Taker::Hand { on, before, edits } = &mut line.by else {
            self.taken.0.insert(key, line);
            return;
        };
        let Some(last) = on.take() else {
            self.taken.0.insert(key, line);
            return;
        };
        let held = !edits.is_empty() && !line.until_landed && !line.until_heard;
        let holds =
            holds.contains(&true) || before.is_some() || has_player || held || stored.is_none();
        // As the song keeps it, so that the same value is the same.
        let last = stored.unwrap_or(last);
        let newest = edits.iter().rev().find(|(edit, _)| self.counts(*edit));
        // Without an edit there's nothing to undo here, and that must not hide what there is.
        if edit.is_some() || newest.is_none_or(|(_, value)| *value != last) {
            edits.push((edit, last));
        }
        line.until_landed = !holds && !waits;
        line.until_heard = !holds && waits;
        // It stays in the list also if it's over, because a keep asks who set it last.
        self.taken.0.insert(key, line);
    }

    /// Some edits have landed. Where a hand held a setting only until what sounds has its number, and it has now, that's over for
    /// good: whatever sets it later is heard.
    pub(crate) fn ends_what_is_heard_now(&mut self) {
        let sound = self.landing.sound();
        for ((node, id), line) in &mut self.taken.0 {
            let Taker::Hand {
                on: None, edits, ..
            } = &line.by
            else {
                continue;
            };
            let is_same = || {
                let unit = setting(sound, *node, id).map(|setting| setting.unit);
                let last = edits.last().map(|(_, value)| value);
                unit == Some(line.means.unit)
                    && sound.value(*node, &format!("set.{id}")).as_ref() == last
            };
            if line.until_heard && is_same() {
                (line.until_heard, line.until_landed) = (false, true);
            }
        }
    }

    /// A setting without automation that a hand turned, and nothing has set since: what's stored is what the hand left.
    pub(crate) fn was_turned_last(&self, (node, id): &(Id, String)) -> bool {
        let Some(line) = self.taken.0.get(&(*node, id.clone())) else {
            return false;
        };
        let Taker::Hand {
            on: None, edits, ..
        } = &line.by
        else {
            return false;
        };
        let newest = edits.iter().rev().find(|(edit, _)| self.counts(*edit));
        let stored = self.sound().value(*node, &format!("set.{id}"));
        (line.until_landed || self.has_ended(line))
            && !has_curve(self.sound(), *node, id)
            && newest.is_some_and(|(_, value)| stored.as_ref() == Some(value))
    }

    /// A keep with this number writes automation for a setting that stays where it is. If a hand turned it when it had none, the
    /// hand holds it from now on, for as long as such a keep stands. One that's still on it does so once it lets go.
    pub(crate) fn stays_for(&mut self, which: &(Id, String), keep: u64) {
        // The song has the keep's own curve already, and what sounds doesn't yet.
        let is_free = !has_curve(self.sound(), which.0, &which.1);
        let is_on = |line: &Line| {
            let by = &line.by;
            matches!(
                by,
                Taker::Hand {
                    on: Some(_),
                    before: None,
                    ..
                }
            )
        };
        let is_on = is_free && self.taken.0.get(which).is_some_and(is_on);
        let is_turned = is_on || self.was_turned_last(which);
        if let Some(line) = self.taken.0.get_mut(which)
            && (is_turned || !line.kept.is_empty())
        {
            (line.until_landed, line.until_heard) = (false, false);
            line.kept.push(keep);
        }
    }

    /// The hand is off, and it's to be as if it had never been there. If it took the setting from a ramp, that stays where it was
    /// then.
    pub fn gives_up(&mut self, node: Id, id: &str) {
        let key = (node, id.to_string());
        let were = self.settings_were();
        let Some(mut line) = self.taken.0.remove(&key) else {
            return;
        };
        let who = line.who.clone();
        let before = match &mut line.by {
            Taker::Hand { before, edits, .. } if edits.is_empty() => {
                // It was for the same node as the hand, so a swap that put that one out of use did this too.
                before.take().map(|before| Line {
                    swapped_by: line.swapped_by,
                    ..*before
                })
            }
            Taker::Hand { on, .. } => {
                *on = None;
                Some(line)
            }
            _ => Some(line),
        };
        if let Some(line) = before {
            self.taken.0.insert(key.clone(), line);
        }
        self.recording_gives_up(&key);
        // A player that had it moves it again.
        self.settings_moved_by_hand(&were);
        self.notes_the_setting(&key);
        self.macros_move_the_tempo(&who);
    }

    /// A person's edit has set these. Each is a turn that's over already. It only takes a setting that something else moves or
    /// has taken, or that the song has at this number already by an edit that still waits: a person's change doesn't wait for that.
    /// All others are what's stored, as ever.
    pub(crate) fn turned_by_an_edit(&mut self, set: &[(Id, String)], edit: Option<u64>, who: &Who) {
        for (node, id) in set {
            let key = (*node, id.clone());
            let is_taken = self.taken.0.contains_key(&key) && !self.is_over(&key);
            let songs = [self.sound(), self.song.records()];
            let [heard, stored] = songs.map(|song| song.value(*node, &format!("set.{id}")));
            let waits = edit.is_none() && heard != stored;
            if !is_taken && !waits && !songs.iter().any(|song| has_curve(song, *node, id)) {
                continue;
            }
            let Some(now) = stored else {
                continue;
            };
            // One that isn't heard, because a swap waits, still takes a hand off the node before it.
            if self.turns(*node, id, now, who) || !self.is_in_the_songs_unit(*node, id) {
                self.lets_go(*node, id, edit);
            }
        }
    }

    /// A line that was only there until its edit landed.
    pub(super) fn is_over(&self, key: &(Id, String)) -> bool {
        self.taken
            .0
            .get(key)
            .is_some_and(|line| self.has_ended(line))
    }

    /// The same line, but a ramp that hasn't arrived stands still where it is now, and so does what a player moves.
    fn stopped(&self, (node, id): &(Id, String), line: &Line) -> Line {
        let mut line = line.clone();
        let now = self.now().running;
        if let Taker::Player { .. } = line.by
            && let Some(value) = self.is_stored_at(*node, id)
        {
            line.by = Taker::Left { value };
        }
        if let Taker::Ramp { from, to, .. } = &mut line.by
            && now < to.0
            && let Some(at) = self.is_at(*node, id)
        {
            (*from, *to) = ((now, at.into()), (now, at.into()));
        }
        line
    }
}
