//! The tools agents use, as text in and text out, and the address where they connect. plan/tools.md says what each tool
//! accepts and returns.
//!
//! A call goes through these, in this order:
//! - `door` listens on this Mac, and lets in whoever has the key. Each connection has a thread.
//! - `mcp` reads and writes the messages of the Model Context Protocol.
//! - `words` has what agents are told, from tools.json, and refuses fields that aren't there.
//! - [`Agents`] knows who's asking.
//! - `bell` wakes a `look` that waits for something to change.
//! - A tool then does it, on the thread that has the song. Each has a file of its own.
//!
//! **To add a tool:** its words and fields in tools.json, a function that takes a [`Call`], and a line in `TOOLS`.

mod about;
mod agents;
mod bell;
mod cue;
mod cuts;
mod door;
mod edit;
mod find;
mod hear;
mod heard;
mod key;
mod look;
mod mcp;
mod names;
mod performed;
mod places;
mod random;
mod refusal;
mod seen;
#[cfg(test)]
mod test_song;
#[cfg(test)]
mod tries;
mod undo;
mod words;

pub use agents::{Agents, Someone};
pub use bell::Bell;
pub use cue::cue;
pub use door::{Door, Within, open};
pub use edit::edit;
pub use find::find;
pub use hear::{Listens, Sound, ToHear, hear};
pub use key::Key;
pub use look::look;
pub use random::random;
pub use refusal::Refusal;
pub use seen::{Seen, Shown};
pub use undo::undo;

use serde_json::{Map, Value};
use song::{Id, Song, Step, Who};
use stage::Stage;
use time::Ticks;

/// What the tools need of the program. Whoever has the song does it.
pub trait Dawai {
    fn stage(&self) -> &Stage;
    fn playback(&self) -> Playback;
    /// Who works on the song, now or before.
    fn people(&self) -> Vec<Someone>;
    /// An agent works on the song from now on. It isn't there yet.
    fn joins(&mut self, who: &Who, name: &str);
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
    /// Undoes a change, as the stage does. What it lands is heard like any other.
    fn undo(&mut self, number: u64, ask: stage::Ask) -> Result<stage::Asked, stage::Refused>;
    /// Whether the person wants to hear it: they pressed Play in the window, and haven't paused since. If not, what an agent
    /// plays is silent.
    fn is_wanted(&self) -> bool {
        false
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
    /// The cues of this agent's that a person's Play, Pause or jump has taken out, and that it hasn't been told of yet.
    fn taken_out(&mut self, _who: &Who) -> Vec<u64> {
        vec![]
    }
    /// Whether a recording's sound is there, so that it can be heard.
    fn is_loaded(&self, sample: Id) -> bool;
    /// Plays some of the song where nobody hears it, and hands the sound over. That's done elsewhere, after whatever was
    /// asked for before, so this returns at once. An error says why it can't be done.
    fn render(&mut self, what: ToHear, listens: Listens) -> Result<(), String>;
    /// Hands over what an agent has seen of this song. `None` if it hasn't looked at it since dawai was started.
    fn take_seen(&mut self, who: &Who) -> Option<Seen>;
    /// And back, once a tool is done with it.
    fn keep_seen(&mut self, who: &Who, seen: Seen);
}

fn cant(what: &str) -> stage::Refused {
    stage::Refused::Stage {
        wrong: format!("This dawai can't {what}"),
        fix: "Ask the person to open the song in dawai's window".into(),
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
    /// The agent that's asking. Its changes are by this.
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
    /// The same, but it only has the song to begin with. Its answer takes a while.
    TakesLong(fn(&mut Call) -> Result<Later, Refusal>),
    /// Is the same for everyone, whatever the song is. It's handed the fields, without `me`.
    ForAnyone(fn(&Map<String, Value>) -> Result<String, Refusal>),
}

/// Waits for what an agent reads. It's called on that agent's own thread, without the song.
pub type Later = Box<dyn FnOnce() -> Result<String, Refusal> + Send>;

/// The most characters in a reply.
const MOST: usize = 8_000;

/// Each is in tools.json too, in the same order.
const TOOLS: [(&str, Tool); 6] = [
    ("look", Tool::WithSong(look::look)),
    ("edit", Tool::WithSong(edit::edit)),
    ("cue", Tool::WithSong(cue::cue)),
    ("undo", Tool::WithSong(undo::undo)),
    ("find", Tool::ForAnyone(find::find)),
    ("hear", Tool::TakesLong(hear::hear)),
];

/// Whether agents have this tool.
pub fn has(tool: &str) -> bool {
    TOOLS.iter().any(|(name, _)| *name == tool)
}

/// Something to do on the thread that has the song.
pub type Job = Box<dyn FnOnce(&mut dyn Dawai) + Send>;

/// Has a job done, and returns once it is. An error says why the song can't be asked any more.
pub type Ask = Box<dyn Fn(Job) -> Result<(), String> + Send + Sync>;
