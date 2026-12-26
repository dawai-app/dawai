//! Everything a node file may use, and how a node is described.
//!
//! **Writing a node?** Read `plan/node-files.md`, then `use kit::*;`. That brings in all a node may
//! use, and nothing else. What's listed on this page is it.
//!
//! **Using nodes?** [`describe`] has what every node says about itself, and [`engine`] runs one.
//! Neither needs to know any node by name. Whoever builds a program or a test says `use nodes as _;`
//! once, so that the nodes are in it.

pub mod describe;
pub mod engine;
mod macros;
mod memory;
mod mistakes;
pub mod notes;
mod passed;
mod place;
mod run;
mod slide;
mod sound;
mod tries;
mod wide;

pub use memory::CountMemory;
pub use passed::{Ago, Passed};
pub use place::{Clock, Turning};
pub use run::{Audio, Came, Entries, Fast, Io, Node, Note, Steps, Switch, Value};
pub use sound::{
    Bands, Clip, Edge, Filter, Line, Peaks, Piece, Reader, Saw, Sine, Square, Triangle,
};
pub use std::f32::consts::{PI, TAU};
pub use tries::{AsNumber, Heard, Try, assert_near};
pub use wide::{BLOCK, SampleRate, Sound, Stereo, ToWide, Which, Wide};

#[doc(hidden)]
pub use linkme;
