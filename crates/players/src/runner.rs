//! dawai's end. A thread of its own starts helpers, asks them and ends them, so no caller ever waits for one.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::gave::{self, Gave};
use crate::{
    Ask, HELPER_TOO_LONG, MOST_GIVEN, MOST_NOTES, PLAYER_TOO_LONG, READY, To, too_long,
    too_much_given,
};

/// How long a helper may take to start.
const STARTS_WITHIN: Duration = Duration::from_secs(5);
const KILLED: i32 = 9;

/// What to start as a helper. It has to call [`crate::help`].
#[derive(Clone, Debug)]
pub struct Helper {
    pub program: PathBuf,
    pub words: Vec<OsString>,
}

/// How the loop with this number went.
#[derive(Debug)]
pub struct Answer {
    pub id: u64,
    pub went: Result<Gave, Stopped>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stopped {
    /// The player did something wrong.
    Failed { message: String, line: Option<u32> },
    /// It used up its processor time. That's most likely the player's doing, but a very busy computer can make a good one
    /// use several times as much.
    OutOfTime { message: String, line: Option<u32> },
    /// It gave this many notes, and that's more than a loop may.
    TooManyNotes(usize),
    /// There was no answer, and it isn't known to be the player's fault.
    Late(String),
    /// It was let go before it was its turn, so it never ran.
    LetGo,
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Stopped::Failed {
                message,
                line: Some(line),
            } => write!(f, "{message} (line {line})"),
            Stopped::Failed { message, .. }
            | Stopped::OutOfTime { message, .. }
            | Stopped::Late(message) => f.write_str(message),
            Stopped::LetGo => f.write_str("Nobody wanted it any more."),
            Stopped::TooManyNotes(notes) => {
                let (gave, most) = (thousands(*notes), thousands(MOST_NOTES));
                write!(f, "It gave {gave} notes, and {most} is the most.")
            }
        }
    }
}

/// Such as 6,200.
fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let comma = |at: usize| at > 0 && (digits.len() - at).is_multiple_of(3);
    let each = digits.char_indices();
    each.flat_map(|(at, digit)| comma(at).then_some(',').into_iter().chain([digit]))
        .collect()
}

/// Runs players one at a time: those that are playing first, in the order they're asked for, then those being tried.
pub struct Runner {
    asks: Sender<ToDo>,
    answers: Receiver<Answer>,
}

enum ToDo {
    Run(Asked),
    LetGo(u64),
}

struct Asked {
    id: u64,
    ask: Ask,
    trying: bool,
}

