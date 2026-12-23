//! The tools agents use, as text in and text out, and the address where they connect. plan/tools.md says what each tool
//! accepts and returns.
//!
//! A call goes through these, in this order:
//! - `door` listens on this Mac, and lets in whoever has the key. Each connection has a thread.
//! - `mcp` reads and writes the messages of the Model Context Protocol.
//! - `words` has what agents are told, from tools.json, and refuses fields that aren't there.
//! - [`Agents`] knows who's asking.
//! - A tool then does it, on the thread that has the song. Each has a file of its own.
//!
//! **To add a tool:** its words and fields in tools.json, a function that takes a [`Call`], and a line in `TOOLS`.

mod agents;
mod door;
mod find;
mod key;
mod look;
mod mcp;
mod random;
mod refusal;
mod words;

pub use agents::{Agents, Someone};
pub use door::{Door, open};
pub use key::Key;
pub use random::random;
pub use refusal::Refusal;

use serde_json::{Map, Value};
use song::Who;
use stage::Stage;
use time::Ticks;

/// What the tools need of the program. Whoever has the song does it.
pub trait Dawai {
    fn stage(&self) -> &Stage;
    fn playback(&self) -> Playback;
    /// Who works on the song, now or before.
    fn people(&self) -> Vec<Someone>;
    /// An agent works on the song from now on. It's called again when its name has changed.
    fn joins(&mut self, who: &Who, name: &str);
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
    /// What it passed, without `me`. The fields are ones tools.json has, and of the right type.
    pub fields: &'a Map<String, Value>,
    /// Every agent that called in the last ten minutes, by name.
    pub here: &'a [String],
    pub dawai: &'a mut dyn Dawai,
}

/// What a tool does. An `Ok` is what the agent reads, under [`MOST`] characters.
#[derive(Clone, Copy)]
enum Tool {
    /// Needs to know who's asking, and has the song.
    WithSong(fn(&mut Call) -> Result<String, Refusal>),
    /// Is the same for everyone, whatever the song is. It's handed the fields, without `me`.
    ForAnyone(fn(&Map<String, Value>) -> Result<String, Refusal>),
}

/// The most characters in a reply.
const MOST: usize = 8_000;

/// Each is in tools.json too, in the same order.
const TOOLS: [(&str, Tool); 2] = [
    ("look", Tool::WithSong(look::look)),
    ("find", Tool::ForAnyone(find::find)),
];

/// Something to do on the thread that has the song.
pub type Job = Box<dyn FnOnce(&mut dyn Dawai) + Send>;

/// Has a job done, and returns once it is. An error says why the song can't be asked any more.
pub type Ask = Box<dyn Fn(Job) -> Result<(), String> + Send + Sync>;
