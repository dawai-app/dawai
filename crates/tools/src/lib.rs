//! The tools agents use, as text in and text out, and the address where they connect. plan/tools.md says what each tool
//! accepts and returns.
//!
//! A call goes through these, in this order:
//! - `door` listens on this Mac, and lets in whoever has the key. Each connection has a thread.
//! - `skill` is what the door gives without a key: the instructions for agents.
//! - `mcp` reads and writes the messages of the Model Context Protocol.
//! - `words` has what agents are told, from tools.json, and refuses fields that aren't there.
//! - [`Agents`] knows who's asking.
//! - `again` keeps a refused edit, so that only what was wrong with it is sent again.
//! - `bell` wakes a `look` that waits for something to change.
//! - `moved` tells an agent that others put bars in or took them out, before it goes by old bar numbers.
//! - A tool then does it, on the thread that has the song. Each has a file of its own.
//!
//! **To add a tool:** its words and fields in tools.json, a function that takes a [`Call`], and a line in `TOOLS`.

mod about;
mod again;
mod agents;
mod bell;
mod cue;
mod cuts;
mod door;
mod edit;
mod feeds_back;
mod find;
mod hear;
mod heard;
mod help;
mod key;
mod look;
mod mcp;
mod moved;
mod names;
mod performed;
mod places;
mod players;
mod project;
mod random;
mod refusal;
mod saved;
mod seen;
mod skill;
mod slow;
mod songs;
mod tempo;
#[cfg(test)]
mod test_song;
#[cfg(test)]
mod tries;
mod undo;
mod volume;
mod words;

pub use agents::{Agents, HERE, Someone};
pub use bell::Bell;
pub use cue::{cue, news, settings_called};
pub use door::{Door, Within, open};
pub use edit::by_hand::{CutAt, Made, cut_sample, make_sample};
pub use edit::edit;
pub use edit::files::{beats_of, not_imported, sample_of};
pub use edit::private::Tries;
pub use find::find;
pub use find::folders::{AddedFolder, FolderIs, Folders, FoundFile};
pub use hear::{
    Find, Found, Listens, Measuring, NoPush, NotLoaded, OfTrack, Push, Reach, Showed, Silence,
    Sound, Stretch, Tail, ToHear, can_find_push, hear, loudness, not_loaded,
};
pub use help::{Example, Page, pages};
pub use key::{Key, Lock};
pub use look::{Chosen, has_something_going, look};
pub use project::{NoExport, OtherSong, RackSaved, SavesRack, WantsExport, begin_export};
pub use random::random;
pub use refusal::Refusal;
pub use saved::{BringsRack, CantUse, InPlaceOf, RackHere, Saved as SavedOne, SavedRacks};
pub use seen::{Seen, Shown};
pub use skill::{SKILL, instructions};
pub use songs::{
    Asks, Because, Cant, Closing, KnownAs, Listed, Missing, No, Other, Saved, Songs, Went, Which,
    as_listed, check_name, check_new_name, is_same, list_songs, open_another, open_this,
};
pub use undo::undo;
pub use volume::Volume;

use serde_json::{Map, Value};
use slow::Turn;
use song::saving::{CantVersion, MadeVersion, ReadVersion, Versions};
use song::{Id, Records, Song, Step, Who};
use stage::Stage;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use time::Ticks;

/// What the tools need of the program. Whoever has the song does it.
pub trait Dawai {
    fn stage(&self) -> &Stage;
    fn playback(&self) -> Playback;
    /// Who works on the song, now or before.
    fn people(&self) -> Vec<Someone>;
    /// The nodes that failed while they played, and are still switched off because of it.
    fn failed(&mut self) -> Vec<Failed> {
        vec![]
    }
    /// How it went with the nodes that this agent has started again, and that it hasn't been told of yet.
    fn tried(&mut self, _who: &Who) -> Vec<Tried> {
        vec![]
    }
    /// The same for one cue, for whoever waits for it: one for each restart in it. If they're gone by then, it's in
    /// [`tried`](Self::tried).
    fn waits_for_try(&mut self, _number: u64) -> Option<Receiver<Tried>> {
        None
    }
    /// An agent works on the song from now on. It isn't there yet.
    fn joins(&mut self, who: &Who, name: &str);

