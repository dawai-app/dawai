//! The program. Starts everything and joins it up.
//!
//! `dawai --data <folder> --agents-port <port> --window-port <port>` starts it with no window. On a Mac it opens the sound
//! device, on silence: nothing is heard until a person presses Play in the window. Anywhere else it can't play. Once
//! everything is open it says so in one line on standard output, with the ports it got:
//!
//! `{"agents_port":40123,"ready":true,"window_port":40124}`
//!
//! If another program has the port for agents, dawai starts without them. `agents_port` is then `null`, and `no_agents`
//! says why and what to do.
//!
//! If nothing could be heard, because it's muted or there's no sound device, a sentence on the error stream says so
//! before that. And so does one if it plays quieter than the song, which it does unless `--louder` or `--full-level` is
//! given.
//!
//! With `--stepped` there's no sound device, and the song's clock only moves when it's told to, on standard input: see
//! [`outside`]. With `--muted` the device gets silence whoever presses Play, and it takes the same requests. With
//! `--first-song` it starts with our own first song and not with a new one, and with `--test-song <number>` with one of the
//! small songs for tests. Nobody saves any of them yet (#326).
//!
//! `dawai render --first-song --to <file.wav>` makes a sound file of that song and stops, or of another with
//! `--test-song <number>`. It opens no folder or port.
//!
//! The ready line is also in the folder's [`folder::RUNNING`], for a window that's opened later, there with the window's
//! secret, `window_secret`. If it can't start, the reason is on the error stream and it ends with [`REFUSED`].
//!
//! It runs until the system asks it to stop, whether or not whoever started it is still there: the window can crash
//! without stopping the music. So nothing here uses `println!` or `eprintln!`, which end the program when nobody can
//! read them any more.

use std::io::Write;
use std::process::ExitCode;

use dawai::launch::Starts;
use dawai::{
    FIRST, Moves, OpenSong, Owner, agents, first_song, folder, launch, outside, ports, test_song,
};
use link::Door;
use mac::Out;
use serde_json::{Value, json};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use song::Song;

/// With this one word, the program only runs players' code for a dawai that's already going. See `players`.
const RUNS_PLAYERS: &str = "run-players";

/// With this one, it makes a sound file and stops.
const RENDER: &str = "render";

/// What the program ends with when it couldn't start, or couldn't make the file.
const REFUSED: u8 = 2;

/// So that what's reserved on the audio thread is counted.
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

fn main() -> ExitCode {
    // Before anything else, so that a helper never opens a song, a port or a sound device.
    let first = std::env::args_os().nth(1);
    let is = |word: &str| first.as_ref().is_some_and(|first| first == word);
    if is(RUNS_PLAYERS) {
        players::help();
    }
    let (went, what) = if is(RENDER) {
        (render(), "render")
    } else {
        (run(), "start")
    };
    match went {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            say(std::io::stderr(), &format!("dawai didn't {what}: {why}"));
            ExitCode::from(REFUSED)
        }
    }
}

fn render() -> Result<(), String> {
    let asked = launch::read_render(std::env::args_os().skip(2))?;
    let song = match asked.test_song {
        Some(number) => test_song(number)?,
        None => our_first()?,
    };
    let mut song = OpenSong::new(song, Moves::Nothing);
    let went = outside::render(&mut song, &asked.to)?;
    say(std::io::stdout(), &went.to_string());
    Ok(())
}

fn our_first() -> Result<Song, String> {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST)?;
    Ok(song)
}

