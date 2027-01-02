//! What a person or an agent can ask for: an edit, an undo, a cue, or taking back one that's waiting.
use crate::about::{About, Heard};
use crate::landing::Lacks;
use crate::log::What;
use crate::stage::{Cue, Item};
use crate::taken::{can_ramp, set_by, units};
use crate::tempo::TEMPOS;
use crate::{Act, Ask, Asked, Cancelled, Landed, Refused, Stage, Told, When};
use song::{By, Fact, Field, Id, Kind, LONGEST, Records, Step, Who};
use std::collections::BTreeSet;
use time::Ticks;

fn clip_owner(records: &Records, clip: Id) -> Option<Id> {
    records.get(clip)?.owner()
}

impl Stage {
    /// Changes the song, and lands that at its moment. `None` if everything was already as asked. But what a person sets to the value
    /// that an older change waits to set is a change too: it's heard now, and that one has nothing left to do there. A person's hand
    /// that was on what it sets is off after this.
    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        let moment = self.moment_of_edit(ask.moment())?;
        let set = if ask.person { set_by(&steps) } else { vec![] };
        self.step_begins();
        let were = self.settings_were();
        let (deed, group) = (ask.deed.as_ref(), ask.group.as_deref());
        let moved = ask.moved_bars.clone();
        let same = if ask.person {
            self.waits_for_the_same(&steps)
        } else {
            vec![]
        };
        let number = match group {
            // The title is about what's different from just before then, and not about the steps.
            Some(group) if ask.again && self.song.group(&ask.by.who, group).is_some() => {
                self.song.edit_again(group, steps, moved, ask.by.clone())?
            }
            _ => self
                .song
                .edit_as(deed, moved, &same, group, steps, ask.by.clone())?,
        };
        for which in &ask.holds {
            if let Some(number) = number {
                self.stays_for(which, number);
            }
        }
        let mut asked = number.map(|number| self.add_edit(number, &ask, moment));
        self.turned_by_an_edit(&set, number, &ask.by.who);
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&ask.by.who);
        if let (Some(player), Some(asked)) = (ask.ends, &mut asked) {
            asked.landed = self.ends_with_an_edit(player, asked.landed.take(), &ask.by.who);
        }
        if number.is_some() {
            self.notes(number, None, What::Edit);
        }
        Ok(asked)
    }

    /// What these steps set that a change still waits to set to what the song has already.
    fn waits_for_the_same(&self, steps: &[Step]) -> Vec<(Id, Field)> {
        let set = steps.iter().filter_map(|step| match step {
            Step::Set { id, field, .. } => Some((*id, &**field)),
            _ => None,
        });
        let set: Vec<(Id, &str)> = set.collect();
        self.landing.waits_for_the_same(self.song.records(), &set)
    }

    /// Undoes a change, landed or not, or its whole group. That's a change too, with a moment of its own.
    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        let moment = self.moment_of_edit(ask.moment())?;
        let is_in_time = ask.moment() == When::Now || self.is_undone_in_time(number, moment);
        if is_in_time && self.goes_unheard(number) {
            let cancelled = self.cancel(number, ask.by)?;
            let undo = cancelled.undo.expect("it's an edit");
            self.tell_whose_waits_again(undo, |stage, number| stage.is_still_to_come(number));
            return Ok(Asked {
                number: undo,
                landed: cancelled.landed,
                waiting: self.waiting().into_iter().find(|w| w.number == undo),
            });
        }
        self.step_begins();
        let were = self.settings_were();
        let undo = self.song.undo(number, ask.by.clone())?;
        let asked = match self.waited_for(number, moment) {
            Some(item) => {
                let item = Item {
                    who: ask.by.who.clone(),
                    // Bringing back an agent's doesn't bring anything forward.
                    person: item.person && ask.person,
                    back: true,
                    ..item
                };
                let asked = self.add_item(undo, item);
                if asked.waiting.is_some() {
                    self.tell_whose_waits_again(undo, |_, _| true);
                }
                asked
            }
            None => self.add_edit(undo, &ask, moment),
        };
        self.taken_back.remove(&number);
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&ask.by.who);
        self.notes(Some(undo), None, What::Edit);
        Ok(asked)
    }

    /// Whether this edit waits, and an undo at this moment isn't later. Not if it's an undo itself: a redo at a bar has a line of its own
    /// until then.
    fn is_undone_in_time(&self, number: u64, moment: Option<Ticks>) -> bool {
        let is_undo = |change: &song::Change| !change.undoes.is_empty();
        if self.song.change(number).is_none_or(is_undo) {
            return false;
        }
        let its = self.queue.get(&number).map(|item| item.moment);
        let is_first =
            |its: Option<Ticks>| its.is_none_or(|its| moment.is_some_and(|at| at <= its));
        its.is_some_and(is_first)
    }

    /// What this change cancelled, if its moment is still to come and is later than the one that's asked for now. Bringing it back waits
    /// for that, or it would be heard before its moment. All of it does, as an edit is never heard in halves.
    fn waited_for(&self, number: u64, asked: Option<Ticks>) -> Option<Item> {
        let items = self.taken_back.get(&number)?.iter();
        let item = items.max_by_key(|item| item.moment)?;
        let asked = asked?;
        let now = self.now().running;
        let is_later = |at: Ticks| at > now && at > asked;
        item.moment.is_none_or(is_later).then(|| item.clone())
    }

    /// Whether this one still waits, over an older one that waits to set the same knob, and nobody has touched its things since. An
    /// undo then only takes it out, as a cancel does. Otherwise the older one's value would be heard before its moment. If this one is
    /// an undo itself, what it undid waits again, unless that does something else too: then a redo is heard at once, all of it. The same
    /// goes for one that brought back what was cancelled, whatever that does: undone and brought back once more, it waits once more.
    fn goes_unheard(&self, number: u64) -> bool {
        let is_edit = |number| self.queue.get(&number).is_some_and(|i| i.cue.is_none());
        let change = self.song.change(number).filter(|c| c.group.is_none());
        let Some(change) = change.filter(|_| is_edit(number)) else {
            return false;
        };
        if self.song.undone_by(number).is_some() {
            return false;
        }
        let fits = || change.undoes.is_empty() || self.landing.only_gives_values(number);
        if !self.queue[&number].back && !(self.landing.is_over_another(number) && fits()) {
            return false;
        }
        let ids: BTreeSet<Id> = change.facts.iter().map(Fact::id).collect();
        let mut since = self.song.since(number).flat_map(|change| &change.facts);
        !since.any(|fact| ids.contains(&fact.id()))
    }

    /// Puts a cue in the queue: something to do that isn't an edit. At its moment all of it is done, after the edits that land
    /// there, and it comes back in [`Landed::cues`](crate::Landed::cues). If a clip it launches is still being made by a
    /// waiting change, that comes forward. If that has to wait for a recording, only this clip waits for it too.
    ///
    /// While playback is paused only a launch, a ramp or a player's start waits, unless it's asked for `now` or the same cue plays the song.
    pub fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        for act in &acts {
            self.can_be(act, &ask.by.who)?;
        }
        let tracks = self.tracks_of(&acts);
        self.can_loop(&acts)?;
        let does = self.loops_before_it_plays(&acts);
        let asked = match ask.person {
            true => ask.when.unwrap_or(self.usual_for_a_person(&acts)),
            false => ask.moment(),
        };
        let has = |what: fn(&Act) -> bool| acts.iter().any(what);
        let waits = has(|act| {
            matches!(
                act,
                Act::Launch { .. }
                    | Act::Ramp { .. }
                    | Act::RampTempo { .. }
                    | Act::StartPlayer { .. }
            )
        });
        let plays = has(|act| matches!(act, Act::Play { .. }));
        let at_once = !self.is_playing() && (plays || !waits);
        let moment = match at_once {
            true => Some(self.now().running),
            false => self.work_out(asked)?,
        };
        self.step_begins();
        self.takes_the_place(&acts, (&ask.by.who, ask.person), moment)?;
        let spares = self.hands_of_others(&ask.by.who);
        let units = units(self.song.records(), &acts);
        let come = self.is_playing() && moment.is_some_and(|at| at <= self.now().running);
        let item = Item {
            person: ask.person,
            asked,
            next_time: self.has_gone_by(asked),
            cue: Some(Cue {
                title: title.into(),
                acts: does,
                spares,
                units,
            }),
            tracks,
            moment,
            due: asked == When::Now || come || at_once,
            ..Item::new(ask.by.who.clone())
        };
        if item.person {
            self.marks_the_loop(item.loops());
        }
        let number = self.song.new_number();
        let asked = self.put_in_queue(number, item);
        self.goes_there_soon();
        let title = title.into();
        self.notes(Some(number), Some(ask.by), What::Cue { title, acts });
        Ok(asked)
    }

    /// The song as it will be, if this is in it. If not, what sounds: it's still heard until its removal lands.
    fn song_or_sound(&self, id: Id) -> &Records {
        match self.song.records().get(id) {
            Some(_) => self.song.records(),
            None => self.sound(),
        }
    }

    /// Whether it's about something that's in the song. What only stops, quiets or gives back something can also be about what's
    /// still heard, or nobody could stop that until its removal lands.
    fn can_be(&self, act: &Act, who: &Who) -> Result<(), Refused> {
        let is_there = |id: &Id, kind| id.kind() == kind && self.song.records().get(*id).is_some();
        let is_heard =
            |id: &Id, kind| id.kind() == kind && self.song_or_sound(*id).get(*id).is_some();
        let (can, wrong, fix) = match act {
            Act::Play { from } => (
                from.is_none_or(|at| (Ticks(0)..=Ticks(LONGEST)).contains(&at)),
                "No song is there",
                "Name a place in the song",
            ),
            Act::Launch { clip } => (
                is_there(clip, Kind::Clip),
                "That clip isn't in the song",
                "Name one that is",
            ),
            Act::StartPlayer { player } => (
                is_there(player, Kind::Player),
                "That player isn't in the song",
                "Name one that is",
            ),
            Act::EndPlayer { player } => (
                is_heard(player, Kind::Player),
                "That player isn't in the song",
                "Name one that is",
            ),
            Act::Ramp {
                node, setting, to, ..
            } if !can_ramp(self.song.records(), *node, setting, *to) => (
                false,
                "That isn't a value a setting of that device can go to",
                "Name one that's in its range",
            ),
            Act::GiveBack { node, setting }
            | Act::EndRamp { node, setting }
            | Act::Ramp { node, setting, .. } => {
                let hand = self.hand_on(*node, setting);
                let is_there = match act {
                    Act::Ramp { .. } => is_there(node, Kind::Node),
                    _ => is_heard(node, Kind::Node),
                };
                (
                    is_there && hand.is_none_or(|hand| hand == who),
                    "That setting isn't there, or a hand is on it",
                    "Name one that nobody is moving",
                )
            }
            Act::RampTempo { to, .. } if !(TEMPOS.0..=TEMPOS.1).contains(to) => (
                false,
                "No song can have that tempo",
                "Name one from 20 to 400",
            ),
            Act::RampTempo { .. } | Act::EndTempoRamp | Act::GiveTempoBack => (
                !self.is_under_anothers_hand(who),
                "A hand is on the tempo",
                "Wait until it's off",
            ),
            Act::Restart { node } => (
                is_heard(node, Kind::Node) || is_heard(node, Kind::Track),
                "That isn't in the song",
                "Name a device or a track that is",
            ),
            Act::Solo { track } if *track == Id::MAIN => (
                false,
                "Master can't be soloed, because every track is heard through it",
                "Solo the tracks you want to hear",
            ),
            Act::Silence { track }
            | Act::Back { track: Some(track) }
            | Act::Solo { track }
            | Act::Unsolo { track: Some(track) }
            | Act::AutomationOn { track: Some(track) } => (
                is_heard(track, Kind::Track),
                "That track isn't in the song",
                "Name one that is",
            ),
            // What it loops is looked at together with everything else.
            Act::Stop
            | Act::Back { track: None }
            | Act::Unsolo { track: None }
            | Act::AutomationOn { track: None }
            | Act::Loop(_) => return Ok(()),
        };
        can.then_some(()).ok_or_else(|| Refused::stage(wrong, fix))
    }

    /// The tracks a cue changes, as things are now.
    fn tracks_of(&self, acts: &[Act]) -> Vec<Id> {
        let mut tracks = BTreeSet::new();
        for act in acts {
            match act {
                Act::Play { .. }
                | Act::Stop
                | Act::Loop(_)
                | Act::RampTempo { .. }
                | Act::EndTempoRamp
                | Act::GiveTempoBack => {}
                Act::GiveBack { node, .. } | Act::Ramp { node, .. } | Act::EndRamp { node, .. } => {
                    tracks.extend(self.song_or_sound(*node).track_of(*node))
                }
                Act::Restart { node } => tracks.extend(match node.kind() {
                    Kind::Track => Some(*node),
                    _ => self.song_or_sound(*node).track_of(*node),
                }),
                Act::AutomationOn { track } => {
                    let settings = self.with_automation_off(*track).into_iter();
                    tracks.extend(settings.filter_map(|(node, _)| self.sound().track_of(node)));
                }
                Act::Launch { clip } => tracks.extend(clip_owner(self.song.records(), *clip)),
                Act::StartPlayer { player } | Act::EndPlayer { player } => {
                    let on = self.song_or_sound(*player).value(*player, "on");
                    let clip = on.and_then(|on| on.id());
                    tracks.extend(clip.and_then(|clip| clip_owner(self.song_or_sound(clip), clip)));
                }
                Act::Silence { track }
                | Act::Back { track: Some(track) }
                | Act::Solo { track }
                | Act::Unsolo { track: Some(track) } => {
                    tracks.insert(*track);
                }
                Act::Unsolo { track: None } => tracks.extend(self.soloed.keys()),
                Act::Back { track: None } => tracks.extend(self.on_tracks.away()),
            }
        }
        tracks.into_iter().collect()
    }

    /// A person presses Play or Pause, or goes to another place. What agents have waiting that would do such a thing
    /// too is taken out, and they're told. Or the music would stop or jump a bar later, because of something asked before.
    /// One that also launches something goes as a whole: a cue is done in full or not at all.
    pub fn a_person_went_first(&mut self) {
        self.takes_out_what_turns(&Told::PersonFirst);
        self.was_moved();
    }

    /// Takes out what agents have waiting that would start, stop or move the song, and tells them this.
    pub(crate) fn takes_out_what_turns(&mut self, told: &Told) {
        let agents = self.queue.iter().filter(|(_, item)| !item.person);
        let would = agents.filter(|(_, item)| {
            let mut acts = item.cue.iter().flat_map(|cue| &cue.acts);
            acts.any(|act| matches!(act, Act::Play { .. } | Act::Stop))
        });
        for number in would.map(|(number, _)| *number).collect::<Vec<_>>() {
            if let Some(item) = self.queue.remove(&number) {
                self.tell(&item.who, number, told.clone());
            }
        }
    }

    /// Takes back one thing that's still waiting, and nothing else, even if it's in a group. Nothing that can be heard
    /// changes. Refused if a later edit needs it.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        let Some(item) = self.queue.get(&number).cloned() else {
            let wrong = format!("#{number} isn't waiting");
            return Err(match self.song.change(number) {
                Some(_) => Refused::stage(wrong + " any more", "Undo it instead"),
                None => Refused::stage(wrong, "Look at the list of what is"),
            });
        };
        let who = by.who.clone();
        let (mut undo, mut landed) = (None, None);
        self.step_begins();
        let were = self.settings_were();
        let asked_by = by.clone();
        if item.cue.is_some() {
            self.queue.remove(&number);
            if item.own {
                landed = self.stays_outside();
            }
        } else {
            let late = self.late_without(&BTreeSet::from([number]));
            let brought_back = if item.back {
                self.brought_back_by(number)
            } else {
                vec![]
            };
            let made = self.song.cancel(number, by)?;
            undo = Some(made);
            self.keeps_the_moments_of(vec![item.clone()], made);
            for (to, number) in brought_back {
                if ![&who, &item.who].contains(&&to) {
                    self.tell(&to, number, Told::Cancelled { by: who.clone() });
                }
            }
            let change = self.song.change(made).expect("it was just made");
            self.landing.add(self.song.records(), change);
            let bars = change.moved_bars.clone();
            self.recorded_goes_along(&bars);
            if self.landing.forget(number, made, self.song.since(number)) {
                self.queue.remove(&number);
                self.note_landed([number, made]);
                self.get_new_moments(late);
            } else {
                // The same thing was changed again in between, so they land together when it would have.
                let undo = Item {
                    who: who.clone(),
                    // Taking back a person's doesn't let an agent bring anything forward.
                    person: item.person && item.who == who,
                    // Whoever took it back is told what this waits for.
                    held: false,
                    lacks: Lacks::default(),
                    tells: false,
                    ..item.clone()
                };
                self.queue.insert(made, undo);
            }
        }
        if item.who != who {
            self.tell(&item.who, number, Told::Cancelled { by: who });
        }
        let settled = self.settle_what_is_due(true);
        // Both are right here, so they're one.
        landed = match (landed, settled) {
            (Some(_), Some(settled)) => Some(Landed {
                goes_round: true,
                ..settled
            }),
            (landed, settled) => landed.or(settled),
        };
        self.settings_moved_by_hand(&were);
        self.macros_move_the_tempo(&asked_by.who);
        self.goes_there_soon();
        match undo {
            Some(_) => self.notes(undo, None, What::Edit),
            None => self.notes(None, Some(asked_by), What::TookBack),
        };
        Ok(Cancelled { undo, landed })
    }

    /// This change has cancelled these edits. Those that are held have no moment any more.
    pub(crate) fn keeps_the_moments_of(&mut self, mut items: Vec<Item>, undo: u64) {
        items.retain(|item| !item.due);
        if !items.is_empty() {
            self.taken_back.insert(undo, items);
        }
    }

    /// The agents' edits that are held, and would land right now if these were taken back. Only a cut can be waiting for
    /// something that may be taken back, and others wait for it through that cut. Mostly there's none, and that's quick to see.
    pub(crate) fn late_without(&mut self, gone: &BTreeSet<u64>) -> Vec<u64> {
        let edits = { self.queue.iter() }.filter(|(_, item)| item.due && item.cue.is_none());
        let edits = edits.map(|(number, _)| *number);
        let edits: Vec<u64> = edits.filter(|number| !gone.contains(number)).collect();
        if !{ edits.iter() }.any(|n| self.landing.is_cut_that_waits(*n, gone)) {
            return vec![];
        }
        let is_playing = self.clock.playing;
        let mut late = edits;
        late.retain(|n| {
            self.queue[n].can_be_late(is_playing) && {
                self.landing.forget_old(*n);
                let lacks = self.landing.lacks(*n).changes;
                lacks.iter().any(|number| gone.contains(number))
            }
        });
        late
    }

    /// While playback is paused, an edit lands at once.
    pub(crate) fn moment_of_edit(&self, asked: When) -> Result<Option<Ticks>, Refused> {
        if self.is_playing() {
            self.work_out(asked)
        } else {
            Ok(Some(self.now().running))
        }
    }

    pub(crate) fn add_edit(&mut self, number: u64, ask: &Ask, moment: Option<Ticks>) -> Asked {
        let item = Item {
            person: ask.person,
            asked: ask.moment(),
            next_time: self.has_gone_by(ask.moment()),
            moment,
            ..Item::new(ask.by.who.clone())
        };
        self.landing.cuts(self.song.records(), &ask.cuts);
        self.add_item(number, item)
    }

    /// `item` has whose it is and its moment.
    fn add_item(&mut self, number: u64, item: Item) -> Asked {
        let (now, moment) = (self.now().running, item.moment);
        let change = self.song.change(number).expect("it was just made");
        let about = About::new(self.song.records(), self.landing.sound(), &change.facts);
        let launched = |clip| {
            let mut cues = self.queue.values();
            self.on_tracks.is_launched(clip) || cues.any(|cue| cue.launches().any(|c| c == clip))
        };
        let before = Heard {
            stretches: moment.map(|at| self.clock.stretches(now, at)),
            launched: &launched,
            runs: &|player| {
                let mut cues = self.queue.values();
                self.players.has(player) || cues.any(|cue| cue.starts_player(player))
            },
        };
        // What nobody can hear before its moment doesn't have to wait for it.
        let due = moment.is_some_and(|at| at <= now) || !about.heard(&before);
        let item = Item {
            tracks: about.tracks(),
            moment: if due { Some(now) } else { moment },
            due,
            tells: !change.undoes.is_empty(),
            ..item
        };
        self.landing.add(self.song.records(), change);
        let bars = change.moved_bars.clone();
        self.recorded_goes_along(&bars);
        self.put_in_queue(number, item)
    }

    fn put_in_queue(&mut self, number: u64, item: Item) -> Asked {
        let is_edit = item.cue.is_none();
        self.queue.insert(number, item);
        // Even if it isn't due itself, a person's that's held may need just this.
        let held_too =
            is_edit && (self.swaps_give_way_to(number) || !self.landing.is_simple(number));
        let landed = self.settle_what_is_due(held_too);
        let waits = self.queue.contains_key(&number);
        // The answer says what it waits for, so that can't come later.
        if self.unlisted.contains(&number) {
            self.say_what_it_lacks(number);
        }
        let waiting = waits.then(|| {
            let (files, too_late) = (self.landing.files_to_come(), self.too_late());
            self.line(number, &files, too_late.as_ref())
        });
        Asked {
            number,
            landed,
            waiting,
        }
    }
}
