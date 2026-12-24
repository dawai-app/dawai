//! The song that's open: the stage has it, the translator puts what's sounding in the engine's words, and a player plays
//! that. They're here together, in one struct with a method for each thing that can be asked, and nothing else changes
//! any of them.
use crate::bring_in::{Importer, Places};
use crate::fresh::Fresh;
use crate::keeping::{Keeping, Player as Started, WhatsKept};
use crate::recordings::{self, Arrived, Reader};
use crate::shelf::Shelf;
use crate::{MOST, Render, Renders, What};
use engine::{Player, Ready, Remote, Start, When, Why};
use link::{Saving, Someone};
use mac::{Speakers, State};
use song::saving::{Opened, Samples, Saver};
use song::{By, Fact, Id, Kind, People, Records, Song, Step, Value, Who};
use sound_files::NewWav;
use stage::{Act, Ask, Asked, Cancelled, Landed, Refused, Stage, Told, Turn};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use time::{BarBeat, Ticks, TimeMap};
use tools::{BroughtIn, NoImporter};
use translator::{Playing, Recordings, Translator, song_id};

mod another;
#[cfg(test)]
mod tests;

/// The id of the person at this Mac.
pub const YOU: &str = "p1";

/// Samples a second, for the song's clock and for renders. A sound device can have another number.
pub const RATE: u32 = 48_000;

/// How many plans can be on their way to the player. The player takes them one after another, and each only once the one
/// before is heard everywhere.
const AWAY: usize = 2;

/// What makes the song's clock go on.
pub enum Moves {
    /// Nothing: this isn't a Mac, or it's only for making a file. So it can't play.
    Nothing,
    /// The sound device. The clock goes by what that has been given.
    Speakers(Speakers),
    /// [`OpenSong::go_on`], as fast as whoever calls it likes.
    Steps,
}

/// How loud it's been, in dB, where 0 is the most a device can play. `None` is silent.
#[derive(Clone, Debug, PartialEq)]
pub struct Loudness {
    /// What the song is turned down by.
    pub level: f32,
    pub is_muted: bool,
    /// The song at its loudest, before anything is done to it. Over 0 it's held to 0 first.
    pub song: Option<f32>,
    /// The loudest the device was given, or would have been if it weren't muted. What nobody pressed Play for in the window
    /// isn't in it.
    pub would_be: Option<f32>,
    /// The loudest the device was given.
    pub given: Option<f32>,
    /// As `would_be`, since it last began to play, jumped or had another rate: in each tenth of the first two seconds.
    pub after_play: Vec<Option<f32>>,
}

impl Moves {
    /// Why nothing would be heard now if a person pressed Play, for whoever starts dawai to read. Nothing if it would be.
    /// Tests that move the clock themselves expect no sound.
    pub fn silent_because(&self) -> Option<String> {
        let Moves::Speakers(speakers) = self else {
            return None;
        };
        if speakers.is_muted() {
            return Some(
                "The sound is off, because dawai was started with --muted. Nothing is heard, whoever presses Play.".into(),
            );
        }
        match speakers.state() {
            Some(State::NoDevice) => Some(
                "This Mac has no speakers or headphones that dawai can play on. It runs without sound until there are some.".into(),
            ),
            Some(State::Failed(why)) => Some(format!("{why}. dawai runs without sound, and keeps trying.")),
            _ => None,
        }
    }
}

/// See the top of this file.
pub struct OpenSong {
    stage: Stage,
    /// For the copy that's sounding, so it follows `stage.sound()` and is told everything that lands.
    translator: Translator,
    recordings: Recordings,
    /// Nothing until something is rendered.
    renders: Option<Renders>,
    /// Does what edits wait for. Nothing until one does.
    works: Option<Renders>,
    /// Where its recordings are, if it's in a folder.
    samples: Option<Samples>,
    /// Recordings that come in with an edit. Nothing until one does.
    fresh: Option<Fresh>,
    /// From where agents may bring files in.
    pub(crate) places: Places,
    /// Reads the recordings it needs. Without one, only those come in that it's given with [`loaded`](Self::loaded).
    reader: Option<Reader>,
    /// The song's newest change when it was last seen which recordings it needs.
    looked: Option<u64>,
    /// What the reader is done with and isn't handed over yet, and how many pieces of the list were worked on since.
    arrived: Vec<Result<Arrived, String>>,
    pieces: usize,
    moves: Moves,
    /// How many samples the stage's clock has gone on. It stands still while paused.
    played: i64,
    /// Goes up with every play, pause and jump.
    turn: u64,
    heard: Option<Heard>,
    /// See [`keep_what_plays`](Self::keep_what_plays).
    keeping: Option<Keeping>,
    /// What each agent has seen of the song.
    pub(crate) seen: HashMap<Who, tools::Seen>,
    /// Everyone who has worked on it, as it's saved with the song.
    pub(crate) known: People,
    /// Those dawai itself had a name for when this was opened, for a song that's opened later.
    named: Vec<tools::Someone>,
    /// Each agent's cues that a person's Play, Pause or jump took out, until it's told.
    pub(crate) taken_out: HashMap<Who, Vec<u64>>,
    /// Whether the person wants to hear what plays: they pressed Play or "Hear it" in the window, and it hasn't stopped since,
    /// whoever stopped it. So it's never on while nothing plays, and what an agent starts is silent. It's the only thing that
    /// says whether what plays is heard.
    is_wanted: bool,
    /// Who started what plays, or turned its sound on. Nobody, if it was started from outside.
    started_by: Option<Who>,
    /// The sound device's rate, if the engine couldn't play at it.
    cant_play: Option<u32>,
    /// The same for the windows, without those whose name nobody knows.
    people: Vec<Someone>,
    /// Only a song that's in a folder has one.
    saver: Option<Saver>,
    /// How the last save went, once it's closed.
    closed: Option<Saving>,
    /// What was wrong with it when it was opened, for a person.
    notes: Vec<String>,
    /// Where agents connect, or why they can't.
    agents: Result<link::Address, String>,
    /// How many songs were opened in place of another since dawai started.
    run: u64,
    /// For opening another one. None for a song that nobody saves.
    shelf: Option<Shelf>,
    /// The name of whoever opened this one in place of another.
    opened_by: Option<String>,
    /// Which song each agent thinks is open, for those that were here when another was opened. Kept from song to song.
    knows: HashMap<Who, String>,
    /// Whether there's a window.
    is_seen: bool,
}

