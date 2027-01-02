//! The program. Starts everything and joins it up.
//!
//! `dawai --stepped --data <folder> --agents-port <port> --window-port <port> --songs <folder>` starts it with no window, and opens
//! the song that was open last: see [`songs`]. With `--aloud` or `--muted` it opens a Mac's sound device, on silence, until
//! somebody plays the song. Anywhere else it can't play then. Once everything is open it says so in one line on
//! standard output, with the ports it got, the song's folder, and what was wrong with the song, if anything was:
//!
//! `{"agents_port":40123,"notes":[],"pid":4321,"ready":true,"song":"/songs/First song.dawai","window_port":40124}`
//!
//! If another program has the port for agents, dawai starts without them. `agents_port` is then `null`, and `no_agents`
//! says why and what to do.
//!
//! If nothing could be heard, because it's muted or there's no sound device, a sentence on the error stream says so
//! before that. Otherwise one says that the sound starts quieter than the song, and where Volume is.
//!
//! Whoever starts it says whether it may be heard, with one of three words. Without one, or with two, it doesn't start, so
//! one that's forgotten is never a sound. `--aloud` is for the person's own app alone. With `--stepped` there's no sound device, and the song's clock only moves when it's told to, on standard input: see
//! [`outside`]. With `--muted` the device gets silence whoever starts the song, and it takes the same requests. With
//! `--test-song <number>` it starts with one of the small songs for tests, which nobody saves.
//!
//! `dawai render --first-song --to <file.wav>` makes a sound file of that song and stops, or of another with
//! `--test-song <number>`. It opens no folder or port.
//!
//! The ready line is also in the folder's [`folder::RUNNING`], for a window that's opened later, there with the window's
//! secret, `window_secret`, and the Mac app's, `app_secret`. If it can't start, the reason is the last line on the error
//! stream, in words for a person. What only helps whoever has to repair a song is on the line before. It ends with
//! [`REFUSED`], or with [`LAST_SONG`] if only the song that was open last is the trouble. Then it can be started with
//! `--first-song`.
//!
//! When it's asked to stop, it saves the song first. If that fails, it says so and ends with [`NOT_SAVED`].
//!
//! It runs until the system asks it to stop, whether or not whoever started it is still there: the window can crash
//! without stopping the music. So nothing here uses `println!` or `eprintln!`, which end the program when nobody can
//! read them any more.

use std::io::Write;
use std::process::ExitCode;
use std::sync::mpsc::channel;

use dawai::browser::Browser;
use dawai::launch::Opens;
use dawai::library::Library;
use dawai::memory::Memory;
use dawai::picked::Picked;
use dawai::racks::Racks;
use dawai::recordings::{Find, Reader, find_in};
use dawai::songs::{self, Couldnt, Found, Why};
use dawai::{
    FIRST, Moves, OpenSong, Owner, Shelf, You, agents, first_song, folder, launch, outside, ports,
    test_song,
};
use link::{App, Beside, CantPick, Door, PickFor};
use serde_json::{Value, json};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use song::Song;
use speakers::Out;

/// With this one word, the program only runs players' code for a dawai that's already going. See `players`.
const RUNS_PLAYERS: &str = "run-players";

/// With this one, it makes a sound file and stops.
const RENDER: &str = "render";

/// What the program ends with when it couldn't start, or couldn't make the file.
const REFUSED: u8 = 2;

/// And when it couldn't start because the song that was open last can't be opened.
const LAST_SONG: u8 = 3;

/// And when it stopped, and the last changes to the song couldn't be saved.
const NOT_SAVED: u8 = 4;

/// Why it ended, when not everything went well.
struct Ended {
    with: u8,
    why: String,
    /// What only helps whoever has to repair it.
    details: Option<String>,
}

