//! Landing what's due at one moment, and telling everyone it matters to.
use crate::clock::time_map;
use crate::ends::moves_the_end;
use crate::landing::{Done, Lacks};
use crate::looping::Went;
use crate::moments::moves_moments;
use crate::moved_bars::BarsMoved;
use crate::players::Turned;
use crate::stage::Item;
use crate::taken::Ramps;
use crate::{Act, Ended, Landed, Place, Restart, Stage, Told, Turn, When, tempo};
use song::{Fact, Id, MovedBars, Who};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

/// How often in a row the list is begun again before it's finished.
const AGAIN: usize = 2;

/// What the cues of one moment did.
#[derive(Default)]
struct Did {
    /// The song started, stopped or went elsewhere.
    turned: bool,
    /// Whose cue did the last thing.
    who: Option<Who>,
    /// Whose cue stopped it last.
    stopped_by: Option<Who>,
    /// What goes round is another, and the song stays where it is.
    goes_round: bool,
    /// The tracks that play something else.
    afresh: BTreeSet<Id>,
    /// The first of the bars that a cue has go round, by its number.
    looped: Option<(u64, Ticks)>,
    /// The settings that something else sets.
    settings: BTreeSet<(Id, String)>,
    ramps: Ramps,
    tempo: tempo::cue::Asked,
    /// What sounds otherwise by players.
    players: Turned,
    /// What wants to begin anew.
    restarts: Vec<Restart>,
    /// Other tracks are soloed.
    solo: bool,
    /// The tracks that people launch, stop or give back at this moment.
    persons: Persons,
}

/// What people's cues of one moment say about what tracks play. On those tracks an agent's cue for the same moment does
/// nothing, whichever was asked for first.
#[derive(Default)]
struct Persons {
    /// Who, and what they do there.
    tracks: BTreeMap<Id, (Who, Act)>,
    /// Someone gives every track back to the song.
    all: Option<(Who, Act)>,
}

/// A track, who of the people does something to it, and what.
type Theirs = (Id, Who, Act);

impl Persons {
    fn has(&self, track: Id) -> Option<&(Who, Act)> {
        self.tracks.get(&track).or(self.all.as_ref())
    }
}

impl Stage {
    /// `held_too` if something has changed that can matter to what's held.
    pub(crate) fn settle_what_is_due(&mut self, held_too: bool) -> Option<Landed> {
        let any = self.queue.values().any(|item| item.due);
        let ends = || self.stops_on().is_some_and(|at| at <= self.now().running);
        if any || self.is_playing() && ends() {
            self.settle(self.now(), held_too).0
        } else {
            None
        }
    }

