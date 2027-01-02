//! What's known of each window. It's all on the thread that has the song, so everything has one order.
//!
//! Whatever is done to the song, by anyone, [`Windows::look`] comes after it. It finds what's new by itself, so nobody has
//! to say what they changed. The answer to a request goes inside the change it made, and anything else that's new comes
//! before the answer.
//!
//! Only two kinds of request are answered later than those after them: to have everything saved, and what's about other songs.
//! The disk can be slow, and nothing waits for it here. See [`Windows::tell_who_waits`] and [`Windows::wants_songs`].
use crate::actions::{HowItFits, with_file};
use crate::chosen::Chosen;
use crate::door::wants_quiet;
use crate::edits::{self, Not};
use crate::exports;
use crate::files::{Brought, Cant, NotTaken};
use crate::keeps;
use crate::line::Text;
use crate::measuring::{self, ToMeasure};
use crate::messages::{self, Answer, Fault, Now, Opened, SettingsNow};
use crate::older::Older;
use crate::once;
use crate::performs;
use crate::racks;
use crate::songs::{self, OfSongs, SaveAsIsAt, SongsAnswer, SongsAsked, SongsWent};
use crate::steps::{self, MadeUp};
use crate::versions;
use crate::{Dawai, Heard, Line, NotHeard, Of, Silent, TryInFolder, TryNote, TrySound, Waveform};
use serde_json::{Map, Value as Json, json};
use song::{By, Id, Kind, Record, Step, Who};
use stage::levels::{Measuring, ToFit, makes_its_sound};
use stage::{Act, Ask, Is, Item, Loops, Refused, Sort, Stage, Things};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::Ticks;

/// How many of its last answers are kept for a window that comes back.
const ANSWERS: usize = 100;
/// How long a window that asked for everything to be saved waits for the disk, before it's told that the disk is slow.
const DISK: Duration = Duration::from_secs(1);
/// How many windows that are gone are remembered, for when they come back.
const GONE: usize = 20;
/// How long a person waits at most, from the press, until a new sound and the one it replaces are measured.
const MEASURES: Duration = Duration::from_secs(2);
/// How long a person's Play waits at most for a sound device that's still being opened. An agent's waits as long.
const OPENS: Duration = Duration::from_secs(3);

const UNKEPT: &str = "this song isn't kept in a folder, so it's gone when dawai stops";
const SLOW: &str =
    "the disk is slow, so the last changes aren't on it yet. dawai is still saving them";

/// What can always be asked for. `file` is to bring a sound file, and `folders` to look through those a person picked, each over
/// a connection of its own. `folder_rows`: that one answers `rows`.
/// Order doesn't matter: put a new one before the first that follows it in the alphabet, not at the end, where two changes clash.
const TAKES: &[&str] = &[
    "bin_songs",
    "edit",
    "turn",
    "record",
    "undo",
    "cancel",
    "stop_agents",
    "play",
    "play_marker",
    "pause",
    "jump",
    "loop",
    "launch",
    "start",
    "stop",
    "back",
    "solo",
    "unsolo",
    "give_back",
    "ramp",
    "set_push",
    "stop_ramp",
    "stop_save_as",
    "restart",
    "turn_tempo",
    "let_go_tempo",
    "give_tempo_back",
    "try_note",
    "try_sound",
    "let_go_note",
    "volume",
    "save",
    "save_as",
    "songs",
    "open_song",
    "new_song",
    "songs_anywhere",
    "find",
    "older",
    "would_keep",
    "keep",
    "keep_notes",
    "export",
    "cancel_export",
    "show_export",
    "make_sample",
    "cut",
    "measure",
    "cancel_measure",
    "file",
    "folder_rows",
    "songs_in_folders",
    "folders",
    "change_racks",
    "chosen",
    "here",
    "inside_songs",
    "open_versions",
    "racks",
    "readings",
    "versions",
    "your_name",
    "swings",
];
/// Settings in one drag.
const MOST_TURNED: usize = 64;
const ONE_OF_THEM: &str = "it takes `sound`, `sample`, `in_folder` or `saved`, one of them";
/// The nodes whose numbers one window can watch.
const MOST_WATCHED: usize = 64;
/// How many of the next bars a window is told.
const BARS: usize = 8;
/// How long what's searched for can be, and what kinds of thing can be asked for alone. `tools` has the same for agents.
const LONGEST: usize = 80;
const KINDS: [&str; 4] = ["node", "note tool", "sample", "sound"];
/// How many of what's found a window is told, of each sort that its menu can show alone.
const MOST_OF_A_SORT: usize = 50;
/// And this too, once an agent has something to come for.
const ADDRESS: &str = "address";
const NEW_KEY: &str = "new_key";

/// Where the song is heard, and what's true of that.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playback {
    pub is_playing: bool,
    /// Goes up with every play, pause and jump, whoever does it.
    pub turn: u64,
    pub at: Ticks,
    pub running: Ticks,
    /// The running tick on which the song goes back next, and to where, while some bars go round.
    pub back: Option<(Ticks, Ticks)>,
    /// The tempo that's heard, in quarter notes a minute, while it's moved away from the song's own.
    pub tempo: Option<f64>,
    /// Something was changed that can't be heard before the next Play.
    pub unheard: bool,
    /// It comes out of the speakers.
    pub is_heard: bool,
    /// Who started it. Only while it plays.
    pub by: Option<Who>,
    /// Which agent stopped it. Only while it stands still because of that.
    pub stopped_by: Option<Who>,
    /// Whether it came to its end and stopped there. Only while it stands still because of that, and then `stopped_by` is nobody.
    pub has_ended: bool,
}

/// How loud a person wants to hear dawai here. It's no part of the song.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volume {
    /// From the song's own level, 0, down to -60. Nothing when it's off.
    pub db: Option<f32>,
    /// Somebody has moved it since dawai started.
    pub was_moved: bool,
    /// The device gets silence, whatever this is at.
    pub is_muted: bool,
    /// This dawai has nothing to play on, and never will.
    pub has_no_sound: bool,
}

/// A node that failed while it played, and is still switched off because of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    /// Its track, if dawai had added the node by itself.
    pub node: Id,
    /// A number one higher for each failure while this song is open. So it's another one if it was started again and failed again.
    pub nth: u64,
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

impl HowBusy {
    /// As a window is told.
    pub fn word(self) -> &'static str {
        match self {
            HowBusy::Nearly => "nearly",
            HowBusy::Breaking => "breaking",
            HowBusy::NotTheSong => "not_the_song",
        }
    }
}

/// Why the recording of a sample can't be heard.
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

/// The quietest that isn't off, in dB.
const LOWEST: f64 = -60.0;

/// What a window asks Volume to be. It's refused if it's louder than the song, and then nothing changes.
fn wanted_volume(to: Option<&Json>) -> Result<Option<f32>, &'static str> {
    match to {
        Some(Json::String(to)) if to == messages::OFF => Ok(None),
        Some(Json::Number(to)) => match to.as_f64() {
            Some(to) if to > 0.0 => Err("Volume can't be louder than the song"),
            Some(to) if to < LOWEST => Ok(None),
            Some(to) => Ok(Some(to as f32)),
            None => Err("Volume can only be a number or off"),
        },
        _ => Err("Volume can only be a number or off"),
    }
}

/// What becomes of the song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saving {
    /// It's gone when dawai stops.
    Never,
    /// By itself, all the time.
    Yes,
    /// It can't be saved for now, and this is why, for a person.
    Failing(String),
}

pub struct Windows {
    /// New each time dawai starts.
    started: String,
    /// Which song this is about, of those since dawai started.
    song: u64,
    /// Who the edits of these windows are by.
    you: Who,
    nodes: Arc<Vec<u8>>,
    /// The newest change that every window has been told.
    number: u64,
    playback: Playback,
    now: Now,
    /// The last whole song that was made, and the change it was made after.
    whole: Option<(u64, Now, Arc<Vec<u8>>)>,
    windows: Vec<Window>,
    /// The window whose hand is on the tempo, or was the last to be.
    tempo_hand: Option<String>,
    /// The connection that said last what the person has chosen. When it goes, so does that.
    chose: Option<u64>,
    /// Those for what can be dropped, each with the number of its line.
    places: Vec<(u64, Line)>,
    /// Those that bring a file, each with the number of its line and the window it's from.
    files: Vec<(u64, Line, String)>,
    /// Someone has asked how loud the tracks are since the first of those came.
    listening: bool,
    /// What all of them watch, as dawai knows it.
    watched: BTreeSet<Id>,
    /// What they draw of those may not be at rest: they were last told of a number, or watch other nodes since.
    reads: bool,
    /// Where they were last told that cables have the settings of those.
    swings: Map<String, Json>,
    /// Something was still sounding when they were last told.
    sounds: bool,
    /// When something was last heard.
    heard: Option<Instant>,
    /// When it was last looked whether the song having played on took a keep out of those that can be changed.
    keeps_looked: Option<Instant>,
    /// When it was last looked how far the exports and the measurement are.
    exports_looked: Option<Instant>,
    /// When windows were last told which samples can't be heard.
    loading_told: Option<Instant>,
    /// Which list of saved racks they were told last.
    racks_known: u64,
    /// The same for the song's versions.
    versions_known: u64,
    /// The edition of the lines beside the song's history that they were told last.
    beside_known: Option<u64>,
    /// The number of what they were told once, the last time there was something.
    once_known: u64,
    /// More has loaded since then.
    owes_loading: bool,
    /// What they were last told of where it is.
    told: Option<Playback>,
    /// What they were last told of the settings that move.
    moving: SettingsNow,
    /// And of how often Master has clipped.
    clipped: u64,
    /// Something was done since, so those may be elsewhere, also while it's paused.
    owes: bool,
    /// The song has another change, or others wait. Until they're told where each setting is, a window shows one that waits as if
    /// it were heard, and a hand would begin there.
    owes_at_once: bool,
    /// Another one listens, which hasn't been told where they are.
    is_new: bool,
    names: u64,
    /// What they want of the other songs, for whoever has the song.
    wants: Vec<SongsAsked>,
    /// Is there while one is being opened or made for any of them.
    opening: Weak<()>,
    /// Is there while a "Save as" of any of them goes on.
    saving_as: Weak<()>,
    /// Is there while a new key for agents is being made for any of them.
    making_a_key: Weak<()>,
    /// Is there while the person's name is being changed for any of them.
    naming: Weak<()>,
    /// How long a window waits for either.
    waits: Duration,
    /// What's to start the music once the sound device is open, in the order it was asked for.
    starts: Vec<Starts>,
    /// How long that waits at most.
    opens: Duration,
}

/// A Play or a launch that waits for the sound device.
struct Starts {
    window: String,
    number: u64,
    /// Without its number, so the same press twice is the same.
    ask: Map<String, Json>,
    since: Instant,
}

