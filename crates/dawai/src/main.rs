//! The program. Starts everything and joins it up.
//!
//! `dawai --data <folder> --agents-port <port> --window-port <port>` starts it with no window and no sound device. Once
//! everything is open it says so in one line on standard output, with the ports it got:
//!
//! `{"ready":true,"agents_port":40123,"window_port":40124}`
//!
//! The same line is in the folder's [`folder::RUNNING`], for a window that's opened later. If it can't start, the reason
//! is on the error stream and it ends with [`REFUSED`].
//!
//! It runs until the system asks it to stop, whether or not whoever started it is still there: the window can crash
//! without stopping the music. So nothing here uses `println!` or `eprintln!`, which end the program when nobody can
//! read them any more.

mod folder;
mod launch;
mod ports;

use std::io::Write;
use std::process::ExitCode;

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// This is all it takes for every node to be in the program. The rest finds them through the kit's list.
use nodes as _;

/// With this one word, the program only runs players' code for a dawai that's already going. See `players`.
const RUNS_PLAYERS: &str = "run-players";

/// What the program ends with when it couldn't start.
const REFUSED: u8 = 2;

fn main() -> ExitCode {
    // Before anything else, so that a helper never opens a song, a port or a sound device.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|word| word == RUNS_PLAYERS)
    {
        players::help();
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            say(std::io::stderr(), &format!("dawai didn't start: {why}"));
            ExitCode::from(REFUSED)
        }
    }
}

/// From starting to being asked to stop. What it opened is closed again when this ends, however it ends.
fn run() -> Result<(), String> {
    let asked = launch::read(std::env::args_os().skip(1))?;
    // Listened for from here on, so being asked to stop while still starting isn't missed.
    let mut stop = Signals::new([SIGTERM, SIGINT, SIGHUP])
        .map_err(|e| format!("it couldn't listen for being asked to stop: {e}"))?;

    // The folder first: if dawai is started twice, "already using this folder" says more than "that port is taken".
    let folder = folder::open(&asked.data)?;
    let agents = ports::open(asked.agents_port)?;
    let window = ports::open(asked.window_port)?;

    let ready = format!(
        r#"{{"ready":true,"agents_port":{},"window_port":{}}}"#,
        ports::number(&agents)?,
        ports::number(&window)?
    );
    // In the folder first, so it's there for whoever has read the line.
    folder.says(&ready)?;
    say(std::io::stdout(), &ready);
    // The terminal it was started from has closed. That's whoever started it going away, so the music plays on.
    stop.forever().find(|signal| *signal != SIGHUP);
    Ok(())
}

/// Nobody has to be listening.
fn say(mut to: impl Write, line: &str) {
    let _ = writeln!(to, "{line}").and_then(|()| to.flush());
}