impl From<String> for Ended {
    fn from(why: String) -> Ended {
        Ended {
            with: REFUSED,
            why,
            details: None,
        }
    }
}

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
        (render().map_err(Ended::from), "render")
    } else {
        (run(), "start")
    };
    match went {
        Ok(()) => ExitCode::SUCCESS,
        Err(Ended { with, why, details }) => {
            // On a line of its own, before the one that a window shows.
            if let Some(details) = details {
                say(
                    std::io::stderr(),
                    &format!("What's wrong exactly: {details}"),
                );
            }
            let what = match with {
                NOT_SAVED => "dawai stopped, and not everything is saved".into(),
                _ => format!("dawai didn't {what}"),
            };
            say(std::io::stderr(), &format!("{what}: {why}"));
            ExitCode::from(with)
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
fn run() -> Result<(), Ended> {
    let asked = launch::read(std::env::args_os().skip(1))?;
    let listens = asked.listens();
    // Listened for from here on, so being asked to stop while still starting isn't missed.
    let mut stop = Signals::new([SIGTERM, SIGINT, SIGHUP])
        .map_err(|e| format!("it couldn't listen for being asked to stop: {e}"))?;

    // The folder first: if dawai is started twice, "already using this folder" says more than "that port is taken".
    let folder = folder::open(&asked.data)?;
    // Before any song: what the person does in one is theirs by this.
    let you = You::kept(&folder)?;
    // Without agents there's still music. Without a window nobody could see why there isn't.
    let agents_at = ports::open(asked.agents_port);
    let window = ports::open(asked.window_port)
        .map_err(|why| format!("{why}, or give another port, or 0 for any free one."))?;

    let moves = if asked.stepped {
        Moves::Steps
    } else {
        speakers(asked.out())
    };
    if let (Moves::Speakers(speakers), Some(part)) = (&moves, asked.time_for_sound) {
        speakers.warns_as_if(part);
    }
    let quieter = || {
        asked
            .quieter()
            .filter(|_| matches!(moves, Moves::Speakers(_)))
    };
    let said = [asked.gone(), moves.silent_because().or_else(quieter)];
    let said: Vec<String> = said.into_iter().flatten().collect();
    if !said.is_empty() {
        say(std::io::stderr(), &said.join(" "));
    }
    let windows = dawai::windows(new_secret(6)?, &you);
    // It reads them on a thread of its own, from here on. Windows are told once it has: whatever is asked of the song's thread is
    // news. If dawai doesn't get as far as having a song, there's nobody to tell.
    let (tells_racks, to_tell) = channel::<Owner>();
    let racks = Racks::start(&folder, move || {
        let _ = to_tell.recv().map(|owner| owner.ask(|_| ()));
    })?;
    // A quarter of the Mac's memory is for recordings. If nobody can tell how much that is, it's as if there were 8 GB.
    let most = system::memory().unwrap_or(8 << 30) / 4;
    let memory = Memory::new(most);
    let mut ready = json!({"ready": true, "window_port": ports::number(&window)?});
    // For a window that finds it still running, so that quitting stops this one: see plan/core.md.
    ready["pid"] = std::process::id().into();
    // dawai's own program, started once more.
    let program = std::env::current_exe();
    let program = program.map_err(|e| format!("it couldn't find its own program: {e}"))?;
    let players = players::Helper {
        program,
        words: vec![RUNS_PLAYERS.into()],
    };
    // The song comes after the folder and the ports, so nothing is made in the person's folder if those are refused.
    let (owner, known) = match asked.opens {
        Opens::Test(number) => {
            let song = test_song(number)?;
            let reader = Reader::start(memory, Find::once(|_| Ok(None)))?;
            let owner = Owner::start(windows, move || {
                let song = OpenSong::new(song, moves).of(you).read_by(reader);
                song.runs_players_by(players)
            })?;
            (owner, None)
        }
        Opens::Kept(song) => {
            let Found {
                opened,
                folder: its,
            } = songs::open(&song, &folder).map_err(|couldnt| {
                let (with, why) = match couldnt {
                    Couldnt::Last(why) => (LAST_SONG, why),
                    Couldnt::Open(why) => (REFUSED, why),
                };
                let Why { said, details } = why;
                Ended {
                    with,
                    why: said,
                    details,
                }
            })?;
            ready["song"] = its.to_string_lossy().into();
            let notes = opened.notes.iter().map(|note| note.says.as_str());
            ready["notes"] = notes.collect();
            let reader = Reader::start(memory, find_in(opened.samples.clone()))?;
            let shelf = Shelf::new(song.songs()?, opened.place.clone(), &folder, most);
            let known = shelf.known();
            let owner = Owner::start(windows, move || {
                let song = OpenSong::opened(opened, moves, you).read_by(reader);
                let mut song = song.runs_players_by(players);
                song.has_shelf(shelf);
                song
            })?;
            (owner, Some(known))
        }
    };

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
    // Another one, because a page knows the window's, and a page must never say where a folder is.
    let (picked, damaged) = Picked::kept(std::env::home_dir(), &folder);
    if let Some(damaged) = damaged {
        say(std::io::stderr(), &format!("dawai: {damaged}"));
    }
    owner.ask(move |song| song.has_racks(racks))?;
    let _ = tells_racks.send(owner.clone());
    // It reads nothing until a person opens one of them in a window.
    let browser = Browser::new(picked, Library::start()?);
    if let Some(known) = &known {
        browser.has_songs(known.clone(), &owner);
    }
    let hears = browser.clone();
    owner.ask(move |song| song.has_folders(hears))?;
    let takes_it = browser.clone();
    let app = App {
        secret: new_secret(32)?,
        takes: Box::new(move |what, at| match (what, &known) {
            (PickFor::Browse | PickFor::Exports, _) => takes_it.takes(what, at),
            (PickFor::SaveIn | PickFor::Song, Some(known)) => known.takes(what, at),
            // One of the songs for tests: there's nothing to go from it to another by.
            (PickFor::SaveIn | PickFor::Song, None) => Err(CantPick::NotThere),
        }),
    };
    in_folder["app_secret"] = app.secret.as_str().into();
    let windows = owner.clone();
    let beside = Beside {
        app,
        browses: browser,
    };
    link::open_with(window, door, beside, move |heard| windows.window(heard))
        .map_err(|e| format!("it couldn't let windows in: {e}"))?;
    // In the folder first, so it's there for whoever has read the line. Only there are the two secrets, because
    // what's printed can end up in a log.
    folder.says(&in_folder.to_string())?;
    say(std::io::stdout(), &ready.to_string());
    if listens {
        listen(owner.clone())?;
    }
    // The terminal it was started from has closed. That's whoever started it going away, so the music plays on.
    stop.forever().find(|signal| *signal != SIGHUP);
    owner.stop().map_err(|why| Ended {
        with: NOT_SAVED,
        why,
        details: None,
    })
}

/// The Mac's sound device, open on silence. If that doesn't work, dawai runs without one, and says why on the error stream.
#[cfg(target_os = "macos")]
fn speakers(out: Out) -> Moves {
    let speakers =
        speakers::CoreAudio::new().and_then(|devices| speakers::Speakers::open(devices, out));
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
