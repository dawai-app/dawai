//! The maths of sound that several nodes share, so that each is right, and quick, once.
mod between;
mod clip;
mod filter;
#[cfg(debug_assertions)]
mod left;
mod line;
mod piece;
mod recording;
mod saw;
mod shares;
mod waves;

pub use between::{Peaks, smooth};
pub use clip::Clip;
pub use filter::{Bands, Edge, Filter};
#[cfg(debug_assertions)]
pub use left::Left;
pub use line::Line;
pub use piece::Piece;
pub use recording::Reader;
pub use saw::Saw;
pub use waves::{Sine, Square, Triangle};
