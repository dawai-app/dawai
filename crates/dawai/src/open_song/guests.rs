//! Sounds that somebody tries before they're in the song. One at a time is a guest in the plans: a track of its own, made by the
//! same steps that would add it, in a small song that nobody sees. The stage isn't told, so it's in no log, no undo and no export.
//!
//! It's in the plans from the first press on, and for a while after the last key is up: a track that goes from a plan fades in
//! 5 ms, so another plan would cut what still rings. No plan is made only to take it out.
use super::OpenSong;
use engine::NodeId;
use link::{Of, SOUNDS, Silent, Sort, TrySound};
use song::{
    AddSample, By, Id, Kind, Record, Recording, Records, Refusal, Song, SongDraft, Step, Value, Who,
};
use translator::{Guest, is_guests};

/// So many seconds after the last key is up it goes with the next plan.
const STAYS: i64 = 30;
/// What plays a sound that has no named row.
const MIDDLE_C: u8 = 60;

#[derive(Default)]
pub(super) struct Guests {
    now: Option<Now>,
    /// How many there have been.
    count: u32,
    /// A key is being pressed for it, so another player gets it too.
    pub(super) is_asked_for: bool,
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
}

/// Which sound: from the list, or a recording that's in the song, or a slice of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TriedSound {
    Listed(String),
    Recording(Id),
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
            false => self.now = None,
        }
    }

    /// Says whether there was one.
    pub(super) fn goes(&mut self) -> bool {
        self.now.take().is_some()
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
        self.wake();
        self.can_play()?;
        self.lets_go_of_a_note(by);
        self.may_be_tried()?;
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
        let is_there = self
            .guests
            .now
            .as_ref()
            .is_some_and(|now| now.is_in && now.of == of);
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
        let done = self.plays_the_guest(by, sound.pitch, sound.velocity);
        self.guests.is_asked_for = false;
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
            TriedSound::Listed(_) => None,
        };
        let recording =
            recording.and_then(|(sample, cuts)| Some((records.get(sample)?.clone(), cuts)));
        let now = self.guests.now.as_ref();
        if now.is_some_and(|now| now.of == of && now.recording == recording) {
            return Ok(());
        }
        let mut small = Song::new(records.nodes().clone());
        let track = self.makes_it_in(&mut small, &of, recording.as_ref())?;
        self.guests.count += 1;
        let is = Guest::new(small.records(), track, &self.recordings, self.guests.count)
            .map_err(|_| "that sound can't be played by itself")?;
        self.guests.now = Some(Now {
            key: its_key(small.records()).unwrap_or(MIDDLE_C),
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
        let copy = recording
            .map(|(sample, _)| draft.add_sample(copy_of(sample)))
            .transpose();
        let copy = copy.map_err(|refusal| refusal.to_string())?;
        let of = match (of, copy) {
            (TriedSound::Listed(id), _) => Of::Sound(id),
            (TriedSound::Recording(_), Some(id)) => Of::Recording(id),
            (TriedSound::Recording(id), None) => Of::Recording(*id),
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
        let Some(now) = self.guests.now.as_ref().filter(|now| now.is_in) else {
            return;
        };
        let is_over = self
            .heard
            .as_ref()
            .is_none_or(|heard| heard.given() - now.down_at > STAYS * i64::from(heard.rate));
        if is_over && !self.guests.is_asked_for || self.guest_has_failed() {
            self.guests.goes();
            self.held.lets_go_of_guests();
        }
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
mod tests;
