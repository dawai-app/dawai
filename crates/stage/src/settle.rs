//! Landing what's due at one moment, and telling everyone it matters to.
use crate::clock::time_map;
use crate::landing::Done;
use crate::moments::moves_moments;
use crate::{Act, Landed, Place, Stage, Told, Turn};
use song::{Fact, Who};
use std::collections::BTreeSet;

/// How often in a row the list is begun again before it's finished.
const AGAIN: usize = 2;

impl Stage {
    /// `held_too` if something has changed that can matter to what's held.
    pub(crate) fn settle_what_is_due(&mut self, held_too: bool) -> Option<Landed> {
        let any = self.queue.values().any(|item| item.due);
        if any {
            self.settle(self.now(), held_too).0
        } else {
            None
        }
    }

    /// Lands everything that's due and can. The rest is told what it waits for.
    pub(crate) fn settle(&mut self, at: Place, held_too: bool) -> (Option<Landed>, Vec<Done>) {
        let (mut cues, mut edits) = (vec![], BTreeSet::new());
        for (number, item) in self.queue.iter().filter(|(_, item)| item.due) {
            match item.cue {
                Some(_) => cues.push(*number),
                None => drop(edits.insert(*number)),
            }
        }
        // What's held was looked at before, and nothing simple changes the answer.
        let mut fresh = edits.clone();
        fresh.retain(|number| !self.queue[number].held);
        if !held_too && fresh.iter().all(|number| self.landing.is_simple(*number)) {
            edits = fresh;
        }
        let queue = &self.queue;
        let (done, forward) = self.landing.land(&edits, |number| queue[&number].person);
        for (number, because) in forward {
            self.tell_both(number, because, Told::CameForward { because });
        }
        for done in &done {
            let undoes = |number: &u64| !self.change(*number).undoes.is_empty();
            for because in done.numbers().filter(undoes).collect::<Vec<_>>() {
                for early in self.landing.heard_early(&done.facts, because) {
                    self.tell_both(early, because, Told::HeardEarly { because });
                }
            }
        }
        let mut landed: Vec<u64> = done.iter().flat_map(Done::numbers).collect();
        landed.sort();
        self.note_landed(landed.iter().copied());
        for number in &landed {
            self.queue.remove(number);
        }
        let done_now = cues.iter().filter_map(|number| self.queue.remove(number));
        let acts: Vec<Act> = done_now
            .filter_map(|item| item.cue)
            .flat_map(|cue| cue.acts)
            .collect();
        let held: Vec<u64> = edits.into_iter().filter(|n| !landed.contains(n)).collect();
        let begins_again = |n: &u64| self.unlisted.contains(n) && self.landing.has_passed(*n);
        let begins_again = held.iter().any(begins_again);
        let keep = begins_again && self.begun_again >= AGAIN;
        self.begun_again += usize::from(begins_again);
        for number in held {
            self.ask_what_it_lacks(number, keep);
        }
        let facts: Vec<Fact> = done.iter().flat_map(|done| done.facts.clone()).collect();
        if facts.iter().any(|fact| moves_moments(fact.id())) {
            let before = self.clock.clone();
            self.clock.use_map(time_map(self.landing.sound()), at);
            self.work_out_again(&before, at.running);
        }
        // Last, so that everything that's still waiting gets its moment by the bars and tempos of now.
        let turns = acts.into_iter().filter(|act| self.does(act)).count();
        let turn = (turns > 0).then(|| Turn {
            is_playing: self.is_playing(),
            at: self.now().song,
        });
        let nothing = landed.is_empty() && cues.is_empty();
        let landed = (!nothing).then_some(Landed {
            at,
            edits: landed,
            cues,
            facts,
            turn,
        });
        (landed, done)
    }

    /// Does one thing of a cue. Says whether that changed the song's course.
    fn does(&mut self, act: &Act) -> bool {
        let was_playing = self.is_playing();
        match act {
            Act::Play { from } => {
                if let Some(to) = from {
                    self.jump(*to);
                }
                if !was_playing {
                    self.play();
                }
                from.is_some() || !was_playing
            }
            Act::Stop => {
                self.pause();
                was_playing
            }
        }
    }

    /// It's worked out later, by [`Stage::work_on_the_list`].
    pub(crate) fn ask_what_it_lacks(&mut self, number: u64, keep: bool) {
        self.landing.ask(number, keep);
        let item = self.queue.get_mut(&number).expect("it didn't land");
        item.held = true;
        self.unlisted.insert(number);
    }

    pub(crate) fn say_what_it_lacks(&mut self, number: u64) {
        let lacks = self.landing.lacks(number);
        let item = self.queue.get_mut(&number).expect("it didn't land");
        if item.lacks == lacks {
            return;
        }
        item.lacks = lacks.clone();
        let who = item.who.clone();
        let waits = Told::Waits {
            needs: lacks.changes,
            loading: lacks.files.into_iter().collect(),
        };
        self.tell(&who, number, waits);
    }

    /// Tells whoever made each of the two, once if that's the same one.
    fn tell_both(&mut self, number: u64, because: u64, what: Told) {
        let who = |number| self.change(number).by.who.clone();
        for who in BTreeSet::<Who>::from([who(number), who(because)]) {
            self.tell(&who, number, what.clone());
        }
    }
}
