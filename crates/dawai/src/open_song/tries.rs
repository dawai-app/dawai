//! Nodes that failed and were started again. The stage says when, the plan says it to the player, and here is how it went: that's
//! only known once the player has it and has played on for a moment. One restart is one try, so nothing is ever started again from
//! here.
use super::{Heard, OpenSong};
use engine::{Failed, NodeId};
use song::{Id, Kind, Who};
use stage::Landed;
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use time::Ticks;
use tools::{Tried, WhyFailed};
use translator::song_id;

/// How many of them it still looks after, in case they fail later.
const MOST: usize = 100;

#[derive(Default)]
pub(super) struct Tries {
    all: Vec<Try>,
    /// What there is to tell, and whom.
    news: Vec<(Who, Tried)>,
    /// Whoever waits for how it goes with a cue. That's then told to them, and isn't news any more.
    waits: Vec<(u64, Sender<Tried>)>,
}

struct Try {
    number: u64,
    who: Who,
    /// What was named: a node or a track.
    asked: Id,
    /// Where in the song.
    at: Ticks,
    /// Those that haven't failed again.
    nodes: BTreeSet<NodeId>,
    /// Those that failed again before this was told, and that a later try has taken over.
    failed: Vec<(Id, WhyFailed)>,
    plays: Plays,
    is_told: bool,
}

#[derive(Clone, Copy)]
enum Plays {
    /// The player hasn't been asked yet.
    No,
    /// Once it has this plan.
    WithPlan(u64),
    /// So many samples had been asked of the player by then.
    Since(i64),
}

impl Tries {
    /// What wasn't yet with the player is in this plan.
    pub(super) fn are_handed_over(&mut self, plan: u64) {
        for one in &mut self.all {
            if matches!(one.plays, Plays::No) {
                one.plays = Plays::WithPlan(plan);
            }
        }
    }

    /// In that, every node begins anew.
    pub(super) fn has_another_player(&mut self) {
        for one in &mut self.all {
            one.plays = Plays::Since(0);
        }
    }

    /// Nobody asks later for what `you` started again.
    fn tell(&mut self, who: Who, what: Tried, you: &Who) {
        let waits = self.waits.iter().find(|(number, _)| *number == what.number);
        let left = match waits {
            // Whoever waited can be gone.
            Some((_, tell)) => tell.send(what).err().map(|no| no.0),
            None => Some(what),
        };
        if let Some(what) = left.filter(|_| who != *you) {
            self.news.push((who, what));
        }
    }

    /// `off` are the nodes that are off now, `given` how many samples have been asked of the player, and `long` how many of them
    /// a node has to play before it's said to run. `has` says whether the player has this plan.
    fn look(
        &mut self,
        off: &[Failed],
        (given, long): (i64, i64),
        has: impl Fn(u64) -> bool,
        you: &Who,
    ) {
        let (mut tell, mut again) = (vec![], BTreeSet::new());
        for one in &mut self.all {
            if let Plays::WithPlan(plan) = one.plays
                && has(plan)
            {
                one.plays = Plays::Since(given);
            }
            let Plays::Since(since) = one.plays else {
                continue;
            };
            let how = |node: &NodeId| {
                let failed = off.iter().find(|failed| failed.node == *node);
                Some((song_id(*node)?, failed.map(|failed| why(failed.why))))
            };
            let mut went: Vec<_> = one.nodes.iter().filter_map(how).collect();
            went.extend(one.failed.iter().map(|(node, why)| (*node, Some(*why))));
            went.sort_by_key(|(node, _)| *node);
            let has_failed = |(_, why): &(Id, Option<WhyFailed>)| why.is_some();
            if one.is_told {
                // Two cues at one moment were about the same try, and one of them is enough.
                went.retain(|node| has_failed(node) && again.insert(node.0));
                if went.is_empty() {
                    (one.nodes).retain(|node| !off.iter().any(|failed| failed.node == *node));
                    continue;
                }
            } else if given - since < long && !went.iter().all(has_failed) {
                continue;
            }
            one.is_told = true;
            (one.nodes).retain(|node| !off.iter().any(|failed| failed.node == *node));
            let once_more = std::mem::take(&mut one.failed).into_iter();
            let once_more = once_more.map(|(node, _)| node).collect();
            let (number, node, at) = (one.number, one.asked, one.at);
            let tried = Tried {
                number,
                node,
                at,
                went,
                once_more,
            };
            tell.push((one.who.clone(), tried));
        }
        self.all
            .retain(|one| !one.nodes.is_empty() || !one.failed.is_empty());
        for (who, what) in tell {
            self.tell(who, what, you);
        }
        let all = &self.all;
        let is_open = |number| all.iter().any(|one| one.number == number && !one.is_told);
        self.waits.retain(|(number, _)| is_open(*number));
    }
}

