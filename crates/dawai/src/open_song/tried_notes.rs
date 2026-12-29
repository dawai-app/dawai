//! Notes that somebody tries by pressing a key in a window. They're heard through a track of the song and are never in it: the
//! stage isn't told, so they're in no log and no undo, and Keep doesn't know of them.
//!
//! While the song stands still the player that's there is used if a person may hear it, and another one if not. Either way the
//! song stays where it is, and what an agent starts afterwards is as silent as before.
use super::{Away, Moves, OpenSong, PlayedBy, can_be_heard};
use engine::When;
use kit::BLOCK;
use link::{Silent, TryNote};
use mac::State;
use song::{Fact, Id, Kind, Part, Record, Records, Value};
use stage::Landed;
use std::time::Instant;
use translator::node_id;

/// Which note: the number of the window's connection, and the window's own number for it.
type By = (u64, u64);

/// So many can be down at once. The one that's down longest makes way.
const MOST: usize = 64;

/// The notes that are held.
#[derive(Default)]
pub(super) struct Held {
    all: Vec<Note>,
    /// How many there have been. It's the number the player knows each by.
    count: u64,
}

struct Note {
    by: By,
    number: u64,
    /// The key is up, and the player couldn't be told yet.
    is_up: bool,
    /// It's for the guest: a sound that isn't in the song.
    is_guests: bool,
    /// The key and velocity, while no plan with the guest in it has gone to the player.
    waits: Option<(u8, u8)>,
}

impl Held {
    /// The player that had them is.
    pub(super) fn are_gone(&mut self) {
        self.all.clear();
    }

    /// The guest goes, or another sound takes its place, and what's held on it ends with it.
    pub(super) fn lets_go_of_guests(&mut self) {
        self.never_begin_late();
        let its = self.all.iter_mut().filter(|note| note.is_guests);
        its.for_each(|note| note.is_up = true);
    }

    /// The song stops, and with it goes the plan that would have brought the guest. So what waits for that isn't heard at all, or it
    /// would be with the next Play.
    pub(super) fn never_begin_late(&mut self) {
        self.all.retain(|note| note.waits.is_none());
    }

    pub(super) fn has_a_guests_key(&self) -> bool {
        self.all.iter().any(|note| note.is_guests && !note.is_up)
    }

    /// Whether any key is down, also one that hasn't sounded yet.
    pub(super) fn has_a_key(&self) -> bool {
        self.all.iter().any(|note| !note.is_up)
    }

    fn next(&mut self) -> u64 {
        self.count += 1;
        self.count
    }
}

impl OpenSong {
    /// See [`link::Dawai::try_note`].
    pub(super) fn tries_a_note(&mut self, by: By, note: TryNote) -> Result<Option<Silent>, String> {
        self.wake();
        self.can_play()?;
        // The same number again is another note.
        self.lets_go_of_a_note(by);
        let sound = self.stage.sound();
        if sound.get(note.track).is_none() {
            return Err("that track isn't in the song".into());
        }
        let Some(plays) = boxes(sound, note.track).next() else {
            return Ok(Some(Silent::NoInstrument));
        };
        if !self.stage.is_playing() {
            self.stands_ready()?;
        }
        self.makes_room();
        let Some(heard) = &mut self.heard else {
            return Err("there's nothing that could play it".into());
        };
        let number = self.held.next();
        let key = (note.pitch, note.velocity);
        heard.remote.try_note(node_id(plays), key, number)?;
        self.held.all.push(Note {
            by,
            number,
            is_up: false,
            is_guests: false,
            waits: None,
        });
        Ok(self.why_silent(note.track))
    }

    fn makes_room(&mut self) {
        if self.held.all.len() >= MOST {
            let oldest = self.held.all[0].by;
            self.lets_go_of_a_note(oldest);
        }
    }

    /// A note for the guest. It begins once the player has a plan with that in it.
    pub(super) fn holds_a_guests_note(&mut self, by: By, key: (u8, u8)) {
        self.makes_room();
        // Of those that wait only the newest is heard, or many taps would begin at once.
        self.held
            .all
            .retain(|note| note.waits.is_none() || !note.is_up);
        let number = self.held.next();
        self.held.all.push(Note {
            by,
            number,
            is_up: false,
            is_guests: true,
            waits: Some(key),
        });
        self.guest_was_played();
        self.tells_which_keys_are_up();
    }

    fn guest_was_played(&mut self) {
        let given = self.heard.as_ref().map(|heard| heard.given());
        self.guests.is_played(given.unwrap_or(0));
    }

    /// See [`link::Dawai::let_go_note`].
    pub(super) fn lets_go_of_a_note(&mut self, by: By) {
        self.guests.reads_no_more(|its| its == by);
        self.keys_are_up(|note| note.by == by);
    }

    /// The window with this connection has gone.
    pub(super) fn lets_go_of_notes_by(&mut self, line: u64) {
        self.guests.reads_no_more(|its| its.0 == line);
        self.keys_are_up(|note| note.by.0 == line);
    }