    /// An agent's call has begun. It may not be in the song yet. Each has a [`call_ended`](Self::call_ended).
    fn called(&mut self, _who: &Who, _now: Instant) {}

    /// One of its calls has ended, also if it was refused or nobody is there to read the reply. A `look` that waits has ended
    /// once it begins to wait.
    fn call_ended(&mut self, _who: &Who, _now: Instant) {}
    /// For putting an edit together, with [`Song::draft`]. The song is as it was afterwards, and the ids that were given
    /// out are used up.
    fn draft(&mut self, make: &mut dyn FnMut(&mut Song));
    /// Changes the song, as the stage does. What it lands is heard like any other. `None` if everything was like that
    /// already.
    fn edit(
        &mut self,
        steps: Vec<Step>,
        ask: stage::Ask,
    ) -> Result<Option<stage::Asked>, stage::Refused>;
    /// The same with recordings that were just made or read, which a step uses. They're heard at once, and are the song's
    /// from then on. If the edit is refused nothing is left of them.
    fn edit_with(
        &mut self,
        steps: Vec<Step>,
        ask: stage::Ask,
        _new: &[&BroughtIn],
    ) -> Result<Option<stage::Asked>, stage::Refused> {
        self.edit(steps, ask)
    }
    /// Undoes a change, as the stage does. What it lands is heard like any other.
    fn undo(&mut self, number: u64, ask: stage::Ask) -> Result<stage::Asked, stage::Refused>;
    /// Why nothing comes out of the speakers, whoever plays the song.
    fn no_sound(&self) -> Option<String> {
        None
    }
    /// Only while the sound device is being opened for the first time, for whoever waits for that.
    fn still_opens(&self) -> Option<StillOpens> {
        None
    }
    /// How loud the person has dawai on this Mac. It's only to be read. `None` if nobody can tell.
    fn volume(&self) -> Option<Volume> {
        None
    }
    /// Plays, stops or moves the song at a moment, as the stage does, and what plays it follows.
    fn cue(
        &mut self,
        _title: &str,
        _acts: Vec<stage::Act>,
        _ask: stage::Ask,
    ) -> Result<stage::Asked, stage::Refused> {
        Err(cant("play"))
    }
    /// Takes back something that's still waiting, as the stage does. Whoever asks has looked whose it is.
    fn cancel(&mut self, _number: u64, _by: song::By) -> Result<stage::Cancelled, stage::Refused> {
        Err(cant("cancel"))
    }
    /// Ends everything that agents have waiting or running, as the stage does. The song plays on.
    fn stop_agents(&mut self, _by: song::By) -> Result<stage::StoppedAgents, stage::Refused> {
        Err(cant("stop agents"))
    }
    /// What became of this agent's cues and edits because of what someone else did, and that it hasn't been told of yet: a
    /// person's Play, Pause or jump, or another loop, took them out, someone cancelled them, they landed or were heard
    /// early, the bar one was for doesn't come any more, or someone took hold of a knob.
    fn told(&mut self, _who: &Who) -> Vec<(u64, stage::Told)> {
        vec![]
    }
    /// Whether there's any of that, or the song has come to its end. It stays to be told.
    fn has_to_tell(&mut self, _who: &Who) -> bool {
        false
    }
    /// Where the song came to its end and stopped while this agent was here, once. Nothing if it knows, or if it has been played since.
    fn came_to_its_end(&mut self, _who: &Who) -> Option<Ticks> {
        None
    }
    /// This agent's edits that landed and can't be heard, because what plays the song couldn't take them. None once it's
    /// played again, or once a later one gets through and brings them along.
    fn unheard(&self, _who: &Who) -> Vec<u64> {
        vec![]
    }
    /// The stage's running tick that's heard now, or would be if the sound were on. While it plays, the stage is ahead of it.
    fn heard_up_to(&self) -> Ticks {
        self.stage().now().running
    }
    /// Whether a recording's sound is there, so that it can be heard.
    fn is_loaded(&self, sample: Id) -> bool;
    /// Every sample of the song, with all its edits, whose recording can't be heard now, and why.
    fn not_loaded(&self) -> Vec<(Id, NotHere)> {
        vec![]
    }
    /// Whether the Mac can hardly keep up with the song, or not at all. Nothing while it can.
    fn busy(&self) -> Option<Busy> {
        None
    }
    /// The sound of a recording, by what a sample has in `file`, for working on it elsewhere. It copies nothing.
    fn recording(&self, file: &str) -> Result<Recording, NotHere>;
    /// Does something slow where it doesn't hold up the song or the sound, after whatever was asked for before. It returns at
    /// once. An error says why it can't be done.
    fn works(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String>;
    /// Runs these loops of a player where nobody hears them, beside those that are about to play, and hands over how each went. It
    /// returns at once. An error says why it can't be done.
    fn tries_players(&mut self, _: Vec<stage::ToRun>, _: TriedLoops) -> Result<(), String> {
        Err("This dawai can't run players".into())
    }
    /// Plays some of this song where nobody hears it, with the recordings dawai has. It can be any copy, such as one with an edit
    /// that's only tried. It plays it and hands the sound over. That's done elsewhere, after whatever was
    /// asked for before, so this returns at once. An error says why it can't be done.
    fn render(&mut self, song: Records, what: ToHear, listens: Listens) -> Result<(), String>;
    /// What puts a recording in the song's folder. It's used where renders are listened to. An error says why it can't be
    /// done.
    fn recorder(&mut self) -> Result<Box<dyn Recorder>, String> {
        Err("this song isn't saved in a folder".into())
    }
    /// What brings a sound file from the Mac into the song's folder. `None` if the song is in no folder.
    fn importer(&mut self) -> Option<Box<dyn Importer>> {
        None
    }
    /// The folders of sounds that the person added to the browser. `None` if this dawai has no such thing.
    fn folders(&self) -> Option<Arc<dyn Folders>> {
        None
    }
    /// The racks that are saved for every song, as they're listed now. It never waits for the disk.
    fn saved_racks(&self) -> SavedRacks {
        SavedRacks::Nowhere
    }
    /// What brings the saved rack with this number into the song's folder, and with `instead` also measures how far it has to go
    /// down. An error says why it can't come.
    fn brings_rack(
        &mut self,
        _number: u64,
        _instead: Option<InPlaceOf>,
    ) -> Result<BringsRack, Refusal> {
        Err(Refusal::new(
            "This dawai has no saved racks",
            "Build it from nodes instead",
        ))
    }
    /// Begins to measure how loud a new sound has to be to fit in the old one's place. It returns at once. Nothing if it can't.
    fn fits(
        &mut self,
        _of: stage::levels::ToFit,
        _until: Instant,
    ) -> Option<stage::levels::Measuring> {
        None
    }
    /// What saves this rack to the browser as it is now, beside those that are there. `name` is what the agent is called. The song
    /// isn't changed. An error says why it can't be saved.
    fn saves_rack(&self, _rack: Id, _name: &str) -> Result<SavesRack, Refusal> {
        Err(Refusal::new(
            "This dawai has no saved racks",
            "Tell the person that it isn't saved",
        ))
    }
    /// Puts a line in History that this agent saved a rack, which the browser has as `rack`. Only once it's on disk, and in the
    /// song that it came from.
    fn a_rack_was_saved(&mut self, _who: &Who, _rack: &str) {}
    /// Makes a version of the song as it is now, with what still waits to land, unless nothing has changed since the one it's
    /// on. `called`: what the agent is called. It never waits for the disk: what comes back says how it went, once it's on
    /// disk. Nothing if the song isn't kept in a folder.
    fn makes_version_for(
        &mut self,
        _name: Option<String>,
        _who: &Who,
        _called: &str,
    ) -> Option<Receiver<Result<MadeVersion, CantVersion>>> {
        None
    }
    /// The song's versions, as far as they're known yet.
    fn song_versions(&self) -> Option<Arc<Versions>> {
        None
    }
    /// Whether [`song_versions`](Self::song_versions) will soon say something else.
    fn versions_are_behind(&self) -> bool {
        false
    }
    /// Reads the song in this version, to be opened. It never waits for the disk. Nothing if the song isn't kept in a folder.
    fn reads_version(
        &mut self,
        _number: u64,
    ) -> Option<Receiver<Result<ReadVersion, CantVersion>>> {
        None
    }
    /// The song becomes what's in this version, all but its name, in one change. `made` has the song as it was after the change
    /// `upto`. Nothing happens if it has changed since, and that's what `None` says: then `made` may not have all of it. In it, it's
    /// what came of it, and nothing if the song was the same as that version already. `called`: what the agent is called.
    fn opens_version_for(
        &mut self,
        _version: &ReadVersion,
        _made: MadeVersion,
        _upto: u64,
        _ask: stage::Ask,
        _called: &str,
    ) -> Option<Result<Option<stage::Opening>, stage::Refused>> {
        None
    }
    /// As [`works`](Self::works), but for what reads a person's own files. The Mac can ask the person first whether dawai may, and
    /// until they answer, nothing else that's asked for here gets done.
    fn reads_files(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        self.works(job)
    }
    /// Hands over what an agent has seen of this song. `None` if it hasn't looked at it since dawai was started.
    fn take_seen(&mut self, who: &Who) -> Option<Seen>;
    /// And back, once a tool is done with it.
    fn keep_seen(&mut self, who: &Who, seen: Seen);
    /// Hands over this agent's private tries on this song. They wait with it while another one is open, and are gone when dawai
    /// closes.
    fn take_tries(&mut self, _who: &Who) -> Tries {
        Tries::default()
    }
    /// And back, once a tool is done with them.
    fn keep_tries(&mut self, _who: &Who, _tries: Tries) {}
    /// Whether private tries can have these recordings too, beside what all agents' tries have by now. Asked while they're all with the
    /// song.
    fn has_room_for_tries(&self, _new: &[BroughtIn]) -> Result<(), TriesFull> {
        Ok(())
    }

    /// The names of those that couldn't be given back, because an older copy of the song was put in its place. Only once.
    fn lost_tries(&mut self, _who: &Who) -> Vec<String> {
        vec![]
    }
    /// Another number for each song that's opened in place of the one before. What a call began in one song never goes on in
    /// the next.
    fn run(&self) -> u64 {
        0
    }
    /// What makes a file of this song, with a copy of it as it is now, every edit in it. `bars`: from where to before where,
    /// or all of it. `stems`: what each track sends to Master, and not the final mix. An error says why this song can't be
    /// exported.
    fn exporter(
        &mut self,
        _bars: Option<(Ticks, Ticks)>,
        _stems: bool,
    ) -> Result<Box<dyn Exporter>, String> {
        Err("This song isn't kept in a folder, so there's nowhere to export it to".into())
    }
    /// The files being made, of this song or one before, and the last ones that ended.
    fn exports(&self) -> Vec<Box<dyn Exporting>> {
        vec![]
    }
    /// Which song is open now, for an agent that worked on the one before and hasn't been told. Only once.
    fn other_song(&mut self, _who: &Who) -> Option<OtherSong> {
        None
    }
    /// Whether the person has a window open.
    fn is_person_here(&self) -> bool {
        false
    }
    /// What the person has chosen in the window, if they've chosen anything. An agent can only read it.
    fn chosen(&self) -> Option<Chosen> {
        None
    }
    /// The songs there are, for opening another. An error says why this song is the only one.
    fn songs(&self) -> Result<Box<dyn Songs>, String> {
        Err("this dawai has only this song".into())
    }
    /// The same for the agent that's called `_name`: it also hears of songs in folders, and can rename one.
    fn songs_for_agents(&self, _by: &Who, _name: &str) -> Result<Box<dyn Songs>, String> {
        self.songs()
    }
    /// Whether everything that was done to the song is on the disk. It doesn't wait.
    fn saved(&mut self) -> Saved {
        Saved::Cant("this dawai doesn't save".into())
    }
    /// Why the song can't be saved right now, in whole sentences for a person. `None` while it's saved. It only looks.
    fn cant_save(&self) -> Option<String> {
        None
    }
    /// Puts this song in place of the one that's open, paused. Only right after [`saved`](Self::saved) said that everything is.
    /// `by` opened it, and is called `name`.
    fn opens(&mut self, _other: Other, _by: &Who, _name: &str) -> Closing {
        Box::new(Vec::new)
    }
}

fn cant(what: &str) -> stage::Refused {
    stage::Refused::Stage {
        wrong: format!("This dawai can't {what}"),
        fix: "Ask the person to open the song in dawai's window".into(),
    }
}

/// Takes how each loop went, in the order they were asked for.
pub type TriedLoops = Box<dyn FnOnce(Vec<Result<stage::Gave, stage::Stopped>>) + Send>;
/// A node that failed while it played, and was switched off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    /// Its track, if dawai had added the node by itself.
    pub node: Id,
    pub why: WhyFailed,
}

