//! Stop agents: a person has had enough of what agents are doing, and everything they have waiting or running ends at once. What's
//! launched, stopped or soloed stays, and so does whatever a person has waiting or running. "Performing" in plan/core.md has the
//! rules.
use crate::log::What;
use crate::players::Turned;
use crate::stage::Item;
use crate::{Act, Landed, Refused, Stage, TempoBy, Told, Turn, When};
use song::{By, CancelledAll, Fact, Id, Who};
use std::collections::{BTreeMap, BTreeSet};

/// What was ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoppedAgents {
    /// The number of its entry in the log. Nothing if there was nothing to end.
    pub number: Option<u64>,
    /// The change that undid the edits, with the same number. Undoing it brings all of them back.
    pub undo: Option<u64>,
    /// The edits and cues that were waiting. One that was undone before it landed isn't here, nor is its undo.
    pub cancelled: Vec<u64>,
    /// The edits that still wait, because a later edit that isn't cancelled needs them or has changed a part of the same, or a
    /// person's cue is about what they make.
    pub stays: Vec<u64>,
    /// How many ramps, with one on the tempo.
    pub ramps: usize,
    pub players: Vec<Id>,
    /// The song too.
    pub song: bool,
    /// What landed or sounds otherwise because of it.
    pub landed: Option<Landed>,
}

/// The part of it that was one agent's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Yours {
    pub cancelled: Vec<u64>,
    pub stays: Vec<u64>,
    pub ramps: usize,
    pub players: Vec<Id>,
}

/// A setting, and who had a ramp on it.
type Ramp = ((Id, String), Who);

fn is_agent(who: &Who) -> bool {
    !who.is_person()
}

impl Item {
    /// Not a cue that the stage made itself to keep a loop going: the loop stays. Nor what a person did to take back an agent's edit,
    /// which lands as late as that and so isn't marked as a person's.
    fn is_an_agents(&self) -> bool {
        !self.person && !self.own && is_agent(&self.who)
    }
}

impl StoppedAgents {
    fn is_nothing(&self) -> bool {
        self.undo.is_none()
            && self.cancelled.is_empty()
            && self.ramps == 0
            && self.players.is_empty()
            && !self.song
    }
}

impl Stage {
    /// Ends everything that agents have waiting or running, whoever asks for it. The edits go in one change, and nothing else
    /// lands on the way. With `song` the song stops too, if it plays: whoever plays it knows whether anybody hears it.
    pub fn stop_agents(&mut self, by: By, song: bool) -> Result<StoppedAgents, Refused> {
        let who = by.who.clone();
        let theirs = self.queue.iter().filter(|(_, item)| item.is_an_agents());
        let whose: BTreeMap<u64, Who> = theirs
            .map(|(number, item)| (*number, item.who.clone()))
            .collect();
        let (cues, edits): (Vec<u64>, Vec<u64>) =
            { whose.keys().copied() }.partition(|number| self.queue[number].cue.is_some());
        let needed = self.needed_by_persons_cues();
        let is_needed = |number: &u64| {
            let mut facts = self.change(*number).facts.iter();
            facts.any(|fact| makes(fact, &needed))
        };
        let edits: Vec<u64> = edits.into_iter().filter(|n| !is_needed(n)).collect();

        self.step_begins();
        let were = self.settings_were();
        // First, because only this can be refused, and then nothing has happened yet.
        let CancelledAll {
            undo, cancelled, ..
        } = self.song.cancel_all(&edits, by.clone())?;
        for number in &cues {
            self.queue.remove(number);
        }
        if let Some(undo) = undo {
            self.take_out(&cancelled, undo, &who);
        }
        self.lands_what_does_nothing(whose.keys().copied());
        let settled = self.settle_what_is_due(true);
        // One of theirs can have been about to start.
        self.goes_there_soon();
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&who);

        let were = self.settings_were();
        let mut turned = Turned::default();
        let players = self.ends_players_of(is_agent, &who, &mut turned);
        let mut ramps = self.ends_ramps_of(is_agent);
        self.macros_move_the_tempo(&who);
        let tempo = self.ends_an_agents_tempo_ramp();
        self.players_go_on(&were, &mut turned);
        let song = song && self.is_playing();
        if song {
            self.stops();
        }
        let mut landed = self.sounds_since(settled, turned, &ramps);
        if song {
            let at = self.now();
            let landed = landed.get_or_insert_with(|| Landed::nothing(at));
            landed.turn = Some(Turn {
                is_playing: false,
                at: at.song,
            });
            landed.stopped_by = Some(who.clone());
        }