impl Runner {
    /// `patience` is how long a loop may take by the clock before its helper is killed.
    pub fn new(helper: Helper, patience: Duration) -> Runner {
        let (asks, asked) = channel();
        let (answer, answers) = channel();
        thread::spawn(move || {
            let mut running = None;
            let mut waiting = Waiting {
                asked,
                let_go: vec![],
                playing: VecDeque::new(),
                trying: VecDeque::new(),
            };
            while let Some((id, ask)) = waiting.next() {
                let went = match ask {
                    Some(ask) => run(&helper, &mut running, &ask, patience),
                    None => Err(Stopped::LetGo),
                };
                if went.as_ref().is_err_and(|why| *why != Stopped::LetGo) {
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

    /// Asks for a loop that's about to play, and returns at once. The answer has the same `id`.
    pub fn play(&self, id: u64, ask: Ask) {
        self.ask(Asked {
            id,
            ask,
            trying: false,
        });
    }

    /// Asks for a loop only to see how it goes. It waits behind all that's about to play.
    pub fn try_out(&self, id: u64, ask: Ask) {
        self.ask(Asked {
            id,
            ask,
            trying: true,
        });
    }

    /// Takes this one out of the line. If it hasn't begun, it never runs, and the answer says so.
    pub fn let_go(&self, id: u64) {
        let _ = self.asks.send(ToDo::LetGo(id));
    }

    fn ask(&self, asked: Asked) {
        // The thread only ends when this is dropped.
        let _ = self.asks.send(ToDo::Run(asked));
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

/// What's been asked for and hasn't run yet.
struct Waiting {
    asked: Receiver<ToDo>,
    let_go: Vec<u64>,
    playing: VecDeque<Asked>,
    trying: VecDeque<Asked>,
}

impl Waiting {
    /// The next one, and what to run for it. Nothing if it was let go. It waits for one if there's none, and ends when nobody can ask any more.
    fn next(&mut self) -> Option<(u64, Option<Ask>)> {
        loop {
            // Everything asked since the last one ran is sorted first, so one to play never waits behind a try.
            match self.asked.try_recv() {
                Ok(asked) => self.sort(asked),
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {
                    if let Some(id) = self.let_go.pop() {
                        return Some((id, None));
                    }
                    if let Some(next) = self.playing.pop_front().or_else(|| self.trying.pop_front())
                    {
                        return Some((next.id, Some(next.ask)));
                    }
                    let asked = self.asked.recv().ok()?;
                    self.sort(asked);
                }
            }
        }
    }

    fn sort(&mut self, to_do: ToDo) {
        let asked = match to_do {
            ToDo::Run(asked) => asked,
            ToDo::LetGo(id) => {
                let waiting = self.playing.len() + self.trying.len();
                self.playing.retain(|one| one.id != id);
                self.trying.retain(|one| one.id != id);
                // One that has run, or runs now, has its own answer.
                if self.playing.len() + self.trying.len() < waiting {
                    self.let_go.push(id);
                }
                return;
            }
        };
        if asked.trying {
            &mut self.trying
        } else {
            &mut self.playing
        }
        .push_back(asked);
    }
}

fn run(
    helper: &Helper,
    running: &mut Option<Running>,
    ask: &Ask,
    patience: Duration,
) -> Result<Gave, Stopped> {
    let running = match running {
        Some(running) => running,
        None => running.insert(Running::start(helper).map_err(Stopped::Late)?),
    };
    let failed = |message| Stopped::Failed {
        message,
        line: None,
    };
    let out_of_time = |message, line| Stopped::OutOfTime { message, line };
    let _ = running.asks.send(ask.lines());
    match running.said.recv_timeout(patience) {
        Ok(Said::Line(line)) => match serde_json::from_str::<Value>(&line) {
            Ok(mut said) if said.get("gave").is_some() => {
                let gave = said["gave"].take();
                match gave::how_many(&gave) {
                    notes if notes > MOST_NOTES => Err(Stopped::TooManyNotes(notes)),
                    _ => gave::read(gave, ask).map_err(failed),
                }
            }
            Ok(said) if said["wrong"].is_string() => {
                let message = said["wrong"].as_str().unwrap_or_default().into();
                let line = said["line"].as_u64().map(|line| line as u32);
                Err(match said["out_of_time"].as_bool() {
                    Some(true) => out_of_time(message, line),
                    _ => Stopped::Failed { message, line },
                })
            }
            Ok(_) if matches!(ask.to, To::Setting) => Err(failed("loop gave nothing back.".into())),
            Ok(_) => Err(failed(
                "loop gave nothing back. For silence, return an empty list.".into(),
            )),
            Err(_) => Err(failed("What it gave back can't be read.".into())),
        },
        Ok(Said::TooMuch) => Err(failed(too_much_given())),
        Ok(Said::Gone) | Err(RecvTimeoutError::Disconnected) => Err(match running.end() {
            Some(how) if how.code() == Some(PLAYER_TOO_LONG) => out_of_time(too_long(), None),
            Some(how) if how.code() == Some(HELPER_TOO_LONG) => {
                Stopped::Late("Its helper took too long to get ready or clear up. The song may be too big for it.".into())
            }
            Some(how) if how.signal() == Some(KILLED) => {
                Stopped::Late("Its helper was killed.".into())
            }
            Some(_) => failed("It crashed its helper.".into()),
            // Only the clock says so, and that's never the player's fault.
            None => Stopped::Late("Its helper stopped answering.".into()),
        }),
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
