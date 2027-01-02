//! The app window's connection. app/link/messages.ts says what goes over it, and messages/ has an example of each message.
//!
//! - `door` lets in who has the secret. Each connection has a thread that reads and one that writes.
//! - [`Windows`] is what's known of each window. It lives on the thread that has the song. Every request goes there, and
//!   after everything that's done there it looks at what's new and puts that in each window's [`Line`].
//! - `files` takes in a sound file, on a connection of its own.
//! - `browse` is about the folders of sounds a person picked, on a connection of its own too.
//! - `picks` takes a folder that a person picked, from the Mac app alone.
//! - `racks` is about the racks that are saved for every song, and `versions` about those of the song.
//! - `messages` writes what dawai says. `edits` puts together what a window asks for: `steps` reads the plain steps, and `actions` the larger ones. `line` is what waits to be sent.
//!
//! It stands on the stage. The rest of what it needs, it asks for in [`Dawai`].

mod actions;
mod browse;
mod chosen;
mod door;
mod edits;
mod exports;
mod files;
mod inside;
mod keeps;
mod line;
mod measuring;
mod messages;
mod older;
mod once;
mod performs;
mod picks;
mod racks;
mod songs;
mod sounds;
mod steps;
mod versions;
mod windows;

pub use browse::{
    BringsSound, Browses, CantRead, Coming, FolderIs, FoundRows, FoundSong, FoundSongs, FoundSound,
    FoundSounds, Has, InnerFolder, Listed, ListedFolder, NotDone, ROWS, WantsRows, WantsSounds,
};
pub use chosen::Chosen;
pub use door::{Beside, Door, Heard, open, open_with};
pub use exports::{Apart, Export, ExportIs};
pub use files::{Brought, Cant, NotTaken, TakesFile};
pub use inside::{FoundInside, NotInside, SoundInSong, WantsInside};
pub use line::Line;
pub use measuring::{
    Broke, Clash, End, FoundPush, Measured, Measurement, MeasurementIs, OfTrack, ToMeasure,
};
pub use messages::{AtVersion, Fault, Is, Opened, Someone, node_list};
pub use once::Once;
pub use picks::{App, CantPick, PickFor};
pub use racks::{
    BringsRack, BroughtRack, CantUse, Instead, OfRacks, RackSaved, RacksNow, SavedRow,
};
pub use songs::{
    CutInto, InFolder, OfSongs, RecentSong, SaveAsIsAt, SongsAnswer, SongsAsked, SongsWent,
    WantsExport,
};
pub use sounds::{
    Not, NotAdded, Of, SOUNDS, Sort, Sound, add_node, add_saved, add_sound, swap_node, use_sound,
};
pub use versions::{OfVersions, VersionRow, VersionsNow};
pub use windows::{Busy, Failed, HowBusy, NotHere, Playback, Saving, Volume, Windows};

use song::saving::Trouble;
use song::{Id, Song, Step, Who};
use stage::levels::{Measuring, ToFit};
use stage::{
    Act, Ask, Asked, Cancelled, CantKeep, Keep, KeepPress, Moving, NotKept, RecordingOver, Refused,
    Stage, StoppedAgents, Waits, When,
};
use std::collections::BTreeSet;
use std::time::Instant;
use time::Ticks;

/// Of the messages, as in messages.ts.
pub const VERSION: u64 = 1;

/// Where agents connect, for a person to copy. The key is in it, so it never prints itself: see [`Debug`](std::fmt::Debug).
#[derive(Clone)]
pub struct Address {
    pub address: String,
    /// The part of it that nobody should see.
    pub key: String,
    /// The old key was damaged, so this is another one. Agents that knew the old one can't come in with it.
    pub was_damaged: bool,
    /// When the person last made a new key, in milliseconds since 1970, if this is that one. The same goes for those agents.
    pub made: Option<i64>,
    /// What an agent should read before it works here, for a person to give it.
    pub instructions: &'static str,
}

impl std::fmt::Debug for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Address(not shown)")
    }
}

/// A note that somebody tries, by pressing a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TryNote {
    pub track: Id,
    /// 60 is middle C, and 127 the highest.
    pub pitch: u8,
    /// From 1 to 127.
    pub velocity: u8,
}