/// What became of a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Tried {
    /// The cue's.
    pub number: u64,
    /// What was named in it: a node or a track.
    pub node: Id,
    /// Where in the song it began again.
    pub at: Ticks,
    /// Each node that did, and why it failed again if it has. None, if nothing was off any more.
    pub went: Vec<(Id, Option<WhyFailed>)>,
    /// Those of them that failed again and that a later restart has started since.
    pub once_more: Vec<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyFailed {
    /// It gave something that isn't sound, or is far too loud for it.
    NotSound,
    /// Its code stopped with a mistake.
    Stopped,
}

impl WhyFailed {
    /// As agents read it.
    fn says(self) -> &'static str {
        match self {
            WhyFailed::NotSound => "what came out of it wasn't sound, or was far too loud",
            WhyFailed::Stopped => "its code stopped with a mistake",
        }
    }
}

/// A recording that's loaded.
#[derive(Clone, Debug)]
pub struct Recording {
    /// Samples a second.
    pub rate: u32,
    /// Left and right.
    pub sound: Arc<[[f32; 2]]>,
}

/// See [`Dawai::recorder`].
pub trait Recorder: Send {
    /// Whether that many samples fit in memory. An error says why not.
    fn has_room(&self, samples: usize) -> Result<(), String>;
    /// Puts it in the folder. It waits for the disk, so never on the thread that has the song.
    fn keep(&self, recording: Recording) -> Result<BroughtIn, String>;
}