pub(crate) fn why(why: engine::Why) -> WhyFailed {
    match why {
        engine::Why::NotSound => WhyFailed::NotSound,
        engine::Why::Stopped => WhyFailed::Stopped,
    }
}

impl OpenSong {
    /// Those of the nodes that were to start again here that are still off begin anew in the next plan. The rest go on: somebody has
    /// started them already, and doing it again would only cut their sound.
    pub(super) fn starts_again(&mut self, landed: &Landed) {
        if !landed.restarts.is_empty() {
            // So that it's known which earlier tries the player already has.
            self.look_at_tries();
        }
        for one in &landed.restarts {
            let sound = self.stage.sound();
            let is_it = |id: Id| {
                id == one.node
                    || one.node.kind() == Kind::Track && sound.track_of(id) == Some(one.node)
            };
            // With no player nothing is off: the next one begins with every node anew.
            let off = self.heard.as_mut();
            let off = off.map_or(vec![], |heard| heard.remote.off());
            let off_now = off.iter().map(|failed| failed.node);
            let nodes: BTreeSet<NodeId> = off_now
                .filter(|node| song_id(*node).is_some_and(is_it))
                .collect();
            let at = landed.at.song;
            let Some(heard) = self.heard.as_mut().filter(|_| !nodes.is_empty()) else {
                let nothing = Tried {
                    number: one.number,
                    node: one.node,
                    at,
                    went: vec![],
                    once_more: vec![],
                };
                self.tries.tell(one.who.clone(), nothing, &self.you.who);
                continue;
            };
            heard.anew.extend(&nodes);
            // From now on it's this try that says how it goes.
            let told = self.tries.all.iter_mut().filter(|one| one.is_told);
            told.for_each(|one| one.nodes.retain(|node| !nodes.contains(node)));
            // One that the player already has and that hasn't said so yet: for it, these have failed again.
            let playing = |one: &&mut Try| !one.is_told && matches!(one.plays, Plays::Since(_));
            for one in self.tries.all.iter_mut().filter(playing) {
                let again = off.iter().filter(|failed| one.nodes.contains(&failed.node));
                let again = again.filter(|failed| nodes.contains(&failed.node));
                let again: Vec<_> = again
                    .filter_map(|f| Some((song_id(f.node)?, why(f.why))))
                    .collect();
                one.nodes.retain(|node| !nodes.contains(node));
                one.failed.extend(again);
            }
            if self.tries.all.len() == MOST {
                self.tries.all.remove(0);
            }
            self.tries.all.push(Try {
                number: one.number,
                who: one.who.clone(),
                asked: one.node,
                at,
                nodes,
                failed: vec![],
                plays: Plays::No,
                is_told: false,
            });
            self.sounds_different(landed.at.running);
        }
    }

    /// Looks how it goes with those that were started again.
    pub(super) fn look_at_tries(&mut self) {
        let is_playing = self.stage.is_playing();
        let Some(heard) = self.heard.as_mut().filter(|_| is_playing) else {
            return;
        };
        if self.tries.all.is_empty() {
            return;
        }
        let off = heard.remote.off();
        let Heard { away, rate, .. } = &*heard;
        // A quarter of a second, and what the nodes delay.
        let long = i64::from(*rate) / 4 + heard.remote.late() as i64;
        let has = |plan| away.iter().all(|one| one.number > plan);
        self.tries
            .look(&off, (heard.given(), long), has, &self.you.who);
    }

    /// How it went with what this agent started again, once.
    pub(crate) fn tried(&mut self, who: &Who) -> Vec<Tried> {
        self.look_at_tries();
        let mine = self.tries.news.extract_if(.., |(to, _)| to == who);
        mine.map(|(_, what)| what).collect()
    }

    /// The same for one cue, as soon as it's known, for whoever waits for it. What they aren't there for any more is told by
    /// [`tried`](Self::tried).
    pub(crate) fn waits_for_try(&mut self, number: u64) -> Receiver<Tried> {
        let (tell, told) = channel();
        let is_it = |(_, what): &mut (Who, Tried)| what.number == number;
        for (_, what) in self.tries.news.extract_if(.., is_it) {
            // It's right here.
            let _ = tell.send(what);
        }
        self.tries.waits.push((number, tell));
        told
    }
}