    /// Lands everything that's due and can. The rest is told what it waits for.
    pub(crate) fn settle(&mut self, at: Place, held_too: bool) -> (Option<Landed>, Vec<Done>) {
        self.bring_forward();
        let (ramps, were) = (self.ramps_that_are_due(), self.settings_were());
        let held = self.holds_before_an_opening(at);
        let (mut done, mut landed) = self.lands_edits(held_too);
        // One of those can have removed what a cue launches, while another still waits to make it again.
        while self.bring_forward() {
            let (more, numbers) = self.lands_edits(true);
            done.extend(more);
            landed.extend(numbers);
        }
        landed.sort();
        let cues = self.queue.iter();
        let cues = cues.filter(|(_, item)| item.due && item.cue.is_some());
        let mut cues: Vec<u64> = cues.map(|(number, _)| *number).collect();
        let mut did = Did::default();
        let facts: Vec<Fact> = done.iter().flat_map(|done| done.facts.clone()).collect();
        if facts.iter().any(moves_the_end) {
            self.finds_the_end();
        }
        let bars = self.bars_that_moved(&landed);
        self.clock.marker.goes_along(&bars);
        if !bars.is_empty() || facts.iter().any(|fact| moves_moments(fact.id())) {
            let before = self.clock.clone();
            let map = time_map(self.landing.sound());
            let went = match self.clock.moves_the_loop(&bars) {
                Some(along) => {
                    did.turned |= along.by != 0;
                    self.clock.goes_with_the_loop(along, map, at)
                }
                None => {
                    self.clock.use_map(map, at);
                    self.clock.keeps_the_band()
                }
            };
            match went {
                Went::No => {}
                Went::Round => did.goes_round = true,
                Went::Elsewhere => did.turned = true,
                // `goes_there_soon` takes it there, once everything has its moment by the new bars.
                Went::Outside if self.is_playing() => {}
                Went::Outside => did.goes_round |= self.clock.stays_here() == Went::Round,
            }
            self.work_out_again(&before, at.running);
        }
        // Last, so that everything that's still waiting gets its moment by the bars and tempos of now.
        did.ramps = ramps;
        did.persons = self.persons_tracks(&cues);
        cues.retain(|number| self.does_all(*number, &mut did));
        did.turned |= self.may_end();
        let began = self.begin(std::mem::take(&mut did.ramps));
        // Whoever turned a macro, if one was turned.
        let ramps = began.last().and_then(|which| self.taken.0.get(which));
        let who = ramps.map(|line| line.who.clone()).or(did.who.take());
        let edit = landed.last().map(|number| &self.change(*number).by.who);
        if let Some(who) = who.or(edit.cloned()) {
            self.macros_move_the_tempo(&who);
        }
        self.does_to_the_tempo(std::mem::take(&mut did.tempo));
        did.settings.extend(began);
        // What was recorded goes by where the song is now, and by who has each setting.
        let bars: Vec<MovedBars> = bars.iter().map(BarsMoved::bars).collect();
        did.settings.extend(self.recording_goes_on(&bars));
        let turn = did.turned.then(|| Turn {
            is_playing: self.is_playing(),
            at: self.now().song,
        });
        // Whatever waits for `loop` goes by what goes round now.
        let by_loop = |item: &Item| !item.due && item.asked == When::Loop;
        if !did.afresh.is_empty() && self.queue.values().any(by_loop) {
            let same = self.clock.clone();
            self.work_out_again(&same, at.running);
        }
        // Before the entry in the log gets its number, or looking ahead would give this cue another one.
        self.goes_there_soon();
        let each = done.iter();
        let each = each.map(|done| (done.numbers().collect(), done.facts.as_slice()));
        self.note_what_landed(each.collect(), &cues);
        let performed = !did.afresh.is_empty() || !did.settings.is_empty();
        // A cue whose launch still waits for its recording isn't in the list, but it can have moved the song already.
        let moved = did.turned || did.goes_round || performed || did.solo;
        let nothing = landed.is_empty() && cues.is_empty() && !moved;
        if !nothing && self.log.is_looking {
            // The number its entry will have, so that what the stage makes itself after it gets the right one.
            self.song.new_number();
        }
        if !nothing {
            self.players.something_landed();
        }
        // Last of all, by what's in the song now and where that is.
        self.players_go_on(&were, &mut did.players);
        // Where the song went elsewhere, everything begins again by itself.
        let opened = landed.iter().any(|number| self.is_an_opening(*number));
        if let Some(held) = held.filter(|_| opened && !did.turned) {
            for track in self.begins_the_others(&held, self.now()) {
                self.begins_afresh(Some(track), &mut did.players);
            }
        }
        let nothing = nothing && did.players.is_nothing();
        did.settings.extend(did.players.settings);
        did.afresh.extend(did.players.afresh);
        let landed = (!nothing).then(|| Landed {
            at,
            edits: landed,
            cues,
            facts,
            turn,
            stopped_by: did.stopped_by.filter(|_| !self.is_playing()),
            goes_round: did.goes_round,
            afresh: did.afresh.into_iter().collect(),
            loops: did.players.loops.into_iter().collect(),
            settings: did.settings.into_iter().collect(),
            restarts: did.restarts,
            solo: did.solo,
        });
        (landed, done)
    }