/// See [`Dawai::importer`].
pub trait Importer: Send {
    /// Opens the file that an agent named, copies it into the song's folder and reads the copy. It waits
    /// for the disk, so never on the thread that has the song. It asks now and then whether it's still wanted.
    fn bring_in(&self, file: &str, is_wanted: &dyn Fn() -> bool) -> Result<Imported, NotImported>;
    /// The same with a sound from one of the person's folders, by the number that [`Folders::finds`] gave it. With why it can't
    /// comes what the file is called, if that's known.
    fn bring_found(
        &self,
        _number: u64,
        _is_wanted: &dyn Fn() -> bool,
    ) -> Result<Imported, (Option<String>, NotImported)> {
        Err((None, NotImported::NotListed))
    }
}

/// A sound file that has come in, and what it says of itself.
pub struct Imported {
    pub new: BroughtIn,
    /// Its own name, without its folder.
    pub source: String,
    /// How many it had. At most two are kept.
    pub channels: i64,
    /// The note it was recorded at.
    pub note: Option<f64>,
    /// The frames it goes round between.
    pub loops: Option<(i64, i64)>,
}

/// Why one file didn't come in. The texts have no path in them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotImported {
    NotWhole,
    NotThere,
    NotAFile,
    /// What's in it is online, as in iCloud, and dawai never fetches it.
    OnlyOnline,
    /// The Mac doesn't let dawai read it.
    NotAllowed,
    NoAccess(String),
    NotSound,
    Unsupported(String),
    Damaged(String),
    /// It's a film, or has much more in it than its sound. All of it would go into the song.
    MostlyOther,
    /// In bytes.
    DoesntFit {
        needs: u64,
        room: u64,
        limit: u64,
    },
    NotCopied(String),
    Stopped,
    /// This and the next ones are only about a sound in one of the person's folders. Here none has this number, or not any more.
    NotListed,
    /// It was there when its folder was read.
    Gone,
    NotAnswering,
    /// Someone wrote in it while it was read.
    Changed,
}