    fn keys_are_up(&mut self, which: impl Fn(&Note) -> bool) {
        let had_a_guests = self.held.has_a_guests_key();
        let its = self.held.all.iter_mut().filter(|note| which(note));
        its.for_each(|note| note.is_up = true);
        if had_a_guests {
            self.guest_was_played();
        }
        self.tells_which_keys_are_up();
    }

    /// Whether the player still has to be told of a key. It had no room, as while a device is slow to start, or it hasn't got the
    /// guest yet.
    pub(super) fn owes_a_key(&self) -> bool {
        let mut all = self.held.all.iter();
        all.any(|note| note.is_up || note.waits.is_some())
    }

    /// And before that, which keys are down on a guest that has just come.
    pub(super) fn tells_which_keys_are_up(&mut self) {
        let heard = &mut self.heard;
        if let (Some(plays), Some(heard)) = (self.guests.plays(), &mut *heard) {
            for note in &mut self.held.all {
                note.waits = note
                    .waits
                    .filter(|key| heard.remote.try_note(plays, *key, note.number).is_err());
            }
        }
        self.held.all.retain(|note| match heard {
            Some(heard) if note.is_up && note.waits.is_none() => {
                heard.remote.let_go_of_note(note.number).is_err()
            }
            Some(_) => true,
            None => false,
        });
    }

    /// The person pauses, and every tried note ends too, also one that would play to the end of its sound.
    pub(super) fn ends_tried_notes(&mut self) {
        self.guests.reads_no_more(|_| true);
        self.guests.draws_no_more();
        if self.held.count == 0 {
            return;
        }
        let ended = match &mut self.heard {
            Some(heard) => heard.remote.end_tried(None).is_ok(),
            None => true,
        };
        match ended {
            true => self.held.are_gone(),
            false => {
                self.held.never_begin_late();
                self.keys_are_up(|_| true);
            }
        }
    }

    /// While the song stands still, something has landed. Notes and clips make no difference to a note that's tried, nor to what
    /// rings.
    pub(super) fn falls_behind(&mut self, landed: &Landed) {
        let through = [
            // Where the song ends, automation stays.
            Kind::Song,
            Kind::Track,
            Kind::Node,
            Kind::Rack,
            Kind::Entry,
            Kind::Cable,
            Kind::Sample,
            Kind::Curve,
            Kind::Point,
        ];
        let facts = landed
            .facts
            .iter()
            .filter(|fact| can_be_heard(self.stage.sound(), fact))
            .filter(|fact| through.contains(&fact.id().kind()));
        // A setting has a quicker way there, which slides: see `what_rings_follows`.
        let is_setting = |fact: &Fact| matches!(fact, Fact::Set { field, .. } if field.to_string().starts_with("set."));
        let (mut is_other, mut is_more) = (false, landed.solo);
        for fact in facts {
            is_other = true;
            is_more |= !is_setting(fact) && fact.id().kind() != Kind::Song;
        }
        if let Some(heard) = &mut self.heard {
            let went = landed.turn.is_some();
            heard.behind |= is_other || landed.solo || went || !landed.settings.is_empty();
            heard.owes |= is_more;
        }
    }

    /// Whether what rings hasn't heard an edit yet, and can. On a device that's closed or has another rate nothing rings.
    pub(super) fn owes_what_rings_a_plan(&self) -> bool {
        let owes = self.heard.as_ref().is_some_and(|heard| heard.owes);
        owes && !self.stage.is_playing() && self.follows_at_once()
    }

    /// While the song stands still, what rings goes through the song as the last edits have left it: a device that was switched off
    /// or removed, a cable, a solo. Anyone's edit, because turning things down is the only way to end an echo that grows. No note
    /// begins or ends by it. One plan is on its way at a time, so edits that come close together share the next.
    pub(super) fn what_rings_catches_up(&mut self) {
        if !self.owes_what_rings_a_plan() {
            return;
        }
        let Some(heard) = &mut self.heard else { return };
        if !heard.away.is_empty() || !heard.remote.has_room() {
            return; // soon
        }
        (heard.owes, heard.behind) = (false, true);
        // There's room, so one that's refused would be refused again. The next Play says why.
        let _ = self.catches_up();
    }

    /// The song stands still, and there's a player that a person may hear and that has the song as it is now.
    pub(super) fn stands_ready(&mut self) -> Result<(), String> {
        let is_right = self.heard.as_mut().is_some_and(|heard| {
            let may_be_heard = match (&heard.by, &self.moves) {
                (PlayedBy::Device(_), Moves::Speakers(speakers)) => {
                    let rate = speakers.state().as_ref().and_then(State::device);
                    !speakers.is_let_go() && rate.is_some_and(|device| device.rate == heard.rate)
                }
                (PlayedBy::Steps(..), _) => true,
                (PlayedBy::Device(_), _) => false,
            };
            may_be_heard && heard.refused.is_none() && heard.off().is_empty()
        });
        if !(is_right && self.catches_up().is_ok()) {
            let now = self.stage.now();
            self.new_player(now.song, now.running, true)?;
            if self.stage.course().is_moved() {
                self.what_rings_goes_by_it();
            }
        }
        if let Moves::Speakers(speakers) = &self.moves {
            speakers.wake();
        }
        Ok(())
    }