struct Window {
    name: String,
    /// The connection it has now. What still comes from an older one doesn't count.
    line: u64,
    to: Option<Line>,
    /// The last request that got here.
    until: u64,
    answers: VecDeque<Given>,
    /// The nodes whose numbers it shows.
    watches: Vec<Id>,
    /// The drags that are under way in it, and where each has its settings.
    hands: BTreeMap<String, Vec<Step>>,
    /// Is there while the songs are being listed for it.
    listing: Weak<()>,
    /// And the newest ones.
    recent: Weak<()>,
    /// Each is there while a folder is looked in for a free name. A person can go on to another folder before the first has
    /// answered.
    looking: [Weak<()>; 4],
    /// Is there while an export is being taken on for it.
    exporting: Weak<()>,
    /// Is there while a "Save as" is being stopped for it.
    stopping: Weak<()>,
    /// Is there while Finder is asked to show an export for it.
    showing: Weak<()>,
    /// Is there while a sample is being made for it.
    making: Weak<()>,
    cutting: Weak<()>,
    /// Is there while a rack is saved, removed or brought back for it.
    racks: Weak<()>,
    /// The same for a version.
    versions: Weak<()>,
    /// An edit of its that waits until two sounds are measured.
    uses: Option<Uses>,
}

/// An edit that puts a sound in another's place, and waits for how loud that has to be.
struct Uses {
    number: u64,
    ask: Map<String, Json>,
    track: Id,
    measuring: Measuring,
    /// What made the track's sound when it was asked.
    was: Vec<(Id, Record)>,
    /// That was something else by the time it was measured, so this is the second time. There's no third.
    is_second: bool,
}

/// What became of one request.
struct Given {
    ask: u64,
    answer: Said,
    /// It can take minutes, and is kept apart from the others.
    is_long: bool,
}

/// One that nothing goes on with, or else any.
fn free_one(all: &mut [Weak<()>; 4]) -> &mut Weak<()> {
    let free = all.iter().position(|one| one.strong_count() == 0);
    &mut all[free.unwrap_or(0)]
}

enum Said {
    Now(Answer),
    /// It was asked for everything to be saved, up to this change, and the disk hasn't got it yet.
    Waits {
        change: u64,
        since: Instant,
    },
    /// It's about other songs, and the disk is busy with it. `line`: the connection that asked. Once `_wanted` is gone, nothing
    /// may come of it any more.
    Songs {
        line: u64,
        wants: OfSongs,
        since: Instant,
        _wanted: Arc<()>,
    },
    /// A sound from a folder is to be heard, and it's being read. The note is the connection's number and the window's own.
    Reads {
        note: (u64, u64),
    },
    /// The two sounds are being measured first: see [`Uses`].
    Uses,
    /// The sound device is still being opened: see [`Starts`].
    Starts,
    /// Any of these was answered after later requests. So a window that comes back can't say with one number whether it has had this,
    /// and gets it again. The second time it means nothing to it.
    Late(Answer),
}

/// The track whose sound this edit puts another in the place of. A saved rack's loudness is known already.
fn track_it_uses(ask: &Map<String, Json>) -> Option<Id> {
    let steps = ask.get("steps")?;
    let is_one = |step: &&Json| {
        step["do"] == "add_sound" && step["instead"] == true && step.get("saved").is_none()
    };
    if ask.get("is")? != "edit" {
        return None;
    }
    let to = steps.as_array()?.iter().find(is_one)?["to"].as_str()?;
    let track = to.parse::<Id>().ok()?;
    (track.kind() == Kind::Track).then_some(track)
}

impl Given {
    fn waits(&self) -> bool {
        matches!(
            self.answer,
            Said::Waits { .. }
                | Said::Songs { .. }
                | Said::Reads { .. }
                | Said::Uses
                | Said::Starts
        )
    }

    /// The answer, for a window that comes back and lacks those from this request on.
    fn missed(&self, first: u64) -> Option<&Answer> {
        match &self.answer {
            Said::Now(answer) => Some(answer).filter(|_| self.ask >= first),
            Said::Late(answer) => Some(answer),
            Said::Waits { .. }
            | Said::Songs { .. }
            | Said::Reads { .. }
            | Said::Uses
            | Said::Starts => None,
        }
    }
}

impl Window {
    /// Those that come one after the other, with none missing between two of them but one that can be long.
    fn in_order(&self) -> impl Iterator<Item = &Given> {
        self.answers.iter().filter(|a| !a.is_long)
    }

    /// Whether every answer after this one is still here, or still to come.
    fn has_since(&self, answered: u64) -> bool {
        // One that's kept apart is always here.
        let is_long = |ask: u64| self.answers.iter().any(|a| a.is_long && a.ask == ask);
        let answered = answered + u64::from(is_long(answered + 1));
        let oldest = self.in_order().next().map_or(self.until + 1, |a| a.ask);
        answered >= self.until || oldest <= answered + 1
    }
}

impl Windows {
    /// `you` is the person at this Mac. `nodes` is from [`node_list`](crate::node_list).
    pub fn new(run: String, you: Who, nodes: Vec<u8>) -> Windows {
        Windows {
            started: run,
            song: 0,
            you,
            nodes: Arc::new(nodes),
            number: 0,
            playback: Playback::default(),
            now: Now::default(),
            whole: None,
            windows: vec![],
            tempo_hand: None,
            chose: None,
            places: vec![],
            files: vec![],
            listening: false,
            watched: BTreeSet::new(),
            reads: false,
            swings: Map::new(),
            sounds: false,
            moving: SettingsNow::default(),
            clipped: 0,
            owes: false,
            owes_at_once: false,
            is_new: false,
            heard: None,
            keeps_looked: None,
            exports_looked: None,
            loading_told: None,
            owes_loading: false,
            racks_known: 0,
            versions_known: 0,
            beside_known: None,
            once_known: 0,
            told: None,
            names: 0,
            wants: vec![],
            opening: Weak::new(),
            saving_as: Weak::new(),
            making_a_key: Weak::new(),
            naming: Weak::new(),
            waits: songs::MOST,
            starts: vec![],
            opens: OPENS,
        }
    }

    /// For a test that can't wait as long as a person: how long it takes until a window hears that the disk is too slow for what it
    /// asked about other songs.
    pub fn waits_for_songs(self, waits: Duration) -> Windows {
        Windows { waits, ..self }
    }

    /// The same for how long a Play waits for a sound device that's still being opened.
    pub fn waits_for_the_device(self, opens: Duration) -> Windows {
        Windows { opens, ..self }
    }

    /// New for each song that's open. Whoever comes back with an older one is told everything afresh.
    fn run(&self) -> String {
        match self.song {
            0 => self.started.clone(),
            song => format!("{}.{song}", self.started),
        }
    }

    /// If it's another song now, every connection is cut, so nothing about the last one can still get through. Nor does
    /// anything that a window has asked for and that isn't done yet: it was about that one.
    fn is_about(&mut self, dawai: &impl Dawai) {
        let song = dawai.run();
        if song == self.song {
            return;
        }
        for to in self.windows.drain(..).filter_map(|window| window.to) {
            to.cut();
        }
        self.places.drain(..).for_each(|(_, to)| to.cut());
        self.no_more_files();
        let blank = Windows {
            song,
            // A name is never given to two windows.
            names: self.names,
            waits: self.waits,
            opens: self.opens,
            nodes: self.nodes.clone(),
            ..Windows::new(self.started.clone(), self.you.clone(), vec![])
        };
        *self = blank;
    }

    pub fn heard(&mut self, heard: Heard, dawai: &mut impl Dawai) {
        self.is_about(dawai);
        match heard {
            Heard::Came { line, to, hello } => {
                // Its old connection may not have ended yet.
                if let Some(window) = self.coming_back(&hello) {
                    self.lets_go(window, dawai);
                }
                self.tell(dawai, None);
                self.came(line, to, &hello, dawai);
            }
            Heard::Asked { line, ask } => {
                let window = self.windows.iter().position(|w| w.line == line);
                if let Some(window) = window {
                    self.asked(window, ask, dawai);
                }
            }
            Heard::CameWithFile {
                line,
                to,
                window,
                name,
                takes,
            } => {
                let went = self.may_bring(&window, || dawai.takes_file(line, &name));
                self.comes((line, to, window), went, &takes);
            }
            Heard::CameForRack {
                line,
                to,
                window,
                saved,
                instead,
                takes,
            } => {
                let went = self.may_bring(&window, || dawai.takes_rack(line, saved, instead));
                self.comes((line, to, window), went, &takes);
            }
            Heard::HasRead { line } => self.has_read(line, dawai),
            Heard::Gone { line } => {
                if self.files.iter().any(|(number, ..)| *number == line) {
                    dawai.file_goes(line);
                }
                if self.chose.take_if(|its| *its == line).is_some() {
                    dawai.chooses(None);
                }
                if let Some(window) = self.windows.iter().position(|w| w.line == line) {
                    self.lets_go(window, dawai);
                }
                self.any_time(heard);
            }
            heard => self.any_time(heard),
        }
    }

    /// Whether this window may bring a file or a saved rack now. Nothing if there's no such window.
    fn may_bring<T>(
        &self,
        window: &str,
        takes: impl FnOnce() -> Result<T, NotTaken>,
    ) -> Option<Result<T, NotTaken>> {
        if !self.windows.iter().any(|w| w.name == window) {
            return None;
        }
        if self.files.iter().any(|(_, _, its)| its == window) {
            let wrong = "Something else from this window is still coming in";
            let fix = "Wait for it, and then try again";
            return Some(Err(NotTaken::new(Cant::Busy, wrong, fix)));
        }
        Some(takes())
    }

    fn comes<T>(
        &mut self,
        (line, to, window): (u64, Line, String),
        went: Option<Result<T, NotTaken>>,
        takes: &Sender<T>,
    ) {
        match went {
            Some(Ok(takes_it)) => {
                self.files.push((line, to, window));
                let _ = takes.send(takes_it); // it says so itself if it's gone
            }
            Some(Err(no)) => {
                to.begin(Text::new(messages::no_file(&no).into()));
                to.end();
            }
            None => to.cut(),
        }
    }

    /// Says what came of a file. An edit that's asked for after this finds it.
    fn has_read(&self, line: u64, dawai: &impl Dawai) {
        // If another song was opened, its connection has been cut.
        let Some((_, to, _)) = self.files.iter().find(|(number, ..)| *number == line) else {
            return;
        };
        let read = match dawai.brought(line) {
            Some(Brought::File(sample)) => {
                let file = &sample.of.file;
                let same = with_file(dawai.stage().song().records(), file);
                messages::read(file, &sample.name, same)
            }
            Some(Brought::Rack(one)) => messages::read_rack(one.number, &one.rack.name),
            None => return to.cut(),
        };
        to.begin(Text::new(read.into()));
    }

