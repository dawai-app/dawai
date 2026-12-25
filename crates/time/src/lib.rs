//! Bars, beats and seconds, turned into each other for any time signatures and tempo changes.
//!
//! A position is always stored in [`Ticks`]. A [`TimeMap`] is built once from a song's signatures
//! and tempo changes. It then says where a position is in bars and beats, when it is in seconds,
//! and where the next line is.
//!
//! ```
//! use time::*;
//!
//! // 7/8 all the way, at 120 quarter notes a minute.
//! let map = TimeMap::new(
//!     &[SignatureChange { at: Ticks(0), top: 7, bottom: 8 }],
//!     &[TempoChange { at: Ticks(0), bpm: 120.0, glides: false }],
//! )?;
//! let position = map.ticks_at_bar_beat(BarBeat { bar: 2, beat: 3.5 })?;
//! assert_eq!(position, Ticks(4560));
//! assert_eq!(map.seconds(position), Seconds(2.375));
//!
//! // Someone asks for a change at the next bar, while the 100,000th sample plays.
//! let now = map.ticks_at_seconds(Seconds::of_sample(100_000, 48_000.0));
//! let bar = map.next(Line::Bar, now.next_whole());
//! assert_eq!(bar, Ticks(6720));
//!
//! // The engine plays a block of 32 samples. Which beats are in it, and on which samples?
//! let (start, end) = (168_000, 168_032);
//! let after = map.first_tick(end, 48_000.0);
//! let mut beat = map.next(Line::Beat, map.first_tick(start, 48_000.0));
//! while beat < after {
//!     let sample = map.seconds(beat).nearest_sample(48_000.0);
//!     assert_eq!((beat, sample), (Ticks(6720), 168_000));
//!     beat = map.next(Line::Beat, Ticks(beat.0 + 1));
//! }
//! # Ok::<(), TimeError>(())
//! ```
//!
//! A [`Course`] says where a song is that plays: from which place, by which map, and going round or not.
//!
//! **While playing:** reading a map never reserves memory, waits or panics, and hundreds of changes
//! cost it only a few more steps. Only building a map, and a refusal's message, reserve memory.
//!
//! The window does the same maths in TypeScript. `examples.json`, in this crate's folder, holds
//! both to the same answers.

use std::fmt;
use std::num::NonZeroU32;

mod course;
mod map;
mod moved;
pub use course::{Course, Next, Pass, SHORTEST_ROUND};
pub use map::TimeMap;
pub use moved::Tempos;

/// How finely time is divided. Triplets, quintuplets and 64th-note triplets fall exactly on a tick.
pub const TICKS_PER_QUARTER: i64 = 960;

/// A position from the start of the song, or a length. This is what gets stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticks(pub i64);

impl Ticks {
    /// The nearest tick to a number of quarter notes. A tick written as quarter notes with three
    /// decimals always reads back as the same tick.
    pub fn from_quarters(quarters: f64) -> Ticks {
        FineTicks(quarters * TICKS_PER_QUARTER as f64).nearest()
    }

    pub fn quarters(self) -> f64 {
        self.0 as f64 / TICKS_PER_QUARTER as f64
    }
}

/// A position that may be between two ticks, such as where a sample is. For playing, not storing.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct FineTicks(pub f64);

impl FineTicks {
    pub fn nearest(self) -> Ticks {
        Ticks(self.0.round() as i64)
    }

    /// The first whole tick that isn't before this. Use it to ask a map for the next line after a
    /// place that's playing. To find what's in a block of samples, use [`TimeMap::first_tick`].
    ///
    /// Seconds can't hold every tick exactly, so a place less than a ten-thousandth past a tick
    /// counts as on it. That's far less than a sample, and without it a place on a bar line could
    /// count as just after it.
    pub fn next_whole(self) -> Ticks {
        Ticks((self.0 - 0.0001).ceil() as i64)
    }
}

impl From<Ticks> for FineTicks {
    fn from(ticks: Ticks) -> FineTicks {
        FineTicks(ticks.0 as f64)
    }
}

/// Seconds from the start of the song.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Seconds(pub f64);

impl Seconds {
    /// When a sample is, counting samples from 0 at the start of the song.
    pub fn of_sample(sample: i64, samples_a_second: f64) -> Seconds {
        Seconds(sample as f64 / samples_a_second)
    }

    /// The sample something at this time is heard on. To find what's in a block of samples, use
    /// [`TimeMap::first_tick`], which rounds in the same way.
    pub fn nearest_sample(self, samples_a_second: f64) -> i64 {
        (self.0 * samples_a_second).round() as i64
    }
}

/// A place as musicians say it. Both count from 1, and a beat is the signature's bottom number:
/// 7/8 has beats 1 to 7. Halfway between beats 3 and 4 is beat 3.5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarBeat {
    pub bar: i64,
    pub beat: f64,
}

/// From here on, a bar has `top` beats, each one a `bottom`th of a whole note. It always starts a
/// new bar, even if that cuts the bar before it short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignatureChange {
    pub at: Ticks,
    /// 1 to 32.
    pub top: u32,
    /// 1, 2, 4, 8, 16 or 32.
    pub bottom: u32,
}

/// From here on, `bpm` quarter notes a minute, whatever the signature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoChange {
    pub at: Ticks,
    /// 20 to 400.
    pub bpm: f64,
    /// Whether the tempo moves in a straight line to the next change, instead of holding until it.
    /// The line is straight against position: halfway there in ticks, the tempo is halfway too.
    /// The last change has nothing to glide to, so it holds.
    pub glides: bool,
}

/// The lines a change can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Beat,
    Bar,
    /// Every so many bars, counted from the last signature change. A signature change is always
    /// such a line itself.
    Bars(NonZeroU32),
}

/// Why something was refused: what was wrong and what's allowed, in words for a person or an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeError(String);

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TimeError {}
