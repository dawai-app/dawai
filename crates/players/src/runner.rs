//! dawai's end. A thread of its own starts helpers, asks them and ends them, so no caller ever waits for one.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{ENDED_ITSELF, MOST_GIVEN, READY, too_long, too_much_given};

/// How long a helper may take to start.
const STARTS_WITHIN: Duration = Duration::from_secs(5);
const KILLED: i32 = 9;

/// What to start as a helper. It has to call [`crate::help`].
#[derive(Clone, Debug)]
pub struct Helper {
    pub program: PathBuf,
    pub words: Vec<OsString>,
}

/// One loop to run. This and [`Ask::line`] are all that says what a player is given.
#[derive(Clone, Debug)]
pub struct Ask {
    pub code: String,
    pub seed: u64,
    pub n: u64,
    pub beats: f64,
    pub key: String,
    pub notes: Vec<Note>,
    pub tracks: Vec<(String, Vec<Note>)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub at: f64,
    pub pitch: f64,
    pub length: f64,
    pub velocity: f64,
}

impl Ask {
    fn line(&self) -> String {
        let notes = |notes: &[Note]| -> Value {
            let note = |x: &Note| json!({ "at": x.at, "pitch": x.pitch, "length": x.length, "velocity": x.velocity });
            notes.iter().map(note).collect()
        };
        let tracks: serde_json::Map<_, _> = self
            .tracks
            .iter()
            .map(|(name, all)| (name.clone(), notes(all)))
            .collect();
        json!({
            "code": self.code,
            "seed": self.seed,
            "given": {
                "n": self.n,
                "beats": self.beats,
                "key": self.key,
                "notes": notes(&self.notes),
                "tracks": tracks,
            },
        })
        .to_string()
    }
}

/// How the loop with this number went.
#[derive(Debug)]
pub struct Answer {
    pub id: u64,
    pub went: Result<Value, Stopped>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stopped {
    /// The player did something wrong.
    Failed { message: String, line: Option<u32> },
    /// There was no answer, and it isn't known to be the player's fault.
    Late(String),
}

/// Runs players one at a time, in the order they're asked for.
pub struct Runner {
    asks: Sender<(u64, Ask)>,
    answers: Receiver<Answer>,
}

impl Runner {
    /// `patience` is how long a loop may take by the clock before its helper is killed.
    pub fn new(helper: Helper, patience: Duration) -> Runner {
        let (asks, asked) = channel::<(u64, Ask)>();
        let (answer, answers) = channel();
        thread::spawn(move || {
            let mut running = None;
            for (id, ask) in asked {
                let went = run(&helper, &mut running, ask.line(), patience);
                if went.is_err() {
                    // Dropping it ends it. Whatever is asked next gets a new one.
                    running = None;
                }
                if answer.send(Answer { id, went }).is_err() {
                    break;
                }
            }
        });
        Runner { asks, answers }
    }

    /// Asks for a loop, and returns at once.
    pub fn ask(&self, id: u64, ask: Ask) {
        // The thread only ends when this is dropped.
        let _ = self.asks.send((id, ask));
    }

    /// The next answer, if there is one yet.
    pub fn answer(&self) -> Option<Answer> {
        self.answers.try_recv().ok()
    }

    /// Waits for the next answer. For tests and trying out: never call it where the sound waits.
    pub fn wait(&self, longest: Duration) -> Option<Answer> {
        self.answers.recv_timeout(longest).ok()
    }
}

fn run(
    helper: &Helper,
    running: &mut Option<Running>,
    line: String,
    patience: Duration,
) -> Result<Value, Stopped> {
    let running = match running {
        Some(running) => running,
        None => running.insert(Running::start(helper).map_err(Stopped::Late)?),
    };
    let failed = |message| {
        Err(Stopped::Failed {
            message,
            line: None,
        })
    };
    let _ = running.asks.send(line);
    match running.said.recv_timeout(patience) {
        Ok(Said::Line(line)) => match serde_json::from_str::<Value>(&line) {
            Ok(mut said) if said.get("gave").is_some() => Ok(said["gave"].take()),
            Ok(said) if said["wrong"].is_string() => Err(Stopped::Failed {
                message: said["wrong"].as_str().unwrap_or_default().into(),
                line: said["line"].as_u64().map(|line| line as u32),
            }),
            _ => failed("What it gave back can't be read.".into()),
        },
        Ok(Said::TooMuch) => failed(too_much_given()),
        Ok(Said::Gone) | Err(RecvTimeoutError::Disconnected) => match running.end() {
            Some(how) if how.code() == Some(ENDED_ITSELF) => failed(too_long()),
            Some(how) if how.signal() == Some(KILLED) => {
                Err(Stopped::Late("Its helper was killed.".into()))
            }
            _ => failed("It crashed its helper.".into()),
        },
        Err(RecvTimeoutError::Timeout) => Err(Stopped::Late(format!(
            "There was no answer after {} ms.",
            patience.as_millis()
        ))),
    }
}

enum Said {
    Line(String),
    TooMuch,
    Gone,
}

/// A helper that's running. A thread of its own writes to it and reads from it, because either can get stuck. Killing
/// the helper frees that thread.
struct Running {
    child: Child,
    asks: Sender<String>,
    said: Receiver<Said>,
}

impl Running {
    fn start(helper: &Helper) -> Result<Running, String> {
        let cant = |why: &str| format!("The helper that runs players can't be started: {why}");
        let mut child = Command::new(&helper.program)
            .args(&helper.words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| cant(&e.to_string()))?;
        let pipes = (child.stdin.take(), child.stdout.take());
        let (asks, asked) = channel::<String>();
        let (say, said) = channel();
        // From here on, dropping this ends the process.
        let running = Running { child, asks, said };
        let (Some(mut to), Some(from)) = pipes else {
            return Err(cant("it can't be spoken to"));
        };
        thread::spawn(move || {
            let mut from = BufReader::new(from);
            if say.send(read(&mut from)).is_err() {
                return;
            }
            for line in asked {
                // If it's gone, reading says so.
                let _ = to
                    .write_all(line.as_bytes())
                    .and_then(|()| to.write_all(b"\n"));
                if say.send(read(&mut from)).is_err() {
                    return;
                }
            }
        });
        match running.said.recv_timeout(STARTS_WITHIN) {
            Ok(Said::Line(line)) if line == READY => Ok(running),
            Ok(Said::Line(_) | Said::TooMuch) => Err(cant("what was started isn't a helper")),
            Ok(Said::Gone) => Err(cant("it ended straight away")),
            Err(_) => Err(cant("it took too long")),
        }
    }

    /// How it ended, once it has closed its end. That's a moment before the process is gone.
    fn end(&mut self) -> Option<ExitStatus> {
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(1) {
            match self.child.try_wait() {
                Ok(None) => thread::sleep(Duration::from_millis(1)),
                Ok(how) => return how,
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One line, never keeping more than a loop may give.
fn read(from: &mut impl BufRead) -> Said {
    // A little more than the most that's given, for what's put round it.
    let most = MOST_GIVEN + 100;
    let mut line = Vec::new();
    match from.by_ref().take(most as u64).read_until(b'\n', &mut line) {
        Ok(_) if line.ends_with(b"\n") => {
            line.pop();
            Said::Line(String::from_utf8_lossy(&line).into_owned())
        }
        Ok(_) if line.len() == most => Said::TooMuch,
        _ => Said::Gone,
    }
}
