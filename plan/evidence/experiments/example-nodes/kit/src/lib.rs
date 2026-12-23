//! A stand-in for the kit: everything a node file may use, and nothing else. Throwaway, but the shape is the real one.
mod describe;
mod run;
mod tries;
mod wide;
pub use {describe::*, linkme, run::*, std::f32::consts::{PI, TAU}, tries::*, wide::*};
