//! Sounds that somebody tries before they're in the song. One at a time is a guest in the plans: a track of its own, made by the
//! same steps that would add it, in a small song that nobody sees. The stage isn't told, so it's in no log, no undo and no export.
//!
//! It's in the plans from the first press on, and for a while after the last key is up: a track that goes from a plan fades in
//! 5 ms, so another plan would cut what still rings. No plan is made only to take it out, but for a sound from a folder or a
//! saved rack: those have their memory only for this.
//!
//! A sound from a folder is read first, by [`Browser::hears`]. Here it's only looked whether it has come, and then it's a guest
//! like any other. If its key is up by then, or another was pressed, it isn't played. The same goes for a saved rack: see [`racks`].
use super::OpenSong;
use crate::RATE;
use crate::browser::{Beginning, Browser, CantHear, Reading};
use crate::render::Renders;
use engine::NodeId;
use link::{NotHeard, Of, SOUNDS, Silent, Sort, TriedInFolder, TryInFolder, TrySound, Waveform};
use song::{
    AddSample, By, Id, Kind, Record, Recording, Records, Refusal, Song, SongDraft, Step, Value, Who,
};
use std::sync::{Arc, Weak};
use translator::{Guest, Recordings, is_guests};
use waveform::Picture;

mod racks;
mod waveform;

/// So many seconds after the last key is up it goes with the next plan.
const STAYS: i64 = 30;
/// And one from a folder or a note of a rack, which has megabytes of its own. Only a hit rings on for long, and that's a short file.
const STAYS_READ: i64 = 10;
/// So many seconds after it went from the plans, no plan plays the end of it any more.
const RINGS_OUT: i64 = 1;
/// What plays a sound that has no named row.
const MIDDLE_C: u8 = 60;

#[derive(Default)]
pub(super) struct Guests {
    now: Option<Now>,
    /// Sounds from a folder that went, and how many samples the player had been asked for when that was seen.
    gone: Vec<(Weak<[[f32; 2]]>, Option<i64>)>,
    /// How many there have been.
    count: u32,
    /// A key is being pressed for it, so another player gets it too.
    pub(super) is_asked_for: bool,
    /// What reads the folders that a person picked. It's dawai's, and not the song's.
    pub(super) folders: Option<Arc<Browser>>,
    /// The key that was pressed last for a sound from there, while that's being read.
    reads: Option<Pressed>,
    /// What came of those, for the windows.
    tried: Vec<TriedInFolder>,
    /// Where waveforms are worked out, one at a time. Nothing until a sound is tried.
    draws: Option<Renders>,
    /// The waveforms that are there and that no window has been told of, each with the press it's for.
    drawn: Vec<((u64, u64), Waveform)>,
    racks: racks::Remembered,
}

struct Pressed {
    by: (u64, u64),
    sound: TryInFolder,
    reading: Reads,
}

enum Reads {
    Folder(Reading),
    Rack(racks::Making),
}

/// What came of one of those.
enum Came {
    Folder(Result<Beginning, CantHear>),
    Rack(Result<racks::MadeRack, NotHeard>),
}

impl Reads {
    /// Once. It never waits.
    fn came(&self) -> Option<Came> {
        match self {
            Reads::Folder(reading) => reading.came().map(Came::Folder),
            Reads::Rack(making) => making.came().map(Came::Rack),
        }
    }
}

struct Now {
    of: TriedSound,
    /// The recording as the song had it, and where it's cut, as [`recording_of`] says.
    recording: Option<(Record, Vec<i64>)>,
    is: Guest,
    /// The key it's played on if nobody says which.
    key: u8,
    /// The player has a plan with it, or one is on its way.
    is_in: bool,
    /// How many samples the player had been asked for when a key was last down.
    down_at: i64,
    picture: Picture,
}

/// Which sound: from the list, or a recording that's in the song, or a slice of one, or one from a folder, with what was read, or
/// a note of a saved rack.
#[derive(Clone)]
pub(super) enum TriedSound {
    Listed(String),
    Recording(Id),
    InFolder(Arc<Beginning>),
    Rack(Arc<racks::HeardRack>, Arc<[[f32; 2]]>),
}