    /// Whatever is coming in from a window stops.
    pub fn no_more_files(&mut self) {
        self.files.drain(..).for_each(|(_, to, _)| to.cut());
    }

    /// For a window that can't do it any more. What its hands did is kept, as if they had let go there.
    fn lets_go(&mut self, window: usize, dawai: &mut impl Dawai) {
        self.windows[window].watches.clear();
        self.watch(dawai);
        dawai.lets_go_of_notes(self.windows[window].line);
        // Nobody else could ever give the tempo back while a hand is on it.
        if self.takes_its_hand_off_the_tempo(window) {
            dawai.lets_go_of_the_tempo(&self.you);
        }
        for (group, last) in std::mem::take(&mut self.windows[window].hands) {
            let ask = Ask::person(self.by(dawai)).in_group(&group);
            // If it can't be done, such as when the node is gone, nobody is there to be told.
            let _ = dawai.lets_go(last, ask);
        }
    }

    /// dawai hears which nodes all the windows watch together, if that's different.
    fn watch(&mut self, dawai: &mut impl Dawai) {
        let each = self.windows.iter().flat_map(|window| &window.watches);
        let all: BTreeSet<Id> = each.copied().collect();
        if all != self.watched {
            dawai.watches(&all);
            self.watched = all;
        }
    }

    /// Whether it was this window's hand, which is then off.
    fn takes_its_hand_off_the_tempo(&mut self, window: usize) -> bool {
        let name = &self.windows[window].name;
        self.tempo_hand.take_if(|hand| hand == name).is_some()
    }

    /// The window that says it was here before, if it's one we know.
    fn coming_back(&self, hello: &Map<String, Json>) -> Option<usize> {
        let back = hello
            .get("back")
            .filter(|back| back["run"] == *self.run())?;
        self.windows.iter().position(|w| back["window"] == *w.name)
    }

    /// What needs no song.
    fn any_time(&mut self, heard: Heard) {
        match heard {
            Heard::CameForPlaces { line, to, window } => {
                match self.windows.iter().any(|w| w.name == window) {
                    true => {
                        self.places.push((line, to));
                        (self.owes, self.is_new) = (true, true);
                    }
                    false => to.cut(),
                }
            }
            Heard::Gone { line } => {
                self.places.retain(|(number, _)| *number != line);
                self.files.retain(|(number, ..)| *number != line);
                self.listening &= !self.places.is_empty();
                if let Some(at) = self.windows.iter().position(|w| w.line == line) {
                    // The one that went last is remembered longest.
                    let mut window = self.windows.remove(at);
                    window.to = None;
                    self.windows.push(window);
                }
                let gone = self.windows.iter().filter(|w| w.to.is_none()).count();
                if gone > GONE
                    && let Some(oldest) = self.windows.iter().position(|w| w.to.is_none())
                {
                    self.windows.remove(oldest);
                }
            }
            // Only after a fault, and then nothing more comes into the song.
            Heard::CameWithFile { to, .. } | Heard::CameForRack { to, .. } => to.cut(),
            Heard::Came { .. } | Heard::Asked { .. } | Heard::HasRead { .. } => {}
        }
    }

    /// Says hello. Gives the window, and the last answer it had if it's one we know.
    fn hello(
        &mut self,
        line: u64,
        to: &Line,
        hello: &Map<String, Json>,
        takes: &[&str],
        opened: Opened,
    ) -> (usize, u64) {
        let window = self.coming_back(hello);
        let known = window.and_then(|window| {
            let answered = hello.get("back")?["answered"].as_u64()?;
            Some((window, answered))
        });
        if let Some((window, _)) = known
            && let Some(old) = self.windows[window].to.take()
        {
            // Nothing more is taken from it, so what we say about its last request stays true.
            old.cut();
            self.windows[window].line = 0;
        }
        let known = known.filter(|(window, answered)| self.windows[*window].has_since(*answered));
        let (window, answered) = known.unwrap_or_else(|| {
            self.names += 1;
            self.windows.push(Window {
                name: format!("w{}", self.names),
                line,
                to: None,
                until: 0,
                answers: VecDeque::new(),
                watches: vec![],
                hands: BTreeMap::new(),
                listing: Weak::new(),
                recent: Weak::new(),
                looking: Default::default(),
                exporting: Weak::new(),
                stopping: Weak::new(),
                showing: Weak::new(),
                making: Weak::new(),
                cutting: Weak::new(),
                racks: Weak::new(),
                versions: Weak::new(),
                uses: None,
            });
            (self.windows.len() - 1, 0)
        });
        let run = self.run();
        let it = &mut self.windows[window];
        (it.line, it.to) = (line, Some(to.clone()));
        let until = known.map(|_| it.until);
        let hello = messages::hello(
            (&run, &self.started, opened),
            &it.name,
            self.you.id(),
            takes,
            until,
        );
        to.begin(Text::new(hello.into()));
        (window, answered)
    }

    fn came(&mut self, line: u64, to: Line, hello: &Map<String, Json>, dawai: &impl Dawai) {
        let mut takes = TAKES.to_vec();
        if dawai.agents_can_edit() {
            takes.extend([ADDRESS, NEW_KEY]);
        }
        let (window, answered) = self.hello(line, &to, hello, &takes, dawai.opened());
        to.begin(Text::new(self.nodes.clone()));
        self.say_whole(window, answered + 1, dawai);
    }

    /// Everything as it is now, with the answers from this request on.
    fn say_whole(&mut self, window: usize, first: u64, dawai: &impl Dawai) {
        // Where it is while it plays has gone on since the last time it was said.
        self.now.playback = messages::playback(&dawai.playback());
        let song = dawai.stage().song();
        let made = self
            .whole
            .take()
            .filter(|(number, now, _)| *number == self.number && *now == self.now);
        let shared = match made {
            Some((_, _, shared)) => shared,
            None => Arc::new(messages::whole(
                self.number,
                song,
                &self.now,
                &self.you,
                |change| dawai.stage().tracks_changed_by(change),
            )),
        };
        self.whole = Some((self.number, self.now.clone(), shared.clone()));
        let window = &self.windows[window];
        let missed = || window.answers.iter().filter_map(|a| a.missed(first));
        let text = Text::new(shared).ending(messages::whole_ends(missed()));
        if let Some(to) = &window.to {
            to.whole(text.answering(missed().next().map(|a| a.ask)));
            if let Some(versions) = self.now.of_versions() {
                let _ = to.say(Text::new(versions.into())); // nothing else waits there, so it fits
            }
        }
    }

    /// Looks at what's new, and tells every window. Comes after everything that's done.
    pub fn look(&mut self, dawai: &impl Dawai) {
        self.is_about(dawai);
        if self.is_anyone_there() {
            self.tell(dawai, None);
        }
        self.owes = true;
    }

    /// Whether there's a window now.
    pub fn is_anyone_there(&self) -> bool {
        self.windows.iter().any(|window| window.to.is_some())
    }

    /// `answer`: to a request that has just been carried out, and which window asked.
    fn tell(&mut self, dawai: &impl Dawai, answer: Option<(usize, &Answer)>) {
        let stage = dawai.stage();
        let playback = dawai.playback();
        let has_changed = stage.song().since(self.number).next().is_some();
        let mut waiting = stage.waiting();
        waiting.retain(|one| !stage.is_settled(one.number));
        let settings = stage.settings();
        let mut now = Now {
            people: messages::people(dawai.people()),
            waiting: messages::waiting(&waiting, stage.course().goes_round().is_some()),
            loops: messages::loops(stage.looping().as_ref(), &waiting, |loops| {
                stage.band_of(loops)
            }),
            play_marker: messages::play_marker(stage.play_marker()),
            plays: messages::plays(&stage.tracks()),
            solo: messages::solo(&stage.soloed(), &stage.unheard_by_solo()),
            bars: messages::bars(&stage.next_bars(BARS)),
            moved: messages::moved(&settings),
            taken: messages::taken(&settings, &stage.coming_back()),
            recording: messages::recording(stage.recording().as_ref()),
            tempo_taken: messages::tempo_taken(stage.tempo_taken()),
            turned_on: messages::turned_on(stage.turned_on()),
            given: messages::given(&stage.given()),
            players: messages::players(
                &stage.players(),
                &stage
                    .players()
                    .into_iter()
                    .map(|(id, _)| (id, stage.not_heard(id), stage.settings_of(id)))
                    .collect::<Vec<_>>(),
                &waiting,
                &stage.players_left_out(),
                [stage.song().records(), stage.sound()],
            ),
            keeps: messages::keeps(stage.changeable()),
            exports: exports::told(&dawai.exports(), &self.you),
            measuring: measuring::told(dawai.measurement().as_ref()),
            louder: messages::louder(stage.song().records().final_mix_louder()),
            failed: messages::failed(&dawai.failed()),
            your_name: dawai.your_name().into(),
            song_in: dawai.song_in().into(),
            song_number: dawai.song_number().into(),
            ..self.now.clone()
        };
        // While a song opens, each recording that arrives makes another list of all that are left.
        let not_loaded = messages::not_loaded(&dawai.not_loaded());
        let is_new = not_loaded != self.now.not_loaded;
        let lately = |at: Instant| at.elapsed() < Self::WATCHES;
        let can_wait = |now: &Json| {
            !has_changed
                && self.loading_told.is_some_and(lately)
                && messages::only_loaded_on(&self.now.not_loaded, now)
        };
        self.owes_loading = is_new && self.is_anyone_there() && can_wait(&not_loaded);
        if is_new && !self.owes_loading {
            now.not_loaded = not_loaded;
            self.loading_told = Some(Instant::now());
        }
        if let Some((known, racks)) = dawai.racks(self.racks_known) {
            now.racks = Arc::new(racks::told(&racks));
            self.racks_known = known;
        }
        if let Some((known, all)) = dawai.versions(self.versions_known) {
            now.versions = Arc::new(versions::told(&all));
            self.versions_known = known;
        }
        let beside = dawai.beside();
        if self.beside_known != Some(beside.edition()) {
            now.beside = Arc::new(messages::beside(beside));
            self.beside_known = Some(beside.edition());
        }
        now.saving = messages::saving(&dawai.saving());
        now.troubles = messages::troubles(&dawai.troubles());
        now.busy = messages::busy(dawai.busy().as_ref());
        now.volume = messages::volume(&dawai.volume());
        if has_changed || now.next.is_null() {
            now.next = messages::next(stage.song().next_undo(&self.you));
        }
        // While it plays, where it is changes all the time. That goes over the other connection.
        let same = Playback {
            at: playback.at,
            running: playback.running,
            back: playback.back,
            tempo: playback.tempo,
            ..self.playback.clone()
        } == playback;
        if !same {
            now.playback = messages::playback(&playback);
        }
        self.playback = playback;

        // Everything else that a request caused comes before its answer, which can be inside a change. But for what has to
        // come after the changes: see below.
        let mut all = vec![];
        self.owes_at_once |= has_changed || now.waiting != self.now.waiting;
        let moved = now.moved_since(&self.now);
        let new = now.since(&self.now);
        let soloed = now.solo_since(&self.now);
        let taken = now.taken_since(&self.now);
        let recording = now.recording_since(&self.now);
        let tempo_taken = now.tempo_taken_since(&self.now);
        let turned_on = now.turned_on_since(&self.now);
        let beside = now.beside_since(&self.now);
        let given = now.given_since(&self.now);
        let not_loaded = now.not_loaded_since(&self.now);
        let players = now.players_since(&self.now);
        let keeps = now.keeps_since(&self.now);
        let louder = now.louder_since(&self.now);
        let failed = now.failed_since(&self.now);
        let is_new = now.versions != self.now.versions;
        let versions = now.of_versions().filter(|_| is_new);
        all.extend(new.into_iter().map(|text| (None, Text::new(text.into()))));
        self.now = now;
        if !self.is_anyone_there() {
            // A song that's been worked on for long has thousands of changes, and nobody to tell them to.
            let newest = stage.song().since(self.number).next_back();
            self.number = newest.map_or(self.number, |change| change.number);
        }
        for change in stage.song().since(self.number) {
            let (tracks, together) = (
                stage.tracks_changed_by(change),
                stage.song().group_in_words(change),
            );
            let text = messages::change(self.number, change, &tracks, together);
            all.push((Some(change.number), Text::new(text.into())));
            self.number = change.number;
        }
        // After the changes, so no window shows a value in between that nobody heard.
        all.extend(moved.map(|text| (None, Text::new(text.into()))));
        all.extend(taken.map(|text| (None, Text::new(text.into()))));
        all.extend(recording.map(|text| (None, Text::new(text.into()))));
        all.extend(tempo_taken.map(|text| (None, Text::new(text.into()))));
        all.extend(turned_on.map(|text| (None, Text::new(text.into()))));
        all.extend(beside.map(|text| (None, Text::new(text.into()))));
        all.extend(given.map(|text| (None, Text::new(text.into()))));
        all.extend(not_loaded.map(|text| (None, Text::new(text.into()))));
        all.extend(players.map(|text| (None, Text::new(text.into()))));
        all.extend(keeps.map(|text| (None, Text::new(text.into()))));
        all.extend(louder.map(|text| (None, Text::new(text.into()))));
        all.extend(failed.map(|text| (None, Text::new(text.into()))));
        all.extend(versions.map(|text| (None, Text::new(text.into()))));
        // And so a window still has a track as soloed when it's told that it was removed, and can say so.
        all.extend(soloed.map(|text| (None, Text::new(text.into()))));
        // Last, so the change that it's about is there, and the song's new number and name.
        if let Some((number, once)) = dawai
            .once()
            .filter(|(number, _)| *number != self.once_known)
        {
            self.once_known = number;
            all.push((None, Text::new(once::told(once).into())));
        }
        let mut behind = vec![];
        for (n, window) in self.windows.iter().enumerate() {
            let Some(to) = &window.to else { continue };
            let mut answer = answer.filter(|(asked, _)| *asked == n).map(|(_, a)| a);
            let mut fits = Ok(());
            for (number, text) in &all {
                let text = match number {
                    None => text.clone(),
                    Some(_) => {
                        let inside = answer.take_if(|a| a.number == *number);
                        let end = messages::change_ends(inside);
                        text.clone().ending(end).answering(inside.map(|a| a.ask))
                    }
                };
                fits = fits.and(to.say(text));
            }
            if let Some(answer) = answer {
                let text = Text::new(answer.text().into()).answering(Some(answer.ask));
                fits = fits.and(to.say(text));
            }
            if fits.is_err() {
                behind.push(n);
            }
        }
        for window in behind {
            self.start_again(window, dawai);
        }
    }

