//! What the program is made of, so that tests can use the parts without starting it.
//!
//! - [`OpenSong`] is the song, the sound of it, and everything that can be asked of them.
//! - [`Render`] is all of it played from the start, on whichever thread.
//! - [`Owner`] is the one thread that has it. Agents, the window, the clock and tests all ask through it, in turn.
//! - [`Exports`] are the files that are being made of songs.
//! - [`recordings`] reads the recordings of a song, beside everything else, and [`memory`] counts what they take.
//! - [`library`] reads the folders of sounds a person picked, and only reads.
//! - [`songs`] is which song dawai opens when it starts, and where.
//! - [`Shelf`] is for opening another one while it runs.
//! - [`picked`] is the folders that a person picked in the Mac's own dialog.
//! - [`browser`] is what's in those that are to be looked through, for a window to show and search.
//! - [`racks`] has the racks that are kept for every song.
//! - [`agents`] lets agents in, over MCP. What they can do is in the crate `tools`.
//! - [`outside`] is how a test talks to a copy that's running, one line at a time.

/// This is all it takes for every node to be in the program. The rest finds them through the kit's list.
use nodes as _;

pub mod agents;
mod bring_in;
pub mod browser;
mod exports;
mod first_song;
pub mod folder;
mod follows;
mod for_a_person;
mod fresh;
mod from_window;
mod keeping;
mod kept;
mod keys;
mod known;
pub mod launch;
pub mod library;
mod measuring;
pub mod memory;
mod open_song;
pub mod outside;
mod owner;
pub mod picked;
pub mod ports;
pub mod racks;
pub mod recordings;
mod render;
mod shelf;
pub mod songs;
mod sounds;
mod test_song;
mod you;

pub use exports::{Export, Exports, Goes, ToExport};
pub use first_song::{FIRST, first_song};
pub use keeping::{First, Is, MOST, WhatsKept};
pub use kept::Kept;
pub use keys::{KEY, Keys};
pub use known::Known;
pub use open_song::{Health, Late, Loudness, Moves, Off, OpenSong, RATE, Sounding};
pub use owner::Owner;
pub use render::{Render, Rendered, Rendering, Renders, What};
pub use shelf::Shelf;
pub use sounds::{SOUND_FILES, ready_sounds};
pub use test_song::test_song;
pub use tools::{Exported, Find, HowItIs, Push, Reach};
pub use you::{PERSON, You};

/// What's known of the app's windows, with none there yet. `run` is new each time dawai starts, and `you` is the person who
/// has them.
pub fn windows(run: String, you: &You) -> link::Windows {
    let nodes = link::node_list(&translator::nodes(), ready_sounds());
    link::Windows::new(run, you.who.clone(), nodes)
}
