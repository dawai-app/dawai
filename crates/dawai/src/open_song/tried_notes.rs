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
use song::{Id, Kind, Part, Record, Records, Value};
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
    /// The key is up, and the player had no room to be told.
    is_up: bool,
}

impl Held {
    /// The player that had them is.
    pub(super) fn are_gone(&mut self) {
        self.all.clear();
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
        } else if !self.is_wanted() {
            // It goes through the same final mix, so it can't be heard without what an agent started.
            return Err("the song plays with its sound off. Press \"Hear it\" first".into());
        }
        if self.held.all.len() >= MOST {
            let oldest = self.held.all[0].by;
            self.lets_go_of_a_note(oldest);
        }
        let Some(heard) = &mut self.heard else {
            return Err("there's nothing that could play it".into());
        };
        self.held.count += 1;
        let number = self.held.count;
        let key = (note.pitch, note.velocity);
        heard.remote.try_note(node_id(plays), key, number)?;
        self.held.all.push(Note {
            by,
            number,
            is_up: false,
        });
        Ok(self.why_silent(note.track))
    }

    /// See [`link::Dawai::let_go_note`].
    pub(super) fn lets_go_of_a_note(&mut self, by: By) {
        self.keys_are_up(|note| note.by == by);
    }

    /// The window with this connection has gone.
    pub(super) fn lets_go_of_notes_by(&mut self, line: u64) {
        self.keys_are_up(|note| note.by.0 == line);
    }

    fn keys_are_up(&mut self, which: impl Fn(&Note) -> bool) {
        let its = self.held.all.iter_mut().filter(|note| which(note));
        its.for_each(|note| note.is_up = true);
        self.tells_which_keys_are_up();
    }

    /// Whether the player still has to be told of a key that's up. It had no room, as while a device is slow to start.
    pub(super) fn owes_a_key(&self) -> bool {
        self.held.all.iter().any(|note| note.is_up)
    }

    pub(super) fn tells_which_keys_are_up(&mut self) {
        let heard = &mut self.heard;
        self.held.all.retain(|note| match heard {
            Some(heard) if note.is_up => heard.remote.let_go_of_note(note.number).is_err(),
            Some(_) => true,
            None => false,
        });
    }

    /// The person pauses, and every tried note ends too, also one that would play to the end of its sound.
    pub(super) fn ends_tried_notes(&mut self) {
        if self.held.count == 0 {
            return;
        }
        let ended = match &mut self.heard {
            Some(heard) => heard.remote.end_tried(None).is_ok(),
            None => true,
        };
        match ended {
            true => self.held.are_gone(),
            false => self.keys_are_up(|_| true),
        }
    }

    /// While the song stands still, something has landed. Notes and clips make no difference to a note that's tried.
    pub(super) fn falls_behind(&mut self, landed: &Landed) {
        let through = [
            Kind::Track,
            Kind::Node,
            Kind::Entry,
            Kind::Cable,
            Kind::Sample,
            Kind::Curve,
            Kind::Point,
        ];
        let mut facts = landed.facts.iter().filter(|fact| can_be_heard(fact));
        let is_other = facts.any(|fact| through.contains(&fact.id().kind()));
        if let Some(heard) = &mut self.heard {
            heard.behind |= is_other || landed.solo || !landed.settings.is_empty();
        }
    }

    /// The song stands still, and there's a player that a person may hear and that has the song as it is now.
    fn stands_ready(&mut self) -> Result<(), String> {
        let is_right = self.heard.as_mut().is_some_and(|heard| {
            let may_be_heard = match (&heard.by, &self.moves) {
                (PlayedBy::Device(device), Moves::Speakers(speakers)) => {
                    let rate = speakers.state().as_ref().and_then(State::device);
                    // One that rang with its sound off stays silent, or a key would turn on what an agent played.
                    device.is_aloud()
                        && !speakers.is_let_go()
                        && rate.is_some_and(|device| device.rate == heard.rate)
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

    /// Nodes, cables or settings have changed since the player's last plan, so it gets another. What rings hears that too, and the
    /// song stays where it stands.
    fn catches_up(&mut self) -> Result<(), String> {
        let piece = self.piece();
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
        let number = heard.remote.change_standing(plan, when, &says)?;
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
        heard.behind = false;
        let taken = heard.ready_by(piece).max(stopped);
        heard.free = heard.free.max(taken) + heard.over_after(heard.remote.late());
        // For freeing the plan before.
        self.paused = Some(Instant::now());
        Ok(())
    }

    /// Why nobody hears a note on this track, if that's known from the song.
    fn why_silent(&self, track: Id) -> Option<Silent> {
        let sound = self.stage.sound();
        let is_muted = |track| {
            let mute = sound.own_node(track, Part::Mute);
            let is = mute.and_then(|mute| sound.value(mute, "set.mute"));
            is.and_then(|is| is.switch()) == Some(true)
        };
        if is_muted(track) || is_muted(Id::MAIN) {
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

/// The Notes boxes of a track that are on.
fn boxes(sound: &Records, track: Id) -> impl Iterator<Item = Id> {
    let nodes = sound.naming_of(track, Kind::Node);
    nodes.filter(move |id| {
        let Some(node) = sound.get(*id).filter(|node| node.owner() == Some(track)) else {
            return false;
        };
        let is = node.get("is").and_then(Value::text);
        let holds = is.and_then(|is| Some(sound.nodes().get(is)?.holds_nodes));
        holds == Some(true) && node.get("on").and_then(Value::switch) != Some(false)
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