/// A recording that's in the song's folder, and that nothing in the song uses yet. A clone has the same hold.
#[derive(Clone)]
pub struct BroughtIn {
    /// What a sample has in `file`.
    pub file: String,
    pub recording: Recording,
    /// Once this is gone, so is the recording, unless an edit used it or the song has it anyway.
    pub held: Arc<dyn Holds>,
}

/// A file's name comes from what's in it.
impl PartialEq for BroughtIn {
    fn eq(&self, other: &BroughtIn) -> bool {
        self.file == other.file
    }
}

impl fmt::Debug for BroughtIn {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "BroughtIn({})", self.file)
    }
}

/// There's no room for recordings in private tries. In bytes: what the new ones need, what's left, and what all tries can have together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriesFull {
    pub needs: u64,
    pub room: u64,
    pub limit: u64,
}

/// An edit's hold on a recording.
pub trait Holds: Send + Sync {
    /// Whether it's kept once this hold is gone. Said before the edit is done, and taken back if that's refused. It's only for
    /// this hold: another edit can still use the recording.
    fn stays(&self, stays: bool);
}

/// How the Mac doesn't keep up with the song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Busy {
    pub how: HowBusy,
    /// The tracks that use the most, the largest first. None if the song isn't the reason, or as long as nobody knows.
    pub tracks: Vec<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HowBusy {
    /// It takes nearly all the time there is.
    Nearly,
    /// Sound keeps coming too late.
    Breaking,
    /// That too, but the song leaves more than half of the time.
    NotTheSong,
}