    /// A keep can fall out of what can be changed just because the song has played on, and then nothing else is news.
    fn tell_keeps(&mut self, dawai: &impl Dawai) {
        const OFTEN: Duration = Duration::from_secs(1);
        if self.keeps_looked.is_some_and(|at| at.elapsed() < OFTEN) {
            return;
        }
        self.keeps_looked = Some(Instant::now());
        let keeps = messages::keeps(dawai.stage().changeable());
        if keeps != self.now.keeps {
            self.tell(dawai, None);
        }
    }

    /// How often it's looked how far exports and a measurement are, and at most how often windows hear that more has loaded.
    pub const WATCHES: Duration = Duration::from_millis(100);

    /// Whether windows still have to hear that more has loaded. Then call [`tell_loading`](Self::tell_loading) again after
    /// [`WATCHES`](Self::WATCHES).
    pub fn owes_loading(&self) -> bool {
        self.owes_loading
    }

    /// So the last recording that loads is always told, also if nothing else is news after it.
    pub fn tell_loading(&mut self, dawai: &impl Dawai) {
        let lately = |at: Instant| at.elapsed() < Self::WATCHES;
        if self.owes_loading && !self.loading_told.is_some_and(lately) {
            self.tell(dawai, None);
        }
    }

    /// Whether windows have been told of an export or a measurement that hasn't ended. Then call
    /// [`tell_far`](Self::tell_far) again after [`WATCHES`](Self::WATCHES).
    pub fn watch_far(&self) -> bool {
        let now = &self.now;
        self.is_anyone_there()
            && (exports::go_on(&now.exports) || measuring::goes_on(&now.measuring))
    }

    /// Tells how far those are. They go on by themselves, on threads of their own, so nothing else says that there's news.
    pub fn tell_far(&mut self, dawai: &impl Dawai) {
        self.is_about(dawai);
        let lately = |at: Instant| at.elapsed() < Self::WATCHES;
        if !self.is_anyone_there() || self.exports_looked.is_some_and(lately) {
            return;
        }
        self.exports_looked = Some(Instant::now());
        let measured = measuring::told(dawai.measurement().as_ref());
        if exports::told(&dawai.exports(), &self.you) != self.now.exports
            || measured != self.now.measuring
        {
            self.tell(dawai, None);
        }
    }

    /// How often windows are told where the song is while it plays. They move it on by themselves in between.
    pub const EVERY: Duration = Duration::from_millis(33);

    /// Whether anyone wants to know where the song is.
    pub fn want_places(&self) -> bool {
        !self.places.is_empty()
    }

    /// How long after a pause it's still asked how loud the tracks are, once nothing is heard any more. The slowest echo repeats
    /// every 12 seconds.
    const RINGS: Duration = Duration::from_millis(12_500);

    /// How long nothing new can come while it plays before that counts as silence.
    const BETWEEN: Duration = Duration::from_millis(500);

    /// Whether something may still ring after a pause, for anyone who wants to know.
    pub fn may_ring(&self) -> bool {
        let lately = |heard: Instant| heard.elapsed() < Self::RINGS;
        self.want_places() && (self.sounds || self.reads || self.heard.is_some_and(lately))
    }

    /// Whether cables have settings of what's in sight, which can move while the song stands still: with a macro, or an LFO that's
    /// free. Then [`Windows::tell_place`] looks as often as while it plays, and only says something if one has.
    pub fn may_swing(&self) -> bool {
        self.want_places() && !self.swings.is_empty()
    }

    /// Whether [`Windows::tell_place`] may have something to tell although nothing plays.
    pub fn owes_places(&self) -> bool {
        self.want_places() && self.owes
    }

    /// Whether they have to be told now, and not when it's time again.
    pub fn owes_places_at_once(&self) -> bool {
        self.want_places() && self.owes_at_once
    }

    /// Where it's heard now, how loud each track is, and where the settings are that something moves. When it begins or stops,
    /// [`Windows::look`] says exactly where. After a pause it only says anything if something is heard, once each time it falls
    /// silent, if a cable moves a setting of what's in sight, and if such a setting is elsewhere than they know, such as after a jump, or something else has it. And if Master has
    /// clipped since, or a window has come that doesn't know it did.
    pub fn tell_place(&mut self, dawai: &mut impl Dawai) {
        self.is_about(dawai);
        self.tell_keeps(dawai);
        let mut levels = messages::levels(&dawai.levels());
        let listened = std::mem::replace(&mut self.listening, true);
        if !listened {
            levels.clear(); // it's how loud it has been since nobody listened any more, which can be long ago
        }
        // After the levels, which count it. What nobody listened to counts too.
        let clipped = dawai.clipped();
        let has_clipped = clipped != self.clipped;
        // Asked each time, also if nothing is told below, or dawai misses some of the sound.
        let loud = dawai.loud();
        let sounds = !levels.is_empty();
        let now = dawai.playback();
        // While the song stands still only a moved tempo changes there, and nothing else says so.
        let has_new_tempo = self
            .told
            .as_ref()
            .is_some_and(|told| told.tempo != now.tempo);
        // Nothing has been played since, which isn't silence yet: a device can take a lot at a time. But it can have stopped.
        let is_between = self.heard.is_some_and(|at| at.elapsed() < Self::BETWEEN);
        if now.is_playing
            && !(sounds || has_clipped)
            && is_between
            && !self.owes_at_once
            && self.told.as_ref() == Some(&now)
        {
            return;
        }
        // Only taken now: what isn't told above is still there the next time.
        let read = dawai.readings();
        let mut readings = messages::readings(&read.shown);
        let mut swings = messages::swings(&read.swings);
        if !listened || !(now.is_playing || sounds) {
            readings.clear(); // no more messages may come, so this one says that everything is at rest
        }
        if !listened && now.is_playing {
            swings.clear(); // from long ago too
        }
        // As with the levels above: nothing has been played since, so what they were told still holds.
        let holds =
            now.is_playing && !sounds && is_between && readings.is_empty() && swings.is_empty();
        let comes_to_rest = !holds && self.reads && readings.is_empty();
        self.reads = holds && self.reads || !readings.is_empty();
        let has_swung = !holds && self.swings != swings;
        let readings = (!holds).then_some([&readings, &swings]);
        self.told = Some(now.clone());
        if sounds {
            self.heard = Some(Instant::now());
        }
        let before = std::mem::replace(&mut self.sounds, sounds);
        (self.owes, self.owes_at_once) = (false, false);
        // With 200 tracks this takes some 0.4 ms, so it can go along each time.
        let moving = SettingsNow::new(&dawai.moving(), &dawai.waits(), dawai.people());
        let has_news = !(moving.moving.is_empty() && moving.waits.is_empty()) || clipped > 0;
        let is_new = std::mem::take(&mut self.is_new) && has_news;
        let has_moved = moving != self.moving;
        let is_news = sounds
            || before
            || comes_to_rest
            || has_swung
            || is_new
            || has_moved
            || has_clipped
            || has_new_tempo;
        if !(now.is_playing || is_news) {
            return;
        }
        let text =
            Text::new(messages::place_now(&now, &levels, readings, clipped, loud, &moving).into());
        (self.moving, self.clipped) = (moving, clipped);
        if !holds {
            self.swings = swings;
        }
        for (_, to) in &self.places {
            to.newest(text.clone());
        }
    }