    /// Nodes, cables or settings have changed since the player's last plan, or somebody went elsewhere, so it gets another. What
    /// rings hears that too, and the song stands where it is now.
    pub(super) fn catches_up(&mut self) -> Result<(), String> {
        let (piece, stands_at) = (self.piece(), self.stage.now().song);
        let Some(heard) = self.heard.as_mut().filter(|heard| heard.behind) else {
            return Ok(());
        };
        heard.follow(&mut self.late);
        let since = heard.since.1;
        let (plan, clips, shut) = (self.plan(since)?, self.clips(), self.shut_now());
        let says: Vec<_> = shut.iter().copied().collect();
        let Some(heard) = &mut self.heard else {
            return Ok(());
        };
        // Right after an agent's stop the song still plays for a moment, and nothing of that is cut.
        let stopped = heard.stopped + BLOCK as i64;
        let when = match stopped > heard.given() + heard.early as i64 {
            true => When::At(stopped + heard.remote.early() as i64),
            false => When::Now,
        };
        let number = heard.remote.change_standing(plan, stands_at, when, &says)?;
        let before = heard.away.back().map_or(&heard.time, |last| &last.time);
        let time = before.clone();
        heard.away.push_back(Away {
            number,
            // It's for no moment, so it's never late.
            at: i64::MAX,
            tempo: false,
            goes: false,
            time,
            clips,
        });
        heard.shut = shut;
        (heard.behind, heard.owes) = (false, false);
        self.guests.is_handed_over();
        let taken = heard.ready_by(piece).max(stopped);
        heard.free = heard.free.max(taken) + heard.over_after(heard.remote.late());
        // For freeing the plan before.
        self.paused = Some(Instant::now());
        Ok(())
    }

    /// Why nobody hears a note on this track, if that's known from the song.
    fn why_silent(&self, track: Id) -> Option<Silent> {
        let sound = self.stage.sound();
        if !self.gets_out(track, &mut vec![]) {
            return Some(Silent::Muted);
        }
        if self.stage.unheard_by_solo().contains(&track) {
            return Some(Silent::NotSoloed);
        }
        let mut samples = boxes(sound, track).flat_map(|a| samples_in(sound, a));
        let first = samples.next()?;
        let is_there = |sample: Id| self.has_loaded(sample);
        (!is_there(first) && !samples.any(is_there)).then_some(Silent::NotLoaded)
    }
}

impl OpenSong {
    pub(super) fn is_muted(&self, track: Id) -> bool {
        let sound = self.stage.sound();
        let mute = sound.own_node(track, Part::Mute);
        let is = mute.and_then(|mute| sound.value(mute, "set.mute"));
        is.and_then(|is| is.switch()) == Some(true)
    }

    /// Whether some way from this track to the speakers has no mute on it, through the groups and sends it goes to. `seen` is for
    /// tracks that lead back to themselves.
    fn gets_out(&self, track: Id, seen: &mut Vec<Id>) -> bool {
        let is_muted = self.is_muted(track);
        if track == Id::MAIN {
            return !is_muted;
        }
        if seen.contains(&track) {
            return false;
        }
        seen.push(track);
        let goes_to = self.stage.sound().goes_to(track);
        if goes_to.is_empty() {
            return !is_muted;
        }
        let mut ways = goes_to.into_iter();
        ways.any(|(to, after)| !(is_muted && after) && self.gets_out(to, seen))
    }
}

/// The Notes boxes of a track that are on.
fn boxes(sound: &Records, track: Id) -> impl Iterator<Item = Id> {
    let nodes = sound.naming_of(track, Kind::Node);
    nodes.filter(move |id| {
        let Some(node) = sound.get(*id).filter(|node| node.owner() == Some(track)) else {
            return false;
        };
        let is = node.get("is").and_then(Value::text);
        let holds = is.and_then(|is| Some(sound.nodes().get(is)?.holds_nodes));
        holds == Some(true) && song::is_on(sound, *id)
    })
}

/// The recordings that the nodes in this box play.
fn samples_in(sound: &Records, notes: Id) -> impl Iterator<Item = Id> {
    let inside = sound.naming_of(notes, Kind::Node);
    let all = inside.flat_map(|node| {
        let entries = sound.naming_of(node, Kind::Entry);
        [node].into_iter().chain(entries)
    });
    let named = |record: &Record| -> Vec<Id> {
        let ids = record.fields().filter_map(|(_, value)| value.id());
        ids.filter(|id| id.kind() == Kind::Sample).collect()
    };
    all.filter_map(|id| sound.get(id)).flat_map(named)
}