/// Why a recording's sound isn't there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotHere {
    Loading,
    Missing,
    /// With the reader's reason, a sentence for a person.
    CantBeRead(String),
    /// In bytes: what it needs, and what the others use of what there is.
    DoesntFit {
        needs: u64,
        used: u64,
        limit: u64,
    },
}

impl NotHere {
    /// `missing`, for in brackets after a name.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            NotHere::Loading => "still loading",
            NotHere::Missing => "missing",
            NotHere::CantBeRead(_) => "can't be read",
            NotHere::DoesntFit { .. } => "doesn't fit in memory",
        }
    }

    /// `is missing`, for after a name.
    pub(crate) fn is(&self) -> String {
        match self {
            NotHere::Loading | NotHere::Missing => format!("is {}", self.word()),
            NotHere::CantBeRead(_) | NotHere::DoesntFit { .. } => self.word().into(),
        }
    }

    /// `it's missing`
    pub(crate) fn it_is(&self) -> String {
        match self {
            NotHere::Loading | NotHere::Missing => format!("it's {}", self.word()),
            NotHere::CantBeRead(_) | NotHere::DoesntFit { .. } => format!("it {}", self.word()),
        }
    }
}

/// See [`Dawai::exporter`]. It touches the disk, so never on the thread that has the song.
pub trait Exporter: Send {
    /// Takes it on, and doesn't wait for it. An error says why not.
    fn begin(self: Box<Self>, asked: NewExport) -> Result<Box<dyn Exporting>, String>;
}

/// The most files in one set of stems. A Mac program may have about 256 files open, and the song has to be saved too.
pub const MOST_STEMS: usize = 64;