    /// It's too far behind to be told each thing, so it gets the whole song instead.
    fn start_again(&mut self, window: usize, dawai: &impl Dawai) {
        let it = &self.windows[window];
        let Some(to) = &it.to else { return };
        let missed = to.forget().unwrap_or(it.until + 1);
        if it.has_since(missed.saturating_sub(1)) {
            self.say_whole(window, missed, dawai);
        } else {
            to.cut(); // it comes back, and is then told that some answers are lost
        }
    }

    fn asked(&mut self, window: usize, mut ask: Map<String, Json>, dawai: &mut impl Dawai) {
        // Three things have no number, because nothing comes of them that a window would want to know.
        match ask.get("is").and_then(Json::as_str) {
            Some("chosen") => {
                self.chose = Some(self.windows[window].line);
                let what = Chosen::read(&ask, dawai.stage().song().records());
                return dawai.chooses(what);
            }
            Some("here") => return dawai.a_person_is_here(),
            Some("watches") => {
                let all = ask.get("nodes").and_then(Json::as_array);
                let ids = all.into_iter().flatten().filter_map(Json::as_str);
                let nodes = ids.filter_map(|id| id.parse::<Id>().ok());
                let nodes = nodes.filter(|id| id.kind() == Kind::Node);
                self.windows[window].watches = nodes.take(MOST_WATCHED).collect();
                // So while nothing plays, one message says that what has come into sight is at rest.
                self.reads |= !self.windows[window].watches.is_empty();
                return self.watch(dawai);
            }
            _ => {}
        }
        let Some(number) = ask.get("ask").and_then(Json::as_u64) else {
            // It can't be answered, and no window of ours does this.
            return self.windows[window].to.iter().for_each(Line::cut);
        };
        if ask.get("is").and_then(Json::as_str) == Some("save") {
            // What was asked before is done by now, and what's asked later isn't waited for.
            let newest = dawai.stage().song().since(0).next_back();
            let change = newest.map_or(0, |change| change.number);
            let since = Instant::now();
            self.keep(window, number, Said::Waits { change, since });
            return self.tell(dawai, None);
        }
        if let Some(wants) = read_first(&ask) {
            let went = wants.and_then(|(note, sound, is_rack)| {
                let note = (self.windows[window].line, note);
                let went = match is_rack {
                    true => dawai.try_rack(note, sound),
                    false => dawai.try_in_folder(note, sound),
                };
                went.map(|()| note)
            });
            return match went {
                Ok(note) => {
                    self.keep(window, number, Said::Reads { note });
                    self.tell(dawai, None);
                }
                Err(why) => {
                    let answer = Answer::cannot(number, &why);
                    self.keep(window, number, Said::Now(answer.clone()));
                    self.tell(dawai, Some((window, &answer)));
                }
            };
        }
        // Whatever changes the song comes after what this window asked before.
        let changes = ["edit", "undo", "cancel", "keep"];
        let is = ask.get("is").and_then(Json::as_str).unwrap_or_default();
        let is = is.to_string();
        let is = is.as_str();
        if changes.contains(&is)
            && let Some(uses) = self.windows[window].uses.take()
        {
            self.does_use(window, uses, HowItFits::Reckoned, dawai);
        }
        if let Some(track) = track_it_uses(&ask)
            && let Some(to_fit) = self.to_fit(window, &ask, dawai)
            && let Some(measuring) = dawai.fits(to_fit, Instant::now() + MEASURES)
        {
            let was = makes_its_sound(dawai.stage().song().records(), track);
            self.windows[window].uses = Some(Uses {
                number,
                ask,
                track,
                measuring,
                was,
                is_second: false,
            });
            self.keep(window, number, Said::Uses);
            return self.tell(dawai, None);
        }
        match is {
            // No music begins after that because of something asked before. A track's stop leaves their Play.
            "pause" => self.starts_nothing(|_| true, dawai),
            "stop" => self.starts_nothing(|one| one.ask["is"] == "launch", dawai),
            // What waited was asked first, and the device can be open by now.
            _ => {
                self.starts_what_waited(dawai);
            }
        }
        if is == "jump" {
            // Play would go to the marker, and they went elsewhere since.
            for one in self.starts.iter_mut().filter(|one| one.ask["is"] == "play") {
                one.ask.insert("going_on".into(), true.into());
            }
        }
        if matches!(is, "play" | "launch") && dawai.still_opens() {
            ask.remove("ask");
            self.starts_nothing(|one| one.ask == ask, dawai);
            self.starts.push(Starts {
                window: self.windows[window].name.clone(),
                number,
                ask,
                since: Instant::now(),
            });
            self.keep(window, number, Said::Starts);
            return self.tell(dawai, None);
        }
        let answer = match OfSongs::read(&ask) {
            Some(Ok(wants)) => match self.wants_of_songs(window, number, wants) {
                Ok(()) => return self.tell(dawai, None),
                Err(why) => Answer::cannot(number, why),
            },
            Some(Err(why)) => Answer::cannot(number, why),
            None => self.carry_out(window, number, ask, HowItFits::Reckoned, dawai),
        };
        self.keep(window, number, Said::Now(answer.clone()));
        self.tell(dawai, Some((window, &answer)));
    }

    fn keep(&mut self, window: usize, ask: u64, answer: Said) {
        let window = &mut self.windows[window];
        window.until = ask;
        let is_long = matches!(&answer, Said::Songs { wants, .. } if wants.can_be_long());
        if is_long {
            // Only the last of these is kept apart.
            window.answers.iter_mut().for_each(|a| a.is_long = false);
        }
        window.answers.push_back(Given {
            ask,
            answer,
            is_long,
        });
        // One that still waits stays, and so do those after it: it's not for long. One that can be long holds up none of the others, and
        // stays itself, so that a window that was away in the meantime hears of it too.
        while window.in_order().count() > ANSWERS {
            let first = window.answers.iter().position(|a| !a.is_long);
            match first.filter(|first| !window.answers[*first].waits()) {
                Some(first) => drop(window.answers.remove(first)),
                None => break,
            }
        }
    }

