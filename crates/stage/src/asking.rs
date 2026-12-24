//! What a person or an agent can ask for: an edit, an undo, a cue, or taking back one that's waiting.
use crate::about::{About, Heard, clip_of, clips_in};
use crate::landing::Lacks;
use crate::log::What;
use crate::stage::{Cue, Item};
use crate::taken::{can_ramp, set_by, units};
use crate::{Act, Ask, Asked, Cancelled, Landed, OnTrack, Refused, Stage, Told, When};
use song::{By, Change, Fact, Id, Kind, LONGEST, Records, Step, Who};
use std::collections::BTreeSet;
use time::Ticks;

fn clip_owner(records: &Records, clip: Id) -> Option<Id> {
    records.get(clip)?.owner()
}

impl Stage {
    /// Changes the song, and lands that at its moment. `None` if everything was already as asked. A person's hand that was on what
    /// it sets is off after this.
    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        let clips = clips_in(self.song.records(), &steps);
        let moment = self.moment_of_edit(ask.moment(), &clips)?;
        let set = if ask.person { set_by(&steps) } else { vec![] };
        self.step_begins();
        let number = match &ask.group {
            Some(group) => self.song.edit_group(group, steps, ask.by.clone())?,
            None => self.song.edit(steps, ask.by.clone())?,
        };
        let asked = number.map(|number| self.add_edit(number, &ask, clips, moment));
        self.turned_by_an_edit(&set, number, &ask.by.who);
        if number.is_some() {
            self.notes(number, None, What::Edit);
        }
        Ok(asked)
    }

    /// Undoes a change, landed or not, or its whole group. That's a change too, with a moment of its own.
    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        let clips = self.clips_of_change(number);
        let moment = self.moment_of_edit(ask.moment(), &clips)?;
        self.step_begins();
        let undo = self.song.undo(number, ask.by.clone())?;
        let asked = self.add_edit(undo, &ask, clips, moment);
        self.notes(Some(undo), None, What::Edit);
        Ok(asked)
    }

    /// Puts a cue in the queue: something to do that isn't an edit. At its moment all of it is done, after the edits that land
    /// there, and it comes back in [`Landed::cues`](crate::Landed::cues). If a clip it launches is still being made by a
    /// waiting change, that comes forward. If that has to wait for a recording, only this clip waits for it too.
    ///
    /// While playback is paused only a launch or a ramp waits, unless it's asked for `now` or the same cue plays the song.
    pub fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        for act in &acts {
            self.can_be(act, &ask.by.who)?;
        }
        let tracks = self.tracks_of(&acts);
        // A loop's end is that of what these tracks play until then.
        let clips: Vec<Id> = tracks.iter().flat_map(|id| self.plays_now(*id)).collect();
        self.can_loop(&acts)?;
        let asked = match ask.person {
            true => ask.when.unwrap_or(self.usual_for_a_person(&acts)),
            false => ask.moment(),
        };
        let has = |what: fn(&Act) -> bool| acts.iter().any(what);
        let waits = has(|act| matches!(act, Act::Launch { .. } | Act::Ramp { .. }));
        let plays = has(|act| matches!(act, Act::Play { .. }));
        let at_once = !self.is_playing() && (plays || !waits);
        let moment = match at_once {
            true => Some(self.now().running),
            false => self.work_out(asked, &clips)?,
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
                acts: acts.clone(),
                spares,
                units,
            }),
            tracks,
            clips,
            moment,
            due: asked == When::Now || come || at_once,
            ..Item::new(ask.by.who.clone())
        };
        let number = self.song.new_number();
        let asked = self.put_in_queue(number, item);
        let title = title.into();
        self.notes(Some(number), Some(ask.by), What::Cue { title, acts });
        Ok(asked)
    }

    /// Whether it's about something that's in the song.
    fn can_be(&self, act: &Act, who: &Who) -> Result<(), Refused> {
        let is_there = |id: &Id, kind| id.kind() == kind && self.song.records().get(*id).is_some();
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
            Act::Ramp {
                node, setting, to, ..
            } if !can_ramp(self.song.records(), *node, setting, *to) => (
                false,
                "That isn't a value a setting of that node can go to",
                "Name one that's in its range",
            ),
            Act::GiveBack { node, setting }
            | Act::EndRamp { node, setting }
            | Act::Ramp { node, setting, .. } => {
                let hand = self.hand_on(*node, setting);
                (
                    is_there(node, Kind::Node) && hand.is_none_or(|hand| hand == who),
                    "That setting isn't there, or a hand is on it",
                    "Name one that nobody is moving",
                )
            }
            Act::Silence { track }
            | Act::Back { track: Some(track) }
            | Act::AutomationOn { track: Some(track) } => (
                is_there(track, Kind::Track),
                "That track isn't in the song",
                "Name one that is",
            ),
            // What it loops is looked at together with everything else.
            Act::Stop
            | Act::Back { track: None }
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
                Act::Play { .. } | Act::Stop | Act::Loop(_) => {}
                Act::GiveBack { node, .. } | Act::Ramp { node, .. } | Act::EndRamp { node, .. } => {
                    tracks.extend(self.song.records().track_of(*node))
                }
                Act::AutomationOn { track } => {
                    let settings = self.with_automation_off(*track).into_iter();
                    tracks.extend(settings.filter_map(|(node, _)| self.sound().track_of(node)));
                }
                Act::Launch { clip } => tracks.extend(clip_owner(self.song.records(), *clip)),
                Act::Silence { track } | Act::Back { track: Some(track) } => {
                    tracks.insert(*track);
                }
                Act::Back { track: None } => tracks.extend(self.on_tracks.away()),
            }
        }
        tracks.into_iter().collect()
    }

    /// The clips a track plays now or may come to: the one it was told to, or those on the timeline.
    fn plays_now(&self, track: Id) -> Vec<Id> {
        match self.on_tracks.of(track) {
            OnTrack::Clip { clip, .. } => vec![*clip],
            OnTrack::Nothing { .. } => vec![],
            OnTrack::Timeline => {
                let clips = self.sound().naming_of(track, Kind::Clip);
                clips.collect()
            }
        }
    }

    /// A person presses Play or Pause, or goes to another place. What agents have waiting that would do such a thing
    /// too is taken out, and they're told. Or the music would stop or jump a bar later, because of something asked before.
    /// One that also launches something goes as a whole: a cue is done in full or not at all.
    pub fn a_person_went_first(&mut self) {
        let agents = self.queue.iter().filter(|(_, item)| !item.person);
        let would = agents.filter(|(_, item)| {
            let mut acts = item.cue.iter().flat_map(|cue| &cue.acts);
            acts.any(|act| matches!(act, Act::Play { .. } | Act::Stop))
        });
        for number in would.map(|(number, _)| *number).collect::<Vec<_>>() {
            if let Some(item) = self.queue.remove(&number) {
                self.tell(&item.who, number, Told::PersonFirst);
            }
        }
        self.was_moved();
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
        let asked_by = by.clone();
        if item.cue.is_some() {
            self.queue.remove(&number);
            landed = self.stays_outside();
        } else {
            let made = self.song.cancel(number, by)?;
            undo = Some(made);
            let change = self.song.change(made).expect("it was just made");
            self.landing.add(change);
            if self.landing.forget(number, made, self.song.since(number)) {
                self.queue.remove(&number);
                self.note_landed([number, made]);
                self.never_landed.extend([number, made]);
                let oldest = self.queue.keys().next().copied();
                let is_newer = |n: &u64| oldest.is_some_and(|oldest| *n > oldest);
                self.never_landed.retain(is_newer);
            } else {
                // The same thing was changed again in between, so they land together when it would have.
                let undo = Item {
                    who: who.clone(),
                    // Taking back a person's doesn't let an agent bring anything forward.
                    person: item.person && item.who == who,
                    // Whoever took it back is told what this waits for.
                    held: false,
                    lacks: Lacks::default(),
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
        match undo {
            Some(_) => self.notes(undo, None, What::Edit),
            None => self.notes(None, Some(asked_by), What::TookBack),
        };
        Ok(Cancelled { undo, landed })
    }

    fn clips_of_change(&self, number: u64) -> Vec<Id> {
        let Some(change) = self.song.change(number) else {
            return vec![];
        };
        let all: Vec<&Change> = match &change.group {
            Some(group) => {
                let since = self.song.since(group.first - 1);
                let first = |c: &Change| c.group.as_ref().map(|g| g.first);
                since.filter(|c| first(c) == Some(group.first)).collect()
            }
            None => vec![change],
        };
        let ids = all.iter().flat_map(|c| &c.facts).map(Fact::id);
        let clips = ids.filter_map(|id| clip_of(self.song.records(), id));
        clips.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// While playback is paused, an edit lands at once.
    fn moment_of_edit(&self, asked: When, clips: &[Id]) -> Result<Option<Ticks>, Refused> {
        if self.is_playing() {
            self.work_out(asked, clips)
        } else {
            Ok(Some(self.now().running))
        }
    }

    fn add_edit(&mut self, number: u64, ask: &Ask, clips: Vec<Id>, moment: Option<Ticks>) -> Asked {
        let now = self.now().running;
        let change = self.song.change(number).expect("it was just made");
        let about = About::new(self.song.records(), self.landing.sound(), &change.facts);
        let launched = |clip| {
            let mut cues = self.queue.values();
            self.on_tracks.is_launched(clip) || cues.any(|cue| cue.launches().any(|c| c == clip))
        };
        let before = Heard {
            stretches: moment.map(|at| self.clock.stretches(now, at)),
            launched: &launched,
        };
        // What nobody can hear before its moment doesn't have to wait for it.
        let due = moment.is_some_and(|at| at <= now) || !about.heard(&before);
        let item = Item {
            person: ask.person,
            asked: ask.moment(),
            next_time: self.has_gone_by(ask.moment()),
            tracks: about.tracks(),
            clips,
            moment: if due { Some(now) } else { moment },
            due,
            ..Item::new(ask.by.who.clone())
        };
        self.landing.add(change);
        self.put_in_queue(number, item)
    }

    fn put_in_queue(&mut self, number: u64, item: Item) -> Asked {
        let is_edit = item.cue.is_none();
        self.queue.insert(number, item);
        // Even if it isn't due itself, a person's that's held may need just this.
        let held_too = is_edit && !self.landing.is_simple(number);
        let landed = self.settle_what_is_due(held_too);
        let waits = self.queue.contains_key(&number);
        // The answer says what it waits for, so that can't come later.
        if self.unlisted.contains(&number) {
            self.say_what_it_lacks(number);
        }
        let waiting = waits.then(|| self.line(number, &self.landing.files_to_come()));
        Asked {
            number,
            landed,
            waiting,
        }
    }
}
