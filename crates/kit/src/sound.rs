//! The maths of sound that several nodes share, so that each is right, and quick, once.
mod filter;
mod saw;

pub use filter::{Bands, Edge, Filter};
pub use saw::Saw;