/// A file that's asked for, or a folder of stems.
pub struct NewExport {
    /// Without `.wav`, and checked. If it's taken, the file or the folder gets a number.
    pub name: String,
    /// For stems: the tracks that can get a file, and what it's called in the folder, without `.wav`. At most
    /// [`MOST_STEMS`], and no two alike, whatever their capitals. One that's silent all through gets none after all.
    pub stems: Option<Vec<(Id, String)>>,
    pub depth: Depth,
    /// Samples a second: 48,000 or 44,100.
    pub rate: u32,
    /// The number of a folder that the person picked for exports. Without it, it goes into `Exports`.
    pub folder: Option<u64>,
    /// Where each bar ends, in seconds from the start.
    pub bars: Vec<f64>,
    /// The numbers of the first bar and the last, if it's only some of the song.
    pub some: Option<(i64, i64)>,
    pub by: Who,
    /// What they're called, which the next song may not know.
    pub by_name: String,
    /// Says what came of it. The song it's about can be gone by then.
    pub says: Box<dyn FnOnce(&Exported) -> Finished + Send>,
}

/// How each value is written in an exported file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Int16,
    Int24,
    Float32,
}

impl Depth {
    const NAMES: [(&str, Depth); 3] = [
        ("16-bit", Depth::Int16),
        ("24-bit", Depth::Int24),
        ("32-bit float", Depth::Float32),
    ];

    /// By its name for people and agents, such as `24-bit`.
    pub fn called(name: &str) -> Option<Depth> {
        let known = Depth::NAMES.iter().find(|(known, _)| *known == name);
        known.map(|(_, depth)| *depth)
    }

    fn name(self) -> &'static str {
        let known = Depth::NAMES.iter().find(|(_, depth)| *depth == self);
        known.expect("each has a name").0
    }
}

/// An export that's waiting, going or has ended.
pub trait Exporting: Send {
    /// Its own, for as long as dawai runs, whatever it's called.
    fn number(&self) -> u64;
    /// Such as `Night Drive.wav`, or `Night Drive stems` for a folder.
    fn name(&self) -> String;
    /// Who asked for it.
    fn by(&self) -> Who;
    fn by_name(&self) -> String;
    fn how(&self) -> HowItIs;
    /// The numbers of the first bar and the last, if it's only some of the song.
    fn bars(&self) -> Option<(i64, i64)>;
    /// It goes into a folder that the person picked. Agents hear neither where that is nor what it's called.
    fn is_in_a_picked_folder(&self) -> bool;
    /// One that's going is stopped within a moment. One that's done stays as it is. `by`: nobody, if it's dawai itself.
    fn cancel(&self, by: Option<&Who>);
}

/// A file that's been made, or a folder of stems.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    /// Only its name if it's in a folder that the person picked: where that is isn't said.
    pub file: std::path::PathBuf,
    /// The tracks that got a file in that folder, and `over` for each.
    pub stems: Vec<(Id, u64)>,
    pub seconds: f64,
    /// How many samples were over 0 dB and are held there, in all files together. Always 0 in 32-bit float.
    pub over: u64,
    /// Which of the bars are silent, from 0. For stems it isn't said.
    pub silent: Vec<usize>,
    /// The nodes that broke on the way.
    pub off: Vec<Id>,
}

/// What came of an export: in words for agents, and what a window makes its own words from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finished {
    pub said: String,
    pub seconds: f64,
    /// As in [`Exported`].
    pub over: u64,
    /// The bars that are silent, by their numbers in the song: the first and the last of each run of them. Not said for stems.
    pub silent: Vec<(i64, i64)>,
    /// How many files a folder of stems got.
    pub files: Option<usize>,
    /// The names of the nodes that broke on the way.
    pub broke: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HowItIs {
    Waiting,
    /// From 0 to 1.
    Going {
        done: f64,
    },
    Done(Finished),
    /// Why, in words. Nothing is left of it.
    Failed(String),
    /// Nothing is left of it.
    Cancelled {
        /// Nobody, if dawai did it by itself, such as when it stops.
        by: Option<Who>,
    },
}

