//! What the program is made of, so that tests can use the parts without starting it.
//!
//! - [`OpenSong`] is the song, the sound of it, and everything that can be asked of them.
//! - [`Render`] is all of it played from the start, on whichever thread.
//! - [`Owner`] is the one thread that has it. Agents, the window, the clock and tests all ask through it, in turn.
//! - [`outside`] is how a test talks to a copy that's running, one line at a time.

/// This is all it takes for every node to be in the program. The rest finds them through the kit's list.
use nodes as _;

pub mod folder;
pub mod launch;
mod open_song;
pub mod outside;
mod owner;
pub mod ports;
mod render;
mod test_song;

pub use open_song::{Health, Moves, Off, OpenSong, RATE, Sounding};
pub use owner::Owner;
pub use render::{Render, Rendered};
pub use test_song::test_song;

/// What's known of the app's windows, with none there yet. `run` is new each time dawai starts.
pub fn windows(run: String) -> link::Windows {
    // Until people are kept with the song (#60), there's one person, whoever is at this Mac.
    let you = link::Someone {
        id: "p1".into(),
        name: "You".into(),
        is_person: true,
    };
    link::Windows::new(run, vec![you], link::node_list(&translator::nodes()))
}