/// A sound that somebody tries before it's in the song. An effect can't be tried: by itself it makes no sound.
#[derive(Clone, Copy)]
pub struct TrySound<'a> {
    pub of: Of<'a>,
    /// Without one it's the note of the sound's first named row, such as a drum's, and middle C if it has none.
    pub pitch: Option<u8>,
    /// From 1 to 127.
    pub velocity: u8,
}

/// The same with one that lies in a folder that a person picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TryInFolder {
    /// The number its row has.
    pub sound: u64,
    /// Without one it's middle C.
    pub pitch: Option<u8>,
    /// From 1 to 127.
    pub velocity: u8,
}

/// Why a sound from a folder or a saved rack can't be heard, for a person. It never says where that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotHeard {
    pub wrong: String,
    pub fix: Option<String>,
}

/// What came of one: the number of the window's connection with the window's own for the note, and whether it's heard.
pub type TriedInFolder = ((u64, u64), Result<Option<Silent>, NotHeard>);

/// The shape of a sound that's tried, for a window to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Waveform {
    /// How much of the sound it covers, from its beginning.
    pub seconds: f64,
    /// How loud each part of that is, from 0 to 1. The loudest is always 1.
    pub parts: Vec<f32>,
}

/// Why nobody hears a note that was tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silent {
    /// Nothing on the track plays notes.
    NoInstrument,
    /// The track is, or Master.
    Muted,
    /// Another track is soloed.
    NotSoloed,
    /// None of the recordings it plays is there yet.
    NotLoaded,
}

impl Silent {
    /// As a window is told.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Silent::NoInstrument => "no instrument",
            Silent::Muted => "muted",
            Silent::NotSoloed => "not soloed",
            Silent::NotLoaded => "not loaded",
        }
    }
}

