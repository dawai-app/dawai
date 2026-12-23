//! The maths of sound that several nodes share, so that each is right, and quick, once.
mod between;
mod filter;
mod line;
mod recording;
mod saw;

pub use between::Peaks;
pub use filter::{Bands, Edge, Filter};
pub use line::Line;
pub use recording::Reader;
pub use saw::Saw;
