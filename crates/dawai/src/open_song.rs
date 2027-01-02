//! The song that's open: the stage has it, the translator puts what's sounding in the engine's words, and a player plays
//! that. They're here together, in one struct with a method for each thing that can be asked, and nothing else changes
//! any of them.
use crate::bring_in::Importer;
use crate::browser::Browser;
use crate::exports::STOPS;
use crate::fresh::Fresh;
use crate::from_window::{Came, CameIn, FromWindow, no_more_files};
use crate::keeping::{Is, Keeping, Player as Started, WhatsKept};
use crate::keys::Keys;
use crate::measuring::Measurements;
use crate::memory::{Full, Memory, Still};
use crate::owner::Back;
use crate::racks::{Comes, RackToSave, Racks};
use crate::recordings::{self, Arrived, Reader};
use crate::shelf::{SavingAs, Shelf};
use crate::{Exports, MOST, Render, Renders, What, You};
use engine::{CableId, NodeId, Player, Ready, Remote, Start, Why};
use kit::BLOCK;
use link::{Once, Saving, Silent, Someone, ToMeasure, TryNote};
use measure::LatelyMeter;
use song::saving::{Beside, BesideLine, Did, Note, Opened, Samples, Saver, Trouble};
use song::{By, Fact, Id, Kind, People, Records, Refusal, Song, Step, Value, Who};
use sound_files::NewWav;
use speakers::{Speakers, State};
use stage::{
    Act, Ask, Asked, Cancelled, CantKeep, First, Keep, KeepPress, Landed, NotKept, Press,
    RecordingOver, Refused, Stage, StoppedAgents, Told, Turn, When,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::{BarBeat, Next, Ticks, TimeMap};
use tools::{BroughtIn, Recording};
use translator::{Plays, Recordings, Translator, node_id, place_in_plan, shut_all_but, song_id};

mod another;
mod aside;
mod busy;
mod compares;
mod ends;
mod guests;
mod hands;
mod measures;
mod presence;
mod recording;
mod runs;
mod save_as;
mod swings;
mod tempo;
#[cfg(test)]
mod tests;
mod tried_notes;
mod tried_sounds;
pub(crate) mod tries;
mod versions;

pub(crate) use compares::ToCompare;
pub(crate) use save_as::{SavedAs, saves_as};
pub(crate) use versions::{ToVersion, gets_ready, opens, row_of_a_version};

/// Samples a second, for the song's clock and for renders. A sound device can have another number.
pub const RATE: u32 = 48_000;

/// How long dawai has for making a plan and handing it over, so that what lands is heard right on its moment.
const READY: Duration = Duration::from_millis(30);

/// How many plans can be on their way to the player, if it can take each on its moment. It takes them one after another, and
/// each only once the one before is heard everywhere. If one would have to wait for that, only `QUEUED` can be on their way,
/// so quick edits never queue up.
const AWAY: usize = 6;
const QUEUED: usize = 2;

/// After a pause, plans that were on their way still come back to be freed.
const COME_BACK: Duration = Duration::from_secs(2);
/// So long after a pause what still rings isn't cut to make room for a recording.
const RINGS: Duration = Duration::from_secs(3);
/// While the song plays, a plan made only for that comes this long after the last at the earliest.
const AGAIN: Duration = Duration::from_secs(1);
/// How long quitting waits at most for the song that was open before.
const CLOSES: Duration = Duration::from_secs(5);

/// Why nothing can play right after dawai has opened. It's over in a moment.
const STILL_OPENS: &str = "It can't play yet: the sound device is still being opened";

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
    /// What Volume is at now, from the song's own level. Endlessly low if it's off.
    pub level: f32,
    pub is_muted: bool,
    /// The song at its loudest, before anything is done to it. Over 0 it's held to 0 first.
    pub song: Option<f32>,
    /// The loudest the device was given, or would have been if it weren't muted.
    pub would_be: Option<f32>,
    /// The loudest the device was given.
    pub given: Option<f32>,
    /// As `would_be`, since it last began to play, jumped or had another rate: in each tenth of the first two seconds.
    pub after_play: Vec<Option<f32>>,
}