/// From starting to being asked to stop. What it opened is closed again when this ends, however it ends.
fn run() -> Result<(), String> {
    let asked = launch::read(std::env::args_os().skip(1))?;
    // Listened for from here on, so being asked to stop while still starting isn't missed.
    let mut stop = Signals::new([SIGTERM, SIGINT, SIGHUP])
        .map_err(|e| format!("it couldn't listen for being asked to stop: {e}"))?;

    // The folder first: if dawai is started twice, "already using this folder" says more than "that port is taken".
    let folder = folder::open(&asked.data)?;
    // Without agents there's still music. Without a window nobody could see why there isn't.
    let agents_at = ports::open(asked.agents_port);
    let window = ports::open(asked.window_port)
        .map_err(|why| format!("{why}, or give another port, or 0 for any free one."))?;

    // The song is made here, and whoever keeps it is only ever handed one. An opened one joins here (#60).
    let song = match asked.starts {
        Starts::New => Song::new(translator::nodes()),
        Starts::First => our_first()?,
        Starts::Test(number) => test_song(number)?,
    };
    let moves = if asked.stepped {
        Moves::Steps
    } else {
        speakers(asked.out())
    };
    let quieter = || {
        asked
            .quieter()
            .filter(|_| matches!(moves, Moves::Speakers(_)))
    };
    if let Some(said) = moves.silent_because().or_else(quieter) {
        say(std::io::stderr(), &said);
    }
    let windows = dawai::windows(new_secret(6)?);
    let owner = Owner::start(windows, move || OpenSong::new(song, moves))?;

    let mut ready = json!({"ready": true, "window_port": ports::number(&window)?});
    let let_in = agents_at.and_then(|listener| {
        let port = ports::number(&listener)?;
        let said = agents::open(&folder, listener, owner.clone());
        Ok((port, said.map_err(|why| format!("{why}. Put that right"))?))
    });
    match let_in {
        Ok((port, said)) => {
            ready["agents_port"] = port.into();
            // Never the key: that's only in the folder, because what's said can end up in a log.
            for line in said {
                say(std::io::stderr(), &format!("dawai: {line}"));
            }
        }
        Err(why) => {
            ready["agents_port"] = Value::Null;
            let why = format!("{why}, then quit dawai and open it again.");
            let said = format!("Agents can't connect right now: {why}");
            owner.ask(move |song| song.lets_agents_in(Err(said)))?;
            ready["no_agents"] = why.into();
        }
    }
    let door = Door {
        secret: new_secret(32)?,
        pages: asked.window_pages,
    };
    let mut in_folder = ready.clone();
    in_folder["window_secret"] = door.secret.as_str().into();
    let windows = owner.clone();
    link::open(window, door, move |heard| windows.window(heard))
        .map_err(|e| format!("it couldn't let windows in: {e}"))?;
    // In the folder first, so it's there for whoever has read the line. Only there is the window's secret, because what's
    // printed can end up in a log.
    folder.says(&in_folder.to_string())?;
    say(std::io::stdout(), &ready.to_string());
    if asked.stepped || asked.muted {
        listen(owner.clone())?;
    }
    // The terminal it was started from has closed. That's whoever started it going away, so the music plays on.
    stop.forever().find(|signal| *signal != SIGHUP);
    owner.stop();
    Ok(())
}

/// The Mac's sound device, open on silence. If that doesn't work, dawai runs without one, and says why on the error stream.
#[cfg(target_os = "macos")]
fn speakers(out: Out) -> Moves {
    let speakers = mac::CoreAudio::new().and_then(|devices| mac::Speakers::open(devices, out));
    match speakers {
        Ok(speakers) => Moves::Speakers(speakers),
        Err(why) => {
            say(
                std::io::stderr(),
                &format!("{why}. dawai runs without sound."),
            );
            Moves::Nothing
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn speakers(_: Out) -> Moves {
    Moves::Nothing
}

/// So many random bytes from the system, as text.
fn new_secret(bytes: usize) -> Result<String, String> {
    tools::random(bytes).map_err(|e| format!("it couldn't make a secret: {e}"))
}

/// Answers what's asked on standard input. When that closes, dawai runs on.
fn listen(owner: Owner) -> Result<(), String> {
    let answers = move || {
        let say = |line: &str| say(std::io::stdout(), line);
        outside::answer_all(std::io::stdin().lock(), &owner, say);
    };
    let thread = std::thread::Builder::new().name("outside".into());
    let started = thread.spawn(answers);
    let couldnt = |e| format!("it couldn't listen to standard input: {e}");
    started.map(drop).map_err(couldnt)
}

/// Nobody has to be listening.
fn say(mut to: impl Write, line: &str) {
    let _ = writeln!(to, "{line}").and_then(|()| to.flush());
}
