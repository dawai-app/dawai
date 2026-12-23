//! Plays through the Mac's sound device, and counts how that goes.
//!
//! [`Speakers`] is what a program uses. It plays from a place in the song, and carries on from where it was when the
//! device or its sample rate changes, or the Mac has slept. Without a sound device it waits for one.
//!
//! Only `core_audio` touches the Mac, so only that is left out anywhere else. Everything that decides anything knows a
//! sound device as [`Devices`], and the tests hand it a pretend one.
//!
//! **Nothing here changes the Mac's settings:** not its volume, its device, nor that device's rate or format. That's why
//! it isn't built on `cpal`, which sets the device's own format when it opens one, for every other app too.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod callback;
#[cfg(target_os = "macos")]
mod core_audio;
mod counts;
mod keeper;
mod speakers;

pub use callback::{Callback, Out};
#[cfg(target_os = "macos")]
pub use core_audio::CoreAudio;
pub use counts::{Counts, Longest, Numbers};
pub use keeper::{Device, Devices, Keeper, State};
pub use speakers::Speakers;