    /// Lands the edits that are due and can, and says which. The rest is asked what it waits for.
    fn lands_edits(&mut self, held_too: bool) -> (Vec<Done>, Vec<u64>) {
        let due = self.queue.iter();
        let due = due.filter(|(_, item)| item.due && item.cue.is_none());
        let mut edits: BTreeSet<u64> = due.map(|(number, _)| *number).collect();
        // What's held was looked at before, and nothing simple changes the answer.
        let mut fresh = edits.clone();
        fresh.retain(|number| !self.queue[number].held);
        let only_fresh = !held_too && fresh.iter().all(|number| self.landing.is_simple(*number));
        let is_all = !only_fresh || fresh.len() == edits.len();
        if only_fresh {
            edits = fresh;
        }
        let queue = &self.queue;
        let (done, forward) = self
            .landing
            .land(&edits, is_all, |number| queue[&number].person);
        for (number, because) in forward {
            self.tell_both(number, because, Told::CameForward { because });
        }
        let mut early_now = BTreeSet::new();
        for done in &done {
            let undoes = |number: &u64| !self.change(*number).undoes.is_empty();
            for because in done.numbers().filter(undoes).collect::<Vec<_>>() {
                for early in self.landing.heard_early(&done.facts, because) {
                    self.tell_both(early, because, Told::HeardEarly { because });
                    early_now.insert(early);
                }
            }
            for because in done.numbers().collect::<Vec<_>>() {
                let same = self.set_to_the_same(because);
                for early in self.landing.were_to_set_the_same(&same, because) {
                    self.tell_both(early, because, Told::HeardEarly { because });
                    early_now.insert(early);
                }
            }
        }
        let landed: Vec<u64> = done.iter().flat_map(Done::numbers).collect();
        self.note_landed(landed.iter().copied());
        self.tell_whose_was_undone(&landed);
        for undo in &landed {
            self.tell_whose_waits_again(*undo, |stage, n| {
                !landed.contains(&n) && !early_now.contains(&n) && stage.is_still_to_come(n)
            });
        }
        for number in &landed {
            self.queue.remove(number);
        }
        if !landed.is_empty() {
            self.ends_what_another_node_had(&landed);
            self.ends_what_is_heard_now();
        }
        let held: Vec<u64> = edits.into_iter().filter(|n| !landed.contains(n)).collect();
        let begins_again = |n: &u64| self.unlisted.contains(n) && self.landing.has_passed(*n);
        let begins_again = held.iter().any(begins_again);
        let keep = begins_again && self.begun_again >= AGAIN;
        self.begun_again += usize::from(begins_again);
        for number in held {
            self.ask_what_it_lacks(number, keep);
        }
        (done, landed)
    }

    /// These have landed and are still in the queue. Whoever asked for a change that one of them undid is told, if nobody will hear
    /// it any more: it still waits with nothing left to do, or lands with its undo right now.
    fn tell_whose_was_undone(&mut self, landed: &[u64]) {
        let mut told = vec![];
        for undo in landed.iter().filter(|number| self.queue[*number].tells) {
            let by = &self.queue[undo].who;
            for number in &self.change(*undo).undoes {
                let Some(item) = self.queue.get(number).filter(|item| item.who != *by) else {
                    continue;
                };
                // It can have been brought back since.
                let is_undone = self.song.undone_by(*number) == Some(*undo);
                if is_undone && (landed.contains(number) || self.landing.is_settled(*number)) {
                    told.push((item.who.clone(), *number, by.clone()));
                }
            }
        }
        for (to, number, by) in told {
            self.tell(&to, number, Told::Cancelled { by });
        }
    }

    /// Whether it waits, with something left to do.
    pub(crate) fn is_still_to_come(&self, number: u64) -> bool {
        self.queue.contains_key(&number) && !self.landing.is_settled(number)
    }

