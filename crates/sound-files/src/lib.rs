//! Reads and writes sound files: exports, and recordings brought into a song.
//! Takes plain audio, and knows nothing of the song.

mod reading;
mod writing;

pub use reading::{Kind, SoundFile, Unreadable, UpTo};
pub use writing::{Format, NewWav, float_wav};
