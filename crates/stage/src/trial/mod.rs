//! THROWAWAY: a trial of "Keep what I'm hearing" (#136), by architect-6. It never goes into main.
//!
//! - `log` stands in for #98: what landed, what each track plays, the song's course, and players' notes. Every entry
//!   has what was there before, so it can be walked back from now.
//! - `heard` rebuilds from it which notes sounded.
//! - `keep` works out a keep, changing nothing, and gives the answer the window asks for.
//! - `steps` turns that into one edit.
//! - `real` compares that second way with the real engine: the kept songs, songs that stay as they are, and songs that
//!   are edited, launched and kept from while they play.
//! - `tests` has a second way to work out what sounded: tick by tick, from what's sounding, never from the log.

mod heard;
mod jam;
mod keep;
mod log;
mod real;
mod steps;
mod tests;
