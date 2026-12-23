//! Reads and writes sound files: exports, and recordings brought into a song.
//! Takes plain audio, and knows nothing of the song.

mod reading;

pub use reading::{Kind, SoundFile, Unreadable};
