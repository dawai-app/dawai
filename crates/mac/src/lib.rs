//! Plays through the Mac's sound device, and counts how that goes.
//!
//! [`Speakers`] is what a program uses. It keeps the device open on silence, and plays the `Player` it's handed, from the
//! next callback on. It never makes one: whoever has the song does, and keeps its `Remote`. When the device changes, or the
//! Mac has slept, the same player goes on. Only for another sample rate does it need a new one. Without a sound device it
//! waits for one.
//!
//! Only `core_audio` touches the Mac's sound, so only that is left out anywhere else. `gives_way`,
//! `only_reads` and `where_is` have the other calls to the Mac, `the_bin` puts a
//! song in its Bin, and `finder` starts a program of the Mac's. Everything that decides anything knows a sound device
//! as [`Devices`], and the tests hand it a pretend one.
//!
//! **Nothing here changes the Mac's settings:** not its volume, its device, nor that device's rate or format. That's why
//! it isn't built on `cpal`, which sets the device's own format when it opens one, for every other app too.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod callback;
mod clones;
mod copied;
#[cfg(target_os = "macos")]
mod core_audio;
mod counts;
mod disk;
mod finder;
mod gives_way;
mod keep;
mod keeper;
mod memory;
mod only_reads;
mod person;
mod renames;
mod speakers;
mod the_bin;
mod voice;
mod volume;
mod where_is;

pub use callback::{Callback, Out};
pub use clones::clones;
#[cfg(target_os = "macos")]
pub use core_audio::CoreAudio;
pub use counts::{Counts, Longest, Numbers};
pub use disk::free_on_disk;
pub use finder::show_in_finder;
pub use gives_way::gives_way;
pub use keep::{Began, Kept, Progress};
pub use keeper::{Device, Devices, Keeper, State};
pub use memory::memory;
pub use only_reads::{OnlyReads, Refused, only_reads};
pub use person::account_name;
pub use renames::rename_onto_nothing;
pub use speakers::Speakers;
pub use the_bin::{NotBinned, move_to_bin};
pub use voice::{Cut, Hands, Heard};
pub use where_is::where_is;