impl TriedSound {
    fn is(&self, other: &TriedSound) -> bool {
        match (self, other) {
            (TriedSound::Listed(a), TriedSound::Listed(b)) => a == b,
            (TriedSound::Recording(a), TriedSound::Recording(b)) => a == b,
            (TriedSound::InFolder(a), TriedSound::InFolder(b)) => Arc::ptr_eq(a, b),
            (TriedSound::Rack(a, _), TriedSound::Rack(b, _)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Guests {
    /// The node that a note for it goes to, once the player has it.
    pub(super) fn plays(&self) -> Option<NodeId> {
        let now = self.now.as_ref().filter(|now| now.is_in);
        now.map(|now| now.is.plays())
    }

    /// The player gets a plan that it's in.
    pub(super) fn is_handed_over(&mut self) {
        if let Some(now) = &mut self.now {
            now.is_in = true;
        }
    }

    /// Another player is made. It goes with the one before, unless it's what somebody wants to hear.
    pub(super) fn has_another_player(&mut self) {
        match self.is_asked_for {
            true => self.now.iter_mut().for_each(|now| {
                (now.is_in, now.down_at) = (false, 0);
            }),
            false => {
                self.goes();
            }
        }
        // It counts from its own beginning.
        self.gone.iter_mut().for_each(|(_, since)| *since = None);
    }

    /// Says whether there was one.
    pub(super) fn goes(&mut self) -> bool {
        let Some(now) = self.now.take() else {
            return false;
        };
        let sound = match &now.of {
            TriedSound::InFolder(read) => read.sound.sound(),
            TriedSound::Rack(_, sound) => sound.clone(),
            _ => return true,
        };
        self.gone.push((Arc::downgrade(&sound), None));
        true
    }

    /// A note of a rack makes way for a recording of the song, also while its key is down. Says whether there was one.
    pub(super) fn makes_way(&mut self) -> bool {
        self.has_a_racks() && self.goes()
    }

    pub(super) fn has_a_racks(&self) -> bool {
        let is_a_racks = |now: &Now| matches!(now.of, TriedSound::Rack(..));
        self.now.as_ref().is_some_and(is_a_racks)
    }

    /// Whether one that went is still in a plan, long after its end was heard. `rate`: of the player.
    fn is_one_still_kept(&mut self, given: i64, rate: u32) -> bool {
        // Whatever will free it has it too, until nothing else does.
        self.gone.retain(|(sound, _)| sound.strong_count() > 1);
        let mut is_kept = false;
        for (_, since) in &mut self.gone {
            let from = *since.get_or_insert(given);
            if given - from >= RINGS_OUT * i64::from(rate) {
                // The next plan has a while too.
                (*since, is_kept) = (Some(given), true);
            }
        }
        is_kept
    }

    /// What was read of this sound in a folder, if it's the one that's there.
    fn has_read(&self, number: u64) -> Option<Arc<Beginning>> {
        match &self.now.as_ref()?.of {
            TriedSound::InFolder(read) if read.number == number => Some(read.clone()),
            _ => None,
        }
    }

    /// What's still being read for a key isn't wanted any more, if it's one of these. Then it's never heard late.
    pub(super) fn reads_no_more(&mut self, is_it: impl Fn((u64, u64)) -> bool) {
        if let Some(pressed) = self.reads.take_if(|pressed| is_it(pressed.by)) {
            self.tried.push((pressed.by, Ok(Some(Silent::NotLoaded))));
        }
    }

    /// A key for it is down, or was until now.
    pub(super) fn is_played(&mut self, given: i64) {
        if let Some(now) = &mut self.now {
            now.down_at = given;
        }
    }

    pub(super) fn put_in(&self, plan: &mut engine::Plan, song: &Records) -> Result<(), String> {
        match &self.now {
            Some(now) => now.is.join(plan, song),
            None => Ok(()),
        }
    }
}

impl OpenSong {
    /// See [`link::Dawai::try_sound`].
    pub(super) fn tries_a_sound(
        &mut self,
        by: (u64, u64),
        sound: TrySound,
    ) -> Result<Option<Silent>, String> {
        self.gets_ready_to_try(by)?;
        let of = match sound.of {
            Of::Sound(id) => TriedSound::Listed(id.into()),
            Of::Recording(id) => TriedSound::Recording(id),
        };
        if let TriedSound::Recording(id) = &of
            && let Some((sample, _)) = recording_of(self.stage.song().records(), *id)
            && !self.has_loaded(sample)
        {
            // Everything that's in the song is being read, so a later press is heard.
            return Ok(Some(Silent::NotLoaded));
        }
        self.plays_it(by, of, (sound.pitch, sound.velocity))
    }

    /// See [`link::Dawai::try_in_folder`].
    pub(super) fn tries_in_folder(
        &mut self,
        by: (u64, u64),
        sound: TryInFolder,
    ) -> Result<(), String> {
        self.gets_ready_to_try(by)?;
        if let Some(read) = self.guests.has_read(sound.sound) {
            let went = self.plays_what_was_read(by, sound, read);
            self.guests.tried.push((by, went));
            return Ok(());
        }
        let folders = self.guests.folders.as_ref();
        let folders = folders.ok_or("this dawai has no folders of sounds")?;
        let memory = self.reader.as_ref().map(|reader| reader.memory().clone());
        let reading = folders.hears(sound.sound, memory);
        let reading = Reads::Folder(reading);
        self.guests.reads = Some(Pressed { by, sound, reading });
        Ok(())
    }

    /// Whatever was pressed before makes way.
    fn gets_ready_to_try(&mut self, by: (u64, u64)) -> Result<(), String> {
        self.wake();
        self.can_play()?;
        self.lets_go_of_a_note(by);
        self.guests.reads_no_more(|_| true);
        self.guests.nobody_waits_for_a_waveform();
        self.may_be_tried()
    }

    /// See [`link::Dawai::tried_in_folder`]. What has been read since is played from here.
    pub(super) fn what_came_from_folders(&mut self) -> Vec<TriedInFolder> {
        let reads = self.guests.reads.as_ref();
        if let Some(came) = reads.and_then(|pressed| pressed.reading.came())
            && let Some(Pressed { by, sound, .. }) = self.guests.reads.take()
        {
            let went = match came {
                Came::Folder(Ok(read)) => self.plays_what_was_read(by, sound, Arc::new(read)),
                Came::Folder(Err(why)) => Err(cant_hear(why)),
                Came::Rack(Ok(one)) => self.plays_a_new_rack(by, one),
                Came::Rack(Err(why)) => Err(why),
            };
            self.guests.tried.push((by, went));
        }
        std::mem::take(&mut self.guests.tried)
    }

    fn plays_what_was_read(
        &mut self,
        by: (u64, u64),
        sound: TryInFolder,
        read: Arc<Beginning>,
    ) -> Result<Option<Silent>, NotHeard> {
        let how = (sound.pitch, sound.velocity);
        self.plays_what_came(by, TriedSound::InFolder(read), how)
    }

    fn plays_what_came(
        &mut self,
        by: (u64, u64),
        of: TriedSound,
        how: (Option<u8>, u8),
    ) -> Result<Option<Silent>, NotHeard> {
        self.wake();
        // It can have changed since the key was pressed.
        let may = self.can_play().and_then(|()| self.may_be_tried());
        let went = may.and_then(|()| self.plays_it(by, of, how));
        went.map_err(|wrong| NotHeard { wrong, fix: None })
    }

    /// `how`: its pitch, if that's said, and its velocity.
    fn plays_it(
        &mut self,
        by: (u64, u64),
        of: TriedSound,
        (pitch, velocity): (Option<u8>, u8),
    ) -> Result<Option<Silent>, String> {
        let is_there = self
            .guests
            .now
            .as_ref()
            .is_some_and(|now| now.is_in && now.of.is(&of));
        if is_there && self.guest_has_failed() {
            // The next plan is without it, and the next press makes another.
            self.guests.goes();
            self.held.lets_go_of_guests();
            self.guest_is_different();
            self.hand_over();
            return Err("that sound stopped working. Press again to try it anew".into());
        }
        self.gets_a_guest(of)?;
        self.guests.is_asked_for = true;
        let done = self.plays_the_guest(by, pitch, velocity);
        self.guests.is_asked_for = false;
        // Only now, so the sound never waits for it.
        if done.is_ok() && pitch.is_none() {
            self.guests.wants_a_waveform(by, velocity);
        }
        done
    }

    fn plays_the_guest(
        &mut self,
        by: (u64, u64),
        pitch: Option<u8>,
        velocity: u8,
    ) -> Result<Option<Silent>, String> {
        let is_playing = self.stage.is_playing();
        let is_in = self.guests.plays().is_some();
        if !is_in {
            self.guest_is_different();
        }
        match is_playing {
            true if !is_in => {
                self.hand_over();
            }
            true => {}
            false => self.stands_ready()?,
        }
        let Some(heard) = &self.heard else {
            return Err("there's nothing that could play it".into());
        };
        if let Some(why) = heard.refused.as_ref().filter(|_| !is_in && is_playing) {
            return Err(why.clone());
        }
        let Some(now) = &self.guests.now else {
            return Err("it couldn't be played".into());
        };
        let pitch = pitch.unwrap_or(now.key);
        self.holds_a_guests_note(by, (pitch, velocity));
        Ok(self.is_muted(Id::MAIN).then_some(Silent::Muted))
    }

    /// What's in the plans beside the song is different now. While the song plays that goes the way of an edit for now.
    fn guest_is_different(&mut self) {
        self.sounds_different(self.stage.now().running);
        if let Some(heard) = &mut self.heard {
            heard.behind = true;
        }
    }

    /// Whether a node of it broke. Nobody else is told of that: it's nothing of the song.
    fn guest_has_failed(&mut self) -> bool {
        let Some(heard) = self.heard.as_mut() else {
            return false;
        };
        heard.remote.off().iter().any(|one| is_guests(one.node))
    }

    /// The one that's there if it's this sound, as it is in the song now, or a new one in its place.
    fn gets_a_guest(&mut self, of: TriedSound) -> Result<(), String> {
        let records = self.stage.song().records();
        let recording = match &of {
            TriedSound::Recording(id) => recording_of(records, *id),
            TriedSound::Listed(_) | TriedSound::InFolder(_) | TriedSound::Rack(..) => None,
        };
        let recording =
            recording.and_then(|(sample, cuts)| Some((records.get(sample)?.clone(), cuts)));
        let now = self.guests.now.as_ref();
        if now.is_some_and(|now| now.of.is(&of) && now.recording == recording) {
            return Ok(());
        }
        let mut small = Song::new(records.nodes().clone());
        let track = self.makes_it_in(&mut small, &of, recording.as_ref())?;
        self.guests.count += 1;
        let mut read = Recordings::default();
        let recordings = match &of {
            TriedSound::InFolder(one) => {
                read.add(READ, one.rate, one.sound.sound());
                &read
            }
            TriedSound::Rack(_, sound) => {
                read.add(READ, RATE, sound.clone());
                &read
            }
            _ => &self.recordings,
        };
        let is = Guest::new(small.records(), track, recordings, self.guests.count)
            .map_err(|_| "that sound can't be played by itself")?;
        let key = its_key(small.records()).unwrap_or(MIDDLE_C);
        let cuts = recording.as_ref().map_or(&[][..], |(_, cuts)| cuts);
        let mut picture = Picture::new(small.records().clone(), recordings, track, key, cuts);
        if let TriedSound::Rack(one, _) = &of {
            picture.is(one.waveform.clone());
        }
        self.guests.goes();
        self.guests.now = Some(Now {
            key,
            picture,
            is,
            of,
            recording,
            is_in: false,
            down_at: self.heard.as_ref().map_or(0, |heard| heard.given()),
        });
        // What's held goes with the one before.
        self.held.lets_go_of_guests();
        Ok(())
    }

    /// The same steps that would add it to the song. Gives its track.
    fn makes_it_in(
        &self,
        small: &mut Song,
        of: &TriedSound,
        recording: Option<&(Record, Vec<i64>)>,
    ) -> Result<Id, String> {
        if let TriedSound::Listed(id) = of
            && SOUNDS
                .iter()
                .any(|one| one.id == id && one.sort == Sort::Effect)
        {
            return Err("an effect makes no sound by itself".into());
        }
        let mut draft = small.draft();
        let add = match of {
            TriedSound::InFolder(read) => Some(sample_of(read)),
            TriedSound::Rack(_, sound) => Some(sample_of_a_rack(sound)),
            _ => recording.map(|(sample, _)| copy_of(sample)),
        };
        let copy = add.map(|add| draft.add_sample(add)).transpose();
        let copy = copy.map_err(|refusal| refusal.to_string())?;
        let is_a_rack = matches!(of, TriedSound::Rack(..));
        let of = match (of, copy) {
            (TriedSound::Listed(id), _) => Of::Sound(id),
            (_, Some(id)) => Of::Recording(id),
            (TriedSound::Recording(id), None) => Of::Recording(*id),
            (TriedSound::InFolder(_) | TriedSound::Rack(..), None) => {
                return Err("it couldn't be played".into());
            }
        };
        let track = link::add_sound(&mut draft, self.stage.ready_sounds(), of, None);
        let track = track.map_err(|not| match not {
            link::NotAdded::Song(refusal) => refusal.to_string(),
            link::NotAdded::Here(not) => not.wrong,
        })?;
        if let Some((copy, (_, cuts))) = copy.zip(recording) {
            let done = plays_the_slice(&mut draft, copy, cuts);
            done.map_err(|refusal| refusal.to_string())?;
        }
        if is_a_rack {
            // How loud it is, is in it already.
            let is_it = |(_, node): &(Id, &Record)| node.get("is") == Some(&"sampler".into());
            let plays = draft.records().of(Kind::Node).find(is_it);
            let plays = plays.map(|(id, _)| id).ok_or("it couldn't be played")?;
            let done = draft.step(Step::set(plays, "set.level", 0.0));
            done.map_err(|refusal| refusal.to_string())?;
        }
        let (steps, _) = draft.done();
        let by = By::new(&Who::new("p1"), 0, 1);
        small
            .edit(steps, by)
            .map_err(|refusal| refusal.to_string())?;
        Ok(track)
    }

    /// Before each plan: it goes once nobody has played it for a while, or if it broke.
    pub(super) fn guest_may_go(&mut self) {
        if self.held.has_a_guests_key() && !self.guest_has_failed() {
            let given = self.heard.as_ref().map(|heard| heard.given());
            self.guests.is_played(given.unwrap_or(0));
            return;
        }
        if !self.guests.now.as_ref().is_some_and(|now| now.is_in) {
            return;
        }
        if self.guest_is_over() && !self.guests.is_asked_for || self.guest_has_failed() {
            self.guests.goes();
            self.held.lets_go_of_guests();
        }
    }

    /// Nobody has played it for a while.
    fn guest_is_over(&self) -> bool {
        let Some(now) = &self.guests.now else {
            return false;
        };
        let stays = match now.of {
            TriedSound::InFolder(_) | TriedSound::Rack(..) => STAYS_READ,
            _ => STAYS,
        };
        let is_over =
            |heard: &super::Heard| heard.given() - now.down_at > stays * i64::from(heard.rate);
        !self.held.has_a_guests_key() && self.heard.as_ref().is_none_or(is_over)
    }

    /// What was read of a sound in a folder takes memory only for as long as it's heard. So once it's over, the player gets a plan
    /// without it. That one still has its end, as for any sampler that goes, so there's another plan a second later. Not with a
    /// device that's closed: it would take none.
    pub(crate) fn lets_go_of_what_was_read(&mut self) {
        let now = self.guests.now.as_ref();
        let read =
            now.filter(|now| matches!(now.of, TriedSound::InFolder(_) | TriedSound::Rack(..)));
        let is_in = read.is_some_and(|now| now.is_in);
        let is_over = read.is_some() && self.guest_is_over();
        if is_over && (!is_in || self.heard.is_none()) {
            self.guests.goes();
            self.held.lets_go_of_guests();
        }
        let follows = self.follows_at_once();
        let Some(heard) = self.heard.as_ref().filter(|_| follows) else {
            return;
        };
        let is_kept = self.guests.is_one_still_kept(heard.given(), heard.rate);
        if !(is_over && is_in || is_kept) {
            return;
        }
        self.guest_is_different();
        if self.stage.is_playing() {
            self.hand_over();
        } else {
            // If it can't, the player stays as it is, and it's tried again.
            let _ = self.catches_up();
        }
    }
}

fn cant_hear(why: CantHear) -> NotHeard {
    let (wrong, fix) = why.says();
    NotHeard {
        wrong: wrong.into(),
        fix: Some(fix.into()),
    }
}

/// What a file from a folder is called in the small song. Nothing of its name or of where it is gets in there.
const READ: &str = "read.wav";

/// The sample it would be once it's added, of as much as was read.
fn sample_of(read: &Beginning) -> AddSample {
    let whole = |at: u64| i64::try_from(at).ok();
    AddSample {
        name: "Sound".into(),
        of: Recording {
            file: READ.into(),
            source: None,
            rate: read.rate.into(),
            frames: read.sound.sound().len() as i64,
            channels: read.channels as i64,
        },
        // The highest there is in a song.
        root: read.note.map(|note| note.min(127.0)),
        beats: read.beats,
        loops: read.loops.and_then(|(from, to)| whole(from).zip(whole(to))),
    }
}

/// The note that was made of it, on [`MIDDLE_C`].
fn sample_of_a_rack(sound: &[[f32; 2]]) -> AddSample {
    AddSample {
        name: "Sound".into(),
        of: Recording {
            file: READ.into(),
            source: None,
            rate: RATE.into(),
            frames: sound.len() as i64,
            channels: 2,
        },
        root: Some(MIDDLE_C.into()),
        beats: None,
        loops: None,
    }
}

/// The sample that a sample's or a slice's id is about, if it's in the song. For a slice also where it's cut: where the slice
/// begins, and the next one if there is one.
fn recording_of(records: &Records, id: Id) -> Option<(Id, Vec<i64>)> {
    if !records.is_slice(id) {
        let is_there = id.kind() == Kind::Sample && records.get(id).is_some();
        return is_there.then(|| (id, vec![]));
    }
    let sample = records.get(id)?.owner()?;
    let at = |slice: Id| records.value(slice, "set.at")?.whole();
    let begins = at(id)?;
    let all = records.naming_of(sample, Kind::Entry).filter_map(at);
    let next = all.filter(|at| *at > begins).min();
    Some((sample, [begins].into_iter().chain(next).collect()))
}

/// What plays the whole sample plays the slice from the first of these cuts on instead, if there are any.
fn plays_the_slice(draft: &mut SongDraft, sample: Id, cuts: &[i64]) -> Result<(), Refusal> {
    let Some(begins) = cuts.first() else {
        return Ok(());
    };
    let lines: Vec<Id> = draft.records().naming_of(sample, Kind::Entry).collect();
    draft.cut(sample, cuts)?;
    let records = draft.records();
    let is_it = |id: &Id| records.value(*id, "set.at") == Some(Value::from(*begins));
    let slice = records.naming_of(sample, Kind::Entry).find(is_it);
    lines.into_iter().try_for_each(|line| {
        draft.step(Step::Set {
            id: line,
            field: "set.sample".into(),
            to: slice.map(Value::from),
        })
    })
}

/// The recording as another song gets it, without its slices.
fn copy_of(sample: &Record) -> AddSample {
    let text = |field| sample.get(field).and_then(Value::text).map(String::from);
    let whole = |field| sample.get(field).and_then(Value::whole);
    let number = |field| sample.get(field).and_then(Value::number);
    AddSample {
        name: text("name").unwrap_or_default(),
        of: Recording {
            file: text("file").unwrap_or_default(),
            source: text("source"),
            rate: whole("rate").unwrap_or(0),
            frames: whole("frames").unwrap_or(0),
            channels: whole("channels").unwrap_or(0),
        },
        root: number("root"),
        beats: number("beats"),
        loops: whole("loop_from").zip(whole("loop_to")),
    }
}

/// The note of its first named row, such as a drum's.
fn its_key(records: &Records) -> Option<u8> {
    let rows = records.of(Kind::Entry).filter_map(|(id, row)| {
        if row.get("list")?.text()? != "rows" {
            return None;
        }
        let order = row.get("order").and_then(Value::number).unwrap_or(0.0);
        let note = records.value(id, "set.note")?;
        let note = note.whole().or(note.number().map(|note| note as i64))?;
        Some((order, id, u8::try_from(note).ok()?))
    });
    let first = rows.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    first.map(|(_, _, note)| note)
}

#[cfg(test)]
mod from_folders;
#[cfg(test)]
mod tests;