/// What's playing, or still ringing after a pause, and what of the song it was made from.
struct Heard {
    by: PlayedBy,
    remote: Remote,
    /// The player's own samples a second, and where it began in the song.
    rate: u32,
    start: Ticks,
    /// How many samples the stage's clock had gone on when it began.
    since: i64,
    /// The bars and tempos in it.
    time: TimeMap,
    /// The clips on the timeline in it, and from where to where.
    clips: Vec<(Id, Ticks, Ticks)>,
    off: Vec<Off>,
    /// The stage's sample from which something is missing here that has landed.
    missing: Option<i64>,
    /// The plans on their way to the player, each with its number and the clips in it.
    away: VecDeque<(u64, Vec<(Id, Ticks, Ticks)>)>,
    /// Why what landed last can't be played.
    refused: Option<String>,
    /// The song has another tempo than this, so for now it needs another player.
    starts_over: bool,
}

/// Who has the player.
enum PlayedBy {
    /// Whoever calls [`OpenSong::go_on`].
    Steps(Box<Player>),
    /// The sound device.
    Device(mac::Heard),
}

/// A node that was switched off while playing, because it went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    /// The node, or its track if the translator had added the node itself.
    pub node: Id,
    pub why: Why,
}

/// Where the song is, and what plays there.
#[derive(Clone, Debug, PartialEq)]
pub struct Sounding {
    pub is_playing: bool,
    /// It isn't, if dawai is muted or the person hasn't asked to hear it. Nor while it's paused, or in steps.
    pub is_heard: bool,
    pub at: Ticks,
    pub place: BarBeat,
    /// The clips that play here, muted or not. None while it's paused.
    pub clips: Vec<Id>,
}

/// What can be known of how it goes. What's `None` isn't known, because only a sound device can tell.
#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    /// Whether everything that's been done is on the disk now.
    pub is_saved: bool,
    /// Whether it's being saved, and if that fails, why.
    pub saving: Saving,
    /// What was wrong with the song when it was opened, and what's wrong with its disk now although everything is saved.
    pub notes: Vec<String>,
    /// Nodes that are switched off since it last started playing, because they went wrong.
    pub off: Vec<Off>,
    /// How far it is with the recording of each sample.
    pub recordings: Vec<(Id, recordings::State)>,
    /// Why what landed last isn't heard, if the engine refused it. What plays goes on as it was.
    pub refused: Option<String>,
    /// The sound device: whether there is one, and whether it runs.
    pub device: Option<State>,
    /// How often sound didn't come in time while a song played: by the device's clock, and by the Mac's own count. The same
    /// fault can be in both.
    pub dropouts: Option<u64>,
    pub overloads: Option<u64>,
    /// The longest time the device had to wait for sound, as a part of what's allowed.
    pub longest_wait: Option<f64>,
    /// How often memory was reserved on the audio thread.
    pub memory_reserved: Option<u64>,
    pub sound: Option<Loudness>,
    /// The last one that was asked for.
    pub kept: Option<WhatsKept>,
}

impl OpenSong {
    /// A song that nobody saves, such as one for a test: it's gone when dawai stops. No recording is loaded yet.
    pub fn new(song: Song, moves: Moves) -> OpenSong {
        OpenSong {
            stage: Stage::new(song, RATE.into()),
            translator: Translator::default(),
            recordings: Recordings::default(),
            renders: None,
            works: None,
            samples: None,
            fresh: None,
            places: Places::so_far(),
            reader: None,
            looked: None,
            arrived: vec![],
            pieces: 0,
            moves,
            played: 0,
            turn: 1,
            heard: None,
            keeping: None,
            seen: HashMap::new(),
            known: People::default(),
            named: vec![],
            taken_out: HashMap::new(),
            is_wanted: false,
            started_by: None,
            cant_play: None,
            people: vec![],
            agents: Err("dawai is still starting. Try again in a moment.".into()),
            saver: None,
            closed: None,
            notes: vec![],
            run: 0,
            shelf: None,
            opened_by: None,
            knows: HashMap::new(),
            is_seen: false,
        }
        .with(People::default())
    }

    /// Whoever is at this Mac is always one of them.
    fn with(mut self, people: People) -> OpenSong {
        self.known = people;
        let you = self.known.person(&Who::new(YOU), "You");
        you.expect("it's a person's id");
        self.tells_who_there_is();
        self
    }

    /// A song from its folder. From here on everything that's done to it is saved there.
    pub fn opened(opened: Opened, moves: Moves) -> OpenSong {
        OpenSong {
            saver: Some(opened.saver),
            samples: Some(opened.samples),
            notes: opened.notes,
            // An agent goes on from what it had seen. Of one that isn't here that isn't known.
            seen: { opened.people.all().iter() }
                .filter(|one| one.not_seen > 0)
                .map(|one| {
                    let seen = tools::Seen::kept(one.not_seen - 1, one.unknown_up_to);
                    (one.who.clone(), seen)
                })
                .collect(),
            ..OpenSong::new(opened.song, moves)
        }
        .with(opened.people)
    }

    /// From here on this reads the recordings that the song needs, now and after every change.
    pub fn read_by(self, reader: Reader) -> OpenSong {
        OpenSong {
            reader: Some(reader),
            ..self
        }
    }

    /// Where agents connect, or why they can't, for a person who wants to connect one.
    pub fn lets_agents_in(&mut self, at: Result<link::Address, String>) {
        self.agents = at;
    }

    /// An agent works on it from now on, such as when it makes its first call. With an id that's there already, it only
    /// gets this name. If someone else here has it, a number is added.
    pub fn joins(&mut self, who: &Who, name: &str) {
        let numbered = (2..100).map(|n| format!("{name} {n}"));
        let mut names = std::iter::once(name.to_string()).chain(numbered);
        names.any(|name| self.known.agent(who, &name).is_ok());
        self.tells_who_there_is();
    }

    /// Gives a name to those of whom the song only has the id, if dawai knows one. The person hears of the others.
    pub fn names(&mut self, known: &[tools::Someone]) {
        let unnamed: Vec<Who> = self.known.unnamed().map(|one| one.who.clone()).collect();
        for who in &unnamed {
            if let Some(one) = known.iter().find(|one| one.who == *who) {
                self.joins(who, &one.name);
            }
        }
        self.named = known.to_vec();
        let left: Vec<&str> = self.known.unnamed().map(|one| one.who.id()).collect();
        if !left.is_empty() {
            self.notes.push(format!(
                "Some changes in this song are by someone whose name dawai doesn't know: {}.",
                left.join(", ")
            ));
        }
    }