impl Moves {
    /// Why nothing would be heard now if the song played, for whoever starts dawai to read. Nothing if it would be.
    /// Tests that move the clock themselves expect no sound.
    pub fn silent_because(&self) -> Option<String> {
        let Moves::Speakers(speakers) = self else {
            return None;
        };
        if speakers.is_muted() {
            return Some(
                "The sound is off, because dawai was started with --muted. Nothing is heard, whoever starts the song.".into(),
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
    /// What the sounds that are tried one after another go by.
    rows: compares::Rows,
    /// The files being made. They're the program's, not this song's. Nothing until one is asked for.
    exports: Option<Exports>,
    /// What the person has measured. Nothing until something is.
    measurements: Option<Measurements>,
    /// Where its recordings are, if it's in a folder.
    samples: Option<Samples>,
    /// Recordings that come in with an edit. Nothing until one does.
    fresh: Option<Fresh>,
    /// The files that windows bring, each by the number of its connection, for as long as that's open.
    came: BTreeMap<u64, Arc<Came>>,
    /// Those that are kept for every song.
    racks: Option<Racks>,
    /// Reads the files that agents bring in. The Mac can ask the person first, and then this waits until they answer.
    reads_files: Option<Renders>,
    /// The person's home folder, for a file that begins with `~/`.
    pub(crate) home: Option<PathBuf>,
    /// Reads the recordings it needs. Without one, only those come in that it's given with [`loaded`](Self::loaded).
    reader: Option<Reader>,
    /// The song's newest change when it was last seen which recordings it needs.
    looked: Option<u64>,
    /// The recordings that nothing here needs, which its [`Memory`] has until their room is needed. The
    /// stage goes on calling them loaded, because they're back at once.
    spares: BTreeSet<String>,
    /// Something has changed since it was last seen which recordings are used.
    uses_may_differ: bool,
    /// When a player last got a plan only so that it would let go of recordings.
    gave_up: Option<Instant>,
    /// What the reader is done with and isn't handed over yet, and how many pieces of the list were worked on since.
    arrived: Vec<Result<Arrived, String>>,
    pieces: usize,
    moves: Moves,
    /// Since when it's paused, or has stopped. Nothing while the player goes on with the song.
    paused: Option<Instant>,
    late: Late,
    /// Goes up with every play, pause and jump.
    turn: u64,
    heard: Option<Heard>,
    /// How many looks at the levels have found Master over 0 dB. It only goes up.
    clipped: u64,
    /// How loud what plays has been lately, and the samples a second that's for. Nothing until a window asks.
    lately: Option<(u32, Box<LatelyMeter>)>,
    /// Whether the Mac can keep up with it.
    busy: busy::Watch,
    /// The nodes that had failed and were off when it was last looked, and the highest number that one of them has had.
    failed: Vec<link::Failed>,
    failures: u64,
    /// Where players are run.
    runs: runs::Runs,
    /// In steps, the player that was let go, while it fades.
    leaves: Option<Leaves>,
    /// The knobs that hands are on in the windows.
    hands: hands::Hands,
    /// The nodes that an agent has started again after they failed, and how that went.
    tries: tries::Tries,
    /// The notes that windows try, and haven't let go of.
    held: tried_notes::Held,
    /// The sound that somebody tries before it's in the song.
    guests: guests::Guests,
    /// See [`keep_what_plays`](Self::keep_what_plays).
    keeping: Option<Keeping>,
    /// Is there while the song that was open before is still being closed, which waits for the disk.
    closing: Weak<()>,
    /// What each agent has seen of the song.
    pub(crate) seen: HashMap<Who, tools::Seen>,
    /// Each agent's private tries. They aren't in the song, and what plays never gets anything of them. Only a render of a song with
    /// one in it gets its recordings: see `tried_sounds.rs`.
    pub(crate) private: HashMap<Who, tools::Tries>,
    /// The same of the songs that were open before, which goes from song to song.
    aside: aside::Aside,
    /// The names of each agent's tries that are gone, until it's told.
    lost_tries: HashMap<Who, Vec<String>>,
    /// What windows are told once, with its number.
    once: Option<(u64, Once)>,
    /// The person at this Mac.
    pub(crate) you: You,
    /// Everyone who has worked on it, as it's saved with the song.
    pub(crate) known: People,
    /// Those dawai itself had a name for when this was opened, for a song that's opened later.
    named: Vec<tools::Someone>,
    /// What became of each agent's cues and edits because of others, until it's told: a person's Play, Pause or jump, or another
    /// loop, took them out, the bar they were for doesn't come any more, or someone took hold of a knob they were for.
    news: HashMap<Who, Vec<(u64, Told)>>,
    /// The running tick of the next bar line. Once that's heard, the windows are told which bars come after it. Nothing until
    /// it's looked up again.
    next_bar: Option<Ticks>,
    /// Who started what plays. Nobody, if it was started from outside.
    started_by: Option<Who>,
    /// The agent whose cue stopped it. Nobody once it has started again, or a person has pressed Pause since.
    stopped_by: Option<Who>,
    /// If it came to its end and stopped there, and nobody has played it since.
    ended: Option<ends::Ended>,
    /// The sound device's rate, if the engine couldn't play at it.
    cant_play: Option<u32>,
    /// The same for the windows, without those whose name nobody knows.
    people: Vec<Someone>,
    /// The agents that were there when this was opened in place of another song. The windows go on listing them, but the
    /// song doesn't know them until they do something in it.
    visitors: Vec<Someone>,
    /// The agents that have called since dawai started, in this song or one before it.
    called: presence::Called,
    /// Only a song that's in a folder has one.
    saver: Option<Saver>,
    /// The lines for History that are no change to the song. In a song that's in no folder, only for as long as it's open.
    beside: Beside,
    /// How the last save went, once it's closed.
    closed: Option<Saving>,
    /// What was wrong with it when it was opened, for a person.
    notes: Vec<Note>,
    /// It was opened in place of another, and then dawai couldn't write down that it's the last one that was open.
    not_remembered: Arc<AtomicBool>,
    /// The "Save as" that's going on, until nothing more comes of it.
    saving_as: Weak<SavingAs>,
    /// The way to this song's own thread, for work on another one that takes turns here.
    back: Back,
    /// Where agents connect and what makes a new key, or why they can't.
    agents: Result<(link::Address, Arc<Keys>), String>,
    /// How many songs were opened in place of another since dawai started.
    run: u64,
    /// For opening another one. None for a song that nobody saves.
    shelf: Option<Shelf>,
    /// Who opened this one in place of another.
    opened_by: Option<OpenedBy>,
    /// How that went, if it was to be at one of its versions.
    at_version: Option<link::AtVersion>,
    /// Which song each agent thinks is open, by its number on the shelf, for those that were here when another was opened. Kept
    /// from song to song.
    knows: HashMap<Who, usize>,
    /// Whether there's a window.
    is_seen: bool,
    /// What the person has chosen in the window that said so last, and since when. It's never written anywhere.
    pub(crate) chosen: Option<(link::Chosen, Instant)>,
    /// The nodes whose numbers the windows show. Every player is told.
    watched: Vec<NodeId>,
    /// Where cables last had the settings of those, as far as it's known: the least and the most.
    swung: BTreeMap<(Id, &'static str), [f32; 2]>,
    /// Why the player refuses every plan, for a test: no song that's valid is known to make it do that.
    #[cfg(test)]
    refuses: Option<&'static str>,
    /// For a test of what comes of comparing how loud a saved rack is, so it doesn't go by how fast the computer is.
    #[cfg(test)]
    times_to_compare: Option<[Duration; 2]>,
}

struct OpenedBy {
    name: String,
    is_person: bool,
    /// The song before, as the list has it.
    before: String,
}

/// What's playing, or still ringing after a pause, and what of the song it was made from.
struct Heard {
    by: PlayedBy,
    remote: Remote,
    /// The highest number of a failure from before this player: its own are counted on from there.
    failures: u64,
    /// The player's own samples a second, and where it began in the song.
    rate: u32,
    start: Ticks,
    /// Where the stage's clock was when it began: how many samples and running ticks it had gone on.
    since: (i64, Ticks),
    /// How many samples of it were played before it was handed over, because its nodes delay the sound.
    early: usize,
    /// The bars and tempos that are heard, and the clips that play, from where to where.
    time: TimeMap,
    clips: Vec<(Id, Ticks, Ticks)>,
    /// The stage's running ticks from which something is missing here that has landed: the first and the last.
    missing: Option<(Ticks, Ticks)>,
    /// The tracks that play something else by what's missing. They're kept until the player gets a plan with that in it.
    afresh: BTreeSet<Id>,
    /// The nodes that have failed and begin anew by what's missing. They're kept just as long.
    anew: BTreeSet<NodeId>,
    /// A cue or a person has had the song go elsewhere since, and no plan has brought the player there yet.
    went: bool,
    /// What goes round is another since, or nothing, and no plan has said so yet. The song stays where it is.
    goes_round: bool,
    /// The song begins again after a stop, and no plan has said so to the player yet.
    begins: bool,
    /// Where a person last had the song go, or where it last began again. It may not be heard yet.
    by_hand: Option<ByHand>,
    /// The plans on their way to the player.
    away: VecDeque<Away>,
    /// From which of its samples on it can take another plan.
    free: i64,
    /// Its sample on which the song stopped, if that was known.
    stopped: i64,
    /// The same as `free`, by what it has really taken so far.
    was_free: i64,
    /// Why what landed last can't be played.
    refused: Option<String>,
    /// While the song stands still, something has changed that isn't in its plan and that a tried note would go through.
    behind: bool,
    /// Something of that is an edit, so what rings has to hear it too: see [`OpenSong::what_rings_catches_up`].
    owes: bool,
    /// The cables it was last told are shut, because other tracks are soloed: by its newest plan, or asked for since.
    shut: BTreeSet<CableId>,
    /// The edits that can be heard and that no plan has brought to the player yet.
    landed: Vec<u64>,
    /// Where it was told that the song is.
    told: tempo::Told,
}

/// A person's jump while it plays, or the song that begins again.
struct ByHand {
    to: Ticks,
    /// The stage's running tick there, if the song begins again. Until that's heard, nothing is.
    begins: Option<Ticks>,
    /// The plan that brings the player there, once there is one, and the player's sample it was taken on. That's later than it
    /// was meant for if it had to wait for another.
    plan: Option<u64>,
    taken: Option<i64>,
}

/// A plan on its way to the player.
struct Away {
    number: u64,
    /// The player's sample it's for.
    at: i64,
    /// It has another tempo than the one before.
    tempo: bool,
    /// It takes the player elsewhere in the song, because of a cue.
    goes: bool,
    time: TimeMap,
    clips: Vec<(Id, Ticks, Ticks)>,
}

/// How often what landed was heard later than on its moment, since dawai started. It's so by design for quick edits, which
/// share the next plan there's room for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Late {
    pub plans: u64,
    /// Those with a new tempo. The song then skips or waits for a moment.
    pub tempos: u64,
    /// The most, not counting the ones that had to wait for another.
    pub most: Duration,
}

/// Who has the player.
enum PlayedBy {
    /// Whoever calls [`OpenSong::go_on`], and how many samples they've been given.
    Steps(Box<Player>, i64),
    /// The sound device.
    Device(speakers::Heard),
}

/// A player that was let go. The sound device does the same with one of its own: see [`speakers::Hands::let_go`].
struct Leaves {
    player: Box<Player>,
    /// How many samples of it are still heard.
    left: usize,
}

impl Leaves {
    /// 5 ms.
    const FADES: usize = RATE as usize / 200;

    /// Adds what's left of it, ever quieter. Says whether there's more after this.
    fn add(&mut self, to: &mut [[f32; 2]]) -> bool {
        let much = self.left.min(to.len());
        let mut sound = [[0.0; 2]; Self::FADES];
        self.player.fill(&mut sound[..much]);
        for (to, from) in to.iter_mut().zip(&sound[..much]) {
            self.left -= 1;
            let loud = self.left as f32 / Self::FADES as f32;
            *to = [to[0] + from[0] * loud, to[1] + from[1] * loud];
        }
        self.left > 0
    }
}

/// A node that was switched off while playing, because it went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    /// The node, or its track if the translator had added the node itself.
    pub node: Id,
    pub why: Why,
}

impl Off {
    /// Nothing for a node of a sound that somebody only tries.
    pub(crate) fn of_the_song(failed: engine::Failed) -> Option<Off> {
        Some(Off {
            node: song_id(failed.node)?,
            why: failed.why,
        })
    }
}

/// Where the song is, and what plays there.
#[derive(Clone, Debug, PartialEq)]
pub struct Sounding {
    pub is_playing: bool,
    /// It isn't, if dawai is muted. Nor while it's paused, or in steps.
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
    /// The nodes that went wrong while they played, and are still switched off because of it.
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
    /// Whether the Mac can hardly keep up with the song. Nothing while it can.
    pub busy: Option<Option<link::Busy>>,
    pub late: Late,
    pub sound: Option<Loudness>,
    /// The last one that was asked for.
    pub kept: Option<WhatsKept>,
}

/// Whether an agent is told this. It names every kind, so that whoever adds one has to decide.
fn is_for_agents(what: &Told) -> bool {
    match what {
        // It has left the list of what's waiting, or does something else than what was asked for.
        Told::CameForward { .. }
        | Told::HeardEarly { .. }
        | Told::WaitsAgain { .. }
        | Told::Cancelled { .. }
        | Told::VersionOpened { .. }
        | Told::GaveWay { .. }
        | Told::AgentsStopped { .. }
        | Told::PersonFirst
        | Told::SongEnded
        | Told::WentBy { .. }
        | Told::OtherLoop { .. }
        | Told::PersonsTrack { .. }
        | Told::ClipIsGone { .. }
        | Told::PlayerIsGone { .. }
        | Told::PlayerDidntStart { .. }
        | Told::PlayerEnded { .. }
        | Told::KnobTaken { .. }
        | Told::RampDoesntFit { .. }
        | Told::RampTaken { .. }
        | Told::TempoTaken { .. }
        | Told::TempoRampTaken { .. } => true,
        // Only if that's another bar: see `keep_the_move`.
        Told::Moved { .. } => true,
        // It's still in the list of what's waiting, with what it needs.
        Told::Waits { .. } => false,
    }
}

/// A change of this agent's moved. Of all its moves that the agent hasn't read, one is kept: from the bar it knows to the newest. None
/// if that's the same bar, as after a new tempo, or a jump there and back.
fn keep_the_move(all: &mut Vec<(u64, Told)>, number: u64, mut moved: Told) {
    let Told::Moved { from, to, was, is } = &mut moved else {
        return;
    };
    for (_, older) in all.iter_mut().filter(|(one, _)| *one == number) {
        match older {
            // That line says where it lands too.
            Told::WentBy { to: lands, .. } => {
                *lands = *to;
                return;
            }
            Told::Moved {
                from: first,
                was: known,
                ..
            } => (*from, *was) = (*first, *known),
            _ => {}
        }
    }
    let is_same = was.map(|at| at.bar) == is.map(|at| at.bar);
    all.retain(|(one, what)| *one != number || !matches!(what, Told::Moved { .. }));
    if !is_same {
        all.push((number, moved));
    }
}

impl OpenSong {
    /// A song that nobody saves, such as one for a test: it's gone when dawai stops. No recording is loaded yet.
    pub fn new(song: Song, moves: Moves) -> OpenSong {
        OpenSong {
            stage: Stage::new(song, RATE.into()).with_sounds(crate::ready_sounds().clone()),
            translator: Translator::default(),
            recordings: Recordings::default(),
            renders: None,
            works: None,
            rows: compares::Rows::default(),
            exports: None,
            measurements: None,
            samples: None,
            fresh: None,
            came: BTreeMap::new(),
            racks: None,
            reads_files: None,
            home: std::env::home_dir(),
            reader: None,
            looked: None,
            spares: BTreeSet::new(),
            uses_may_differ: false,
            gave_up: None,
            arrived: vec![],
            pieces: 0,
            moves,
            paused: None,
            leaves: None,
            late: Late::default(),
            turn: 1,
            heard: None,
            clipped: 0,
            lately: None,
            busy: busy::Watch::default(),
            failed: vec![],
            failures: 0,
            runs: runs::Runs::default(),
            hands: hands::Hands::default(),
            tries: tries::Tries::default(),
            held: tried_notes::Held::default(),
            guests: guests::Guests::default(),
            keeping: None,
            closing: Weak::new(),
            seen: HashMap::new(),
            private: HashMap::new(),
            aside: aside::Aside::default(),
            lost_tries: HashMap::new(),
            once: None,
            you: You::nobody(),
            known: People::default(),
            named: vec![],
            news: HashMap::new(),
            next_bar: None,
            started_by: None,
            stopped_by: None,
            ended: None,
            cant_play: None,
            people: vec![],
            visitors: vec![],
            called: presence::Called::new(),
            agents: Err("dawai is still starting. Try again in a moment.".into()),
            saver: None,
            beside: Beside::default(),
            closed: None,
            notes: vec![],
            not_remembered: Arc::default(),
            saving_as: Weak::new(),
            back: Back::to_nobody(),
            run: 0,
            shelf: None,
            opened_by: None,
            at_version: None,
            knows: HashMap::new(),
            is_seen: false,
            chosen: None,
            watched: vec![],
            swung: BTreeMap::new(),
            #[cfg(test)]
            refuses: None,
            #[cfg(test)]
            times_to_compare: None,
        }
        .with(People::default())
    }

    /// Whoever is at this Mac is always one of them.
    fn with(mut self, people: People) -> OpenSong {
        self.known = people;
        let you = self.known.person(&self.you.who, &self.you.name);
        you.expect("it's a person's id");
        self.tells_who_there_is();
        self
    }

    /// For a new one that isn't kept, but that a person has windows on.
    pub fn of(mut self, you: You) -> OpenSong {
        self.you = you;
        self.with(People::default())
    }

    /// A song from its folder. From here on everything that's done to it is saved there. `you` is the person at this Mac.
    pub fn opened(opened: Opened, moves: Moves, you: You) -> OpenSong {
        let versions: Vec<u64> = { opened.beside.opened_versions() }
            .map(|(change, _)| change)
            .collect();
        let mut open = OpenSong {
            you,
            saver: Some(opened.saver),
            samples: Some(opened.samples),
            notes: opened.notes,
            beside: opened.beside,
            // An agent goes on from what it had seen. Of one that isn't here that isn't known.
            seen: { opened.people.all().iter() }
                .filter(|one| one.not_seen > 0)
                .map(|one| {
                    let seen = tools::Seen::kept(one.not_seen - 1, one.unknown_up_to);
                    (one.who.clone(), seen)
                })
                .collect(),
            ..OpenSong::new(opened.song, moves)
        };
        open.stage.has_opened_versions(versions);
        open.with(opened.people)
    }

    /// From here on this reads the recordings that the song needs, now and after every change.
    pub fn read_by(self, reader: Reader) -> OpenSong {
        OpenSong {
            reader: Some(reader),
            ..self
        }
    }

    /// From here on a person can hear what's in the folders they picked.
    pub fn has_folders(&mut self, folders: Arc<Browser>) {
        self.guests.folders = Some(folders);
    }

    /// This rack as it is now, for [`Racks::save`](crate::racks::Racks::save) on another thread. `by` is what the agent is
    /// called that saves it, if it's one. The song isn't changed.
    pub fn rack_to_save(&self, rack: Id, by: Option<&str>) -> Result<RackToSave, Refusal> {
        RackToSave::new(self.stage.song().records(), self.samples.clone(), rack, by)
    }

    /// The saved racks, for an agent.
    pub(crate) fn saved_racks(&self) -> tools::SavedRacks {
        let racks = self.racks.as_ref();
        racks.map_or(tools::SavedRacks::Nowhere, Racks::for_agents)
    }

    /// Gets a saved rack ready to come in, for a window or an agent. `instead`: the track whose sound it takes the place of, once
    /// these steps are done.
    pub(crate) fn rack_comes(
        &mut self,
        saved: u64,
        instead: Option<(Id, &[Step])>,
    ) -> Result<Comes, link::NotTaken> {
        let racks = self.racks.clone().ok_or_else(|| {
            let wrong = "This dawai has no saved racks";
            link::NotTaken::new(link::Cant::Gone, wrong, "Quit dawai and open it again")
        })?;
        let mut comes = racks.comes(saved)?;
        if comes.has_files() {
            comes.fresh = Some(self.takes_in("a rack with samples")?);
        }
        if let Some((track, before)) = instead {
            comes.compares = Some(self.to_compare(saved, &comes.rack, track, before)?);
        }
        Ok(comes)
    }

    /// From here on a person can use the racks they saved.
    pub fn has_racks(&mut self, racks: Racks) {
        self.racks = Some(racks);
    }

    /// The rest of it is for another thread.
    pub(crate) fn does_to_racks(
        &self,
        wants: link::OfRacks,
    ) -> Option<Box<dyn FnOnce() -> link::SongsWent + Send>> {
        let racks = self.racks.as_ref()?;
        Some(racks.does(wants, |rack| self.rack_to_save(rack, None)))
    }

    /// The same for an agent that's called `by`, and it can only save a new one.
    pub(crate) fn saves_rack(
        &self,
        rack: Id,
        by: &str,
    ) -> Result<tools::SavesRack, tools::Refusal> {
        let racks = self.racks.clone().ok_or_else(|| {
            let fix = "Ask the person to quit dawai and open it again";
            tools::Refusal::new("This dawai has no saved racks", fix)
        })?;
        let to_save = self.rack_to_save(rack, Some(by));
        let to_save = to_save.map_err(|no| tools::Refusal::new(no.wrong, no.fix))?;
        Ok(Box::new(move || racks.saves_for_an_agent(to_save)))
    }

    /// Where a window's files go.
    fn takes_in(&mut self, what: &str) -> Result<Fresh, link::NotTaken> {
        self.fresh().map_err(|_| {
            let wrong = format!("This song isn't saved in a folder, so it can't take in {what}");
            let fix = "Open a song that is, or make a new one";
            link::NotTaken::new(link::Cant::NoFolder, wrong, fix)
        })
    }

    /// Where agents connect, or why they can't, for a person who wants to connect one.
    pub fn lets_agents_in(&mut self, at: Result<(link::Address, Arc<Keys>), String>) {
        self.agents = at;
    }

    /// The person at this Mac is called this from now on, in the song too. It's on disk with dawai's own files already.
    pub(crate) fn calls_you(&mut self, name: String) {
        self.you.name = name;
        let you = self.known.person(&self.you.who, &self.you.name);
        you.expect("it's a person's id");
    }

    /// What makes a new key for agents, or why they can't connect.
    pub(crate) fn keys(&self) -> Result<Arc<Keys>, String> {
        let agents = self.agents.as_ref();
        agents.map(|(_, keys)| keys.clone()).map_err(String::clone)
    }

    /// Agents connect here from now on, with another key than before. What they have waiting or running carries on.
    pub(crate) fn has_a_new_key(&mut self, at: link::Address) {
        if let Ok((now, _)) = &mut self.agents {
            *now = at;
        }
        self.nobody_knows_the_key();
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
        for who in &self.unnamed() {
            if let Some(one) = known.iter().find(|one| one.who == *who) {
                self.joins(who, &one.name);
            }
        }
        self.named = known.to_vec();
        let left = self.unnamed();
        let left: Vec<&str> = left.iter().map(Who::id).collect();
        if !left.is_empty() {
            let says = format!(
                "Some changes in this song are by someone whose name dawai doesn't know: {}.",
                left.join(", ")
            );
            self.notes.push(Note::new(Trouble::Other, says));
        }
    }

    /// Those whose name nobody knows. What counts as the person's own needs no name.
    fn unnamed(&self) -> Vec<Who> {
        let unnamed = self.known.unnamed().map(|one| &one.who);
        let others = unnamed.filter(|who| !who.counts_as(&self.you.who));
        others.cloned().collect()
    }

    /// Whether this is the id that the person at this Mac had in songs from before they had their own.
    pub(crate) fn is_you_before(&self, who: &Who) -> bool {
        *who != self.you.who && who.counts_as(&self.you.who)
    }

    fn tells_who_there_is(&mut self) {
        let unnamed = self.unnamed();
        let all = self.known.all().iter();
        let named = all.filter(|one| !unnamed.contains(&one.who) && !self.is_you_before(&one.who));
        let people = named.map(|one| Someone {
            id: one.who.id().into(),
            name: match one.who == self.you.who {
                true => "You".into(),
                false => one.name.clone(),
            },
            is_person: one.who.is_person(),
            is: self.what_it_is(&one.who),
            has_old_key: self.has_old_key(&one.who),
        });
        let mut people: Vec<Someone> = people.collect();
        for one in &self.visitors {
            // A window tells them apart by their names.
            if people.iter().all(|p| p.id != one.id && p.name != one.name) {
                let who = Who::new(&one.id);
                people.push(Someone {
                    is: self.what_it_is(&who),
                    has_old_key: self.has_old_key(&who),
                    ..one.clone()
                });
            }
        }
        self.people = people;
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
        self.may_name_it(&steps, &ask)?;
        let is_person = ask.person;
        let under = if is_person {
            self.hands.under(&steps)
        } else {
            vec![]
        };
        let set = if is_person {
            hands::set_by(&steps)
        } else {
            vec![]
        };
        let tempo = self.stage.tempo();
        let spares = self.spares_stay();
        let asked = self.stage.edit(steps, ask)?;
        self.has_spares_back(spares);
        self.hands.lose(&under);
        let landed = asked.as_ref().and_then(|asked| asked.landed.as_ref());
        self.has_landed(landed);
        if is_person {
            self.keep_the_news();
        }
        if is_person && landed.is_none() {
            // Nothing sounds different in the song yet, but a curve can have moved a knob that the person has now.
            self.sounds_different(self.stage.now().running);
        }
        self.hand_over();
        if is_person {
            self.what_rings_follows(set, landed);
        }
        self.what_rings_goes_by(tempo, is_person);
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
        let _still = self.spares_stay();
        for one in all {
            if self.spares.contains(&one.file) {
                self.has_spare_back(&one.file);
            }
        }
        let new = all.iter().filter(|one| !self.recordings.has(&one.file));
        let new: Vec<&BroughtIn> = new.copied().collect();
        for BroughtIn {
            file, recording, ..
        } in &new
        {
            // What's counted once is in memory once.
            let there = self.tried_sound(file).cloned();
            let Recording { rate, sound } = there.unwrap_or_else(|| recording.clone());
            self.recordings.add(file, rate, sound);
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
                let _ = self.recordings.remove(file);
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

    /// For bringing in files that an agent names, on another thread. Not for a song that's in no folder.
    pub(crate) fn importer(&mut self) -> Option<Importer> {
        let fresh = self.fresh().ok()?;
        let home = self.home.clone();
        let folders = self.guests.folders.clone();
        Some(Importer {
            fresh,
            home,
            folders,
        })
    }

    /// The folders that a person picked, for agents.
    pub(crate) fn folders(&self) -> Option<Arc<Browser>> {
        self.guests.folders.clone()
    }

    pub fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.may_undo_its_name(number, &ask)?;
        let is_person = ask.person;
        let tempo = self.stage.tempo();
        let spares = self.spares_stay();
        let asked = self.stage.undo(number, ask)?;
        self.has_spares_back(spares);
        self.has_landed(asked.landed.as_ref());
        self.hand_over();
        if is_person {
            self.what_rings_follows(vec![], asked.landed.as_ref());
        }
        self.what_rings_goes_by(tempo, is_person);
        Ok(asked)
    }

    /// What pressing Keep or Change would do now, as [`Stage::would_press`]. Nothing changes.
    pub fn would_press(&mut self, press: &KeepPress) -> Result<Keep, CantKeep> {
        self.stage.would_press(press)
    }

    /// Makes clips of what was heard, and gives what it did. That's worked out here, right before it's done, and never handed
    /// in: since it was asked with [`would_press`](Self::would_press), someone may have edited what's in the way.
    ///
    /// It lands at once, unless it cuts a clip that a change waits on, or shortens one that a change has still to make: a
    /// person's then brings that change along, and an agent's waits for it. If the song is just then playing the part after the
    /// cut, on the timeline, it needn't, but an agent's does if the song can go back to the part before it. If it's instead of
    /// another keep, that one is undone in the same go, both or neither. So then it's refused if it would have to wait.
    pub fn keep(&mut self, press: &KeepPress, ask: Ask) -> Result<(Keep, Asked), NotKept> {
        let ask = ask.at(When::Now);
        let keep = self.stage.would_press(press)?;
        let (steps, cuts) = self.stage.steps_to_keep(&keep, ask.person)?;
        // A title is what the keep is called. An undo says itself what it undid.
        let mut undoes = ask.clone();
        undoes.by.title = None;
        let mut undone = None;
        if let Some(First::Goes(first)) = keep.first {
            // With nothing to wait for it can't have to.
            if !self.stage.waiting().is_empty() {
                let mut tried = self.stage.clone();
                tried.undo(first, undoes.clone())?;
                let asked = tried.edit(steps.clone(), ask.clone().cutting(&cuts))?;
                if asked.is_some_and(|asked| asked.waiting.is_some()) {
                    return Err(NotKept::Refused(Refused::Stage {
                        wrong:
                            "It goes where a change is still to come, and that change can't come yet"
                                .into(),
                        fix: "Try again once it has landed".into(),
                    }));
                }
            }
            // Not handed over yet, so the sound only ever gets both.
            let spares = self.spares_stay();
            let asked = self.stage.undo(first, undoes.clone())?;
            self.has_spares_back(spares);
            self.has_landed(asked.landed.as_ref());
            undone = Some(asked.number);
        }
        let holds = ask.cutting(&cuts).holding(keep.stay());
        let not = match self.edit(steps, holds) {
            Ok(Some(asked)) => {
                self.stage.has_kept(asked.number, &keep);
                return Ok((keep, asked));
            }
            not => not,
        };
        // It was tried before, so there's no way here. But then the first is still wanted.
        if let Some(undone) = undone {
            self.undo(undone, undoes)?;
        }
        not?;
        let (most, left_out) = (keep.most, keep.left_out);
        Err(CantKeep::NothingNew { most, left_out }.into())
    }

    /// A person launches clips, stops tracks or gives them back to the song, in the window. This is the one way in for that.
    ///
    /// While the song plays it's on the next bar line, unless they say another moment.
    ///
    /// While nothing plays, a stop or a way back happens at once, and a ramp waits for Play and its moment, unless that's `now`.
    /// A launch starts the music from the start of the bar the play marker is in.
    /// That's a press of Play, so it takes out what an agent's `play` and `stop` wait for. If the song can't play,
    /// nothing is launched.
    pub fn performs(
        &mut self,
        title: &str,
        acts: Vec<Act>,
        when: Option<When>,
        by: By,
    ) -> Result<Asked, Refused> {
        let look = "Look at the Mac's sound, and then try again";
        let cant = |why: String| Refused::Stage {
            wrong: why,
            fix: look.into(),
        };
        let launches = acts.iter().any(|act| matches!(act, Act::Launch { .. }));
        let ask = Ask::person(by.clone());
        if self.stage.is_playing() || !launches {
            return self.cue(title, acts, ask.at(when.unwrap_or(When::Bar)));
        }
        self.can_start(look)?;
        // Without the launch it could begin elsewhere, but a clip keeps the song going wherever that is.
        let line = self.bar_of_the_marker();
        let stands = self.stage.now().song;
        // The song goes to the line first: what's launched is told where the song is then. So the log has their jump, the
        // launch and their Play, in that order.
        if line != stands {
            let jumped = self.pressed(by.clone(), Press::Jump, |open| open.jump(line));
            jumped.map_err(cant)?;
        }
        // It waits for the song to play, and lands with its first sample.
        let asked = match self.cue(title, acts, ask.at(When::Now)) {
            Ok(asked) => asked,
            Err(refused) => {
                if line != stands {
                    let _ = self.pressed(by, Press::Jump, |open| open.jump(stands));
                }
                return Err(refused);
            }
        };
        let started = self.presses_play(by.clone(), Begins::Anew);
        if let Err(why) = started {
            // Or it would be launched by whoever starts the song next.
            let _ = self.cancel(asked.number, by.clone());
            if line != stands {
                let _ = self.pressed(by, Press::Jump, |open| open.jump(stands));
            }
            return Err(cant(why));
        }
        let waiting = None;
        Ok(Asked { waiting, ..asked })
    }

    /// Where the music starts when a person launches a clip while nothing plays.
    fn bar_of_the_marker(&self) -> Ticks {
        let (map, at) = (self.stage.time_map(), self.stage.play_marker());
        let bar = map.bar_beat(at).bar;
        let line = map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
        line.unwrap_or(at)
    }

    /// Has the song play, stop or go elsewhere at a moment, as [`Stage::cue`]. It's heard, whoever asks for it.
    pub fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        let was_playing = self.stage.is_playing();
        let before = self.stage.now().song;
        let (who, is_person) = (ask.by.who.clone(), ask.person);
        let look = "Ask the person to look at the Mac's sound, and then try again";
        let cant = |why: String| Refused::Stage {
            wrong: why,
            fix: look.into(),
        };
        if !was_playing && acts.iter().any(|act| matches!(act, Act::Play { .. })) {
            self.can_start(look)?;
        }
        let asked = self.stage.cue(title, acts, ask)?;
        self.has_landed(asked.landed.as_ref());
        let turn = asked.landed.as_ref().and_then(|landed| landed.turn);
        if was_playing {
            self.hand_over();
            // Its player couldn't go there, so it has stopped.
            if turn.is_some_and(|turn| turn.is_playing) && !self.stage.is_playing() {
                let why = self.heard.as_ref().and_then(|heard| heard.refused.clone());
                return Err(cant(why.unwrap_or_else(|| "it can't play there".into())));
            }
            return Ok(asked);
        }
        self.turn += u64::from(turn.is_some());
        if self.stage.is_playing() {
            self.begin(before).map_err(cant)?;
            self.started_by = Some(who);
            self.wake();
        } else if is_person {
            self.what_rings_follows(vec![], asked.landed.as_ref());
        }
        Ok(asked)
    }

    /// The song plays from where it is, with the player that's there if that's right for it, or with a new one. If there can't be
    /// one it stands still, at `before`.
    fn begin(&mut self, before: Ticks) -> Result<(), String> {
        self.stopped_by = None;
        self.forgets_that_it_ended();
        self.stage.play();
        // What's for this very moment is in the player from its first sample, or what it takes the place of would be heard.
        while let Some(landed) = self.stage.land_whats_due_here() {
            self.has_landed(Some(&landed));
        }
        if !self.stage.is_playing() {
            // A cue that waited for this has stopped it right away. At its end it doesn't: it begins at its start.
            return Ok(());
        }
        // What players have ready is in it too.
        self.players_go_on();
        let now = self.stage.now();
        let next = Next {
            tick: now.song,
            running: now.running,
        };
        let went = match self.can_begin_again() {
            true => self.begin_again(),
            false => self.start_from(now.song, next),
        };
        match went {
            Ok(()) => self.paused = None,
            Err(_) => {
                self.as_one(|stage| {
                    stage.pause();
                    stage.jump(before);
                });
            }
        }
        went
    }

    /// Whether the player that's there can play on after a stop, so that echoes ring on. Another one gives a node
    /// that has failed another try.
    fn can_begin_again(&mut self) -> bool {
        // What's asked for in a pause is kept from the first sample of another player.
        let is_kept = |keeping: &mut Keeping| keeping.how_is_it().is == Is::Waiting;
        if !self.follows_at_once() || self.keeping.as_mut().is_some_and(is_kept) {
            return false;
        }
        let heard = self.heard.as_mut();
        heard.is_some_and(|heard| heard.off().is_empty())
    }

    /// The song begins again with the player that's there. It goes the way of a jump: it's heard as soon as one by hand is, and
    /// the stage's clock goes on from there.
    fn begin_again(&mut self) -> Result<(), String> {
        let piece = self.piece();
        let (now, played) = (self.stage.now(), self.stage.played());
        let Some(heard) = &mut self.heard else {
            return Err("there's nothing that could play on".into());
        };
        // Not before the player can take the plan, or the song would begin without its first moment.
        let at = heard.ready_by(piece).max(heard.free);
        let at = at.max(heard.stopped + BLOCK as i64);
        // The player's samples went on while the stage stood still.
        heard.since.0 += played - heard.in_stage(at);
        (heard.begins, heard.went) = (true, true);
        heard.by_hand = Some(ByHand {
            to: now.song,
            begins: Some(now.running),
            plan: None,
            taken: None,
        });
        if let (Moves::Speakers(speakers), PlayedBy::Device(device)) = (&self.moves, &heard.by) {
            device.song_begins(at - heard.early as i64 + heard.remote.late() as i64);
            speakers.go_on();
        }
        // Right on the tick, as for a new player.
        self.stage.jump(now.song);
        self.sounds_different(now.running);
        self.hand_over();
        match self.stage.is_playing() {
            true => Ok(()),
            // It was refused, and another player couldn't be made either.
            false => {
                let refused = self.heard.as_ref().and_then(|heard| heard.refused.clone());
                Err(refused.unwrap_or_else(|| "it couldn't go on".into()))
            }
        }
    }

    /// A cue has done this to the song while it plays, or its end has, and the player follows. It isn't there yet, because the stage is ahead
    /// of it, so it does that right on the sample it landed on.
    fn follow(&mut self, landed: &Landed, turn: Turn) {
        self.turn += 1;
        if turn.is_playing {
            // The next plan brings it there.
            self.sounds_different(landed.at.running);
            if let Some(heard) = &mut self.heard {
                heard.went = true;
            }
            return;
        }
        let map = self.stage.time_map();
        let at = self.heard.as_ref().map(|heard| {
            let course = (self.stage.course()).counted_from(heard.since, heard.rate.into(), map);
            course.sample_of(Ticks(landed.at.running.0 - heard.since.1.0), map)
        });
        self.stands_still(at);
        if landed.stopped_by.is_none() {
            self.notes_that_it_ended();
        }
    }

    /// The song has stopped, and nobody pressed Pause. The player stops on this sample of its own, or as soon as it can.
    fn stands_still(&mut self, at: Option<i64>) {
        self.stage.pause();
        self.stage.is_ahead_by(0);
        self.paused = Some(Instant::now());
        self.held.never_begin_late();
        if let Some(heard) = &mut self.heard {
            if heard.stops(at).is_err() {
                self.drops_its_player(); // it's silent without a player
            }
        }
        if let Moves::Speakers(speakers) = &self.moves {
            speakers.rest();
        }
    }

    /// A person has pressed something, and this does it. All of it is one entry in the log.
    fn pressed<T>(&mut self, by: By, press: Press, does: impl FnOnce(&mut Self) -> T) -> T {
        self.stage.is_pressed(by, press);
        self.a_person_went_first();
        let done = does(self);
        self.stage.press_is_over();
        done
    }

    /// Several things that the stage does as one. Nobody asked for them, unless it's for a press.
    fn as_one(&mut self, does: impl FnOnce(&mut Stage)) {
        let is_its_own = self.stage.does_itself();
        does(&mut self.stage);
        if is_its_own {
            self.stage.press_is_over();
        }
    }

    /// A person presses Play or Pause, or goes elsewhere: see [`Stage::a_person_went_first`]. It comes before that's done,
    /// because each of those lands what's due first.
    fn a_person_went_first(&mut self) {
        self.stage.a_person_went_first();
        self.keep_the_news();
    }

    /// Keeps what an agent has to be told. A person sees it in the window.
    fn keep_the_news(&mut self) {
        for news in self.stage.take_news() {
            if !is_for_agents(&news.what) || news.to == self.you.who {
                continue;
            }
            let is_early = matches!(news.what, Told::HeardEarly { .. });
            let is_back = matches!(news.what, Told::WaitsAgain { .. });
            // It's undone, and something else has the same value.
            if (is_early || is_back) && self.stage.song().undone_by(news.number).is_some() {
                continue;
            }
            let all = self.news.entry(news.to).or_default();
            if let Told::Moved { .. } = news.what {
                keep_the_move(all, news.number, news.what);
                continue;
            }
            // It names each of those that it ended.
            if let Told::AgentsStopped { yours, .. } = &news.what {
                all.retain(|(number, what)| {
                    let is_old = matches!(
                        what,
                        Told::HeardEarly { .. } | Told::WaitsAgain { .. } | Told::Moved { .. }
                    );
                    !(is_old && yours.cancelled.contains(number))
                });
            }
            let went_by = matches!(news.what, Told::WentBy { .. });
            // Each turn and undo of a knob makes the same change heard early again, and what became of it since says more.
            let is_over = is_early
                || matches!(
                    news.what,
                    Told::CameForward { .. }
                        | Told::Cancelled { .. }
                        | Told::VersionOpened { .. }
                        | Told::GaveWay { .. }
                );
            all.retain(|(number, what)| match what {
                _ if *number != news.number => true,
                Told::HeardEarly { .. } | Told::WaitsAgain { .. } => !(is_over || is_back),
                // What undid it was undone too.
                Told::Cancelled { .. } | Told::VersionOpened { .. } | Told::GaveWay { .. } => {
                    !(is_early || is_back)
                }
                Told::Moved { .. } => is_early || !(is_over || went_by),
                _ => true,
            });
            all.push((news.number, news.what));
        }
    }

    /// Whether there's something to tell this agent that ends a `wait`. That its change moved doesn't: the change still waits, and
    /// a person who jumps around would end one `wait` after another.
    ///
    /// Of what's here, only a change that the agent brought forward and undid itself has no words. That never ends a `wait` with
    /// nothing to say: it comes of the agent's own call, and the reply to that has taken it away already.
    pub(crate) fn has_to_tell(&mut self, who: &Who) -> bool {
        self.keep_the_news();
        let all = self.news.get(who);
        all.is_some_and(|all| {
            all.iter()
                .any(|(_, what)| !matches!(what, Told::Moved { .. }))
        })
    }

    /// What there is to tell this agent, once.
    pub(crate) fn told(&mut self, who: &Who) -> Vec<(u64, Told)> {
        self.keep_the_news();
        self.news.remove(who).unwrap_or_default()
    }

    /// Takes back something that's still waiting.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        let spares = self.spares_stay();
        let cancelled = self.stage.cancel(number, by)?;
        self.has_spares_back(spares);
        self.has_landed(cancelled.landed.as_ref());
        self.hand_over();
        Ok(cancelled)
    }

    /// Ends everything that agents have waiting or running: see [`Stage::stop_agents`]. The song plays on, whoever
    /// started it.
    pub fn stop_agents(&mut self, by: By) -> Result<StoppedAgents, Refused> {
        let spares = self.spares_stay();
        let stopped = self.stage.stop_agents(by)?;
        self.has_spares_back(spares);
        self.has_landed(stopped.landed.as_ref());
        self.hand_over();
        Ok(stopped)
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
            self.uses_may_differ = true; // the song may have stopped needing it meanwhile
        }
        let tempo = self.stage.tempo();
        let landed = self.stage.loaded(&files);
        self.has_landed(landed.as_ref());
        self.what_rings_goes_by(tempo, false);
        // Nothing lands if no edit waited for them, such as those that were in the song from the start. But now they sound.
        if is_new {
            self.sounds_different(self.stage.now().running);
            if let Some(heard) = &mut self.heard {
                heard.behind = true;
            }
        }
        self.hand_over();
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
            self.uses_may_differ = true;
        }
        if std::mem::take(&mut self.uses_may_differ)
            && let Some(reader) = &mut self.reader
        {
            let (song, sounding) = (self.stage.song().records(), self.stage.sound());
            let used = recordings::used(song, sounding, self.stage.recordings_to_come());
            reader.needs(&used);
            let memory = reader.memory().clone();
            self.sets_spares_aside(&used, &memory);
        }
        self.gives_up_old_plans();
        self.lets_go_of_what_was_read();
    }

    /// Whatever isn't used goes to the memory's spares.
    fn sets_spares_aside(&mut self, used: &[String], memory: &Memory) {
        let used: BTreeSet<&str> = used.iter().map(String::as_str).collect();
        let spares = self.recordings.files().filter(|file| !used.contains(file));
        let spares: Vec<String> = spares.map(String::from).collect();
        if spares.is_empty() {
            return;
        }
        for file in spares {
            if let Some((rate, sound)) = self.recordings.remove(&file) {
                memory.sets_aside(&file, rate, sound);
                self.spares.insert(file);
            }
        }
        self.translator.forgets_recordings(&self.recordings);
    }

    /// Before anything that can bring a sample back into the song. The stage is told which spares are gone, so what needs one of
    /// those waits until it's read again. The others stay as long as what this gives is kept.
    fn spares_stay(&mut self) -> Option<Still> {
        let reader = self.reader.as_mut().filter(|_| !self.spares.is_empty())?;
        let (still, went) = reader.memory().stays_still();
        for file in went {
            self.spares.remove(&file);
            reader.went(&file);
            self.stage.not_loaded(&file);
        }
        Some(still)
    }

    /// And right after it, before what has landed is planned: the song has back what it needs again.
    fn has_spares_back(&mut self, still: Option<Still>) {
        if still.is_none() || self.spares.is_empty() {
            return;
        }
        let back = self.named().filter(|file| self.spares.contains(*file));
        let back: BTreeSet<String> = back.map(String::from).collect();
        back.iter().for_each(|file| self.has_spare_back(file));
    }

    fn has_spare_back(&mut self, file: &str) {
        let back = (self.reader.as_ref()).and_then(|reader| reader.memory().takes_back(file));
        if let Some((rate, sound)) = back {
            self.recordings.add(file, rate, sound);
        }
        self.spares.remove(file);
    }

    /// A player keeps the recordings of its plan. Those of a sampler that has changed or gone ring out in the plan after it, so
    /// they're only free with another one, which may be long in coming, above all while the song stands still. If that's all that
    /// keeps a spare whose room is needed, the player gets one now. A tried note of a rack goes then too. Not with a device
    /// that's closed: it would take none.
    fn gives_up_old_plans(&mut self) {
        if self.spares.is_empty() && !self.guests.has_a_racks()
            || self.heard.is_none()
            || !self.follows_at_once()
        {
            return;
        }
        let plays = self.stage.is_playing();
        let (since, waits) = match plays {
            true => (self.gave_up, AGAIN),
            // Whoever needs the room doesn't wait that long, and only the note is cut.
            false if self.guests.has_a_racks() => (None, RINGS),
            false => (self.paused, RINGS),
        };
        let is_wanted = |reader: &Reader| reader.memory().was_wanted();
        if since.is_some_and(|since| since.elapsed() < waits)
            || !self.reader.as_ref().is_some_and(is_wanted)
        {
            return;
        }
        self.gave_up = Some(Instant::now());
        if self.guests.makes_way() {
            self.held.lets_go_of_guests();
        }
        if let Some(heard) = &mut self.heard {
            heard.behind = true;
        }
        if plays {
            self.sounds_different(self.stage.now().running);
            self.hand_over();
        } else {
            // If it can't, the player stays as it is and the room is taken.
            let _ = self.catches_up();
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
        let new = new.iter().map(|one| {
            // A private try can have it already, and then that's the one that's kept.
            let there = self.tried_sound(&one.file);
            let sound = there.map_or(&one.sound, |there| &there.sound);
            (&*one.file, one.rate, sound.clone())
        });
        let new: Vec<_> = new.collect();
        let cant: Vec<&str> = cant.iter().map(String::as_str).collect();
        self.arrive(new, &cant);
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

    /// One piece of working out what everything that's held waits for, as [`Stage::work_on_the_list`]. Before that, it looks on for
    /// what a person's held changes need, as [`Stage::looks_on`], and lands what it finds. But a recording that has been read
    /// goes before that: it would wait for it, and what's found without it says little. Says whether there's more.
    pub fn work_on_the_list(&mut self) -> bool {
        if self.stage.is_behind() && self.arrived.is_empty() {
            let landed = self.stage.looks_on();
            self.has_landed(landed.as_ref());
            self.hand_over();
            return true;
        }
        self.stage.work_on_the_list()
    }

    /// The copy that's sounding has changed, whatever made it do so. Everything that lands comes through here, or the
    /// translator would go on with what it knew.
    fn has_landed(&mut self, landed: Option<&Landed>) {
        let Some(landed) = landed else { return };
        self.uses_may_differ = true;
        self.translator.changed(self.stage.sound(), &landed.facts);
        if landed.stopped_by.is_some() {
            self.stopped_by = landed.stopped_by.clone();
        }
        let sound = self.stage.sound();
        let is_heard = landed.facts.iter().any(|fact| can_be_heard(sound, fact));
        if is_heard || !landed.settings.is_empty() || !landed.loops.is_empty() {
            self.sounds_different(landed.at.running);
        }
        // If it was paused, there's no player to follow it. Then whoever made it play starts one.
        if self.paused.is_some() || self.heard.is_none() {
            self.falls_behind(landed);
            self.is_told_to_what_rings(&hands::set_in(landed));
            // What was to start again does so with that Play, and whoever asked is still told how it went.
            self.starts_again(landed);
            return;
        }
        if let Some(heard) = &mut self.heard {
            let (song, sound) = (self.stage.song(), self.stage.sound());
            let audible = |number: &&u64| {
                let facts = song.change(**number).map(|change| &change.facts);
                facts.is_some_and(|facts| facts.iter().any(|fact| can_be_heard(sound, fact)))
            };
            heard.landed.extend(landed.edits.iter().filter(audible));
        }
        if let Some(heard) = self.heard.as_mut().filter(|_| !landed.afresh.is_empty()) {
            // Edits from just before it that aren't handed over yet come along. They can be a little late, but this can't be
            // early: what played before would be cut.
            heard.missing = Some((landed.at.running, landed.at.running));
            heard.afresh.extend(&landed.afresh);
        }
        if landed.goes_round {
            self.sounds_different(landed.at.running);
            if let Some(heard) = &mut self.heard {
                heard.goes_round = true;
            }
        }
        if landed.solo {
            self.solo_is_different(landed.at.running);
        }
        self.starts_again(landed);
        if let Some(turn) = landed.turn {
            self.follow(landed, turn);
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

    /// Puts a line in History that an agent has just saved a rack to the browser, which called it `rack`. It's no change: it has no
    /// number, and undo passes over it. The thread that saves the song writes it, and nothing waits for that. If it can't be
    /// written, the line is there all the same, and it's tried again.
    ///
    /// Call it once the rack itself is on disk, and only if the song it was saved from is still the one that's open.
    pub fn a_rack_was_saved(&mut self, who: &Who, rack: &str) {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let named = self.people.iter().find(|one| one.id == who.id());
        self.beside.add(BesideLine {
            after: self.newest(),
            date: since.map_or(0, |since| since.as_millis() as i64),
            who: who.clone(),
            name: named.map(|one| one.name.clone()),
            did: Did::SavedRack(rack.into()),
        });
        // It comes after the change it names.
        self.save_soon();
        if let Some(saver) = &mut self.saver {
            saver.save_beside(&self.beside);
        }
    }

    pub fn saving(&self) -> Saving {
        match self.saver.as_ref().map(|saver| saver.state().trouble) {
            None => self.closed.clone().unwrap_or(Saving::Never),
            Some(None) => Saving::Yes,
            Some(Some(why)) => Saving::Failing(why),
        }
    }

    /// What was wrong with it when it was opened, and what is now.
    pub fn troubles(&self) -> Vec<Trouble> {
        let mut all: Vec<Trouble> = self.notes.iter().map(|note| note.trouble).collect();
        if self.not_remembered.load(Ordering::Relaxed) {
            all.push(Trouble::NotRemembered);
        }
        // While the changes can't be saved either, that's told, and this would say that they are.
        let saves = self.saver.as_ref().map(Saver::state);
        if saves.is_some_and(|now| now.trouble.is_none() && now.warning.is_some()) {
            all.push(Trouble::NearlyFull);
        }
        all
    }

    /// The number of the song's newest change.
    fn newest(&self) -> u64 {
        let newest = self.stage.song().since(0).next_back();
        newest.map_or(0, |change| change.number)
    }

    /// Every window hears this, and only now.
    fn tells_once(&mut self, once: Once) {
        let number = self.once.as_ref().map_or(0, |(number, _)| *number);
        self.once = Some((number + 1, once));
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
        self.all_let_go();
        self.stops_saving_as();
        // It stops in the middle of a file.
        (self.reader, self.arrived) = (None, vec![]);
        let Some(mut saver) = self.saver.take() else {
            return Ok(());
        };
        saver.save_people(&self.known);
        // Before that: once it's closed nothing can be taken out of its folder.
        let tried = self.lose_tried_sounds();
        no_more_files(std::mem::take(&mut self.came), tried, self.works.as_ref());
        let went = saver.close(self.stage.song());
        // Or dawai could stop before it's written down that this is the song that was open last. That's on another thread.
        let until = Instant::now() + CLOSES;
        // And what there is of a new song that isn't whole yet goes.
        let waits = |song: &OpenSong| song.closing.strong_count() + song.saving_as.strong_count();
        while waits(self) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        if went.is_ok()
            && let Some(shelf) = &self.shelf
        {
            shelf.quits(self.calls_itself(), until);
        }
        let said = went.clone().err().map_or(Saving::Yes, Saving::Failing);
        self.closed = Some(said);
        went
    }

    /// From this running tick of the stage's on, what plays isn't the copy that's sounding.
    fn sounds_different(&mut self, from: Ticks) {
        self.next_bar = None;
        // Whatever lands while it's paused is in the player that the next Play makes.
        if let Some(heard) = self.heard.as_mut().filter(|_| self.stage.is_playing()) {
            let (first, last) = heard.missing.unwrap_or((from, from));
            heard.missing = Some((first.min(from), last.max(from)));
        }
    }

    /// The cables that are shut now because other tracks are soloed, for the copy that's sounding. **Every plan brings all of
    /// them, and so does a new player,** so a cable that's new is silent from its first sample, and nothing has to be asked
    /// for after a plan. A soloed track that isn't sounding doesn't count.
    fn shut_now(&self) -> BTreeSet<CableId> {
        let alone = self.stage.heard_alone();
        let shut = shut_all_but(self.stage.sound(), &alone);
        shut.into_iter().collect()
    }

    /// Other tracks are soloed from this running tick of the stage's on, and nothing else is different. The player is asked for
    /// just the cables that change, to be there right on that sample: the stage is ahead of it, so the fade is over by then.
    ///
    /// It can only be asked for cables its newest plan has, and it leaves the others out: the next plan says those. If
    /// there isn't room to ask for all of them, none is asked for, and a plan says everything instead of half a solo.
    ///
    /// **While a plan is owed or on its way, only what shuts is asked for,** and another plan opens the rest. What plays until
    /// then can have a cable where it was before an edit, and opening it there would let something through that's shut.
    fn solo_is_different(&mut self, from: Ticks) {
        let shut = self.shut_now();
        let map = self.stage.time_map();
        let Some(heard) = &mut self.heard else {
            return;
        };
        let changes = heard.shut.symmetric_difference(&shut);
        let changes: Vec<(CableId, bool)> = changes.map(|c| (*c, shut.contains(c))).collect();
        if changes.is_empty() {
            return;
        }
        let course = (self.stage.course()).counted_from(heard.since, heard.rate.into(), map);
        let at = course.sample_of(Ticks(from.0 - heard.since.1.0), map);
        let is_new = heard.missing.is_none() && heard.away.is_empty();
        let now = changes.iter().copied().filter(|(_, shut)| is_new || *shut);
        let now: Vec<_> = now.collect();
        let asked = heard.remote.shut_each(&now, engine::When::At(at));
        if asked {
            // Those that aren't open yet stay in here, in case the plan is refused.
            for (cable, is_shut) in &now {
                match is_shut {
                    true => heard.shut.insert(*cable),
                    false => heard.shut.remove(cable),
                };
            }
        }
        let asked = asked && now.len() == changes.len();
        // A plan that's owed anyway isn't for before this, or a cable it brings would be shut or open too early.
        if !asked || heard.missing.is_some() {
            let (first, last) = heard.missing.unwrap_or((from, from));
            heard.missing = Some((first.min(from), last.max(from)));
        }
    }

    /// Hands the player a plan with everything that has landed, if there's something it hasn't got. Every edit ends with this,
    /// and so does every wake-up. Says whether another plan is on its way or has got there, or was refused.
    ///
    /// The stage runs ahead of the sound, so the plan is there before its moment. If it isn't, or has to wait for another, it's
    /// a little late. The plan brings the song's place along, so the player and the stage are never apart after that.
    fn hand_over(&mut self) -> bool {
        self.players_go_on();
        self.look_at_tries();
        self.follows_the_tempo(None);
        let is_playing = self.stage.is_playing();
        let Some(heard) = self.heard.as_mut().filter(|_| is_playing) else {
            return false;
        };
        let news = heard.follow(&mut self.late);
        let Some((first, last)) = heard.missing else {
            return news;
        };
        let map = self.stage.time_map();
        let course = (self.stage.course()).counted_from(heard.since, heard.rate.into(), map);
        let ticks = |running: Ticks| Ticks(running.0 - heard.since.1.0);
        // It takes over where the last thing in it landed, so that this is right.
        let (from, last) = (ticks(first), ticks(last));
        // Whatever has landed since it began again is there from the start.
        let at = match heard.begins {
            true => course.began(),
            false => course.sample_of(last, map),
        };
        // A plan is only taken once the one before is over. So what lands just before something else, or on the same tick,
        // goes with that, a few milliseconds late, or the other would be late. That's an edit for now right before a bar, for
        // one. A jump, a loop or a launch isn't held back: it has to be right itself.
        let next = self.stage.next_moment();
        let next = next.map(|next| course.sample_of(ticks(next), map));
        let gap = heard.over_after(heard.remote.late());
        if !heard.went
            && !heard.goes_round
            && heard.afresh.is_empty()
            && next.is_some_and(|next| next >= at && next - course.sample_of(from, map) < gap)
        {
            return news;
        }
        // What isn't handed over yet goes with what lands next, or once there's room.
        let most = if at < heard.free { QUEUED } else { AWAY };
        if heard.away.len() >= most || !heard.remote.has_room() {
            return news;
        }
        let began = heard.since.1;
        let (plan, clips) = (self.plan(began), self.clips());
        let shut = self.shut_now();
        let says: Vec<CableId> = shut.iter().copied().collect();
        #[cfg(test)]
        let plan = plan.and_then(|plan| self.refuses.map_or(Ok(plan), |why| Err(why.into())));
        let sound = self.stage.sound();
        let Some(heard) = &mut self.heard else {
            return news;
        };
        let afresh = heard.afresh.iter();
        let afresh: Vec<usize> = afresh.filter_map(|t| place_in_plan(sound, *t)).collect();
        let anew: Vec<NodeId> = heard.anew.iter().copied().collect();
        let told = plan.and_then(|plan| {
            let time = plan.time.clone();
            let before = heard.remote.late();
            let number = match heard.begins {
                true => heard.remote.begin_again(plan, course, &says)?,
                false => {
                    let begin = (&afresh[..], &anew[..]);
                    (heard.remote).change_course_at(plan, (from, last), begin, &says, course)?
                }
            };
            Ok((number, time, before.max(heard.remote.late())))
        });
        match told {
            Ok((number, time, late)) => {
                let last = heard.away.back().map_or(&heard.time, |last| &last.time);
                let tempo = !time.has_the_tempo_of(last);
                (heard.missing, heard.refused) = (None, None);
                heard.told.is_told(*self.stage.course());
                heard.shut = shut;
                (heard.behind, heard.owes) = (false, false);
                // The plan is of everything that has landed, also what was refused before.
                heard.landed.clear();
                heard.afresh.clear();
                heard.anew.clear();
                self.tries.are_handed_over(number);
                self.guests.is_handed_over();
                (heard.goes_round, heard.begins) = (false, false);
                let goes = std::mem::take(&mut heard.went);
                if let Some(by_hand) = heard.by_hand.as_mut().filter(|_| goes) {
                    by_hand.plan.get_or_insert(number);
                }
                heard.away.push_back(Away {
                    number,
                    at,
                    tempo,
                    goes,
                    time,
                    clips,
                });
                heard.free = heard.free.max(at) + heard.over_after(late);
            }
            // What plays goes on as it was. The next thing that lands tries again.
            Err(why) => {
                // The song never does without its plan because of a sound that isn't in it.
                if self.guests.goes() {
                    self.held.lets_go_of_guests();
                    return self.hand_over();
                }
                (heard.missing, heard.refused) = (None, Some(why));
                heard.told.is_refused(self.stage.course());
                // Nothing plays yet, so it can begin with another player.
                if heard.begins {
                    let now = self.stage.now();
                    let next = Next {
                        tick: now.song,
                        running: now.running,
                    };
                    if self.start_from(now.song, next).is_ok() {
                        return true;
                    }
                }
                let Some(heard) = &self.heard else {
                    return true;
                };
                // But it can't go on somewhere else than the song is.
                if heard.went || heard.goes_round {
                    self.turn += 1;
                    self.stands_still(None);
                }
            }
        }
        self.tells_which_keys_are_up();
        true
    }

    /// Something has landed that the player couldn't take, so it's only heard from another Play. That's all the windows are
    /// told: any other edit is heard within a few hundredths of a second.
    fn cant_be_heard(&self) -> bool {
        let heard = self.heard.as_ref().filter(|_| self.stage.is_playing());
        heard.is_some_and(|heard| heard.refused.is_some())
    }

    /// The edits of this one that can't be heard because of that. Those of others aren't theirs to hear of.
    pub(crate) fn unheard(&self, who: &Who) -> Vec<u64> {
        let heard = self.heard.as_ref().filter(|_| self.cant_be_heard());
        let landed = heard.into_iter().flat_map(|heard| &heard.landed);
        let song = self.stage.song();
        let is_theirs = |number: &&u64| song.change(**number).is_some_and(|c| c.by.who == *who);
        landed.filter(is_theirs).copied().collect()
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

    /// Plays from where the song is, and it's heard. What plays already goes on.
    pub fn play(&mut self) -> Result<(), String> {
        self.plays_for(None, Begins::Here)
    }

    /// A person presses Play in the window.
    fn presses_play(&mut self, by: By, begins: Begins) -> Result<(), String> {
        let who = by.who.clone();
        self.pressed(by, Press::Play, |open| open.plays_for(Some(who), begins))
    }

    /// Why nothing comes out of the speakers, whoever starts the song.
    pub(crate) fn no_sound(&self) -> Option<String> {
        self.moves.silent_because()
    }

    /// See [`Speakers::still_opens`].
    pub(crate) fn still_opens(&self) -> Option<tools::StillOpens> {
        match &self.moves {
            Moves::Speakers(speakers) => speakers.still_opens(),
            Moves::Steps | Moves::Nothing => None,
        }
    }

    /// As [`can_play`](Self::can_play). `look` is what to do about it, unless the device is only still being opened: then
    /// there's nothing to look at.
    fn can_start(&self, look: &str) -> Result<(), Refused> {
        if self.still_opens().is_some() {
            return Err(Refused::Stage {
                wrong: STILL_OPENS.into(),
                fix: "Try again in a moment".into(),
            });
        }
        self.can_play().map_err(|wrong| Refused::Stage {
            wrong,
            fix: look.into(),
        })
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
                None => return Err(format!("{STILL_OPENS}. Try again in a moment")),
                Some(_) => None,
            },
        };
        match why {
            Some(why) => Err(format!("It can't play: {why}")),
            None => Ok(()),
        }
    }

    /// `who` starts it, if it stands still.
    fn plays_for(&mut self, who: Option<Who>, begins: Begins) -> Result<(), String> {
        self.can_play()?;
        if self.stage.is_playing() {
            return Ok(());
        }
        let stands = self.stage.now().song;
        match (begins, &who) {
            (Begins::AtTheMarker, Some(who)) => self.stage.goes_to_the_marker(who),
            (Begins::Anew, Some(who)) => self.stage.launches_anew(who),
            _ => {}
        }
        self.begin(stands)?;
        self.turn += 1;
        self.started_by = who;
        // What's due right after the start is with the player before it gets there.
        self.wake();
        Ok(())
    }

    /// The person pauses, until somebody plays it again. What still rings goes on. If the player can't take that, it's let go, so
    /// that a pause always works.
    pub fn pause(&mut self) -> Result<(), String> {
        self.wake();
        self.ends_tried_notes();
        if let Some(heard) = self.heard.as_mut().filter(|_| self.stage.is_playing()) {
            // Before what's next, because the device goes on meanwhile.
            let to = heard.goes_by_hand();
            let mut next = heard.next();
            if let Some(to) = to {
                // They went there and paused before it was heard. It stands where they want it, and what was launched stays
                // in step, because the running clock is still what was heard.
                next.tick = to;
            }
            let is_taken = heard.stops(None).is_ok();
            self.as_one(|stage| {
                stage.pause();
                stage.was_heard_to(next);
            });
            self.stage.is_ahead_by(0);
            self.paused = Some(Instant::now());
            self.turn += 1;
            if !is_taken {
                self.drops_its_player();
            }
            if let Moves::Speakers(speakers) = &self.moves {
                speakers.rest();
            }
        }
        // Also if an agent had just stopped it, or it had come to its end.
        self.stopped_by = None;
        self.forgets_that_it_ended();
        Ok(())
    }

    /// The player goes, and whatever still rings in it fades out in 5 ms, whichever node makes it. The next Play makes another,
    /// which has nothing in it. The song has to stand still. It's for another song that's opened, and for a player that can't
    /// take a stop. A person or an agent who wants something to end turns it down instead.
    pub fn drops_its_player(&mut self) {
        link::Dawai::levels(self); // they go with it, and so would a clip
        let heard = self.heard.take();
        if let Moves::Speakers(speakers) = &mut self.moves {
            speakers.let_go();
        } else if let Some(PlayedBy::Steps(player, _)) = heard.map(|heard| heard.by) {
            let left = Leaves::FADES;
            self.leaves = Some(Leaves { player, left });
        }
    }

    /// Goes to another place in the song. While it plays, the same player goes there, as with a cue's jump: what sounds is let
    /// go, and echoes ring on over it. It's heard as soon as an edit by hand is.
    pub fn jump(&mut self, to: Ticks) -> Result<(), String> {
        is_in_a_song(to)?;
        self.wake();
        if !self.stage.is_playing() {
            self.stage.jump(to);
            self.turn += 1;
            if let Some(heard) = &mut self.heard {
                // A note that's tried has the automation of where the song is now.
                heard.behind = true;
            }
            return Ok(());
        }
        if !self.follows_at_once()
            && let Some(heard) = &self.heard
        {
            let next = heard.next();
            self.start_from(to, next)?;
            self.turn += 1;
            // What waits for this very place, such as a launch for the bar that begins here, has to be in the player from
            // its first sample: this one can't be told in time, so it's made again with that in it.
            let mut came = false;
            while let Some(landed) = self.stage.land_whats_due_here() {
                self.has_landed(Some(&landed));
                came = true;
            }
            // What landed can have taken the song elsewhere, so it begins where the song is now.
            let now = self.stage.now();
            let begun = match came && self.stage.is_playing() {
                true => self.start(now.song, now.running),
                false => Ok(()),
            };
            // If it couldn't be made, the first one still gets what landed.
            self.wake();
            return begun;
        }
        self.turn += 1;
        let now = self.stage.now().running;
        self.stage.jump(to);
        self.sounds_different(now);
        if let Some(heard) = &mut self.heard {
            heard.went = true;
            // If it hasn't begun yet, it still hasn't.
            heard.by_hand = Some(ByHand {
                to,
                begins: heard.not_begun().map(|next| next.running),
                plan: None,
                taken: None,
            });
        }
        // What's for this very place comes with it, such as what waits for a bar when someone jumps onto one.
        while let Some(landed) = self.stage.land_whats_due_here() {
            self.has_landed(Some(&landed));
        }
        self.hand_over();
        match self.heard.as_ref().and_then(|heard| heard.refused.clone()) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Whether what plays takes a plan within a few hundredths of a second. It doesn't without a sound device, on one that
    /// doesn't run yet or has another rate, or once it has refused a plan. Then a jump makes another player.
    fn follows_at_once(&self) -> bool {
        let Some(heard) = self.heard.as_ref().filter(|heard| heard.refused.is_none()) else {
            return false;
        };
        match &self.moves {
            Moves::Speakers(speakers) => {
                matches!(speakers.state(), Some(State::Playing(device)) if device.rate == heard.rate)
            }
            _ => true,
        }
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
            let much = left.min(piece.len());
            // Before it's played, so that every new plan is there in time.
            landed.extend(self.run_ahead(much).0);
            self.tells_what_rings_again();
            self.what_rings_catches_up();
            self.tells_which_keys_are_up();
            // Without a player it stays silent.
            if let Some(heard) = &mut self.heard {
                if let PlayedBy::Steps(player, given) = &mut heard.by {
                    player.fill(&mut piece[..much]);
                    *given += much as i64;
                }
                heard.follow(&mut self.late);
            } else {
                piece[..much].fill([0.0; 2]);
            }
            self.leaves
                .take_if(|leaves| !leaves.add(&mut piece[..much]));
            take(&piece[..much]);
            left -= much;
        }
        self.say_how_far_ahead();
        Ok(landed)
    }

    /// Lets the stage go on to where it has to be, and hands over a plan for each moment that something lands on. `piece` is the
    /// most that's asked of the player at once, in its own samples. Also says whether there's anything new.
    ///
    /// **It runs ahead of the sound,** because a plan has to be there before its moment is played. So it's ahead of what the
    /// player has been asked for by the next piece, by the time it takes to make a plan, and by what a slide needs to be over in
    /// time. What nodes delay is played that much earlier, so the player is ahead of what's heard by that already. It never
    /// goes back: if it's further ahead than it has to be, it waits.
    fn run_ahead(&mut self, piece: usize) -> (Vec<Landed>, bool) {
        let Some(heard) = self.heard.as_ref().filter(|_| self.stage.is_playing()) else {
            return (vec![], false);
        };
        let to = heard.in_stage(heard.ready_by(piece));
        let to = self.stage.played().max(to);
        let (mut all, mut news) = (vec![], false);
        while let Some(landed) = self.stage.play_to_next(to) {
            // What came before it goes to the player first, or it would wait for the plan with this in it.
            self.follows_the_tempo(Some(landed.at.sample));
            self.has_landed(Some(&landed));
            self.hand_over();
            all.push(landed);
            news = true;
        }
        news |= self.hand_over();
        (all, news)
    }

    /// So that people and agents are told how long it is until something is heard, and not until it lands.
    fn say_how_far_ahead(&mut self) {
        if let Some(heard) = self.heard.as_ref().filter(|_| self.stage.is_playing()) {
            let now = heard.given() + heard.early as i64 - heard.remote.late() as i64;
            let ahead = self.stage.played() - heard.in_stage(now);
            self.stage.is_ahead_by(ahead);
        }
    }

    /// Whether the song's clock moves by itself now, so that [`wake`](Self::wake) has to be called every few milliseconds.
    pub fn moves_by_itself(&self) -> bool {
        matches!(self.moves, Moves::Speakers(_)) && self.stage.is_playing()
    }

    /// Whether a waveform is on its way, for a window to be told of.
    pub(crate) fn is_drawing(&self) -> bool {
        self.guests.is_drawing()
    }

    /// Whether the clock only moves when it's asked to.
    pub(crate) fn moves_by_hand(&self) -> bool {
        !matches!(self.moves, Moves::Speakers(_))
    }

    /// Whether [`wake`](Self::wake) still has something to do every few milliseconds: while the song plays, and for a moment after.
    pub fn needs_waking(&self) -> bool {
        let comes_back = || {
            let heard = self.heard.as_ref();
            let waits = self.paused.is_some_and(|since| since.elapsed() < COME_BACK);
            waits && heard.is_some_and(|heard| heard.remote.has_some_away())
        };
        self.moves_by_itself()
            || self.runs.is_busy()
            || self.owes_what_rings()
            || self.owes_what_rings_a_plan()
            || self.owes_a_key()
            || matches!(self.moves, Moves::Speakers(_)) && comes_back()
    }

    /// Goes on from what the device has been given by now, and lands what's due on the way. However late it's called, nothing
    /// is skipped. It comes before anything else that's asked or done, because each of those can take some 20 ms.
    /// Says whether there's anything new, apart from the time.
    ///
    /// Plans are handed over from here too, and what the player has finished with is freed.
    pub fn wake(&mut self) -> bool {
        if !self.moves_by_itself() {
            let mut news = false;
            if self.runs.is_busy() {
                // What the windows are told of players.
                let players = |stage: &Stage| (stage.given(), stage.players());
                let before = players(&self.stage);
                self.players_go_on();
                news = players(&self.stage) != before;
            }
            // What still rings goes on, and what's done with is freed.
            if let Some(heard) = &mut self.heard {
                heard.follow(&mut self.late);
            }
            self.tells_what_rings_again();
            self.what_rings_catches_up();
            self.tells_which_keys_are_up();
            return news;
        }
        self.tells_which_keys_are_up();
        let (_, mut news) = self.run_ahead(self.piece());
        self.say_how_far_ahead();
        if !self.stage.is_playing() {
            // A cue has just stopped it, or its end has, so nothing may begin below.
            return news;
        }
        let (Moves::Speakers(speakers), Some(heard)) = (&mut self.moves, &self.heard) else {
            return news;
        };
        speakers.tidy();
        let is_heard = heard.next().running;
        if self.next_bar.is_none_or(|bar| is_heard >= bar) {
            // The windows are told which bars come next.
            news |= self.next_bar.is_some();
            let next = self.stage.next_bars(1);
            // Right on a bar line it's the one after that.
            let next = next.first().map(|bar| match bar.running <= is_heard {
                true => Ticks(bar.running.0 + bar.long.0),
                false => bar.running,
            });
            // Nothing comes after a stop, and that's news by itself.
            self.next_bar = Some(next.unwrap_or(Ticks(i64::MAX)));
        }
        // It waits in silence on a device with another rate, until there's a player for that.
        let device = speakers.state().and_then(|state| state.device());
        // One that was cut from another thread is silent: dawai is being quit.
        if let Some(device) = device
            && device.rate != heard.rate
            && !speakers.is_let_go()
            && self.cant_play != Some(device.rate)
        {
            // If the song has gone elsewhere and that isn't heard yet, it begins there.
            let now = self.stage.now();
            let next = match heard.goes_elsewhere() {
                true => Next {
                    tick: now.song,
                    running: now.running,
                },
                false => heard.next(),
            };
            self.cant_play = match self.start_from(self.stage.goes_on_from(next.tick), next) {
                Ok(()) => None,
                // Making a plan takes a while, so it isn't tried again and again.
                Err(_) => Some(device.rate),
            };
            news = true;
        }
        news
    }

    /// The most the sound device has asked for at once. In steps nothing is asked for before it's known.
    fn piece(&self) -> usize {
        match &self.moves {
            Moves::Speakers(speakers) => speakers.numbers().most as usize,
            _ => 0,
        }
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

    /// Another player from this place on. `heard` is the first tick that nobody has heard of what played before. The stage was
    /// ahead of that, so it goes back there first, and nothing that's counted from it, such as a launched clip, gets out of step.
    /// If the player can't be made, nothing changes.
    fn start_from(&mut self, at: Ticks, heard: Next) -> Result<(), String> {
        self.start(at, heard.running)?;
        self.as_one(|stage| {
            stage.was_heard_to(heard);
            // The player starts right on the tick, so the stage does too, and not a part of a tick before it.
            stage.jump(at);
        });
        // It was made with the tempo as it is, so it has all of these.
        self.stage.take_moves(None);
        Ok(())
    }

    /// A new player, with everything that has landed so far. It begins right with the song: what nodes delay is left off,
    /// as in a render. `running` is what the stage's running clock says then. The stage isn't there yet.
    fn start(&mut self, at: Ticks, running: Ticks) -> Result<(), String> {
        self.new_player(at, running, false)
    }

    /// `stands`: it's for a tried note, so the song stands still in it.
    fn new_player(&mut self, at: Ticks, running: Ticks, stands: bool) -> Result<(), String> {
        self.guests.has_another_player();
        let (plan, clips) = (self.plan(running)?, self.clips());
        let time = plan.time.clone();
        let rate = self.rate();
        // As the stage will have it once it's there too.
        let since = (self.stage.played(), running);
        let course = self.stage.course_from(at, running);
        // The player refuses what the song never goes round, such as what's too short.
        let round = course.goes_round();
        // What's shut is so before the first sample: `fill` below plays some already.
        let shut = self.shut_now();
        let says: Vec<CableId> = shut.iter().copied().collect();
        let ready = Ready::new(plan, rate)?.with_shut(&says);
        let make = if stands {
            Player::standing
        } else {
            Player::new
        };
        let (mut player, mut remote) = make(ready, Start { at, round })?;
        if course.is_moved() && !stands {
            remote.goes_by(course.counted_from(since, rate.into(), self.stage.time_map()));
        }
        let early = player.late();
        player.fill(&mut vec![[0.0; 2]; early]);
        remote.watch(&self.watched);
        let by = match &mut self.moves {
            Moves::Speakers(speakers) => PlayedBy::Device(speakers.play(player, rate)?),
            _ => PlayedBy::Steps(Box::new(player), 0),
        };
        // The player before takes its levels with it, and a clip that nobody has looked at yet.
        link::Dawai::levels(self);
        self.heard = Some(Heard {
            by,
            remote,
            failures: self.failures,
            rate,
            start: at,
            since,
            early,
            time,
            clips,
            missing: None,
            afresh: BTreeSet::new(),
            anew: BTreeSet::new(),
            went: false,
            goes_round: false,
            begins: false,
            by_hand: None,
            away: VecDeque::new(),
            free: 0,
            stopped: 0,
            was_free: 0,
            refused: None,
            behind: false,
            owes: false,
            shut,
            landed: vec![],
            told: tempo::Told::from(course),
        });
        self.tries.has_another_player();
        self.held.are_gone();
        self.guests.is_handed_over();
        if stands {
            self.paused = Some(Instant::now());
        }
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
            since: heard.since.0,
            courses: heard.told.courses(),
            time: self.stage.time_map().clone(),
        })
    }

    /// All of it from the start, to be played or written to a file by whoever asks, on any thread. It touches nothing
    /// that's playing. It's the copy that's sounding: what's still waiting to land isn't in it.
    pub fn to_render(&self) -> Render {
        Render {
            song: self.stage.sound().clone(),
            recordings: self.recordings.clone(),
            what: What::Song,
            rate: RATE,
            before_levels: false,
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
            rate: RATE,
            before_levels: false,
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

    /// Where files are made of songs. It's started for the first one, and lets them wait for this song's renders.
    pub fn exports(&mut self) -> Result<Exports, String> {
        if let Some(exports) = &self.exports {
            return Ok(exports.clone());
        }
        let exports = Exports::start(self.renders()?)?;
        self.exports = Some(exports.clone());
        Ok(exports)
    }

    /// Before dawai ends: what isn't finished leaves no file, and nothing is measured any more. It waits two seconds at most
    /// for all of it.
    pub(crate) fn stop_long_work(&mut self) {
        let latest = Instant::now() + STOPS;
        if let Some(measurements) = &mut self.measurements {
            measurements.forget();
        }
        if let Some(exports) = &self.exports {
            exports.stop();
        }
        if let Some(measurements) = &self.measurements {
            measurements.is_over_by(latest);
        }
    }

    pub(crate) fn works(&mut self) -> Result<Renders, String> {
        if let Some(works) = &self.works {
            return Ok(works.clone());
        }
        let works = Renders::start("slow edits")?;
        self.works = Some(works.clone());
        Ok(works)
    }

    /// Nothing ever waits for this one: not hits, not another song, and not quitting.
    pub(crate) fn reads_files(&mut self) -> Result<Renders, String> {
        if let Some(reads) = &self.reads_files {
            return Ok(reads.clone());
        }
        let reads = Renders::start("files for edits")?;
        self.reads_files = Some(reads.clone());
        Ok(reads)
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
        let Some(sample) = self.stage.song().records().get(sample) else {
            return self.has_tried(sample);
        };
        let file = sample.get("file").and_then(|file| file.text());
        file.is_some_and(|file| self.recordings.has(file))
    }

    /// What plays from here on, for a player that began when the stage's running clock said `began`.
    /// The copy that's sounding, with what's performed, and behind it the sound that somebody tries, if there is one.
    fn plan(&mut self, began: Ticks) -> Result<engine::Plan, String> {
        self.guest_may_go();
        let performed = self.stage.performed(began);
        let sound = self.stage.sound();
        let mut plan = (self.translator).plan(sound, &performed, &self.recordings)?;
        self.guests.put_in(&mut plan, sound)?;
        Ok(plan)
    }

    /// The clips that play, and from where in the song to where. One that was launched plays wherever the song is.
    fn clips(&self) -> Vec<(Id, Ticks, Ticks)> {
        let playing = self.stage.performed(Ticks(0)).tracks;
        let clips = self.stage.sound().of(Kind::Clip);
        let place = clips.filter_map(|(id, clip)| {
            let plays = playing.get(&clip.owner()?).copied().unwrap_or_default();
            match plays {
                Plays::Timeline => {
                    let (from, to) = self.stage.sound().plays_at(id)?;
                    Some((id, from, to))
                }
                Plays::Clip { clip, .. } if clip == id => {
                    Some((id, Ticks(i64::MIN), Ticks(i64::MAX)))
                }
                Plays::Clip { .. } | Plays::Nothing => None,
            }
        });
        place.collect()
    }

    /// Cuts what plays from any thread, also while this one is busy or hangs. Nothing without a sound device.
    pub(crate) fn cut_from_anywhere(&self) -> Option<speakers::Cut> {
        match &self.moves {
            Moves::Speakers(speakers) => Some(speakers.cut()),
            _ => None,
        }
    }

    /// Quiet at once and for good, after a fault: it cuts what plays in 5 ms and lets go of the sound device. It reads nothing of
    /// the song, which can be half changed.
    pub(crate) fn cut(&mut self) {
        if let Moves::Speakers(speakers) = &mut self.moves {
            speakers.let_go();
        }
        self.close_speakers();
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
    /// it's paused, that's the first one after the next Play. It has the level in it and how that rises. [`how_are_you`](Self::how_are_you) says how it goes. Only for tests, so only while dawai is muted.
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

    /// Whether what's played comes out of the speakers.
    fn is_aloud(&self) -> bool {
        matches!(&self.moves, Moves::Speakers(speakers) if !speakers.is_muted())
    }

    /// The stage's running tick that's heard now. The stage itself is ahead of that while it plays.
    pub(crate) fn heard_up_to(&self) -> Ticks {
        match self.heard.as_ref().filter(|_| self.stage.is_playing()) {
            Some(heard) => heard.next().running,
            None => self.stage.now().running,
        }
    }

    /// What's sounding now.
    pub fn sounding(&self) -> Sounding {
        let is_playing = self.stage.is_playing();
        let (at, time, clips) = match self.heard.as_ref().filter(|_| is_playing) {
            Some(heard) => (heard.next().tick, &heard.time, &heard.clips[..]),
            None => (self.stage.now().song, self.stage.time_map(), &[][..]),
        };
        let here = |clip: &&(Id, Ticks, Ticks)| (clip.1..clip.2).contains(&at);
        Sounding {
            is_playing,
            is_heard: is_playing && self.is_aloud(),
            at,
            place: time.bar_beat(at),
            clips: clips.iter().filter(here).map(|clip| clip.0).collect(),
        }
    }

    /// Whether nothing waits any more, so that the copy that's sounding is the song.
    pub fn has_everything_landed(&self) -> bool {
        self.stage.waiting().is_empty()
    }

    /// The nodes that went wrong while they played, and are still switched off because of it.
    pub(crate) fn off(&mut self) -> Vec<Off> {
        let heard = self.heard.as_mut();
        heard.map_or(vec![], Heard::off)
    }

    /// Looks which nodes are off because they failed. Says whether that's news. Each failure has a number, one higher each time while
    /// this song is open, so one that's started again and fails at once is news too.
    pub fn looks_what_failed(&mut self) -> bool {
        let mut now: Vec<link::Failed> = vec![];
        if let Some(heard) = &mut self.heard {
            let before = heard.failures;
            for (failed, nth) in heard.remote.off_by_number() {
                let Some(node) = song_id(failed.node) else {
                    continue; // of a sound that somebody only tries
                };
                let nth = before + nth;
                self.failures = self.failures.max(nth);
                // Several that dawai had added to one track are that track.
                match now.iter_mut().find(|one| one.node == node) {
                    Some(one) => one.nth = nth,
                    None => now.push(link::Failed { node, nth }),
                }
            }
        }
        let is_new = now != self.failed;
        self.failed = now;
        is_new
    }

    pub fn how_are_you(&mut self) -> Health {
        let off = self.off();
        let speakers = match &self.moves {
            Moves::Speakers(speakers) => Some(speakers),
            _ => None,
        };
        let numbers = speakers.map(Speakers::numbers);
        // Those that came with nothing to hear don't matter to anyone.
        let part =
            |longest: speakers::Longest| longest.took.as_secs_f64() / longest.allowed.as_secs_f64();
        Health {
            is_saved: self.is_saved(),
            saving: self.saving(),
            notes: {
                let warning = self.saver.as_ref().and_then(|s| s.state().warning);
                let notes = self.notes.iter().map(|note| note.says.clone());
                notes.chain(warning).collect()
            },
            off,
            recordings: self.recordings(),
            refused: self.heard.as_ref().and_then(|heard| heard.refused.clone()),
            device: speakers.and_then(Speakers::state),
            dropouts: numbers.map(|n| n.dropouts.saturating_sub(n.early_dropouts)),
            overloads: numbers.and_then(|n| Some(n.overloads?.saturating_sub(n.early_overloads?))),
            longest_wait: numbers.and_then(|n| n.longest).map(part),
            memory_reserved: numbers.and_then(|n| n.memory),
            busy: numbers.map(|_| self.is_busy()),
            late: self.late,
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
    fn follow(&mut self, late: &mut Late) -> bool {
        self.remote.tidy();
        let away = self.away.len();
        while let Some((number, at)) = self.remote.landed() {
            while let Some(plan) = self.away.pop_front_if(|plan| plan.number <= number) {
                // It's asked for on a sample, and one that's there before its block is taken right on it.
                if at > plan.at {
                    late.plans += 1;
                    late.tempos += u64::from(plan.tempo);
                    let by = Duration::from_secs_f64((at - plan.at) as f64 / f64::from(self.rate));
                    if plan.at >= self.was_free {
                        late.most = late.most.max(by);
                    }
                }
                if let Some(by_hand) = self
                    .by_hand
                    .as_mut()
                    .filter(|b| b.plan == Some(plan.number))
                {
                    by_hand.taken = Some(at);
                }
                self.was_free = at + self.over_after(self.remote.late());
                (self.time, self.clips) = (plan.time, plan.clips);
            }
        }
        self.away.len() < away
    }

    /// The song stops, on this sample or as soon as it can. What was still to be asked of the player isn't any more, because the
    /// next plan has everything.
    fn stops(&mut self, at: Option<i64>) -> Result<(), String> {
        match at {
            Some(at) => self.remote.stop_at(at),
            None => self.remote.stop(),
        }?;
        self.stopped = at.unwrap_or(0);
        // The plan that was owed isn't coming, and one on its way may be for a moment that isn't either.
        self.behind = self.missing.is_some() || !self.away.is_empty();
        // An edit can have landed right before, or on the very moment of the stop.
        self.owes = !self.landed.is_empty();
        (self.missing, self.by_hand) = (None, None);
        (self.went, self.goes_round, self.begins) = (false, false, false);
        self.afresh.clear();
        self.anew.clear();
        Ok(())
    }

    /// The nodes that failed and are still off. One that begins anew in a plan is no longer in it once that's handed over.
    fn off(&mut self) -> Vec<Off> {
        let off = self.remote.off().into_iter();
        off.filter_map(Off::of_the_song).collect()
    }

    /// The first of its samples that a plan made now can be there for, if this many are asked for at once at most.
    fn ready_by(&self, piece: usize) -> i64 {
        let ready = match self.by {
            // Nothing else happens in between.
            PlayedBy::Steps(..) => 0.0,
            PlayedBy::Device(_) => READY.as_secs_f64() * f64::from(self.rate),
        };
        // It plays whole blocks, and can be up to one further than it was asked for. And it takes a plan before its moment.
        let more = piece + BLOCK + self.remote.early();
        self.given() + self.early as i64 + more as i64 + ready as i64
    }

    /// The song has gone elsewhere, and the player isn't there yet.
    fn goes_elsewhere(&self) -> bool {
        self.went || self.away.iter().any(|plan| plan.goes)
    }

    /// Where a person had the song go, if that isn't heard yet.
    fn goes_by_hand(&self) -> Option<Ticks> {
        self.not_there().map(|by_hand| by_hand.to)
    }

    fn not_there(&self) -> Option<&ByHand> {
        let by_hand = self.by_hand.as_ref()?;
        let heard = self.given() + self.early as i64 - self.remote.late() as i64;
        let is_heard = by_hand.taken.is_some_and(|taken| heard > taken);
        (!is_heard).then_some(by_hand)
    }

    /// Where the song begins again, if that isn't heard yet.
    fn not_begun(&self) -> Option<Next> {
        let by_hand = self.not_there()?;
        Some(Next {
            tick: by_hand.to,
            running: by_hand.begins?,
        })
    }

    /// How long after a plan's moment the next one can have its own: it's taken a little before that, and only once the one
    /// before is over everywhere. That's looked at once a block. `late` is what the nodes delay.
    fn over_after(&self, late: usize) -> i64 {
        (late + 2 * BLOCK + self.remote.early()) as i64
    }

    /// How many samples of it have been asked for since it began.
    fn given(&self) -> i64 {
        match &self.by {
            PlayedBy::Steps(_, given) => *given,
            PlayedBy::Device(device) => device.samples(),
        }
    }

    /// The first tick that hasn't been heard, and the stage's running tick then.
    fn next(&self) -> Next {
        if let Some(next) = self.not_begun() {
            return next;
        }
        let next = match &self.by {
            // Its first block is played before anybody hears it.
            PlayedBy::Device(device) if device.samples() == 0 => Next {
                tick: self.start,
                running: Ticks(0),
            },
            _ => self.remote.next(),
        };
        Next {
            running: Ticks(self.since.1.0 + next.running.0),
            ..next
        }
    }

    /// The stage's sample on which this many of the player's have been played.
    fn in_stage(&self, sample: i64) -> i64 {
        self.since.0 + (sample as f64 * f64::from(RATE) / f64::from(self.rate)).ceil() as i64
    }
}

/// Where a person's Play begins, and with what.
#[derive(Clone, Copy)]
enum Begins {
    /// Every clip that's launched begins at its top with the song.
    AtTheMarker,
    /// Where the song stands, and clips go on where they were.
    Here,
    /// Where the song stands, with clips from their top.
    Anew,
}

/// Whether a song can have this place.
fn is_in_a_song(at: Ticks) -> Result<(), String> {
    if at < Ticks(0) {
        return Err("the song has nothing before its start".into());
    }
    match at > Ticks(song::LONGEST) {
        true => Err("no song is that long".into()),
        false => Ok(()),
    }
}

/// What a window needs.
impl link::Dawai for OpenSong {
    fn chooses(&mut self, what: Option<link::Chosen>) {
        self.chosen = what.map(|what| (what, Instant::now()));
    }

    fn takes_file(
        &mut self,
        line: u64,
        name: &str,
    ) -> Result<Box<dyn link::TakesFile>, link::NotTaken> {
        let fresh = self.takes_in("files")?;
        let came = Arc::<Came>::default();
        self.came.insert(line, came.clone());
        Ok(Box::new(FromWindow::new(name, fresh, came)))
    }

    fn takes_rack(
        &mut self,
        line: u64,
        saved: u64,
        instead: Option<Id>,
    ) -> Result<Box<dyn link::BringsRack>, link::NotTaken> {
        let comes = self.rack_comes(saved, instead.map(|track| (track, &[][..])))?;
        self.came.insert(line, comes.came.clone());
        Ok(Box::new(comes))
    }

    fn fits(
        &mut self,
        of: stage::levels::ToFit,
        until: Instant,
    ) -> Option<stage::levels::Measuring> {
        Some(self.fits(of, until))
    }

    fn racks(&self, known: u64) -> Option<(u64, link::RacksNow)> {
        self.racks.as_ref()?.now(known)
    }

    fn versions(&self, known: u64) -> Option<(u64, link::VersionsNow)> {
        self.versions_for_windows(known)
    }

    fn brought(&self, line: u64) -> Option<link::Brought> {
        Some(match self.came.get(&line)?.one.get()? {
            CameIn::File(one) => {
                link::Brought::File(tools::sample_of(one, self.stage.song().records()))
            }
            CameIn::Rack(rack, _) => link::Brought::Rack(rack.clone()),
        })
    }

    fn file_goes(&mut self, line: u64) {
        let came = self.came.remove(&line);
        // It can be many megabytes, so it's let go of elsewhere.
        if let Ok(works) = self.works() {
            works.ask(move || drop(came));
        }
    }

    fn edit_with(
        &mut self,
        steps: Vec<Step>,
        ask: Ask,
        file: u64,
    ) -> Result<Option<Asked>, Refused> {
        let came = self.came.get(&file).cloned();
        let all = match came.as_ref().and_then(|came| came.one.get()) {
            Some(CameIn::File(one)) => std::slice::from_ref(one),
            Some(CameIn::Rack(_, all)) => all,
            None => &[],
        };
        let new: Vec<&BroughtIn> = all.iter().map(|one| &one.new).collect();
        self.edit_with(steps, ask, &new)
    }

    fn not_loaded(&self) -> Vec<(Id, link::NotHere)> {
        use link::NotHere;
        use recordings::State;
        let all = self.recordings().into_iter();
        let all = all.filter_map(|(id, state)| {
            let why = match state {
                State::Loaded => return None,
                State::Loading => NotHere::Loading,
                State::Missing => NotHere::Missing,
                State::CantBeRead(why) => NotHere::CantBeRead(why),
                State::DoesntFit(Full { needs, used, limit }) => {
                    NotHere::DoesntFit { needs, used, limit }
                }
            };
            Some((id, why))
        });
        all.collect()
    }

    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.edit_in_a_window(steps, ask)
    }

    fn turns(&mut self, all: Vec<Step>, ask: Ask) -> Result<(), Refused> {
        self.hand_turns(all, ask)
    }

    fn lets_go(&mut self, all: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.hand_lets_go(all, ask)
    }

    fn gives_up(&mut self, all: Vec<(Id, String)>, ask: Ask) {
        self.hand_gives_up(&all, &ask);
    }

    fn turns_the_tempo(&mut self, to: f64, who: &Who) {
        self.turns_the_tempo(to, who);
    }

    fn lets_go_of_the_tempo(&mut self, who: &Who) {
        self.lets_go_of_the_tempo(who);
    }

    fn gives_the_tempo_back(&mut self, who: &Who) -> bool {
        self.gives_the_tempo_back(who)
    }

    fn records(&mut self, on: bool, by: By) -> Result<RecordingOver, Refused> {
        self.records(on, by)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.undo(number, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.cancel(number, by)
    }

    fn stop_agents(&mut self, by: By) -> Result<StoppedAgents, Refused> {
        self.stop_agents(by)
    }

    fn would_press(&mut self, press: &KeepPress) -> Result<Keep, CantKeep> {
        self.would_press(press)
    }

    fn keep(&mut self, press: &KeepPress, ask: Ask) -> Result<(Keep, Asked), NotKept> {
        self.keep(press, ask)
    }

    fn try_note(&mut self, by: (u64, u64), note: TryNote) -> Result<Option<Silent>, String> {
        self.tries_a_note(by, note)
    }

    fn try_sound(
        &mut self,
        by: (u64, u64),
        sound: link::TrySound,
    ) -> Result<Option<Silent>, String> {
        self.tries_a_sound(by, sound)
    }

    fn try_in_folder(&mut self, by: (u64, u64), sound: link::TryInFolder) -> Result<(), String> {
        self.tries_in_folder(by, sound)
    }

    fn try_rack(&mut self, by: (u64, u64), rack: link::TryInFolder) -> Result<(), String> {
        self.tries_a_rack(by, rack)
    }

    fn tried_in_folder(&mut self) -> Vec<link::TriedInFolder> {
        self.what_came_from_folders()
    }

    fn waveforms(&mut self) -> Vec<((u64, u64), link::Waveform)> {
        self.guests.waveforms()
    }

    fn let_go_note(&mut self, by: (u64, u64)) {
        self.lets_go_of_a_note(by);
    }

    fn lets_go_of_notes(&mut self, line: u64) {
        self.lets_go_of_notes_by(line);
    }

    fn still_opens(&self) -> bool {
        self.still_opens().is_some()
    }

    fn play(&mut self, goes_on: bool, by: By) -> Result<(), String> {
        let begins = match goes_on {
            true => Begins::Here,
            false => Begins::AtTheMarker,
        };
        self.presses_play(by, begins)
    }

    fn moves_the_play_marker(&mut self, to: Ticks) -> Result<(), String> {
        is_in_a_song(to)?;
        self.stage.moves_the_play_marker(to);
        Ok(())
    }

    fn pause(&mut self, by: By) -> Result<(), String> {
        self.pressed(by, Press::Pause, Self::pause)
    }

    fn jump(&mut self, to: Ticks, by: By) -> Result<(), String> {
        self.pressed(by, Press::Jump, |open| open.jump(to))
    }

    fn volume(&self) -> link::Volume {
        let Moves::Speakers(speakers) = &self.moves else {
            return link::Volume {
                db: Some(crate::launch::QUIET),
                has_no_sound: true,
                ..link::Volume::default()
            };
        };
        link::Volume {
            db: Some(speakers.level()).filter(|db| db.is_finite()),
            was_moved: speakers.was_turned(),
            is_muted: speakers.is_muted(),
            has_no_sound: false,
        }
    }

    /// While the song plays the device is in use, and `wake` would have it closed in a long rest.
    fn a_person_is_here(&mut self) {
        if let Moves::Speakers(speakers) = &self.moves
            && !self.stage.is_playing()
        {
            speakers.wake();
        }
    }

    /// Also while it's muted: that's the last step, so it can be measured what would be heard.
    fn turns_the_volume(&mut self, to: Option<f32>) {
        if let Moves::Speakers(speakers) = &mut self.moves {
            speakers.turn(to.unwrap_or(f32::NEG_INFINITY));
        }
    }

    fn performs(
        &mut self,
        title: &str,
        acts: Vec<Act>,
        when: Option<When>,
        by: By,
    ) -> Result<Asked, Refused> {
        self.performs(title, acts, when, by)
    }

    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.cue(title, acts, ask)
    }

    fn run(&self) -> u64 {
        self.run
    }

    fn opened(&self) -> link::Opened<'_> {
        let one = self.opened_by.as_ref();
        link::Opened {
            by: one.map(|one| match one.is_person {
                true => "You",
                false => &one.name,
            }),
            before: one.map(|one| one.before.as_str()),
            song: self.number(),
            notes: &self.notes,
            at_version: self.at_version,
        }
    }

    fn playback(&self) -> link::Playback {
        let now = self.sounding();
        // As it's heard, like the place.
        let running = self.heard_up_to();
        link::Playback {
            is_playing: now.is_playing,
            turn: self.turn,
            at: now.at,
            running,
            back: self.stage.goes_back(running).filter(|_| now.is_playing),
            tempo: self.heard_tempo(),
            unheard: self.cant_be_heard(),
            is_heard: now.is_heard,
            by: self.started_by.clone().filter(|_| now.is_playing),
            stopped_by: self.stopped_by.clone().filter(|_| !now.is_playing),
            has_ended: self.ended.is_some() && !now.is_playing,
        }
    }

    fn levels(&mut self) -> Vec<(Id, [f32; 2])> {
        let Some(heard) = &mut self.heard else {
            return vec![];
        };
        let records = self.stage.sound();
        let levels = heard.remote.levels().into_iter();
        let track = |node| records.get(song_id(node)?)?.owner();
        let levels: Vec<_> = levels
            .filter_map(|(node, sides)| Some((track(node)?, sides)))
            .collect();
        // As the engine gave it. Rounded for a message, a small one would be missed.
        let clips =
            |(id, sides): &(Id, [f32; 2])| *id == Id::MAIN && sides.iter().any(|x| *x > 1.0);
        self.clipped += u64::from(levels.iter().any(clips));
        levels
    }

    fn watches(&mut self, nodes: &BTreeSet<Id>) {
        self.watched = nodes.iter().copied().map(node_id).collect();
        self.swung.retain(|(node, _), _| nodes.contains(node));
        if let Some(heard) = &mut self.heard {
            heard.remote.watch(&self.watched);
        }
    }

    fn readings(&mut self) -> link::Readings {
        self.read_the_watched()
    }

    fn clipped(&self) -> u64 {
        self.clipped
    }

    fn loud(&mut self) -> Option<f64> {
        let Moves::Speakers(speakers) = &mut self.moves else {
            return None;
        };
        let heard = self.heard.as_ref().filter(|_| self.stage.is_playing());
        let of = heard.and_then(|heard| match &heard.by {
            PlayedBy::Device(device) => Some((heard.rate, device)),
            PlayedBy::Steps(..) => None,
        });
        if let Some((rate, _)) = of
            && self.lately.as_ref().is_none_or(|(its, _)| *its != rate)
        {
            let meter = LatelyMeter::new(rate).ok();
            self.lately = meter.map(|meter| (rate, Box::new(meter)));
        }
        let mut meter = self.lately.as_mut().map(|(_, meter)| meter);
        speakers.copied(of.map(|(_, device)| device), |sound| {
            if let Some(meter) = &mut meter {
                match sound {
                    Some(sound) => meter.add(sound),
                    None => meter.clear(),
                }
            }
        });
        meter?.loudness()
    }

    fn moving(&mut self) -> Vec<stage::Moving> {
        self.stage.moving(&mut self.translator)
    }

    fn waits(&self) -> Vec<stage::Waits> {
        self.stage.waits()
    }

    fn saving(&self) -> Saving {
        self.saving()
    }

    fn troubles(&self) -> Vec<Trouble> {
        self.troubles()
    }

    fn failed(&self) -> Vec<link::Failed> {
        self.failed.clone()
    }

    fn busy(&self) -> Option<link::Busy> {
        self.is_busy()
    }

    fn saved(&self) -> u64 {
        self.on_disk()
    }

    fn people(&self) -> &[Someone] {
        &self.people
    }

    fn beside(&self) -> &Beside {
        &self.beside
    }

    fn your_name(&self) -> &str {
        &self.you.name
    }

    fn once(&self) -> Option<(u64, &Once)> {
        self.once.as_ref().map(|(number, once)| (*number, once))
    }

    fn song_in(&self) -> Option<String> {
        self.lies_in()
    }

    fn song_number(&self) -> Option<u64> {
        self.number()
    }

    fn exports(&self) -> Vec<link::Export> {
        self.exports_for_windows()
    }

    fn cancel_export(&mut self, number: u64, by: &Who) -> bool {
        OpenSong::cancel_export(self, number, by)
    }

    fn measurement(&self) -> Option<link::Measurement> {
        self.measurements.as_ref()?.now()
    }

    fn measure(&mut self, what: ToMeasure) -> Result<u64, String> {
        self.measures(what)
    }

    fn sets_push(&mut self, number: u64, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.sets_the_push(number, ask)
    }

    fn cancel_measure(&mut self, number: u64) -> bool {
        let measurements = self.measurements.as_ref();
        measurements.is_some_and(|all| all.cancel(number))
    }

    fn agents_can_edit(&self) -> bool {
        tools::has("edit")
    }

    fn address(&self) -> Result<&link::Address, &str> {
        let agents = self.agents.as_ref();
        agents.map(|(at, _)| at).map_err(String::as_str)
    }
}

/// Whether it can make a difference to the sound. A name or a colour can't, and a rack only if it's off. `sound` is after it.
fn can_be_heard(sound: &Records, fact: &Fact) -> bool {
    if fact.id().kind() == Kind::Rack {
        return match fact {
            Fact::Made(_, rack) | Fact::Gone(_, rack) => rack.get("on").is_some(),
            Fact::Set { field, .. } => field.to_string() == "on",
        };
    }
    if let Fact::Set {
        field, was, now, ..
    } = fact
        && field.to_string() == "rack"
    {
        // A rack that went or was switched in the same edit says so itself.
        let mut racks = [was, now].into_iter().flatten().filter_map(Value::id);
        return racks.any(|rack| sound.value(rack, "on").is_some());
    }
    if fact.id().kind() == Kind::Song {
        // Nothing on the timeline plays after its end.
        return matches!(fact, Fact::Set { field, .. } if field.to_string() == "end");
    }
    let silent = [Kind::Section, Kind::Row].contains(&fact.id().kind());
    let words = |field: &str| ["name", "colour", "pinned"].contains(&field);
    !(silent || matches!(fact, Fact::Set { field, .. } if words(&field.to_string())))
}