/// A number that a node shows, by its id there: the least and the most it was for a while, in its own unit.
pub type Reading = (Id, &'static str, [f32; 2]);

/// What the watched nodes have shown, and where cables have had their settings, each by its id and with what it's set to in it.
#[derive(Default)]
pub struct Readings {
    pub shown: Vec<Reading>,
    pub swings: Vec<Reading>,
}

/// What a window needs of the program. Whoever has the song does it.
pub trait Dawai {
    fn stage(&self) -> &Stage;
    /// Another number for each song that's opened in place of the one before. Then every window is sent away, and comes back to
    /// the new one.
    fn run(&self) -> u64 {
        0
    }
    /// How it came that this one is open.
    fn opened(&self) -> Opened<'_> {
        Opened::default()
    }
    /// For putting an edit together, with [`Song::draft`]. The song is as it was afterwards, and the ids that were given out are
    /// used up.
    fn draft(&mut self, make: &mut dyn FnMut(&mut Song));
    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused>;
    /// The same with the recordings that came over the connection `file`, which a step uses. They're heard at once, and are the
    /// song's from then on. If the edit is refused, everything is as it was.
    fn edit_with(
        &mut self,
        steps: Vec<Step>,
        ask: Ask,
        _file: u64,
    ) -> Result<Option<Asked>, Refused> {
        self.edit(steps, ask)
    }
    /// What takes in a sound file of this name, over the connection with this number. It only says whether the song can take one:
    /// all that waits for the disk is done with what it gives.
    fn takes_file(&mut self, _line: u64, _name: &str) -> Result<Box<dyn TakesFile>, NotTaken> {
        let wrong = "This dawai can't take in files";
        Err(NotTaken::new(
            Cant::NoFolder,
            wrong,
            "Quit dawai and open it again",
        ))
    }
    /// What takes in a saved rack, over the connection with this number, in the same way. `instead`: the track whose sound it's to
    /// take the place of.
    fn takes_rack(
        &mut self,
        _line: u64,
        _saved: u64,
        _instead: Option<Id>,
    ) -> Result<Box<dyn BringsRack>, NotTaken> {
        let wrong = "This dawai has no saved racks";
        Err(NotTaken::new(
            Cant::Gone,
            wrong,
            "Quit dawai and open it again",
        ))
    }
    /// Begins to measure how loud a new sound has to be to fit in the old one's place. It returns at once. Nothing if this dawai
    /// can't.
    fn fits(&mut self, _of: ToFit, _until: Instant) -> Option<Measuring> {
        None
    }
    /// What came over this connection, for the song as it is now. Nothing if none has been read there, or it's gone.
    fn brought(&self, _line: u64) -> Option<Brought> {
        None
    }
    /// That connection is over. What it brought goes too, unless an edit used it.
    fn file_goes(&mut self, _line: u64) {}
    /// A person's hand has moved these settings, each to its value. They're heard at once, and it's no edit yet. The group in `ask` is
    /// the drag, and each time all of its settings are named. If another one has a setting, this one takes it. **In a drag of
    /// several, a setting that someone else takes stays out until it's over.** So does one whose device goes, and the others go on.
    /// Refused if nothing is left because of that, or if one of them isn't a number: then nothing moves.
    fn turns(&mut self, all: Vec<Step>, ask: Ask) -> Result<(), Refused>;
    /// The hand is off, and what it did becomes one edit, without what someone else has taken since. While it's recorded, what goes
    /// into automation is one edit and the rest another, and the later one is given. A number outside the range becomes the nearest
    /// one inside it. If it's refused, the settings are held where the hand left them.
    fn lets_go(&mut self, all: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused>;
    /// The hand is off, and it's to be as if this drag had never been. Each is a node and a field such as `set.cutoff`.
    fn gives_up(&mut self, all: Vec<(Id, String)>, ask: Ask);
    /// A person's hand has the tempo here now, in quarter notes a minute. It's no edit, also once the hand is off.
    fn turns_the_tempo(&mut self, to: f64, who: &Who);
    /// The hand is off, and the tempo stays. Nobody else can give it back before that, so a window that goes away lets go too.
    fn lets_go_of_the_tempo(&mut self, who: &Who);
    /// The song's own tempos count again. Says no if they did already, or if someone else has a hand on it.
    fn gives_the_tempo_back(&mut self, who: &Who) -> bool;
    /// A person presses a key: this note is heard now through its track, playing or stopped, and is never in the song. It's held
    /// until that key is up, and for 30 seconds at most. `by` is the number of the window's connection and the window's own number
    /// for the note. With a number that's still held, that one is let go first. If it's known that nobody hears it, it says why.
    fn try_note(&mut self, by: (u64, u64), note: TryNote) -> Result<Option<Silent>, String>;
    /// The same through a sound that isn't in the song. It's as loud as once it's added, and goes through Master, whatever is soloed.
    /// One of a recording that isn't loaded yet isn't heard, and a later press is.
    fn try_sound(&mut self, by: (u64, u64), sound: TrySound) -> Result<Option<Silent>, String>;
    /// The same with a sound from a folder that a person picked. It has to be read first, and nothing waits for that: what came of
    /// it is in [`tried_in_folder`](Self::tried_in_folder), once for each that isn't refused here.
    fn try_in_folder(&mut self, _by: (u64, u64), _sound: TryInFolder) -> Result<(), String> {
        Err("this dawai can't play sounds from folders".into())
    }
    /// The same with a rack that's saved for every song, `sound` being its number. It isn't louder than dawai's own sounds, whatever
    /// is in it.
    fn try_rack(&mut self, _by: (u64, u64), _rack: TryInFolder) -> Result<(), String> {
        Err("this dawai can't play saved racks".into())
    }
    /// What came of those since this was last asked, each with its `by`. If its key was up or another sound was pressed before it
    /// was read, nobody hears it, and it's [`Silent::NotLoaded`].
    fn tried_in_folder(&mut self) -> Vec<TriedInFolder> {
        vec![]
    }
    /// The waveforms that came since this was last asked, each with the `by` of its press: of a sound that's heard, and was pressed
    /// without a pitch. Nothing waits for one, so it comes some time after the press, or never.
    fn waveforms(&mut self) -> Vec<((u64, u64), Waveform)> {
        vec![]
    }
    /// The key is up. Nothing happens if the note has ended already.
    fn let_go_note(&mut self, by: (u64, u64));
    /// The connection with this number is over, and so all its keys are up.
    fn lets_go_of_notes(&mut self, line: u64);
    /// Turns recording of knob moves on or off. What was recorded is said once it goes off, and that can be nothing. Turning it on or
    /// off again changes nothing.
    fn records(&mut self, on: bool, by: song::By) -> Result<RecordingOver, Refused>;
    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused>;
    fn cancel(&mut self, number: u64, by: song::By) -> Result<Cancelled, Refused>;
    /// Ends everything that agents have waiting or running: see [`Stage::stop_agents`].
    fn stop_agents(&mut self, by: song::By) -> Result<StoppedAgents, Refused>;
    /// What pressing Keep or Change would do now, as [`Stage::would_press`]. Nothing changes.
    fn would_press(&mut self, press: &KeepPress) -> Result<Keep, CantKeep>;
    /// Makes clips of what was heard, and gives what it did.
    fn keep(&mut self, press: &KeepPress, ask: Ask) -> Result<(Keep, Asked), NotKept>;
    /// The sound device is being opened for the first time, so nothing can play yet. A Play and a launch wait for that in
    /// [`Windows`], and the song's thread doesn't.
    fn still_opens(&self) -> bool {
        false
    }
    /// From the play marker, or if it `goes_on`, from where it stopped. What plays already goes on.
    fn play(&mut self, goes_on: bool, by: song::By) -> Result<(), String>;
    /// A person says where Play begins from now on. The song stays where it is.
    fn moves_the_play_marker(&mut self, to: Ticks) -> Result<(), String>;
    /// What still rings goes on.
    fn pause(&mut self, by: song::By) -> Result<(), String>;
    fn jump(&mut self, to: Ticks, by: song::By) -> Result<(), String>;
    /// How loud a person hears it here. Windows are told when that changes.
    fn volume(&self) -> Volume;
    /// The person is at a window: it got the focus, or they pressed something in it. It's no press of theirs on anything here, and
    /// lets nothing be heard. It's only so that Play is instant, and must not wait for a sound device.
    fn a_person_is_here(&mut self);
    /// A person's hand has Volume here, in dB from the song's own level, or off. It's no edit, and only a window asks for it.
    fn turns_the_volume(&mut self, to: Option<f32>);
    /// A person launches clips, stops tracks or gives them back to the song. Without `when` it's on the next bar line while
    /// the song plays. While nothing plays, a stop or a way back happens at once, and a launch starts the music, heard.
    fn performs(
        &mut self,
        title: &str,
        acts: Vec<Act>,
        when: Option<When>,
        by: song::By,
    ) -> Result<Asked, Refused>;
    /// At a moment, as the stage does.
    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused>;
    fn playback(&self) -> Playback;
    /// How far from 0 the sound of each track has been at most, left and right, since this was last asked. Nothing is missed in
    /// between, so only one may ask.
    fn levels(&mut self) -> Vec<(Id, [f32; 2])>;
    /// From now on [`readings`](Self::readings) is about these nodes: what all the windows together show. One that the song doesn't
    /// have, or that shows no numbers, counts as soon as that's different.
    fn watches(&mut self, _nodes: &BTreeSet<Id>) {}
    /// What those have shown since this was last asked. Nothing is missed in between, so only one may ask. While the song stands
    /// still, `swings` is all that's known of them, also if nothing is new.
    fn readings(&mut self) -> Readings {
        Readings::default()
    }
    /// How many times [`levels`](Self::levels) has found Master over 0 dB since this song was opened. It only goes up, so whoever
    /// hears any later number knows of every clip before it.
    fn clipped(&self) -> u64;
    /// How loud the mix has been over the last 3 seconds, in LUFS, after everything on Master and whatever Volume is at. Nothing
    /// when that isn't known, so while the song stands still too. It has to be asked as often as places are told.
    fn loud(&mut self) -> Option<f64> {
        None
    }
    /// See [`Stage::moving`].
    fn moving(&mut self) -> Vec<Moving>;
    /// See [`Stage::waits`].
    fn waits(&self) -> Vec<Waits>;
    /// Every sample of the song, with all its edits, whose recording can't be heard now, and why. Windows are told when that
    /// changes.
    fn not_loaded(&self) -> Vec<(Id, NotHere)> {
        vec![]
    }
    /// Whether the song is being saved. Windows are told when that changes.
    fn saving(&self) -> Saving;
    /// What's wrong with the song although it's open: what was when it was opened, and what is now. Windows are told when that
    /// changes.
    fn troubles(&self) -> Vec<Trouble> {
        vec![]
    }
    /// The nodes that failed while they played, and are still switched off because of it. For one that dawai had added by itself it's
    /// the track. Windows are told all of them whenever that changes.
    fn failed(&self) -> Vec<Failed> {
        vec![]
    }
    /// Whether the Mac can hardly keep up with the song, or not at all. Nothing while it can. Windows are told when that changes.
    fn busy(&self) -> Option<Busy> {
        None
    }
    /// The last change that's really on the disk.
    fn saved(&self) -> u64;
    /// Who works on the song, now or before. Windows are told when anyone joins.
    fn people(&self) -> &[Someone];
    /// The lines for History that are no change to the song. Windows are told each new one.
    fn beside(&self) -> &song::saving::Beside;
    /// The name that others see for the person at this Mac, in songs they're sent. Windows are told when that changes.
    fn your_name(&self) -> &str {
        ""
    }
    /// What the folder is called that this song is in, and never where that is. None if it's kept nowhere.
    fn song_in(&self) -> Option<String> {
        None
    }
    /// The song's number among those since dawai started, as in [`opened`](Self::opened). It's another one after a "Save as". Windows are told
    /// when that changes.
    fn song_number(&self) -> Option<u64> {
        None
    }
    /// What windows are told once, as it happens: the newest, with a number that goes up with each. One that comes later doesn't hear
    /// of it.
    fn once(&self) -> Option<(u64, &Once)> {
        None
    }
    /// What the person has chosen now, in the window that said so last, or nothing any more. It's only there to be told: it's no
    /// edit, and it's never saved.
    fn chooses(&mut self, _what: Option<Chosen>) {}
    /// The racks that are saved for every song, if there's news since `known`: the number that this gave with them the last time, and
    /// 0 at first. Windows are told all of them then. It never waits for the disk.
    fn racks(&self, _known: u64) -> Option<(u64, RacksNow)> {
        None
    }
    /// The song's versions, if there's news since `known`, in the same way.
    fn versions(&self, _known: u64) -> Option<(u64, VersionsNow)> {
        None
    }
    /// The files being made, of this song or one before, and the last ones that ended.
    fn exports(&self) -> Vec<Export> {
        vec![]
    }
    /// Stops the export with this number, whoever asked for it. One that has ended stays as it is. Says whether there's one.
    fn cancel_export(&mut self, _number: u64, _by: &Who) -> bool {
        false
    }
    /// What was measured last, or is being measured. Nothing once another song is open.
    fn measurement(&self) -> Option<Measurement> {
        None
    }
    /// Begins to measure the song as it's written now, in place of the one before, and gives its number. If it can't, it says why.
    fn measure(&mut self, _what: ToMeasure) -> Result<u64, String> {
        Err("This dawai can't measure the song".into())
    }
    /// Sets the push that the measurement with this number found, as one edit. It's refused if that was cancelled or replaced, if
    /// the song has changed since it was asked for, or if something else has the setting.
    fn sets_push(&mut self, _number: u64, _ask: Ask) -> Result<Option<Asked>, Refused> {
        Err(Refused::Stage {
            wrong: "This dawai can't find a push".into(),
            fix: "Turn it by hand".into(),
        })
    }
    /// Stops the one with this number. One that has ended stays as it is, but for a push that was found: that can't be set any
    /// more. Says whether it's the one there is.
    fn cancel_measure(&mut self, _number: u64) -> bool {
        false
    }
    /// Whether an agent that connects can do something to the song. Until then no window offers to connect one.
    fn agents_can_edit(&self) -> bool;
    /// Where agents connect, or why they can't.
    fn address(&self) -> Result<&Address, &str>;
}
