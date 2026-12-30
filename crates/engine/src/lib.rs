//! Plays a plan. It has never heard of songs, clips or agents.
//!
//! A [`Plan`] is plain data: nodes, the cables between them, what sets each setting, notes, and a tempo map. [`Ready`] is that
//! plan made ready to play. Making it reserves everything, puts the nodes in order, works out how long each sound has
//! to wait for the others, and refuses a mistake. A [`Player`] then plays it, and [`render`] does so without waiting
//! for a sound device.
//!
//! ```
//! use engine::*;
//! use time::*;
//! # use kit::*;
//! # node! { id: "hum", name: "Hum", about: "One steady level.", takes: [], gives: Sound,
//! #     settings: { level: Percent(0.0..100.0) = 50.0, "How loud it is."; } }
//! # pub struct State<const V: usize>;
//! # impl<const V: usize> Node<V> for State<V> {
//! #     type Settings<'a> = Settings<'a, V>;
//! #     fn new(_: SampleRate) -> Self { State }
//! #     fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
//! #         for i in 0..BLOCK { io.sound[i] = Stereo::both(set.level.at(i) / 100.0); }
//! #     }
//! # }
//! # fn main() -> Result<(), String> {
//! let find = |id| kit::describe::find(id).ok_or("no such node");
//! let hum = NodeId(1);
//! let plan = Plan {
//!     time: TimeMap::new(
//!         &[SignatureChange { at: Ticks(0), top: 4, bottom: 4 }],
//!         &[TempoChange { at: Ticks(0), bpm: 120.0, glides: false }],
//!     ).map_err(|e| e.to_string())?,
//!     tracks: vec![Track {
//!         nodes: vec![plan::Node { set: vec![("level", Set::Still(25.0))], ..plan::Node::new(hum, find("hum")?) }],
//!         ..Track::default()
//!     }],
//!     cables: vec![],
//!     heard: hum,
//! };
//! let mut sound = vec![];
//! render(Ready::new(plan, 48_000)?, Start::at(Ticks(0)), 1000, |piece| sound.extend_from_slice(piece))?;
//! assert_eq!(sound, vec![[0.25, 0.25]; 1000]);
//! # Ok(()) }
//! ```
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod behind;
mod curve;
mod gate;
mod joined;
mod kept;
mod known;
mod levels;
mod loudness;
mod newest;
mod notes_box;
mod order;
mod out;
mod place;
pub mod plan;
mod player;
mod readings;
mod ready;
mod remote;
mod round;
mod score;
mod settings;
mod shift;
mod spare;
mod times;
mod voices;
mod wiring;

pub use curve::value_before;
pub use place::Start;
pub use plan::{
    Cable, CableId, Clock, Curve, CurvePattern, Entry, EntryValue, Goes, NodeId, Note, Pattern,
    Plan, Point, Set, Then, Track,
};
pub use player::{InBlock, Player, Render, render};
pub use readings::Number;
pub use ready::Ready;
pub use remote::{Failed, Remote, When, Why};