    /// The changes that this one brings back, with whoever asked for them. One of those can bring back others itself: after a second
    /// undo and redo it does.
    pub(crate) fn brought_back_by(&self, number: u64) -> Vec<(Who, u64)> {
        let (mut all, mut look) = (vec![], vec![number]);
        while let Some(number) = look.pop() {
            let undos = self.change(number).undoes.iter();
            let undos = undos.filter_map(|undo| self.song.change(*undo));
            let back = undos.flat_map(|undo| &undo.undoes).copied();
            // A damaged history can have lost what an undo in it took back.
            let back = back.filter_map(|number| self.song.change(number));
            for change in back.filter(|change| self.song.undone_by(change.number).is_none()) {
                all.push((change.by.who.clone(), change.number));
                look.push(change.number);
            }
        }
        all
    }

    /// Whoever asked for a change that this one brings back is told that it waits again: they may have read that it won't happen.
    /// `waits`: whether one does.
    pub(crate) fn tell_whose_waits_again(
        &mut self,
        because: u64,
        waits: impl Fn(&Stage, u64) -> bool,
    ) {
        let who = self.change(because).by.who.clone();
        let mut told = self.brought_back_by(because);
        // What a person set to the same as one that waits is undone, now or once more, so that one has it to do again.
        let undos = told.iter().map(|(_, number)| *number).chain([because]);
        let undone = undos.flat_map(|undo| self.change(undo).undoes.clone());
        for undone in undone.collect::<BTreeSet<u64>>() {
            if self.song.change(undone).is_none() {
                continue; // a damaged history can have lost it
            }
            let same = self.set_to_the_same(undone);
            for number in self.landing.were_to_set_the_same(&same, undone) {
                told.push((self.change(number).by.who.clone(), number));
            }
        }
        told.retain(|(theirs, number)| *theirs != who && waits(self, *number));
        told.sort_unstable();
        told.dedup();
        for (to, number) in told {
            self.tell(&to, number, Told::WaitsAgain { because });
        }
    }

    /// What this change set to what the song had already. Undos aren't meant.
    fn set_to_the_same(&self, number: u64) -> Vec<Fact> {
        let change = self.change(number);
        let facts = change.facts.iter().filter(|_| change.undoes.is_empty());
        let same = facts.filter(|fact| matches!(fact, Fact::Set { was, now, .. } if was == now));
        same.cloned().collect()
    }

    /// If a cue that's due launches a clip that a waiting change still makes, or starts such a player, that change is due too, with
    /// all it needs. Says whether that made any due.
    fn bring_forward(&mut self) -> bool {
        let due = self.queue.iter().filter(|(_, item)| item.due);
        let launches = due.flat_map(|(number, item)| item.begins().map(|id| (*number, id)));
        let mut any = false;
        for (cue, id) in launches.collect::<Vec<_>>() {
            let maker = self.maker(id);
            let Some(maker) = maker.filter(|maker| !self.queue[maker].due) else {
                continue;
            };
            self.landing.ask(maker, false);
            let needs = self.landing.lacks(maker).changes;
            for number in needs.into_iter().chain([maker]) {
                let Some(item) = self.queue.get_mut(&number).filter(|item| !item.due) else {
                    continue;
                };
                item.due = true;
                any = true;
                let both = BTreeSet::from([item.who.clone(), self.queue[&cue].who.clone()]);
                for who in both {
                    self.tell(&who, number, Told::CameForward { because: cue });
                }
            }
        }
        any
    }

    /// The tracks that the people's cues among these are about.
    fn persons_tracks(&self, cues: &[u64]) -> Persons {
        let mut persons = Persons::default();
        let theirs = cues.iter().filter_map(|number| self.queue.get(number));
        for item in theirs.filter(|item| item.person) {
            let acts = item.cue.iter().flat_map(|cue| &cue.acts);
            for act in acts {
                match act {
                    Act::Back { track: None } => {
                        persons.all = Some((item.who.clone(), act.clone()))
                    }
                    act => {
                        if let Some(track) = self.track_put_on(act) {
                            let theirs = (item.who.clone(), act.clone());
                            persons.tracks.insert(track, theirs);
                        }
                    }
                }
            }
        }
        persons
    }

