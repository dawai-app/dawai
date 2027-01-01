//! An agent's swap waits for its moment, and somebody sends another track through an effect that it would take away, such as a
//! limiter. That track would be louder all at once, and nobody chose that: what stays was decided when the swap was asked for. So
//! the swap is given up, and its agent is told. "Landing" in plan/core.md has the rule.
use crate::stop_agents::makes;
use crate::{Stage, Told};
use song::{By, Fact, Id, Kind, effect_a_swap_takes};
use std::collections::BTreeSet;

impl Stage {
    /// Gives up what has to give way to this edit, which is in the queue already and hasn't landed. Says whether it gave up any.
    pub(crate) fn swaps_give_way_to(&mut self, number: u64) -> bool {
        let sent = self.sent_in_by(number);
        if sent.is_empty() {
            return false;
        }
        let send = &self.queue[&number];
        let waiting = self.queue.iter().filter(|(other, item)| {
            // What lands with the send or before it changes nothing that was heard.
            let is_later = match (send.moment, item.moment) {
                (Some(send), Some(item)) => send < item,
                (send, _) => send.is_some(),
            };
            **other != number && item.cue.is_none() && item.is_an_agents() && (send.due || is_later)
        });
        let waiting: Vec<u64> = waiting.map(|(number, _)| *number).collect();
        let mut any = false;
        for swap in waiting {
            // It can have gone with the one before.
            if self.song.undone_by(swap).is_some() {
                continue;
            }
            // By what's heard until then: the newest song has the swap in it already.
            let facts = &self.change(swap).facts;
            let found = sent.iter().find_map(|(track, at)| {
                effect_a_swap_takes(self.sound(), facts, *at).map(|effect| (*track, effect))
            });
            if let Some((track, effect)) = found {
                any |= self.takes_back_the_swap(swap, number, track, effect);
            }
        }
        any
    }

    /// The tracks whose sound this edit sends into another, each with where it arrives.
    fn sent_in_by(&self, number: u64) -> Vec<(Id, Id)> {
        let song = self.song.records();
        let joins = |fact: &Fact| match fact {
            Fact::Made(..) => true,
            Fact::Set { field, .. } => ["from", "to"].contains(&field.to_string().as_str()),
            Fact::Gone(..) => false,
        };
        let cables = self.change(number).facts.iter();
        let cables = cables.filter(|fact| fact.id().kind() == Kind::Cable && joins(fact));
        let sent = cables.filter_map(|fact| {
            let cable = song.get(fact.id())?;
            let (from, to) = (cable.get("from")?.id()?, cable.get("to")?.id()?);
            let is_sound = cable.get("amount").is_none()
                && cable.get("into").and_then(|into| into.text()) != Some("trigger");
            let track = song.track_of(from)?;
            (is_sound && song.track_of(to) != Some(track)).then_some((track, to))
        });
        sent.collect()
    }

    /// Takes back this swap with every later edit of agents that needs it, all in one, or nothing at all if something else does.
    fn takes_back_the_swap(&mut self, swap: u64, send: u64, sent: Id, effect: Id) -> bool {
        let needed = self.needed_by_persons_cues();
        let who = self.queue[&swap].who.clone();
        // As its own agent's: a person's next undo has to take back the send, and not this.
        let by = By {
            who: who.clone(),
            player: None,
            title: None,
            ..self.change(send).by.clone()
        };
        let mut all = BTreeSet::from([swap]);
        let undo = loop {
            let mut facts = all.iter().flat_map(|one| &self.change(*one).facts);
            if facts.any(|fact| makes(fact, &needed)) {
                return false;
            }
            let numbers: Vec<u64> = all.iter().copied().collect();
            let refusal = match self.song.cancel_together(&numbers, by.clone()) {
                Ok(undo) => break undo,
                Err(refusal) => refusal,
            };
            // The send always goes through. One that needs the swap itself can't be heard before it.
            let can_go = |one: &u64| {
                let item = self.queue.get(one).filter(|_| *one != send);
                item.is_some_and(|item| item.cue.is_none() && item.is_an_agents())
            };
            let in_the_way = refusal.causes.iter().filter_map(|cause| cause.change);
            let in_the_way: BTreeSet<u64> = in_the_way.filter(|one| !all.contains(one)).collect();
            if in_the_way.is_empty() || !in_the_way.iter().all(can_go) {
                return false;
            }
            all.extend(in_the_way);
        };
        let whose: Vec<_> = { all.iter() }
            .map(|one| (*one, self.queue[one].who.clone()))
            .collect();
        let all: Vec<u64> = all.into_iter().collect();
        self.take_out(&all, undo, &who);
        for (one, its) in whose.iter().filter(|(_, its)| *its != who) {
            self.tell(its, *one, Told::Cancelled { by: who.clone() });
        }
        let with = whose
            .iter()
            .filter(|(one, its)| *one != swap && *its == who);
        let what = Told::GaveWay {
            sent,
            effect,
            with: with.map(|(one, _)| *one).collect(),
        };
        self.tell(&who, swap, what);
        true
    }
}