    /// Notes that it waits. An error says why it's not even begun.
    fn wants_of_songs(
        &mut self,
        window: usize,
        ask: u64,
        wants: OfSongs,
    ) -> Result<(), &'static str> {
        let (is_busy, why) = match wants {
            // It waits for no disk, so it isn't held up by one that hangs.
            OfSongs::Recent => (
                &mut self.windows[window].recent,
                "dawai is still looking for your songs.",
            ),
            OfSongs::FreeName { .. } => (
                free_one(&mut self.windows[window].looking),
                "dawai is still looking in other folders. Try again in a moment.",
            ),
            OfSongs::SaveAs { .. } => (
                &mut self.saving_as,
                "dawai is still saving this song under another name.",
            ),
            OfSongs::StopSaveAs => (
                &mut self.windows[window].stopping,
                "That's being stopped already.",
            ),
            OfSongs::List => (
                &mut self.windows[window].listing,
                "dawai is still looking for your songs.",
            ),
            OfSongs::Export(_) => (
                &mut self.windows[window].exporting,
                "dawai is still busy with the last export you asked for. Try again in a moment.",
            ),
            OfSongs::ShowExport(_) => (
                &mut self.windows[window].showing,
                "dawai is still waiting for Finder. Try again in a moment.",
            ),
            OfSongs::MakeSample { .. } => (
                &mut self.windows[window].making,
                "dawai is still making the last sample you asked for. Try again in a moment.",
            ),
            OfSongs::Cut { .. } => (
                &mut self.windows[window].cutting,
                "dawai is still cutting what you last asked for. Try again in a moment.",
            ),
            OfSongs::Racks(_) => (
                &mut self.windows[window].racks,
                "dawai is still busy with the last rack. Try again in a moment.",
            ),
            OfSongs::Versions(_) => (
                &mut self.windows[window].versions,
                "dawai is still busy with the last version. Try again in a moment.",
            ),
            OfSongs::NewKey => (
                &mut self.making_a_key,
                "A new key is being made already. Try again in a moment.",
            ),
            OfSongs::YourName(_) => (
                &mut self.naming,
                "Your name is being changed already. Try again in a moment.",
            ),
            OfSongs::Open(_) | OfSongs::OpenNumber { .. } | OfSongs::New { .. } => (
                &mut self.opening,
                "Another song is being opened already. Try again in a moment.",
            ),
        };
        if is_busy.strong_count() > 0 {
            return Err(why);
        }
        let (busy, wanted) = (Arc::new(()), Arc::new(()));
        *is_busy = Arc::downgrade(&busy);
        let line = self.windows[window].line;
        self.wants.push(SongsAsked {
            line,
            ask,
            wants: wants.clone(),
            wanted: Arc::downgrade(&wanted),
            _busy: busy,
        });
        let since = Instant::now();
        let waits = Said::Songs {
            line,
            wants,
            since,
            _wanted: wanted,
        };
        self.keep(window, ask, waits);
        Ok(())
    }

    /// What windows have asked for about other songs since this was last called. It's about the song that's open now. Each has to
    /// be done on another thread, because it waits for the disk, and what came of it goes to [`answers`](Self::answers).
    pub fn wants_songs(&mut self) -> Vec<SongsAsked> {
        std::mem::take(&mut self.wants)
    }

    /// How far a "Save as" is, for the window that asked. Nothing if that's answered by now.
    pub fn save_as_is_at(&mut self, far: SaveAsIsAt, dawai: &impl Dawai) {
        self.is_about(dawai);
        let Some(window) = self.who_asked(far.line, far.ask) else {
            return;
        };
        let Some(to) = &self.windows[window].to else {
            return;
        };
        if to
            .say(Text::new(messages::saving_as(far.done).into()))
            .is_err()
        {
            self.start_again(window, dawai);
        }
    }

    /// The window that waits for this request about songs, which it made over that connection.
    fn who_asked(&self, line: u64, ask: u64) -> Option<usize> {
        let is_it = |given: &Given| {
            given.ask == ask && matches!(given.answer, Said::Songs { line: by, .. } if by == line)
        };
        let mut windows = self.windows.iter();
        windows.position(|window| window.answers.iter().any(is_it))
    }

    /// What came of one of those. If its window has been told already that it took too long, or another song is open, this is
    /// nothing any more.
    pub fn answers(&mut self, came: &SongsAnswer, dawai: &impl Dawai) {
        self.is_about(dawai);
        if let Some(window) = self.who_asked(came.line, came.ask) {
            self.answers_late(window, came.ask, Answer::songs(came.ask, &came.went), dawai);
        }
    }

    /// The answer to something that waited.
    fn answers_late(&mut self, window: usize, ask: u64, answer: Answer, dawai: &impl Dawai) {
        let it = &mut self.windows[window];
        let is_last = it.until == ask;
        let given = it.answers.iter_mut().find(|a| a.ask == ask && a.waits());
        if let Some(given) = given {
            given.answer = match is_last {
                true => Said::Now(answer.clone()),
                false => Said::Late(answer.clone()),
            };
            self.tell(dawai, Some((window, &answer)));
        }
    }

    /// Whether anyone waits to hear what the disk did, or for anything else that comes later.
    pub fn wait_for_the_disk(&self) -> bool {
        let mut answers = self.windows.iter().flat_map(Window::in_order);
        answers.any(Given::waits)
    }

    /// Answers those who asked for everything to be saved, once the disk has it, or it's known that it won't have it soon. And
    /// those who asked about other songs, once that has taken too long. And those who wait for a sound from a folder.
    /// Everything new has to be handed to the disk before this. It never waits, so call it again while
    /// [`wait_for_the_disk`](Self::wait_for_the_disk) says so. The waveforms that have come are told here too.
    pub fn tell_who_waits(&mut self, dawai: &mut impl Dawai) {
        self.is_about(dawai);
        if self.wait_for_the_disk() {
            self.answer_who_waits(dawai);
        }
        // After those, so a press is always answered before its waveform comes.
        for (by, waveform) in dawai.waveforms() {
            self.tell_waveform(by, &waveform, dawai);
        }
    }

    /// Only the window that pressed. If it has another connection by now, it goes without.
    fn tell_waveform(&mut self, (line, note): (u64, u64), its: &Waveform, dawai: &impl Dawai) {
        let Some(window) = self.windows.iter().position(|w| w.line == line) else {
            return;
        };
        let Some(to) = &self.windows[window].to else {
            return;
        };
        let text = Text::new(messages::waveform(note, its).into());
        if to.say(text).is_err() {
            self.start_again(window, dawai);
        }
    }

    fn answer_who_waits(&mut self, dawai: &mut impl Dawai) {
        for (note, went) in dawai.tried_in_folder() {
            self.was_read(note, went, dawai);
        }
        let (saving, saved) = (dawai.saving(), dawai.saved());
        let mut answers = vec![];
        for (n, window) in self.windows.iter().enumerate() {
            for given in window.in_order() {
                let ask = given.ask;
                let (change, since) = match &given.answer {
                    Said::Waits { change, since } => (*change, *since),
                    Said::Songs { wants, since, .. } => {
                        if since.elapsed() > self.waits {
                            let open = dawai.stage().song().records().name(Id::SONG);
                            let wrong = wants.too_slow(open.unwrap_or_default());
                            let went = SongsWent::Refused { wrong, field: None };
                            answers.push((n, ask, Answer::songs(ask, &went)));
                        }
                        continue;
                    }
                    _ => continue,
                };
                let answer = match &saving {
                    Saving::Never => Answer::cannot(ask, UNKEPT),
                    Saving::Failing(why) => Answer::cannot(ask, why),
                    Saving::Yes if saved >= change => Answer::done(ask, None, &MadeUp::new()),
                    Saving::Yes if since.elapsed() > DISK => Answer::cannot(ask, SLOW),
                    Saving::Yes => continue,
                };
                answers.push((n, ask, answer));
            }
        }
        for (window, ask, answer) in answers {
            self.answers_late(window, ask, answer, dawai);
        }
    }

    /// What came of a sound from a folder that somebody tried.
    fn was_read(
        &mut self,
        by: (u64, u64),
        went: Result<Option<Silent>, NotHeard>,
        dawai: &impl Dawai,
    ) {
        let waits = |given: &Given| matches!(given.answer, Said::Reads { note } if note == by);
        let found = self.windows.iter().enumerate().find_map(|(n, window)| {
            let given = window.answers.iter().find(|given| waits(given))?;
            Some((n, given.ask))
        });
        let Some((window, ask)) = found else {
            return;
        };
        let answer = match went {
            Ok(silent) => {
                self.heard = Some(Instant::now()); // as for any note
                Answer::tried(ask, silent)
            }
            Err(why) => Answer::not_heard(ask, &why),
        };
        self.answers_late(window, ask, answer, dawai);
    }

    /// What there is to measure before this edit is done. Nothing if it puts no sound in another's place, or can't be done: then it's
    /// refused as any other.
    fn to_fit(
        &self,
        window: usize,
        ask: &Map<String, Json>,
        dawai: &mut impl Dawai,
    ) -> Option<ToFit> {
        let mut steps = Some(ask.get("steps")?.as_array()?.clone());
        let who = self.by(dawai).who;
        let group = ask.get("group").and_then(Json::as_str);
        let group = group.map(|group| format!("{} {group}", self.windows[window].name));
        let is_again = ask.get("again") == Some(&Json::Bool(true));
        let ready = dawai.stage().ready_sounds().clone();
        let mut edit = None;
        dawai.draft(&mut |song| {
            if let Some(steps) = steps.take() {
                let first = group.as_ref().and_then(|name| song.group(&who, name));
                let again = group.as_deref().filter(|_| is_again);
                let into = edits::InGroup {
                    first,
                    again: again.map(|group| (&who, group)),
                };
                let asks = HowItFits::Asks(None);
                edit = edits::put_together(song, steps, into, None, asks, &ready).ok();
            }
        });
        edit?.to_fit
    }

    /// Does the edits that waited until two sounds were measured, if they are by now or it has taken too long. Gives whether there was
    /// one. It never waits, so call it again while [`wait_for_the_disk`](Self::wait_for_the_disk) says so.
    pub fn does_what_was_measured(&mut self, dawai: &mut impl Dawai) -> bool {
        self.is_about(dawai);
        let mut did = false;
        for window in 0..self.windows.len() {
            let uses = self.windows[window].uses.as_ref();
            let Some(fits) = uses.and_then(|uses| uses.measuring.waits(Duration::ZERO)) else {
                continue;
            };
            let Some(mut uses) = self.windows[window].uses.take() else {
                continue;
            };
            let now = makes_its_sound(dawai.stage().song().records(), uses.track);
            if uses.was != now
                && !uses.is_second
                && let Some(to_fit) = self.to_fit(window, &uses.ask, dawai)
                && let Some(again) = dawai.fits(to_fit, uses.measuring.until())
            {
                (uses.measuring, uses.was, uses.is_second) = (again, now, true);
                self.windows[window].uses = Some(uses);
                continue;
            }
            let fits = HowItFits::Measured(uses.track, fits);
            self.does_use(window, uses, fits, dawai);
            did = true;
        }
        did
    }

    /// Does every Play and launch that waited for the sound device, if that's open by now, can't be opened, or has taken too long:
    /// then they're refused. Gives whether there was one. It never waits, so call it again while
    /// [`wait_for_the_disk`](Self::wait_for_the_disk) says so.
    pub fn starts_what_waited(&mut self, dawai: &mut impl Dawai) -> bool {
        self.is_about(dawai);
        let Some(first) = self.starts.first() else {
            return false;
        };
        if dawai.still_opens() && first.since.elapsed() < self.opens {
            return false;
        }
        for one in std::mem::take(&mut self.starts) {
            if let Some(window) = self.windows.iter().position(|w| w.name == one.window) {
                let fits = HowItFits::Reckoned;
                let answer = self.carry_out(window, one.number, one.ask, fits, dawai);
                self.answers_late(window, one.number, answer, dawai);
            }
        }
        true
    }

    /// These don't wait any more and start nothing, because the person asked for something else since. So there's nothing to say
    /// about them.
    fn starts_nothing(&mut self, which: impl Fn(&Starts) -> bool, dawai: &impl Dawai) {
        let all = std::mem::take(&mut self.starts);
        let (gone, stay) = all.into_iter().partition::<Vec<_>, _>(which);
        self.starts = stay;
        for one in gone {
            if let Some(window) = self.windows.iter().position(|w| w.name == one.window) {
                let answer = Answer::done(one.number, None, &MadeUp::new());
                self.answers_late(window, one.number, answer, dawai);
            }
        }
    }

    fn does_use(&mut self, window: usize, uses: Uses, fits: HowItFits, dawai: &mut impl Dawai) {
        let answer = self.carry_out(window, uses.number, uses.ask, fits, dawai);
        self.answers_late(window, uses.number, answer, dawai);
    }

    fn carry_out(
        &mut self,
        window: usize,
        number: u64,
        mut ask: Map<String, Json>,
        fits: HowItFits,
        dawai: &mut impl Dawai,
    ) -> Answer {
        let nothing_new = MadeUp::new();
        let plain = |went: Result<(), String>| match went {
            Ok(()) => Answer::done(number, None, &nothing_new),
            Err(why) => Answer::cannot(number, &why),
        };
        let which = ask.get("number").and_then(Json::as_u64);
        let by = self.by(dawai);
        let what = ask.get("is").and_then(Json::as_str).unwrap_or_default();
        match (what, which) {
            ("edit", _) => {
                let Some(Json::Array(steps)) = ask.remove("steps") else {
                    return Answer::cannot(number, "an edit needs its steps");
                };
                // Two windows can call theirs the same.
                let group = ask.get("group").and_then(Json::as_str);
                let group = group.map(|group| format!("{} {group}", self.windows[window].name));
                let again = match (ask.get("again"), &group) {
                    (None | Some(Json::Bool(false)), _) => None,
                    (Some(Json::Bool(true)), Some(group)) => Some((&by.who, &**group)),
                    _ => return Answer::cannot(number, "only a group can be started again"),
                };
                let starts_again = again.is_some();
                // Only looked up for an edit that wants it: it takes all the song's names.
                let wants = |step: &Json| step["do"] == "add_sample" || step.get("saved").is_some();
                let wants_file = steps.iter().any(wants);
                let name = &self.windows[window].name;
                let mut files = self.files.iter().filter(|_| wants_file);
                let file = files.find(|(_, _, its)| its == name);
                let file = file.map(|(line, ..)| *line);
                let mut brought = file.and_then(|line| dawai.brought(line));
                let (mut steps, mut edit) = (Some((steps, fits)), None);
                let ready = dawai.stage().ready_sounds().clone();
                dawai.draft(&mut |song| {
                    if let Some((steps, fits)) = steps.take() {
                        let first = group.as_ref().and_then(|name| song.group(&by.who, name));
                        let into = edits::InGroup { first, again };
                        edit = Some(edits::put_together(
                            song,
                            steps,
                            into,
                            brought.take(),
                            fits,
                            &ready,
                        ));
                    }
                });
                let mut edit = match edit.expect("a draft is made at once") {
                    Ok(edit) => edit,
                    Err(Not::Wrong(wrong)) => return Answer::wrong(number, &wrong),
                    Err(Not::Refused { refusal, step, new }) => {
                        let refused = Refused::Song(refusal);
                        return Answer::refused(number, &refused, &new, &self.you, dawai.people())
                            .at_step(step);
                    }
                    Err(Not::Here { not, step, new }) => {
                        return Answer::not_here(number, &not, &new).at_step(Some(step));
                    }
                };
                let mut asks = Ask::person(by);
                if let Some(group) = &group {
                    asks = asks.in_group(group);
                }
                if let Some(told) = &edit.told {
                    asks = asks.cutting(&told.outcome.cut);
                }
                if starts_again {
                    asks = asks.again();
                }
                if let Some(told) = &edit.told {
                    asks.moved_bars = told.outcome.moved_bars.clone();
                }
                asks.deed = edit.told.as_mut().and_then(|told| told.outcome.deed.take());
                let went = match file.filter(|_| edit.uses_file) {
                    Some(file) => dawai.edit_with(edit.steps.clone(), asks, file),
                    None => dawai.edit(edit.steps.clone(), asks),
                };
                match went {
                    Ok(Some(asked)) => {
                        let told = edit.told.unwrap_or_default();
                        Answer::done(number, Some(asked.number), &edit.new).that_did(&told)
                    }
                    // A name can be for something that was there already, such as the tempo in that place.
                    Ok(None) => {
                        let records = dawai.stage().song().records();
                        edit.new.retain(|_, id| records.get(*id).is_some());
                        Answer::done(number, None, &edit.new)
                    }
                    Err(refused) => {
                        let step = match &refused {
                            Refused::Song(refusal) => edit.step_behind(refusal),
                            _ => None,
                        };
                        Answer::refused(number, &refused, &edit.new, &self.you, dawai.people())
                            .at_step(step)
                    }
                }
            }
            ("turn" | "let_go", _) => self.turned(window, number, what, &ask, by, dawai),
            ("turn_tempo", _) => match ask.get("now").and_then(Json::as_f64) {
                Some(now) => {
                    self.tempo_hand = Some(self.windows[window].name.clone());
                    dawai.turns_the_tempo(now, &by.who);
                    Answer::done(number, None, &nothing_new)
                }
                None => Answer::cannot(number, "a hand can only move the tempo to a number"),
            },
            // Another window of the same person may have taken it since. Then it stays in that hand.
            ("let_go_tempo", _) => {
                if self.takes_its_hand_off_the_tempo(window) {
                    dawai.lets_go_of_the_tempo(&by.who);
                }
                Answer::done(number, None, &nothing_new)
            }
            ("give_tempo_back", _) => {
                let had = dawai.gives_the_tempo_back(&by.who);
                match dawai.stage().tempo_taken() {
                    Some(taken) if !had => {
                        let who = dawai.people().iter().find(|one| one.id == taken.who.id());
                        let who = who.map_or("Someone else", |one| &one.name);
                        Answer::cannot(number, &format!("{who} has a hand on the tempo"))
                    }
                    _ => {
                        self.tempo_hand = None;
                        Answer::done(number, None, &nothing_new)
                    }
                }
            }
            ("try_note" | "try_sound", _) => {
                let id = |name: &str| {
                    let id = ask.get(name).and_then(Json::as_str);
                    id.and_then(|id| id.parse::<Id>().ok())
                };
                let is_sound = what == "try_sound";
                let has_pitch = !is_sound || ask.contains_key("pitch");
                let (note, pitch, velocity) = match a_press(&ask, has_pitch) {
                    Ok(press) => press,
                    Err(wrong) => return Answer::cannot(number, &wrong),
                };
                let note = (self.windows[window].line, note);
                let sound = ask.get("sound").and_then(Json::as_str);
                let tried = match (is_sound, id("track"), pitch) {
                    (false, Some(track), Some(pitch)) => dawai.try_note(
                        note,
                        TryNote {
                            track,
                            pitch,
                            velocity,
                        },
                    ),
                    (true, ..) => {
                        let of = match (sound, id("sample")) {
                            (Some(sound), None) => Of::Sound(sound),
                            (None, Some(sample)) => Of::Recording(sample),
                            _ => {
                                return Answer::cannot(number, ONE_OF_THEM);
                            }
                        };
                        dawai.try_sound(
                            note,
                            TrySound {
                                of,
                                pitch,
                                velocity,
                            },
                        )
                    }
                    _ => return Answer::cannot(number, "a note needs its track"),
                };
                match tried {
                    Ok(silent) => {
                        // So that levels are looked at from now on, also while the song is stopped.
                        self.heard = Some(Instant::now());
                        Answer::tried(number, silent)
                    }
                    Err(why) => Answer::cannot(number, &why),
                }
            }
            ("let_go_note", _) => match ask.get("note").and_then(Json::as_u64) {
                Some(note) => {
                    dawai.let_go_note((self.windows[window].line, note));
                    Answer::done(number, None, &nothing_new)
                }
                None => Answer::cannot(number, "it doesn't say which note"),
            },
            ("undo", Some(which)) => match dawai.undo(which, Ask::person(by)) {
                Ok(asked) => Answer::done(number, Some(asked.number), &nothing_new),
                Err(refused) => {
                    let before = dawai.stage().song().undo_before(&self.you, which);
                    Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                        .before(before)
                }
            },
            ("cancel", Some(which)) => match dawai.cancel(which, by) {
                Ok(cancelled) => Answer::done(number, cancelled.undo, &nothing_new),
                Err(refused) => {
                    Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                }
            },
            ("record", _) => {
                let on = match ask.get("set").and_then(Json::as_str) {
                    Some("on") => true,
                    Some("off") => false,
                    _ => {
                        return Answer::cannot(
                            number,
                            "it doesn't say whether to turn it on or off",
                        );
                    }
                };
                match dawai.records(on, by) {
                    Ok(_) if on => Answer::done(number, None, &nothing_new),
                    Ok(over) => Answer::recorded(number, &over),
                    Err(refused) => {
                        Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                    }
                }
            }
            ("stop_agents", _) => match dawai.stop_agents(by) {
                Ok(stopped) => Answer::stopped(number, &stopped),
                Err(refused) => {
                    Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                }
            },
            ("undo" | "cancel", None) => {
                Answer::cannot(number, "it doesn't say the number of a change")
            }
            ("cancel_export", _) => match ask.get("export").and_then(Json::as_u64) {
                Some(export) if dawai.cancel_export(export, &by.who) => {
                    Answer::done(number, None, &nothing_new)
                }
                Some(_) => Answer::no_such_export(number),
                None => Answer::cannot(number, "it doesn't say which export"),
            },
            ("measure", _) => match ToMeasure::read(ask.get("what")) {
                Some(what) => match dawai.measure(what) {
                    Ok(measuring) => Answer::measures(number, measuring),
                    Err(why) => Answer::cannot(number, &why),
                },
                None => Answer::cannot(number, "it doesn't say what to measure"),
            },
            ("set_push", _) => match ask.get("measuring").and_then(Json::as_u64) {
                Some(which) => match dawai.sets_push(which, Ask::person(by)) {
                    Ok(asked) => Answer::done(number, asked.map(|a| a.number), &nothing_new),
                    Err(refused) => {
                        Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                    }
                },
                None => Answer::cannot(number, "it doesn't say which measurement"),
            },
            ("cancel_measure", _) => match ask.get("measuring").and_then(Json::as_u64) {
                Some(which) if dawai.cancel_measure(which) => {
                    Answer::done(number, None, &nothing_new)
                }
                Some(_) => Answer::no_such_measurement(number),
                None => Answer::cannot(number, "it doesn't say which measurement"),
            },
            ("play", _) => {
                let goes_on = ask.get("going_on") == Some(&Json::Bool(true));
                plain(dawai.play(goes_on, by))
            }
            ("play_marker", _) => match ask.get("at").and_then(Json::as_f64) {
                Some(at) => plain(dawai.moves_the_play_marker(Ticks::from_quarters(at))),
                None => Answer::cannot(number, "it doesn't say where to"),
            },
            ("pause", _) => plain(dawai.pause(by)),
            // The only way there is to Volume: a person's hand on it, in a window.
            ("volume", _) => match wanted_volume(ask.get("to")) {
                Ok(to) => {
                    dawai.turns_the_volume(to);
                    Answer::done(number, None, &nothing_new)
                }
                Err(why) => Answer::cannot(number, why),
            },
            ("jump", _) => match ask.get("at").and_then(Json::as_f64) {
                Some(at) => plain(dawai.jump(Ticks::from_quarters(at), by)),
                None => Answer::cannot(number, "it doesn't say where to"),
            },
            ("loop", _) => {
                let time = |name| {
                    ask.get(name)
                        .and_then(Json::as_f64)
                        .map(Ticks::from_quarters)
                };
                let loops = match ask.get("set").and_then(Json::as_str) {
                    Some("on") => Some(Loops::On),
                    Some("off") => Some(Loops::Off),
                    Some("remove") => Some(Loops::Remove),
                    Some(_) => None,
                    None => {
                        (time("from").zip(time("to"))).map(|(from, to)| Loops::These { from, to })
                    }
                };
                let Some(loops) = loops else {
                    return Answer::cannot(number, "it doesn't say what to loop");
                };
                let title = dawai.stage().title_of(loops);
                match dawai.cue(&title, vec![Act::Loop(loops)], Ask::person(by)) {
                    Ok(_) => Answer::done(number, None, &nothing_new),
                    Err(refused) => {
                        Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                    }
                }
            }
            (
                "launch" | "start" | "stop" | "back" | "solo" | "unsolo" | "give_back" | "ramp"
                | "stop_ramp" | "restart",
                _,
            ) => {
                let (records, sound) = (dawai.stage().song().records(), dawai.stage().sound());
                // With the next Play everything that failed begins anew, so there's nothing to do. An agent's `cue` goes by that too.
                // And the window can be a moment behind, with one that's gone.
                if what == "restart" {
                    let node = ask.get("node").and_then(Json::as_str);
                    let node = node.and_then(|id| id.parse::<Id>().ok());
                    let is_there = |id: Id| records.get(id).or_else(|| sound.get(id)).is_some();
                    if node.is_some_and(|id| !is_there(id) || !dawai.playback().is_playing) {
                        return Answer::done(number, None, &nothing_new);
                    }
                }
                let asked = match performs::read(what, |name| ask.get(name), records, sound) {
                    Ok(asked) => asked,
                    Err(why) => return Answer::cannot(number, &why),
                };
                match dawai.performs(&asked.title, asked.acts, asked.when, by) {
                    Ok(_) => Answer::done(number, None, &nothing_new),
                    Err(refused) => {
                        Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
                    }
                }
            }
            ("would_keep" | "keep", _) => {
                let does = what == "keep";
                keeps::carry_out(number, does, &ask, by, &self.you, dawai)
            }
            ("keep_notes", _) => {
                let player = ask.get("player").and_then(Json::as_str);
                let player = player.and_then(|id| id.parse::<Id>().ok());
                let player = player.filter(|id| id.kind() == Kind::Player);
                keeps::keep_notes(number, player, by, &self.you, dawai)
            }
            ("find", _) => find(number, &ask, dawai.stage(), &self.you),
            ("older", _) => match Older::read(&ask) {
                Ok(asked) => {
                    let stage = dawai.stage();
                    let page = asked.page(stage.song(), &self.now.beside, &self.you, |change| {
                        stage.tracks_changed_by(change)
                    });
                    Answer::older(number, page)
                }
                Err(why) => Answer::cannot(number, why),
            },
            (ADDRESS, _) => match dawai.address() {
                Ok(address) => Answer::address(number, address),
                Err(why) => Answer::cannot(number, why),
            },
            (what, _) => {
                let why = format!("this dawai doesn't know how to do \"{what}\"");
                Answer::cannot(number, &why)
            }
        }
    }

    /// A hand on some settings has moved them, or lets go.
    fn turned(
        &mut self,
        window: usize,
        number: u64,
        what: &str,
        ask: &Map<String, Json>,
        by: By,
        dawai: &mut impl Dawai,
    ) -> Answer {
        let group = ask.get("group").and_then(Json::as_str);
        let (Some(group), Some(Json::Array(all))) = (group, ask.get("all")) else {
            let why = "it doesn't say which settings, or which drag they're in";
            return Answer::cannot(number, why);
        };
        if all.is_empty() || all.len() > MOST_TURNED {
            let why = format!("a hand can move from 1 to {MOST_TURNED} settings at once");
            return Answer::cannot(number, &why);
        }
        let nothing_new = MadeUp::new();
        let is_back = what == "let_go" && ask.get("back").and_then(Json::as_bool) == Some(true);
        let (mut steps, mut which) = (vec![], BTreeSet::new());
        for one in all {
            let word = |name| one.get(name).and_then(Json::as_str);
            let (Some(set), Some(field)) = (word("set"), word("field")) else {
                return Answer::cannot(number, "it doesn't say which setting");
            };
            let Ok(node) = set.parse::<Id>() else {
                return Answer::cannot(number, &format!("there's nothing called {set}"));
            };
            if !which.insert((node, field.to_string())) {
                return Answer::cannot(number, "the same setting is in it twice");
            }
            if is_back {
                continue;
            }
            let Some(now) = one.get("now").filter(|now| now.is_number()) else {
                return Answer::cannot(number, "a hand can only move a setting to a number");
            };
            let step = json!({"set": set, "field": field, "now": now});
            match steps::read_step(step, &nothing_new) {
                Ok(step) => steps.push(step),
                Err(wrong) => return Answer::wrong(number, &wrong),
            }
        }
        let window = &mut self.windows[window];
        // Two windows can call theirs the same.
        let group = format!("{} {group}", window.name);
        let asks = Ask::person(by).in_group(&group);
        let went = if is_back {
            window.hands.remove(&group);
            dawai.gives_up(which.into_iter().collect(), asks);
            Ok(None)
        } else if what == "turn" {
            let went = dawai.turns(steps.clone(), asks);
            went.map(|()| {
                window.hands.insert(group, steps);
                None
            })
        } else {
            window.hands.remove(&group);
            dawai.lets_go(steps, asks)
        };
        match went {
            Ok(asked) => Answer::done(number, asked.map(|a| a.number), &nothing_new),
            Err(refused) => {
                Answer::refused(number, &refused, &nothing_new, &self.you, dawai.people())
            }
        }
    }

    fn by(&self, dawai: &impl Dawai) -> By {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let date = since.map_or(0, |since| since.as_millis() as i64);
        let bar = dawai.stage().time_map().bar_beat(dawai.playback().at).bar;
        By::new(&self.you, date, bar)
    }

    /// The song's thread has stopped because of a fault, and nothing more can be done to the song. Every window is told.
    /// Again once it's `quiet`.
    pub fn fault(&self, now: &Fault) {
        let text = Text::new(messages::fault(now).into());
        for to in self.windows.iter().filter_map(|window| window.to.as_ref()) {
            let _ = to.say(text.clone());
        }
    }

    /// What windows say after that. The same reason answers everything, but for `pause` once it's quiet: that's done.
    pub fn heard_after_fault(&mut self, heard: Heard, now: &Fault) {
        match heard {
            Heard::Came { line, to, hello } => {
                self.hello(line, &to, &hello, TAKES, Opened::default());
                to.begin(Text::new(messages::fault(now).into()));
            }
            Heard::Asked { line, ask } => {
                let window = self.windows.iter().position(|w| w.line == line);
                let number = ask.get("ask").and_then(Json::as_u64);
                if let (Some(window), Some(number)) = (window, number) {
                    let answer = if now.quiet && wants_quiet(&ask) {
                        Answer::done(number, None, &MadeUp::new())
                    } else {
                        let (wrong, fix) = (now.wrong.to_string(), now.fix.to_string());
                        let why = stage::Refused::Stage { wrong, fix };
                        Answer::refused(number, &why, &MadeUp::new(), &self.you, &[])
                    };
                    self.keep(window, number, Said::Now(answer.clone()));
                    if let Some(to) = &self.windows[window].to {
                        let _ = to.say(Text::new(answer.text().into()));
                    }
                }
            }
            heard => self.any_time(heard),
        }
    }

    /// dawai is about to stop, on purpose. Tells every window and waits until they have it, but not for long.
    pub fn stop(&mut self, within: Duration) {
        let lines: Vec<Line> = self
            .windows
            .iter_mut()
            .filter_map(|w| w.to.take())
            .collect();
        let text = Text::new(messages::stopping().into());
        for to in &lines {
            let _ = to.say(text.clone());
            to.end();
        }
        let until = std::time::Instant::now() + within;
        for to in lines {
            to.is_over(until.saturating_duration_since(std::time::Instant::now()));
        }
        self.no_more_files();
        self.places.drain(..).for_each(|(_, to)| to.cut());
    }
}