    /// The track whose playing this changes, if it's a launch, a stop or a way back for one track. None if it launches a clip
    /// that isn't ready yet: a person's launch takes the track over once it is, and until then keeps nobody away.
    fn track_put_on(&self, act: &Act) -> Option<Id> {
        match act {
            Act::Launch { clip } => self.sound().get(*clip).and_then(|clip| clip.owner()),
            Act::Silence { track } | Act::Back { track: Some(track) } => Some(*track),
            _ => None,
        }
    }

    /// What's left of an agent's act once the tracks are out that a person's cue is about at this moment, and those tracks
    /// with who it was and what they do there. Anything else is left as it is.
    fn without_the_persons(&self, item: &Item, act: Act, did: &Did) -> (Vec<Act>, Vec<Theirs>) {
        if item.person {
            return (vec![act], vec![]);
        }
        let tracks = match act {
            Act::Back { track: None } => self.on_tracks.away(),
            // Its clip may not be ready yet. It gives way all the same, or it would come later, over what the person did.
            Act::Launch { clip } => self
                .track_put_on(&act)
                .or_else(|| {
                    let made = self.song.records().get(clip)?;
                    made.owner()
                })
                .into_iter()
                .collect(),
            _ => self.track_put_on(&act).into_iter().collect(),
        };
        let taken = |track: &Id| {
            let (by, does) = did.persons.has(*track)?.clone();
            Some((*track, by, does))
        };
        let taken: Vec<Theirs> = tracks.iter().filter_map(taken).collect();
        if taken.is_empty() {
            return (vec![act], vec![]);
        }
        let is_free = |track: &Id| taken.iter().all(|(one, ..)| one != track);
        let free = tracks.iter().copied().filter(is_free);
        // Only giving every track back has others left.
        let left = free.map(|track| Act::Back { track: Some(track) });
        (left.collect(), taken)
    }

    /// Does what a cue asks for. A launch waits on if the change that makes its clip couldn't land. Says whether that was all.
    fn does_all(&mut self, number: u64, did: &mut Did) -> bool {
        // What landed just before this can have taken away the need for it.
        let Some(mut item) = self.queue.remove(&number) else {
            return false;
        };
        let acts = item.cue.as_mut().map(|cue| std::mem::take(&mut cue.acts));
        let (mut later, mut lacks) = (vec![], Lacks::default());
        // The tracks it does nothing on, because a person's cue is about them, and whether it does anything else.
        let (mut theirs, mut rest): (Vec<Theirs>, bool) = (vec![], false);
        for act in acts.into_iter().flatten() {
            did.ramps.asked(number, &item, &act);
            did.tempo.asked(number, &item.who, &act);
            if let Act::Restart { node } = act {
                did.restarts.push(Restart {
                    number,
                    who: item.who.clone(),
                    node,
                });
                rest = true;
                continue;
            }
            let (left, taken) = self.without_the_persons(&item, act, did);
            rest |= !left.is_empty();
            for one in taken {
                // It can do more than one thing to a track, and is told once.
                if theirs.iter().all(|(track, ..)| *track != one.0) {
                    theirs.push(one);
                }
            }
            for act in left {
                let maker = match act {
                    Act::Launch { clip: id } | Act::StartPlayer { player: id } => self.maker(id),
                    _ => None,
                };
                if let Some(maker) = maker {
                    lacks.files.extend(self.landing.lacks(maker).files);
                    lacks.changes.push(maker);
                    later.push(act);
                } else if !self.does(&act, number, &item, did) {
                    let gone = match act {
                        Act::Launch { clip } => Told::ClipIsGone { clip },
                        Act::StartPlayer { player } => Told::PlayerIsGone { player },
                        _ => continue,
                    };
                    self.tell(&item.who, number, gone);
                }
            }
        }
        for (track, by, does) in theirs {
            let told = Told::PersonsTrack {
                track,
                by,
                does,
                waited: item.held,
                rest: rest && later.is_empty(),
            };
            self.tell(&item.who, number, told);
        }
        if later.is_empty() {
            return true;
        }
        if item.lacks != lacks {
            let waits = Told::Waits {
                needs: lacks.changes.clone(),
                loading: lacks.files.iter().cloned().collect(),
            };
            self.tell(&item.who, number, waits);
        }
        if let Some(cue) = &mut item.cue {
            cue.acts = later;
            // What it launches later leaves the ramps alone that begin now.
            cue.spares.extend(did.ramps.of(number));
        }
        (item.held, item.lacks) = (true, lacks);
        self.queue.insert(number, item);
        false
    }

