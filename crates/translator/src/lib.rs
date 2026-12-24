//! Turns the song into a plan, and speaks to the engine in the song's words.
//! The only part that knows both.
//!
//! - [`nodes`] tells the song which nodes exist, from what they say about themselves.
//! - [`Translator`] turns the song, or the copy that's sounding, into a plan. It's handed what each track plays, in
//!   [`Plays`], and the recordings that are loaded, in [`Recordings`]. It never works those out itself.
//! - [`shut_all_but`] says which cables to shut so that only some tracks are heard.
//! - [`node_id`], [`cable_id`] and [`song_id`] turn the song's ids into the engine's and back.
//!
//! ```
//! use nodes as _; // so that there are some
//! use song::{By, Song, Who};
//! use translator::{Playing, Recordings, Translator};
//!
//! let mut song = Song::new(translator::nodes());
//! let mut translator = Translator::default();
//! let (playing, recordings) = (Playing::new(), Recordings::default());
//! let before = translator.plan(song.records(), &playing, &recordings)?;
//!
//! let (_, steps) = song.new_track("Bass", 4, 1.0);
//! let change = song.edit(steps, By::new(&Who::new("p1"), 0, 1)).unwrap().unwrap();
//! // Say what changed, so that only that is worked out again.
//! translator.changed(song.records(), &song.change(change).unwrap().facts);
//! let after = translator.plan(song.records(), &playing, &recordings)?;
//! assert_eq!(after.tracks.len(), before.tracks.len() + 1);
//! # Ok::<(), String>(())
//! ```
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod about;
mod alone;
mod clips;
mod ids;
mod nodes;
mod recordings;
mod translate;
mod values;

pub use about::{About, AboutList, AboutSetting, Added, Sort, about_nodes};
pub use alone::shut_all_but;
pub use clips::{Playing, Plays};
pub use ids::{cable_id, node_id, song_id};
pub use nodes::{MACRO, nodes};
pub use recordings::Recordings;
pub use translate::{Translator, comes_from, place_in_plan};