    fn tells_who_there_is(&mut self) {
        let unnamed: HashSet<&Who> = self.known.unnamed().map(|one| &one.who).collect();
        let all = self.known.all().iter();
        let named = all.filter(|one| !unnamed.contains(&one.who));
        let people = named.map(|one| Someone {
            id: one.who.id().into(),
            // Someone else's song has another name for them.
            name: match one.who.id() {
                YOU => "You".into(),
                _ => one.name.clone(),
            },
            is_person: one.who.is_person(),
        });
        self.people = people.collect();
    }

    /// For looking at the song, the copy that's sounding and what's waiting.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    // What changes the song. Each can make something land, and `has_landed` has to be told of all of it.

    /// For what the song has to count while steps are made, as [`Stage::make_steps`].
    pub fn make_steps<T>(&mut self, make: impl FnOnce(&mut Song) -> T) -> T {
        self.stage.make_steps(make)
    }

    pub fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        let asked = self.stage.edit(steps, ask)?;
        let landed = asked.as_ref().and_then(|asked| asked.landed.as_ref());
        self.has_landed(landed);
        self.hand_over_what_landed();
        Ok(asked)
    }

    /// The same with recordings that aren't in the song yet. They're loaded before the edit is done, so it doesn't wait for
    /// them. If it's refused they're forgotten again.
    pub fn edit_with(
        &mut self,
        steps: Vec<Step>,
        ask: Ask,
        all: &[&BroughtIn],
    ) -> Result<Option<Asked>, Refused> {
        let new = all.iter().filter(|one| !self.recordings.has(&one.file));
        let new: Vec<&BroughtIn> = new.copied().collect();
        for BroughtIn {
            file, recording, ..
        } in &new
        {
            self.recordings
                .add(file, recording.rate, recording.sound.clone());
        }
        let files: Vec<&str> = new.iter().map(|one| &*one.file).collect();
        if !files.is_empty() {
            let landed = self.stage.loaded(&files);
            self.has_landed(landed.as_ref());
        }
        // Before the edit: if there's a fault in it, it may be in the song all the same.
        all.iter().for_each(|one| one.held.stays(true));
        let asked = self.edit(steps, ask);
        if asked.is_err() {
            all.iter().for_each(|one| one.held.stays(false));
        }
        self.says_whats_named();
        for one in new {
            let file = &*one.file;
            // Someone else's edit can use it, and have landed with it just now.
            if asked.is_ok() || self.named().any(|named| named == file) {
                // Its sound stays in memory, so the room it took does too.
                one.held.stays(true);
                if let Some(reader) = &mut self.reader {
                    reader.is_here(file);
                }
            } else {
                self.recordings.remove(file);
                self.stage.not_loaded(file);
            }
        }
        asked
    }

    /// The file of every sample in the song, with every edit in it.
    fn named(&self) -> impl Iterator<Item = &str> {
        let samples = self.stage.song().records().of(Kind::Sample);
        samples.filter_map(|(_, sample)| sample.get("file")?.text())
    }

    fn says_whats_named(&self) {
        if let Some(fresh) = &self.fresh {
            fresh.are_named(self.named());
        }
    }

    /// For bringing recordings in, on another thread. Not for a song that's in no folder.
    pub(crate) fn fresh(&mut self) -> Result<Fresh, String> {
        if let Some(fresh) = &self.fresh {
            return Ok(fresh.clone());
        }
        let samples = self.samples.clone();
        let samples = samples.ok_or("this song isn't saved in a folder")?;
        let memory = self.reader.as_ref().map(|reader| reader.memory().clone());
        // Not where renders are: letting go waits while a file is copied, and nobody's `hear` should.
        let fresh = Fresh::new(samples, memory, self.works()?);
        self.fresh = Some(fresh.clone());
        self.says_whats_named();
        Ok(fresh)
    }

    /// For bringing in files that an agent names, on another thread.
    pub(crate) fn importer(&mut self) -> Result<Importer, NoImporter> {
        if self.places.are_none() {
            return Err(NoImporter::NotYet);
        }
        let fresh = self.fresh().map_err(|_| NoImporter::NotInAFolder)?;
        let places = self.places.clone();
        Ok(Importer { fresh, places })
    }

    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        let asked = self.stage.undo(number, ask)?;
        self.has_landed(asked.landed.as_ref());
        self.hand_over_what_landed();
        Ok(asked)
    }

    /// Has the song play, stop or go elsewhere at a moment, as [`Stage::cue`]. If it starts by this it's silent until the person
    /// wants to hear it: see [`play_aloud`](Self::play_aloud). If they're hearing it already, they still do after a jump.
    pub fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        let was_playing = self.stage.is_playing();
        let before = self.stage.now().song;
        let who = ask.by.who.clone();
        let cant = |why: String| Refused::Stage {
            wrong: why,
            fix: "Ask the person to look at the Mac's sound, and then try again".into(),
        };
        if !was_playing && acts.iter().any(|act| matches!(act, Act::Play { .. })) {
            self.can_play().map_err(cant)?;
        }
        let asked = self.stage.cue(title, &[], acts, ask)?;
        self.has_landed(asked.landed.as_ref());
        if let Some(turn) = asked.landed.as_ref().and_then(|landed| landed.turn) {
            if let Err(why) = self.follow(turn) {
                if !was_playing {
                    self.stage.jump(before);
                }
                return Err(cant(why));
            }
            if !was_playing && turn.is_playing {
                self.started_by = Some(who);
            }
        }
        self.hand_over_what_landed();
        Ok(asked)
    }

    /// What plays does what a cue has just done to the song. The stage is right at that place, so a player that begins there
    /// is in step. If there can't be one, the song stands still, or it would go on without its sound.
    fn follow(&mut self, turn: Turn) -> Result<(), String> {
        self.turn += 1;
        let went = match turn.is_playing {
            true => self.start(turn.at),
            false => Ok(()),
        };
        if turn.is_playing && went.is_ok() {
            return went;
        }
        self.stage.pause();
        // What an agent starts after this is silent.
        self.is_wanted = false;
        if let Some(heard) = &mut self.heard {
            if let Err(why) = &went {
                heard.refused = Some(why.clone());
            }
            if heard.remote.stop().is_err() {
                self.heard = None; // it's silent without a player
            }
        }
        if let Moves::Speakers(speakers) = &self.moves {
            speakers.rest();
        }
        went
    }

    /// A person presses Play or Pause, or goes elsewhere: see [`Stage::a_person_went_first`]. It comes before that's done,
    /// because each of those lands what's due first.
    fn a_person_went_first(&mut self) {
        self.stage.a_person_went_first();
        // Nobody reads the rest yet. The list of what's waiting says where everything is.
        for news in self.stage.take_news() {
            if news.what == Told::PersonFirst {
                self.taken_out.entry(news.to).or_default().push(news.number);
            }
        }
    }

    /// Takes back something that's still waiting.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        let cancelled = self.stage.cancel(number, by)?;
        self.has_landed(cancelled.landed.as_ref());
        self.hand_over_what_landed();
        Ok(cancelled)
    }

    /// These recordings can be heard from now on: what each one's sample has in `file`, its rate, and its sound, left and
    /// right.
    ///
    /// While the list of what's held isn't finished, this can take some hundred milliseconds: see [`Stage::loaded`]. So
    /// whoever reads recordings hands over all that have arrived at once, and asks for this after
    /// [`work_on_the_list`](Self::work_on_the_list) says there's no more. But it doesn't wait for ever: after twice as many
    /// pieces as there are held edits, it asks anyway.
    pub fn loaded<S: Into<Arc<[[f32; 2]]>>>(&mut self, new: Vec<(&str, u32, S)>) -> Option<Landed> {
        self.arrive(new, &[])
    }

    /// These are loaded, and those can't come. The stage is told of both at once: after something has landed, telling it
    /// again can take some hundred milliseconds.
    fn arrive<S: Into<Arc<[[f32; 2]]>>>(
        &mut self,
        new: Vec<(&str, u32, S)>,
        cant: &[&str],
    ) -> Option<Landed> {
        let is_new = !new.is_empty();
        let mut files: Vec<&str> = new.iter().map(|(file, ..)| *file).collect();
        files.extend(cant);
        for (file, rate, sound) in new {
            // It may have come from elsewhere, and then it needn't be read.
            if let Some(reader) = &mut self.reader {
                reader.is_here(file);
            }
            self.recordings.add(file, rate, sound);
        }
        let landed = self.stage.loaded(&files);
        self.has_landed(landed.as_ref());
        // Nothing lands if no edit waited for them, such as those that were in the song from the start. But now they sound.
        if is_new {
            self.sounds_different(self.stage.now().sample);
        }
        self.hand_over_what_landed();
        landed
    }

    /// These recordings can't come: they're missing, can't be read or don't fit. So what waits for them lands without them,
    /// by the same rules as for one that's loaded, and it's silent. If one turns up later, [`loaded`](Self::loaded) makes it
    /// heard. Call it only once that's certain.
    pub fn cant_come(&mut self, files: &[&str]) -> Option<Landed> {
        self.arrive(Vec::<(&str, u32, Vec<[f32; 2]>)>::new(), files)
    }

    /// Has the recordings read that the song needs and that nobody has asked for yet. It doesn't wait, and only looks if the
    /// song has changed. Like saving, it comes after everything that's done, in one place.
    pub fn read_soon(&mut self) {
        let newest = Some(self.newest());
        if self.looked != newest {
            self.looked = newest;
            self.says_whats_named();
            if let Some(reader) = &mut self.reader {
                reader.needs(self.stage.song().records());
            }
        }
    }

    /// Whether a recording is being read, or is on its way from there, so it's worth looking often.
    pub fn is_reading(&self) -> bool {
        !self.arrived.is_empty() || self.reader.as_ref().is_some_and(Reader::is_reading)
    }

    /// Makes heard what has been read, once that's quick: see [`loaded`](Self::loaded). Call it after each
    /// [`work_on_the_list`](Self::work_on_the_list), with what that said. Says whether anything came of it.
    pub fn take_what_was_read(&mut self, more: bool) -> bool {
        let Some(reader) = &mut self.reader else {
            return false;
        };
        self.arrived.extend(reader.arrived());
        if self.arrived.is_empty() {
            return false;
        }
        self.pieces += 1;
        if more {
            let waiting = self.stage.waiting();
            let held = waiting.iter().filter(|line| line.held).count();
            if self.pieces <= 2 * held {
                return false;
            }
        }
        self.pieces = 0;
        let (mut new, mut cant) = (vec![], vec![]);
        for one in std::mem::take(&mut self.arrived) {
            match one {
                Ok(one) => new.push(one),
                Err(file) => cant.push(file),
            }
        }
        let new = new.iter();
        let new = new.map(|one| (&*one.file, one.rate, one.sound.clone()));
        let cant: Vec<&str> = cant.iter().map(String::as_str).collect();
        self.arrive(new.collect(), &cant);
        true
    }

    /// How far it is with each sample's recording: of the song with everything in it, also what hasn't landed.
    pub fn recordings(&self) -> Vec<(Id, recordings::State)> {
        self.recordings_of(self.stage.song().records())
    }

    /// The samples that a render has to do without if it's made now, and why.
    pub fn without(&self) -> Vec<(Id, recordings::State)> {
        let mut all = self.recordings_of(self.stage.sound());
        all.retain(|(_, state)| *state != recordings::State::Loaded);
        all
    }

    fn recordings_of(&self, song: &song::Records) -> Vec<(Id, recordings::State)> {
        use recordings::State;
        let states = self.reader.as_ref().map(Reader::states);
        let each = song.of(Kind::Sample).filter_map(|(id, sample)| {
            let file = sample.get("file")?.text()?;
            let is_on_its_way = || self.arrived.iter().flatten().any(|one| one.file == file);
            let state = match states.and_then(|states| states.get(file)) {
                _ if self.recordings.has(file) => State::Loaded,
                Some(State::Loaded) if is_on_its_way() => State::Loading,
                Some(state) => state.clone(),
                // It has only just come into the song.
                None if self.reader.is_some() => State::Loading,
                None => State::Missing,
            };
            Some((id, state))
        });
        each.collect()
    }

    /// One piece of working out what everything that's held waits for, as [`Stage::work_on_the_list`]. Nothing lands by it.
    /// Says whether there's more.
    pub fn work_on_the_list(&mut self) -> bool {
        self.stage.work_on_the_list()
    }

    /// The copy that's sounding has changed, whatever made it do so. Everything that lands comes through here, or the
    /// translator would go on with what it knew.
    fn has_landed(&mut self, landed: Option<&Landed>) {
        let Some(landed) = landed else { return };
        self.translator.changed(self.stage.sound(), &landed.facts);
        if landed.facts.iter().any(can_be_heard) {
            self.sounds_different(landed.at.sample);
        }
    }

    // What saves it.

    /// Hands over what's new in the song, and doesn't wait. It comes after everything that's done, in one place: see
    /// [`Owner`](crate::Owner).
    pub fn save_soon(&mut self) {
        if let Some(saver) = &mut self.saver {
            // Someone new is on disk before their first change.
            saver.save_people(&self.known);
            saver.save(self.stage.song());
        }
    }

    pub fn saving(&self) -> Saving {
        match self.saver.as_ref().map(|saver| saver.state().trouble) {
            None => self.closed.clone().unwrap_or(Saving::Never),
            Some(None) => Saving::Yes,
            Some(Some(why)) => Saving::Failing(why),
        }
    }

    /// The number of the song's newest change.
    fn newest(&self) -> u64 {
        let newest = self.stage.song().since(0).next_back();
        newest.map_or(0, |change| change.number)
    }

    fn is_saved(&self) -> bool {
        let newest = self.newest();
        self.saver.is_some() && self.on_disk() >= newest
    }

    /// The last change that's on the disk. Once it's closed and that went well, that's the newest.
    pub fn on_disk(&self) -> u64 {
        match (&self.saver, &self.closed) {
            (Some(saver), _) => saver.state().saved,
            (None, Some(Saving::Yes)) => self.newest(),
            (None, _) => 0,
        }
    }

    /// For when what's here may be wrong. Only what was handed over before is still written, and the folder is let go of.
    pub fn save_no_more(&mut self) {
        self.saver = None;
    }

    /// Saves everything and lets go of the folder. The song isn't saved any more after this, and
    /// [`saving`](Self::saving) goes on saying how this went.
    pub fn close(&mut self) -> Result<(), String> {
        // It stops in the middle of a file.
        (self.reader, self.arrived) = (None, vec![]);
        let Some(mut saver) = self.saver.take() else {
            return Ok(());
        };
        saver.save_people(&self.known);
        let went = saver.close(self.stage.song());
        let said = went.clone().err().map_or(Saving::Yes, Saving::Failing);
        self.closed = Some(said);
        went
    }

    /// From this sample of the stage's on, what plays isn't the copy that's sounding.
    fn sounds_different(&mut self, from: i64) {
        // Whatever lands while it's paused is in the player that the next Play makes.
        if let Some(heard) = self.heard.as_mut().filter(|_| self.stage.is_playing()) {
            heard.missing = Some(heard.missing.map_or(from, |before| before.min(from)));
        }
    }

    /// Makes what has landed heard. Every edit ends with this, and so does every wake-up. Says whether another plan is on its
    /// way or has got there, or was refused.
    fn hand_over_what_landed(&mut self) -> bool {
        self.hand_over() | self.start_over()
    }

    /// Hands the player a plan with everything that has landed, if there's something it hasn't got.
    ///
    /// **What isn't exact yet** (#97): the stage goes by what has been heard, and the player is ahead of that by what the
    /// device has asked for and by what the nodes delay. So a plan comes a little late. A note that began since then is
    /// still played, late by as much. What landed at two moments between two wake-ups comes with one plan, at the first.
    fn hand_over(&mut self) -> bool {
        let is_playing = self.stage.is_playing();
        let Some(heard) = self.heard.as_mut().filter(|_| is_playing) else {
            return false;
        };
        let news = heard.follow();
        // While some are on their way, only what's newest is kept, and it goes once one of them is there. So quick edits
        // never queue up.
        let Some(from) = heard.missing.filter(|_| heard.away.len() < AWAY) else {
            return news;
        };
        let (plan, clips) = (self.plan(), self.timeline());
        let Some(heard) = &mut self.heard else {
            return news;
        };
        let told = plan.and_then(|plan| {
            if !plan.time.has_the_tempo_of(&heard.time) {
                // The stage has changed its tempo already, and only a new player is in step with that.
                heard.starts_over = true;
                return Ok(None);
            }
            // In the player's own count. What the nodes delay isn't in it, and the engine allows for that.
            let at = (from - heard.since) * i64::from(heard.rate) / i64::from(RATE);
            // It can have other bars. Those don't sound, so they count at once.
            let time = plan.time.clone();
            let number = heard.remote.change(plan, When::At(at), &[])?;
            heard.time = time;
            Ok(Some(number))
        });
        match told {
            Ok(None) => {}
            Ok(Some(number)) => {
                (heard.missing, heard.refused) = (None, None);
                heard.away.push_back((number, clips));
            }
            // What plays goes on as it was. The next thing that lands tries again.
            Err(why) => (heard.missing, heard.refused) = (None, Some(why)),
        }
        true
    }

    /// Another player from the same place, if the song has got another tempo. The one before plays on while this one is
    /// made, some 20 ms, so that bit is heard twice. And its echoes and ringing notes are cut.
    ///
    /// **A stopgap that #97 takes out** once the stage runs ahead of the sound. Then the same player goes on at the new
    /// tempo. Build nothing on it.
    fn start_over(&mut self) -> bool {
        let Some(heard) = &mut self.heard else {
            return false;
        };
        if !std::mem::take(&mut heard.starts_over) || !self.stage.is_playing() {
            return false;
        }
        let at = self.stage.now().song;
        match self.start(at) {
            // As when it starts: the player begins right on the tick.
            Ok(()) => self.stage.jump(at),
            Err(why) => {
                if let Some(heard) = &mut self.heard {
                    (heard.missing, heard.refused) = (None, Some(why));
                }
            }
        }
        true
    }

    /// Something has landed that the player couldn't take, so it's only heard from another Play. That's all the windows are
    /// told: any other edit is heard within a few hundredths of a second.
    fn cant_be_heard(&self) -> bool {
        let heard = self.heard.as_ref().filter(|_| self.stage.is_playing());
        heard.is_some_and(|heard| heard.refused.is_some())
    }

    /// Something has landed, and what plays was made before that.
    #[cfg(test)]
    fn is_unheard(&self) -> bool {
        let heard = self.heard.as_ref().filter(|_| self.stage.is_playing());
        heard.is_some_and(|heard| {
            heard.missing.is_some() || heard.refused.is_some() || !heard.away.is_empty()
        })
    }

    // What plays it.

    /// Plays from where the song is. Whether it's heard is up to the person: see [`play_aloud`](Self::play_aloud).
    pub fn play(&mut self) -> Result<(), String> {
        self.play_from_here(false)
    }

    /// The same, and it's heard until it stops. Only for a person who pressed Play or "Hear it" in the window. If it plays
    /// silently already, its sound comes on and it goes on.
    pub fn play_aloud(&mut self) -> Result<(), String> {
        self.play_from_here(true)
    }

    /// Whether the person wants to hear what plays. Never while nothing does.
    pub(crate) fn is_wanted(&self) -> bool {
        self.is_wanted
    }

    fn can_play(&self) -> Result<(), String> {
        let why = match &self.moves {
            Moves::Steps => None,
            Moves::Nothing => {
                Some("there's no sound device, and nothing else moves its clock".into())
            }
            Moves::Speakers(speakers) => match speakers.state() {
                Some(State::NoDevice) => Some("the Mac has no sound device to play on".into()),
                Some(State::Failed(why)) => Some(why),
                None => Some("the sound device is still being opened. Try again".into()),
                Some(_) => None,
            },
        };
        match why {
            Some(why) => Err(format!("It can't play: {why}")),
            None => Ok(()),
        }
    }

    fn play_from_here(&mut self, aloud: bool) -> Result<(), String> {
        self.can_play()?;
        let was_wanted = self.is_wanted;
        self.is_wanted |= aloud;
        if let Some(PlayedBy::Device(heard)) = self.heard.as_ref().map(|heard| &heard.by)
            && self.stage.is_playing()
            && aloud
        {
            heard.let_it_be_heard();
        }
        if !self.stage.is_playing() {
            let at = self.stage.now().song;
            if let Err(why) = self.start(at) {
                // Or what an agent starts later would be heard.
                self.is_wanted = was_wanted;
                return Err(why);
            }
            // The player starts right on the tick, so the stage does too, and not a part of a tick before it.
            self.stage.jump(at);
            self.stage.play();
            self.turn += 1;
            self.started_by = None;
        }
        if aloud {
            self.started_by = Some(Who::new(YOU));
        }
        Ok(())
    }

    /// The person pauses, so nothing is heard until they press Play again. What still rings goes on.
    pub fn pause(&mut self) -> Result<(), String> {
        self.wake();
        if let Some(heard) = self.heard.as_mut().filter(|_| self.stage.is_playing()) {
            let at = heard.place();
            heard.remote.stop()?;
            self.stage.pause();
            self.turn += 1;
            if let Moves::Speakers(speakers) = &self.moves {
                speakers.rest();
            }
            // They're only apart if a new tempo has landed. What was heard is what's true.
            if at != self.stage.now().song {
                self.stage.jump(at);
            }
        }
        self.is_wanted = false;
        Ok(())
    }

    /// Goes to another place in the song. What was playing stops at once.
    pub fn jump(&mut self, to: Ticks) -> Result<(), String> {
        if to < Ticks(0) {
            return Err("the song has nothing before its start".into());
        }
        if to > Ticks(song::LONGEST) {
            return Err("no song is that long".into());
        }
        self.wake();
        if self.stage.is_playing() {
            self.start(to)?;
        }
        self.stage.jump(to);
        self.turn += 1;
        Ok(())
    }

    /// Plays on by so many samples and hands over the sound in pieces, or what still rings while it's paused. Says what
    /// landed.
    pub fn go_on(
        &mut self,
        samples: usize,
        mut take: impl FnMut(&[[f32; 2]]),
    ) -> Result<Vec<Landed>, String> {
        if !matches!(self.moves, Moves::Steps) {
            return Err("the clock isn't moved in steps here".into());
        }
        let mut landed = vec![];
        let mut piece = [[0.0; 2]; 512];
        let mut left = samples;
        while left > 0 {
            let mut much = left.min(piece.len());
            let mut turn = None;
            if self.stage.is_playing() {
                let to = self.played + much as i64;
                // Before it's played, so that a new plan can be handed over in time.
                while let Some(new) = self.stage.play_to_next(to) {
                    self.has_landed(Some(&new));
                    turn = new.turn;
                    landed.push(new);
                    if turn.is_some() {
                        // What plays now goes on right up to there.
                        much = (self.stage.now().sample - self.played) as usize;
                        break;
                    }
                }
                self.played += much as i64;
                self.hand_over();
            }
            // Without a player it stays silent.
            if let Some(PlayedBy::Steps(player)) = self.heard.as_mut().map(|heard| &mut heard.by) {
                player.fill(&mut piece[..much]);
            }
            if let Some(heard) = &mut self.heard {
                heard.follow();
            }
            // Only now, because the stage is at the end of this piece.
            if let Some(turn) = turn {
                // If it can't be played the song stands still, and `how_are_you` says why.
                let _ = self.follow(turn);
            } else {
                self.start_over();
            }
            take(&piece[..much]);
            left -= much;
        }
        Ok(landed)
    }

    /// Whether the song's clock moves by itself now, so that [`wake`](Self::wake) has to be called every few milliseconds.
    pub fn moves_by_itself(&self) -> bool {
        matches!(self.moves, Moves::Speakers(_)) && self.stage.is_playing()
    }

    /// Whether the clock only moves when it's asked to.
    pub(crate) fn moves_by_hand(&self) -> bool {
        !matches!(self.moves, Moves::Speakers(_))
    }

    /// Goes on to what the device has been given by now, and lands what's due on the way. However late it's called, nothing
    /// is skipped. It comes before anything else that's asked or done, because each of those can take some 20 ms.
    /// Says whether there's anything new, apart from the time.
    ///
    /// Plans are handed over from here too, and what the player has finished with is freed.
    pub fn wake(&mut self) -> bool {
        if !self.moves_by_itself() {
            return false;
        }
        let Some(heard) = &self.heard else {
            return false;
        };
        let mut to = self.played;
        if let PlayedBy::Device(device) = &heard.by {
            let samples = i128::from(device.samples()) * i128::from(RATE) / i128::from(heard.rate);
            // It never goes back: the stage's clock can't.
            to = to.max(heard.since + samples as i64);
        }
        let mut news = false;
        while let Some(landed) = self.stage.play_to_next(to) {
            self.has_landed(Some(&landed));
            news = true;
            if let Some(turn) = landed.turn {
                // The sound is a little past that already. The stage isn't, so the next player begins with all of what comes.
                to = self.stage.now().sample;
                self.played = to;
                // If it can't be played the song stands still, and `how_are_you` says why.
                let _ = self.follow(turn);
                break;
            }
        }
        self.played = to;
        news |= self.hand_over_what_landed();
        if !self.stage.is_playing() {
            // A cue has just stopped it, so nothing may begin below.
            return news;
        }
        let (Moves::Speakers(speakers), Some(heard)) = (&mut self.moves, &self.heard) else {
            return news;
        };
        speakers.tidy();
        // It waits in silence on a device with another rate, until there's a player for that.
        let device = speakers.state().and_then(|state| state.device());
        if let Some(device) = device
            && device.rate != heard.rate
            && self.cant_play != Some(device.rate)
        {
            let at = heard.place();
            self.cant_play = match self.start(at) {
                Ok(()) => None,
                // Making a plan takes a while, so it isn't tried again and again.
                Err(_) => Some(device.rate),
            };
            news = true;
        }
        news
    }

    /// The samples a second of a player that's made now.
    fn rate(&self) -> u32 {
        let device = match &self.moves {
            Moves::Speakers(speakers) => speakers.state().and_then(|state| state.device()),
            _ => None,
        };
        // Without a device the song waits for one, and most likely it's the same again.
        let before = || self.heard.as_ref().map(|heard| heard.rate);
        device.map(|d| d.rate).or_else(before).unwrap_or(RATE)
    }

    /// A new player, with everything that has landed so far. It begins right with the song: what nodes delay is left off,
    /// as in a render.
    fn start(&mut self, at: Ticks) -> Result<(), String> {
        let plan = self.plan()?;
        let time = plan.time.clone();
        let rate = self.rate();
        let (mut player, remote) = Player::new(Ready::new(plan, rate)?, Start::at(at))?;
        player.fill(&mut vec![[0.0; 2]; player.late()]);
        let by = match &mut self.moves {
            Moves::Speakers(speakers) => {
                PlayedBy::Device(speakers.play(player, rate, self.is_wanted)?)
            }
            _ => PlayedBy::Steps(Box::new(player)),
        };
        self.heard = Some(Heard {
            by,
            remote,
            rate,
            start: at,
            since: self.played,
            time,
            clips: self.timeline(),
            off: vec![],
            missing: None,
            away: VecDeque::new(),
            refused: None,
            starts_over: false,
        });
        let started = self.started();
        if let (Some(keeping), Some(started)) = (&mut self.keeping, started) {
            keeping.starts(started);
        }
        Ok(())
    }

    /// The player the device has, for whoever has to know where in the song its samples are.
    fn started(&self) -> Option<Started> {
        let heard = self.heard.as_ref()?;
        let PlayedBy::Device(device) = &heard.by else {
            return None;
        };
        Some(Started {
            number: device.number(),
            since: heard.since,
            start: heard.start,
            time: heard.time.clone(),
        })
    }

    /// All of it from the start, to be played or written to a file by whoever asks, on any thread. It touches nothing
    /// that's playing. It's the copy that's sounding: what's still waiting to land isn't in it.
    pub fn to_render(&self) -> Render {
        Render {
            song: self.stage.sound().clone(),
            recordings: self.recordings.clone(),
            what: What::Song,
        }
    }

    /// The same for some of it, with every edit in it, also those that are still waiting to land.
    pub fn to_hear(&self, what: What) -> Render {
        self.to_hear_in(self.stage.song().records().clone(), what)
    }

    /// The same for any copy of the song, with the recordings that have been loaded for this one.
    pub fn to_hear_in(&self, song: Records, what: What) -> Render {
        Render {
            song,
            recordings: self.recordings.clone(),
            what,
        }
    }

    /// Where renders are done, one at a time. It's started for the first one.
    pub(crate) fn renders(&mut self) -> Result<Renders, String> {
        if let Some(renders) = &self.renders {
            return Ok(renders.clone());
        }
        let renders = Renders::start("renders")?;
        self.renders = Some(renders.clone());
        Ok(renders)
    }

    pub(crate) fn works(&mut self) -> Result<Renders, String> {
        if let Some(works) = &self.works {
            return Ok(works.clone());
        }
        let works = Renders::start("slow edits")?;
        self.works = Some(works.clone());
        Ok(works)
    }

    /// The sound of a recording, by its file, or how far it is with it.
    pub(crate) fn sound_of(&self, file: &str) -> Result<(u32, Arc<[[f32; 2]]>), recordings::State> {
        use recordings::State;
        if let Some(sound) = self.recordings.sound(file) {
            return Ok(sound);
        }
        let reader = self.reader.as_ref();
        Err(match reader.map(|reader| reader.states().get(file)) {
            // It has been read, and isn't handed over yet. Or it has only just come into the song.
            Some(Some(State::Loaded) | None) => State::Loading,
            Some(Some(state)) => state.clone(),
            None => State::Missing,
        })
    }

    /// Whether the sound of this sample is there. If not it's silent, in what plays and in every render.
    pub(crate) fn has_loaded(&self, sample: Id) -> bool {
        let sample = self.stage.song().records().get(sample);
        let file = sample.and_then(|sample| sample.get("file")?.text());
        file.is_some_and(|file| self.recordings.has(file))
    }

    fn plan(&mut self) -> Result<engine::Plan, String> {
        // Every track plays the timeline until clips of the grid can be launched.
        let playing = Playing::new();
        (self.translator).plan(self.stage.sound(), &playing, &self.recordings)
    }

    /// The clips that have a place on the timeline, and from where to where.
    fn timeline(&self) -> Vec<(Id, Ticks, Ticks)> {
        let clips = self.stage.sound().of(Kind::Clip);
        let place = clips.filter_map(|(id, clip)| {
            let time = |field| clip.get(field).and_then(Value::time);
            let from = time("at")?;
            Some((id, from, Ticks(from.0 + time("for")?.0)))
        });
        place.collect()
    }

    /// Lets go of the sound device, for when dawai stops. What plays fades out first, so this takes up to half a second.
    pub fn close_speakers(&mut self) {
        self.moves = Moves::Nothing;
        // Nothing more comes now, so it ends at once, and removes a file that isn't whole.
        if let Some(keeping) = &mut self.keeping {
            keeping.wait();
        }
    }

    /// Writes so many seconds of what the device would be given if it weren't muted, from the next sample the song plays. If
    /// it's paused, that's the first one after the next Play. It has the level in it and how that rises, and what nobody
    /// pressed Play for in the window is silent. [`how_are_you`](Self::how_are_you) says how it goes. Only for tests, so only while dawai is muted.
    pub fn keep_what_plays(&mut self, seconds: u32, to: &Path) -> Result<(), String> {
        let (rate, plays) = (self.rate(), self.stage.is_playing());
        let started = self.started().filter(|_| plays);
        let Moves::Speakers(speakers) = &mut self.moves else {
            return Err("there's no sound device here to keep the sound of. \"render\" makes a file of the song".into());
        };
        if !speakers.is_muted() {
            return Err("only a dawai that was started with --muted keeps what plays".into());
        }
        if seconds == 0 || seconds > MOST {
            return Err(format!("it keeps from 1 to {MOST} seconds"));
        }
        if self.keeping.as_mut().is_some_and(|one| !one.has_ended()) {
            return Err("it's still keeping what was asked for before".into());
        }
        let to = song::folders::ours(to)?;
        if to.symlink_metadata().is_ok() {
            return Err(format!("there's already something at {}", to.display()));
        }
        // The file first: if it can't be made, the device has been asked for nothing.
        let no = |e| format!("{} can't be made: {e}", to.display());
        let wav = NewWav::create(&to, rate).map_err(no)?;
        let kept = speakers.keep(seconds, rate, plays)?;
        self.keeping = Some(Keeping::new(&to, wav, kept, started)?);
        Ok(())
    }

    // What can be asked.

    /// What's sounding now.
    pub fn sounding(&self) -> Sounding {
        let is_playing = self.stage.is_playing();
        let (at, time, clips) = match self.heard.as_ref().filter(|_| is_playing) {
            Some(heard) => (heard.place(), &heard.time, &heard.clips[..]),
            None => (self.stage.now().song, self.stage.time_map(), &[][..]),
        };
        let here = |clip: &&(Id, Ticks, Ticks)| (clip.1..clip.2).contains(&at);
        let is_heard = match (&self.moves, &self.heard) {
            (Moves::Speakers(speakers), Some(heard)) if is_playing && !speakers.is_muted() => {
                matches!(&heard.by, PlayedBy::Device(device) if device.is_aloud())
            }
            _ => false,
        };
        Sounding {
            is_playing,
            is_heard,
            at,
            place: time.bar_beat(at),
            clips: clips.iter().filter(here).map(|clip| clip.0).collect(),
        }
    }

    /// Whether nothing waits any more, so that the copy that's sounding is the song.
    pub fn has_everything_landed(&self) -> bool {
        self.stage.waiting().is_empty()
    }

    pub fn how_are_you(&mut self) -> Health {
        let off = self.heard.as_mut().map(|heard| {
            let new = std::iter::from_fn(|| heard.remote.failed());
            heard.off.extend(new.map(Off::from));
            heard.off.clone()
        });
        let speakers = match &self.moves {
            Moves::Speakers(speakers) => Some(speakers),
            _ => None,
        };
        let numbers = speakers.map(Speakers::numbers);
        // Those that came with nothing to hear don't matter to anyone.
        let part =
            |longest: mac::Longest| longest.took.as_secs_f64() / longest.allowed.as_secs_f64();
        Health {
            is_saved: self.is_saved(),
            saving: self.saving(),
            notes: {
                let warning = self.saver.as_ref().and_then(|s| s.state().warning);
                self.notes.iter().cloned().chain(warning).collect()
            },
            off: off.unwrap_or_default(),
            recordings: self.recordings(),
            refused: self.heard.as_ref().and_then(|heard| heard.refused.clone()),
            device: speakers.and_then(Speakers::state),
            dropouts: numbers.map(|n| n.dropouts.saturating_sub(n.early_dropouts)),
            overloads: numbers.and_then(|n| Some(n.overloads?.saturating_sub(n.early_overloads?))),
            longest_wait: numbers.and_then(|n| n.longest).map(part),
            memory_reserved: numbers.and_then(|n| n.memory),
            sound: speakers.map(Loudness::of),
            kept: self.keeping.as_mut().map(Keeping::how_is_it),
        }
    }
}

