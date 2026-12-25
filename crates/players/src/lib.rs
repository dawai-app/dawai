//! Runs a player's code within its limits. Plain data in, plain data out.
//!
//! The code runs in a helper: a process of its own, which can be ended from outside whatever it's doing. This crate is
//! both ends of it: [`Runner`] in dawai, and [`help`] in the helper.
//!
//! **What stops a player,** first that applies:
//! 1. The JavaScript engine's own limits on time and memory. They say which line it was.
//! 2. A second thread in the helper ends the whole helper. Some of the engine's own functions never ask whether to
//!    stop, and this is the only thing that ends those.
//! 3. The runner kills the helper, when there's no answer long after that.
//!
//! The first two count the processor time used, which a busy computer changes much less than the clock. It still can: the same
//! player has been seen to use 3 to 8 times as much on starved processors. So running out of time is told apart from failing.
//! The third goes by the clock, so it only makes a player late.
//!
//! What a player is given is in `given.rs`, and what it gives back in `gave.rs`.

mod gave;
mod given;
mod helper;
mod runner;

pub use gave::{Change, Gave, Moves, Note, Point, Setting, Then, in_words};
pub use given::{Ask, To};
pub use helper::{help, help_patiently};
pub use runner::{Answer, Helper, Runner, Stopped};

/// The processor time a loop may use before the JavaScript engine is told to stop. It begins with the player's own code:
/// taking in what it's given costs more in a bigger song, and isn't its doing.
const TIME_MS: i64 = 50;
/// The processor time after which the helper ends itself in the player's own code.
const ENDS_ITSELF_MS: i64 = 100;
/// The same for getting ready for the player, and again for clearing up after it. None of the player's code runs then, so
/// this is only there in case something is wrong. It's long, because it grows with the song.
const HELPERS_OWN_MS: i64 = 500;
/// The memory a player may use, on top of what it's given.
const MEMORY: usize = 16 << 20;
/// How deep calls may go, in bytes.
const STACK: usize = 256 << 10;
/// The most a loop may give back, in bytes of text. Both ends check it.
const MOST_GIVEN: usize = 1 << 20;

/// The most notes a loop may give, on all its tracks together.
const MOST_NOTES: usize = 5_000;

/// What the helper says when it has started.
const READY: &str = "ready";
/// What the helper ends with when it has ended itself in the player's own code.
const PLAYER_TOO_LONG: i32 = 75;
/// And when it was getting ready or clearing up, which isn't the player's fault.
const HELPER_TOO_LONG: i32 = 76;

fn too_long() -> String {
    format!("It used {TIME_MS} ms without finishing, so it was stopped.")
}

/// For one that did finish, but only after its time.
fn finished_late() -> String {
    format!("It used more than {TIME_MS} ms, which is the most a loop may use.")
}

fn too_much_given() -> String {
    format!("It gave back more than {} MB.", MOST_GIVEN >> 20)
}