/// What a window's menu shows it under: instruments, effects, recordings, or none of them.
fn sort_shown(is: Is) -> usize {
    match is {
        Is::Node(Sort::Source) | Is::Sound | Is::SavedRack => 0,
        Is::Node(Sort::Effect) => 1,
        Is::Sample => 2,
        Is::Node(Sort::Control) | Is::NoteTool | Is::Help => 3,
    }
}

/// If it's about trying a sound that has to be read first: the window's number for the note, which sound, and whether that's a saved
/// rack and not one from a folder. An error says what's wrong with it.
fn read_first(ask: &Map<String, Json>) -> Option<Result<(u64, TryInFolder, bool), String>> {
    let is_it = ask.get("is").and_then(Json::as_str) == Some("try_sound");
    let (folder, rack) = (ask.get("in_folder"), ask.get("saved"));
    let sound = folder.or(rack).filter(|_| is_it)?;
    let all = [folder, rack, ask.get("sound"), ask.get("sample")];
    let one_of_them = all.into_iter().flatten().count() == 1;
    let Some(sound) = sound.as_u64().filter(|_| one_of_them) else {
        return Some(Err(ONE_OF_THEM.into()));
    };
    let pressed = a_press(ask, ask.contains_key("pitch"));
    Some(pressed.map(|(note, pitch, velocity)| {
        let sound = TryInFolder {
            sound,
            pitch,
            velocity,
        };
        (note, sound, rack.is_some())
    }))
}