    /// Does one thing of a cue. Says whether that changed anything.
    fn does(&mut self, act: &Act, number: u64, item: &Item, did: &mut Did) -> bool {
        let who = &item.who;
        did.who = Some(who.clone());
        let none = BTreeSet::new();
        let spares = item.cue.as_ref().map_or(&none, |cue| &cue.spares);
        let was_playing = self.is_playing();
        let turned = match act {
            Act::Play { from } => {
                // Without a place it begins at the marker, or at the bars that this cue has go round.
                let begins = || match did.looped {
                    Some((cue, first)) if cue == number => first,
                    _ => self.play_marker(),
                };
                if let Some(to) = from.or_else(|| (!was_playing).then(begins)) {
                    self.goes_to(to);
                }
                if !was_playing {
                    if from.is_none() {
                        did.afresh.extend(self.begins_clips_anew(who));
                    }
                    self.starts();
                }
                from.is_some() || !was_playing
            }
            Act::Stop => {
                self.stops();
                if was_playing {
                    did.stopped_by = Some(who.clone());
                }
                was_playing
            }
            Act::Loop(loops) => {
                let before = self.clock.clone();
                let went = self.clock.loops(*loops, who, item.person);
                if went != Went::No {
                    self.work_out_again(&before, self.now().running);
                }
                did.goes_round |= went == Went::Round;
                let on = self.clock.band().filter(|_| loops.starts());
                did.looped = on.map(|(first, _)| (number, first)).or(did.looped);
                went == Went::Elsewhere
            }
            Act::Launch { .. } | Act::Silence { .. } | Act::Back { .. } => {
                let tracks = self.puts_on(act, who);
                did.afresh.extend(&tracks);
                if let Act::Launch { clip } = act {
                    let own = self.moved_by(*clip);
                    did.settings
                        .extend(self.gives_back(own, spares, who).settings);
                    self.starts_with_its_clip(*clip);
                }
                return !tracks.is_empty();
            }
            Act::Solo { .. } | Act::Unsolo { .. } => {
                let changed = self.solos(act, who);
                did.solo |= changed;
                return changed;
            }
            Act::GiveBack { node, setting } => {
                let one = vec![(*node, setting.clone())];
                let given_back = self.gives_back(one, spares, who).settings;
                did.settings.extend(given_back.iter().cloned());
                return !given_back.is_empty();
            }
            Act::AutomationOn { track } => {
                let off = self.with_automation_off(*track);
                let returned = self.gives_back(off.clone(), spares, who);
                let left = self.left_to_hands(&off, spares);
                self.forgets_turns(*track, spares);
                let given_back = returned.settings;
                if !given_back.is_empty() || !left.is_empty() {
                    self.notes_turned_on(who, *track, returned.ended, left);
                }
                did.settings.extend(given_back.iter().cloned());
                return !given_back.is_empty();
            }
            Act::EndRamp { node, setting } => {
                let ended = self.ends_ramp(*node, setting);
                did.settings.extend(ended.then(|| (*node, setting.clone())));
                return ended;
            }
            Act::StartPlayer { player } => return self.starts_player(*player, item, number),
            Act::EndPlayer { player } => {
                return self.stops_player(*player, who, Ended::By, &mut did.players);
            }
            // A ramp begins once everything else is done, and so does whatever is done to the tempo. A restart is for whoever
            // plays the song.
            Act::Ramp { .. }
            | Act::RampTempo { .. }
            | Act::EndTempoRamp
            | Act::GiveTempoBack
            | Act::Restart { .. } => return true,
        };
        did.turned |= turned;
        turned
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