impl HowItIs {
    pub fn has_ended(&self) -> bool {
        !matches!(self, HowItIs::Waiting | HowItIs::Going { .. })
    }
}

/// Where the song is. While it plays that comes from what plays it, and not from the stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playback {
    pub is_playing: bool,
    pub at: Ticks,
}

/// One call of a tool. It has the song for as long as it takes, so nothing can change between looking and doing. That
/// also means everyone else waits: what takes long is done elsewhere.
pub struct Call<'a> {
    /// The agent that's asking. Its changes are by this. For another song it can be the person too: see [`Asks`].
    pub by: &'a Who,
    pub name: &'a str,
    /// Whether it has only just got its name, so there's nothing it could have seen before.
    pub is_new: bool,
    /// What it passed, without `me`. The fields are ones tools.json has, and of the right type.
    pub fields: &'a Map<String, Value>,
    /// Every agent that called in the last ten minutes, by name.
    pub here: &'a [String],
    pub dawai: &'a mut dyn Dawai,
}

impl Call<'_> {
    /// What a person or an agent is called.
    pub fn name_of(&self, who: &Who) -> String {
        if who == self.by {
            return format!("{} (you)", self.name);
        }
        let people = self.dawai.people();
        let known = people.into_iter().find(|one| one.who == *who);
        known.map_or("someone who isn't known here".into(), |one| one.name)
    }
}

/// What a tool does. An `Ok` is what the agent reads, under [`MOST`] characters.
#[derive(Clone, Copy)]
enum Tool {
    /// Needs to know who's asking, and has the song.
    WithSong(fn(&mut Call) -> Result<String, Refusal>),
    /// The same, and it can need something slow before it changes the song. It's handed what was found so far.
    InTurns(fn(&mut Call, Vec<edit::Found>) -> Result<Turn, Refusal>),
    /// Its answer can take a while, without the song, and it can need the song once more after something slow.
    Halfway(fn(&mut Call) -> Result<hear::Halfway, Refusal>),
    /// Goes to and fro between the song and the disk, on the agent's own thread. It has the song for each turn it asks for.
    Between(fn(&mcp::Turns) -> Result<String, Refusal>),
    /// Works without knowing who's asking, and only reads the song. It's handed the sounds that come with dawai, the
    /// saved racks, how many folders of sounds the person added, and the fields, without `me`.
    ForAnyone(ForAnyone),
}

type ForAnyone = fn(
    &Records,
    &[song::saving::Sound],
    &SavedRacks,
    usize,
    &Map<String, Value>,
) -> Result<String, Refusal>;

/// Whether the sound device is still being opened. It's asked without the song.
pub type StillOpens = Box<dyn Fn() -> bool + Send>;

/// Waits for what an agent reads. It's called on that agent's own thread, without the song.
pub type Later = Box<dyn FnOnce(GoesOn) -> Result<String, Refusal> + Send>;

/// Says why there's nobody to do it for any more, once there isn't. Whoever waits asks it now and then.
pub type GoesOn<'a> = &'a dyn Fn() -> Result<(), Refusal>;

/// The most characters in a reply.
const MOST: usize = 8_000;

/// Each is in tools.json too, in the same order.
const TOOLS: [(&str, Tool); 7] = [
    ("look", Tool::WithSong(look::look)),
    ("edit", Tool::InTurns(edit::in_turns)),
    ("cue", Tool::Halfway(cue::in_turns)),
    ("undo", Tool::WithSong(undo::undo)),
    ("find", Tool::ForAnyone(find::find_beside)),
    ("hear", Tool::Halfway(hear::in_turns)),
    ("project", Tool::Between(project::project)),
];

/// Whether agents have this tool.
pub fn has(tool: &str) -> bool {
    TOOLS.iter().any(|(name, _)| *name == tool)
}

/// Something to do on the thread that has the song.
pub type Job = Box<dyn FnOnce(&mut dyn Dawai) + Send>;

/// Has a job done, and returns once it is. An error says why the song can't be asked any more.
pub type Ask = Box<dyn Fn(Job) -> Result<(), String> + Send + Sync>;