/// Of a key that's pressed: the window's own number for the note, its pitch, which has to be there if it `has_pitch`, and its
/// velocity.
fn a_press(ask: &Map<String, Json>, has_pitch: bool) -> Result<(u64, Option<u8>, u8), String> {
    let in_range = |name, from| {
        let x = ask.get(name).and_then(Json::as_u64);
        u8::try_from(x.filter(|x| (from..=127).contains(x))?).ok()
    };
    let note = ask.get("note").and_then(Json::as_u64);
    let note = note.ok_or("a note needs a number of its own")?;
    let (pitch, velocity) = (in_range("pitch", 0), in_range("velocity", 1));
    let velocity = velocity.filter(|_| pitch.is_some() || !has_pitch);
    let velocity =
        velocity.ok_or("a note's pitch goes from 0 to 127, and its velocity from 1 to 127")?;
    Ok((note, pitch, velocity))
}

/// The search agents have, for a window. It gets everything that fits: after what has exactly the name that was asked for
/// comes what has the words, so a sample "Kick 1" is still there once "kick" is typed out. Each sort is cut off by
/// itself, so a thousand samples don't push out the instruments that a window then asks to see alone.
fn find(number: u64, ask: &Map<String, Json>, stage: &Stage, you: &Who) -> Answer {
    let refused = |wrong: String, fix: &str| {
        let fix = fix.into();
        Answer::refused(
            number,
            &Refused::Stage { wrong, fix },
            &MadeUp::new(),
            you,
            &[],
        )
    };
    let Some(asked) = ask.get("for").and_then(Json::as_str) else {
        return Answer::cannot(number, "it doesn't say what to search for");
    };
    let asked = asked.trim();
    if asked.chars().count() > LONGEST {
        let wrong = format!("A search can't be longer than {LONGEST} characters");
        return refused(wrong, "Use a few words");
    }
    let kind = ask.get("kind").map(|kind| {
        let known = kind.as_str().filter(|kind| KINDS.contains(kind));
        known.ok_or_else(|| format!("dawai doesn't know the kind {kind}"))
    });
    let kind = match kind.transpose() {
        Ok(kind) => kind,
        Err(wrong) => return refused(wrong, "Ask for node, note tool, sample or sound"),
    };
    let mut things = Things::of(stage.song().records());
    let ready = stage.ready_sounds().iter();
    things.all.extend(ready.map(Item::sound));
    let is_wanted = |item: &Item| kind.is_none_or(|kind| item.is.kind() == kind);
    things.all.retain(|item| !item.is_hidden && is_wanted(item));
    let mut first: Vec<Item> = vec![];
    loop {
        let found = things.search(asked);
        if !found.is_exact {
            break;
        }
        let named: Vec<Item> = found.items.into_iter().cloned().collect();
        things.all.retain(|item| !named.contains(item));
        first.extend(named);
    }
    let rest = things.search(asked).items;
    let in_all = first.len() + rest.len();
    let mut of_each = [0; 4];
    let all = first.iter().chain(rest);
    let shown: Vec<&Item> = all
        .filter(|item| {
            let so_far = &mut of_each[sort_shown(item.is)];
            *so_far += 1;
            *so_far <= MOST_OF_A_SORT
        })
        .collect();
    Answer::found(number, asked, &shown, in_all - shown.len())
}