        let cancelled: BTreeSet<u64> = cancelled.into_iter().collect();
        let is_named = |number: &u64| {
            self.queue.contains_key(number)
                && !cancelled.contains(number)
                && self.song.undone_by(*number).is_none()
        };
        let stays: Vec<u64> = whose.keys().copied().filter(is_named).collect();
        let mut all = self.those_that_counted(&cancelled);
        all.extend(cues);
        ramps.extend(tempo.map(|who| ((Id::SONG, "tempo".into()), who)));
        let each_once: BTreeSet<Id> = players.iter().map(|(player, _)| *player).collect();
        let mut stopped = StoppedAgents {
            number: None,
            undo,
            cancelled: all.into_iter().collect(),
            stays,
            ramps: ramps.len(),
            players: each_once.into_iter().collect(),
            song,
            landed,
        };
        if stopped.is_nothing() {
            self.notes(None, None, What::Itself);
            return Ok(stopped);
        }
        let number = undo.unwrap_or_else(|| self.song.new_number());
        stopped.number = Some(number);
        self.notes(Some(number), Some(by), What::StoppedAgents);

        let mut yours = BTreeMap::<Who, Yours>::new();
        for number in &stopped.cancelled {
            yours
                .entry(whose[number].clone())
                .or_default()
                .cancelled
                .push(*number);
        }
        for number in &stopped.stays {
            yours
                .entry(whose[number].clone())
                .or_default()
                .stays
                .push(*number);
        }
        for (_, whose) in &ramps {
            yours.entry(whose.clone()).or_default().ramps += 1;
        }
        for (player, whose) in &players {
            yours
                .entry(whose.clone())
                .or_default()
                .players
                .push(*player);
        }
        for (to, yours) in yours.into_iter().filter(|(to, _)| *to != who) {
            let by = who.clone();
            self.tell(&to, number, Told::AgentsStopped { by, yours });
        }
        Ok(stopped)
    }

    /// What people's waiting cues are about. An edit that makes one of these stays, or the cue would find nothing there.
    fn needed_by_persons_cues(&self) -> BTreeSet<Id> {
        let theirs = self.queue.values().filter(|item| item.person);
        let about = theirs.flat_map(Item::acts).filter_map(|act| match act {
            Act::Launch { clip: id }
            | Act::StartPlayer { player: id }
            | Act::EndPlayer { player: id }
            | Act::Silence { track: id }
            | Act::Solo { track: id }
            | Act::Back { track: Some(id) }
            | Act::Unsolo { track: Some(id) }
            | Act::AutomationOn { track: Some(id) }
            | Act::Restart { node: id }
            | Act::GiveBack { node: id, .. }
            | Act::Ramp { node: id, .. }
            | Act::EndRamp { node: id, .. } => Some(*id),
            Act::Play { .. }
            | Act::Stop
            | Act::Loop(_)
            | Act::Back { track: None }
            | Act::Unsolo { track: None }
            | Act::AutomationOn { track: None }
            | Act::RampTempo { .. }
            | Act::EndTempoRamp
            | Act::GiveTempoBack => None,
        });
        about.collect()
    }

    /// `undo` took these back in the song. Mostly they leave the queue, as if none had ever been. Where somebody has changed the
    /// same thing since, theirs and what undid them land together, right now.
    fn take_out(&mut self, cancelled: &[u64], undo: u64, who: &Who) {
        let all: BTreeSet<u64> = cancelled.iter().copied().collect();
        let Some(oldest) = all.first().copied() else {
            return;
        };
        let late = self.late_without(&all);
        // One undo brings all of them back, so all wait for the last.
        let waits = { all.iter() }.filter_map(|number| self.queue.get(number));
        let last = waits
            .filter(|item| !item.due)
            .max_by_key(|item| item.moment);
        if let Some(last) = last.cloned() {
            self.keeps_the_moment_of(&last, undo);
        }
        let change = self.song.change(undo).expect("it was just made");
        let facts_of = |number| self.song.change(number).map_or(0, |c| c.facts.len());
        let since = self.song.since(oldest);
        let went = self
            .landing
            .forget_all(self.song.records(), &all, change, facts_of, since);
        self.bars_stay_without(&went.gone);
        for number in &went.gone {
            self.queue.remove(number);
        }
        self.note_landed(went.gone.iter().copied());
        if went.stay.is_empty() {
            self.note_landed([undo]);
        } else {
            self.lands_with(&went.stay, undo, who);
        }
        self.get_new_moments(late);
    }

    /// What somebody has set or removed since can't be undone any more. If that has landed, nothing is left to do for the older one,
    /// so it goes now, or it would only stand in the list.
    fn lands_what_does_nothing(&mut self, those: impl Iterator<Item = u64>) {
        let now = self.now().running;
        for number in those {
            if self.landing.is_settled(number)
                && let Some(item) = self.queue.get_mut(&number)
            {
                (item.moment, item.due) = (Some(now), true);
            }
        }
    }

    /// These and what undid them land together, right now or as soon as they can. Until then nothing of either is heard.
    fn lands_with(&mut self, those: &BTreeSet<u64>, undo: u64, who: &Who) {
        let mut tracks = BTreeSet::new();
        for number in those {
            if let Some(item) = self.queue.get(number) {
                tracks.extend(item.tracks.iter().copied());
            }
        }
        let undoes = Item {
            tracks: tracks.into_iter().collect(),
            ..Item::new(who.clone())
        };
        self.queue.insert(undo, undoes);
        let now = self.now().running;
        for number in those.iter().chain([&undo]) {
            if let Some(item) = self.queue.get_mut(number) {
                item.asked = When::Now;
                (item.moment, item.due) = (Some(now), true);
                (item.missed, item.next_time) = (false, false);
            }
        }
    }

    /// Without those that undid each other: nothing would have been heard of them.
    fn those_that_counted(&self, cancelled: &BTreeSet<u64>) -> BTreeSet<u64> {
        let mut nothing = BTreeSet::new();
        for number in cancelled.iter().rev() {
            let undoes = &self.change(*number).undoes;
            let is_undo = !undoes.is_empty() && undoes.iter().all(|one| cancelled.contains(one));
            if is_undo && !nothing.contains(number) {
                nothing.insert(*number);
                nothing.extend(undoes);
            }
        }
        cancelled.difference(&nothing).copied().collect()
    }

    /// Whose it was, if there was one.
    fn ends_an_agents_tempo_ramp(&mut self) -> Option<Who> {
        let taken = self.tempo_taken()?;
        let TempoBy::Ramp { to, .. } = taken.by else {
            return None;
        };
        let who = taken.who.clone();
        if !is_agent(&who) || self.now().running >= to.0 {
            return None;
        }
        self.ends_the_tempo_ramp();
        Some(who)
    }

    /// What landed, together with what sounds otherwise since.
    pub(crate) fn sounds_since(
        &self,
        landed: Option<Landed>,
        turned: Turned,
        ramps: &[Ramp],
    ) -> Option<Landed> {
        if turned.is_nothing() && ramps.is_empty() {
            return landed;
        }
        let landed = landed.unwrap_or_else(|| Landed::nothing(self.now()));
        let ramps = ramps.iter().map(|(which, _)| which.clone());
        let settings = turned.settings.into_iter().chain(ramps);
        Some(Landed {
            settings: join(landed.settings, settings),
            loops: join(landed.loops, turned.loops),
            afresh: join(landed.afresh, turned.afresh),
            ..landed
        })
    }
}

/// Each once.
fn join<T: Ord>(some: Vec<T>, more: impl IntoIterator<Item = T>) -> Vec<T> {
    let all: BTreeSet<T> = some.into_iter().chain(more).collect();
    all.into_iter().collect()
}

/// Whether it makes one of these, or makes one another type of node.
fn makes(fact: &Fact, those: &BTreeSet<Id>) -> bool {
    match fact {
        Fact::Made(id, _) => those.contains(id),
        Fact::Set { id, field, .. } => those.contains(id) && field.to_string() == "is",
        Fact::Gone(..) => false,
    }
}