impl Loudness {
    fn of(speakers: &Speakers) -> Loudness {
        let numbers = speakers.numbers();
        let db = |x: f32| (x > 0.0).then(|| 20.0 * x.log10());
        Loudness {
            level: speakers.level(),
            is_muted: speakers.is_muted(),
            song: db(numbers.song),
            would_be: db(numbers.would),
            given: db(numbers.out),
            after_play: numbers.after_play.map(db).to_vec(),
        }
    }
}

impl Heard {
    /// Looks which plans the player has taken, and frees what it has given back. Says whether it has taken any.
    fn follow(&mut self) -> bool {
        self.remote.tidy();
        let away = self.away.len();
        while let Some((number, _)) = self.remote.landed() {
            while self.away.front().is_some_and(|(away, _)| *away <= number) {
                if let Some((_, clips)) = self.away.pop_front() {
                    self.clips = clips;
                }
            }
        }
        self.away.len() < away
    }

    /// Where in the song the sound is.
    fn place(&self) -> Ticks {
        match &self.by {
            // Its first block is played before anybody hears it.
            PlayedBy::Device(device) if device.samples() == 0 => self.start,
            _ => self.remote.place().at,
        }
    }
}

/// What a window needs.
impl link::Dawai for OpenSong {
    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn new_id(&mut self, kind: Kind) -> Id {
        self.make_steps(|song| song.new_id(kind))
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.undo(number, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.cancel(number, by)
    }

    /// Only a person's window says this, so it's heard.
    fn play(&mut self) -> Result<(), String> {
        self.a_person_went_first();
        self.play_aloud()
    }

    fn pause(&mut self) -> Result<(), String> {
        self.a_person_went_first();
        self.pause()
    }

    fn jump(&mut self, to: Ticks) -> Result<(), String> {
        self.a_person_went_first();
        self.jump(to)
    }

    fn run(&self) -> u64 {
        self.run
    }

    fn opened_by(&self) -> Option<&str> {
        self.opened_by.as_deref()
    }

    fn playback(&self) -> link::Playback {
        let now = self.sounding();
        link::Playback {
            is_playing: now.is_playing,
            turn: self.turn,
            at: now.at,
            running: self.stage.now().running,
            unheard: self.cant_be_heard(),
            is_heard: now.is_heard,
            silent: now.is_playing && !self.is_wanted,
            by: self.started_by.clone().filter(|_| now.is_playing),
        }
    }

    fn levels(&mut self) -> Vec<(Id, [f32; 2])> {
        let Some(heard) = &mut self.heard else {
            return vec![];
        };
        let records = self.stage.sound();
        let levels = heard.remote.levels().into_iter();
        let track = |node| records.get(song_id(node))?.owner();
        levels
            .filter_map(|(node, sides)| Some((track(node)?, sides)))
            .collect()
    }

    fn saving(&self) -> Saving {
        self.saving()
    }

    fn saved(&self) -> u64 {
        self.on_disk()
    }

    fn people(&self) -> &[Someone] {
        &self.people
    }

    fn agents_can_edit(&self) -> bool {
        tools::has("edit")
    }

    fn address(&self) -> Result<&link::Address, &str> {
        self.agents.as_ref().map_err(String::as_str)
    }
}

/// Whether it can make a difference to the sound. A name or a colour can't.
fn can_be_heard(fact: &Fact) -> bool {
    let silent = [Kind::Song, Kind::Section, Kind::Row].contains(&fact.id().kind());
    let words = |field: &str| ["name", "colour"].contains(&field);
    !(silent || matches!(fact, Fact::Set { field, .. } if words(&field.to_string())))
}

impl From<engine::Failed> for Off {
    fn from(failed: engine::Failed) -> Off {
        Off {
            node: song_id(failed.node),
            why: failed.why,
        }
    }
}
