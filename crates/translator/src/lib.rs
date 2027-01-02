//! Turns the song into a plan, and speaks to the engine in the song's words.
//! The only part that knows both.
//!
//! - [`nodes`] tells the song which nodes exist, from what they say about themselves.
//! - [`Translator`] turns the song, or the copy that's sounding, into a plan. It's handed what's performed beside the
//!   song, in [`Performed`], and the recordings that are loaded, in [`Recordings`]. It never works those out itself.
//! - [`value_before`] says what a setting was set to just before a moment, and [`Translator::values_before`] what many were.
//! - [`shut_all_but`] says which cables to shut so that only some tracks are heard.
//! - [`comes_from`] says which of the engine's nodes a cable's sound comes from.
//! - [`Guest`] is a sound that isn't in the song, put beside it in a plan so that somebody can try it.
//! - [`held`] says what a track has sounding at a moment, for whoever has to know if that goes on in another state of the song.
//! - [`node_id`], [`cable_id`] and [`song_id`] turn the song's ids into the engine's and back.
//!
//! ```
//! use nodes as _; // so that there are some
//! use song::{By, Song, Who};
//! use translator::{Performed, Recordings, Translator};
//!
//! let mut song = Song::new(translator::nodes());
//! let mut translator = Translator::default();
//! let (performed, recordings) = (Performed::default(), Recordings::default());
//! let before = translator.plan(song.records(), &performed, &recordings)?;
//!
//! let (_, steps) = song.new_track("Bass", 4, 1.0);
//! let change = song.edit(steps, By::new(&Who::new("p1"), 0, 1)).unwrap().unwrap();
//! // Say what changed, so that only that is worked out again.
//! translator.changed(song.records(), &song.change(change).unwrap().facts);
//! let after = translator.plan(song.records(), &performed, &recordings)?;
//! assert_eq!(after.tracks.len(), before.tracks.len() + 1);
//! # Ok::<(), String>(())
//! ```
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod about;
mod alone;
mod clips;
mod guest;
mod held;
mod ids;
mod nodes;
mod performed;
mod recordings;
mod translate;
mod values;

pub use about::{About, AboutList, AboutSetting, Added, Sort, about_nodes};
pub use alone::{idle_but, shut_all_but, sound_into, unheard_but};
pub use clips::{Plays, notes, notes_between};
pub use engine::{Note, Then};
pub use guest::Guest;
pub use held::{Held, held};
pub use ids::{cable_id, is_guests, node_id, song_id};
pub use nodes::{MACRO, nodes};
pub use performed::{ByPlayer, Given, InLoop, InLoops, IsSet, Performed};
pub use recordings::Recordings;
pub use translate::{Translator, comes_from, place_in_plan, value_before};
pub use values::number;
