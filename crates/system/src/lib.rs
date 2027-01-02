//! What else dawai asks of the computer: the Bin, Finder, room on the disk, memory, who's logged in, and giving way.
//!
//! Each file is one thing that's asked. What differs between a Mac and Linux stands side by side in it. `gives_way`, `only_reads`
//! and `where_is` call the system, `the_bin` puts a song in the Mac's Bin, and `finder` starts a program of the Mac's. The sound
//! device is in `speakers`, and neither uses the other.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod clones;
mod disk;
mod finder;
mod gives_way;
mod memory;
mod only_reads;
mod person;
mod renames;
mod the_bin;
mod where_is;

pub use clones::clones;
pub use disk::free_on_disk;
pub use finder::show_in_finder;
pub use gives_way::gives_way;
pub use memory::memory;
pub use only_reads::{OnlyReads, Refused, only_reads};
pub use person::account_name;
pub use renames::rename_onto_nothing;
pub use the_bin::{NotBinned, move_to_bin};
pub use where_is::where_is;
