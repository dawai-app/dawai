//! A dawai that's running, and a place of its own to run it in.
#![allow(dead_code)] // each test program uses some of this

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// What a window looks up before it connects, in the folder dawai keeps its own things in.
pub fn window_secret(data: &Path) -> String {
    secret(data, "window_secret")
}

/// What only the Mac app looks up there.
pub fn app_secret(data: &Path) -> String {
    secret(data, "app_secret")
}

fn secret(data: &Path, whose: &str) -> String {
    let said = fs::read_to_string(data.join("running.json")).expect("it's there");
    let said: serde_json::Value = serde_json::from_str(&said).expect("one line");
    said[whose].as_str().expect("a secret").into()
}

pub const DAWAI: &str = env!("CARGO_BIN_EXE_dawai");
/// Only a fault takes this long.
const LONG: Duration = Duration::from_secs(60);

/// A new empty folder, which is also the home folder of what's started in it. It's removed at the end.
pub struct Place(PathBuf);

impl Place {
    pub fn new() -> Place {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("starts-{}-{n}", std::process::id());
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Place(path)
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    pub fn command(&self, words: &[OsString]) -> Command {
        let mut command = Command::new(DAWAI);
        command
            .args(words)
            .env("HOME", &self.0)
            .env("TMPDIR", &self.0)
            .current_dir(&self.0);
        command
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The words to start it with: a folder, then the ports for agents and the window. It has a song for tests, that nobody
/// saves.
pub fn both(data: &Path, ports: (u16, u16)) -> Vec<OsString> {
    with(data, ports, &["--test-song", "1"])
}

/// The same with these after them, which have to say what song.
pub fn with(data: &Path, (agents, window): (u16, u16), more: &[&str]) -> Vec<OsString> {
    let mut words = vec![
        "--data".into(),
        data.into(),
        "--agents-port".into(),
        agents.to_string().into(),
        "--window-port".into(),
        window.to_string().into(),
    ];
    words.extend(more.iter().map(OsString::from));
    words
}

/// Why it wouldn't start. It says nothing on its output then.
pub fn refused(place: &Place, words: &[OsString]) -> String {
    match Dawai::try_start(place, words) {
        Ok(_) => panic!("it started with {words:?}"),
        Err(why) => why,
    }
}

pub fn until(what: &str, mut so: impl FnMut() -> bool) {
    let since = Instant::now();
    while !so() {
        assert!(since.elapsed() < LONG, "waited too long until {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Whether there was anyone to send it to.
pub fn send(signal: &str, id: u32) -> bool {
    Command::new("kill")
        .args([format!("-{signal}"), id.to_string()])
        .stderr(Stdio::null())
        .status()
        .expect("kill runs")
        .success()
}

/// It's killed when this is dropped, so a failed test leaves nothing running.
pub struct Dawai {
    pub child: Child,
    /// 0 if it let no agents in.
    pub agents: u16,
    pub window: u16,
    /// The line it said when it was ready.
    pub said: String,
    /// Where to ask it something and where it answers, if it was started to be asked.
    talks: Option<(ChildStdin, BufReader<ChildStdout>)>,
}

impl Dawai {
    pub fn of(child: Child) -> Dawai {
        Dawai {
            child,
            agents: 0,
            window: 0,
            said: String::new(),
            talks: None,
        }
    }

    pub fn start(place: &Place, data: &str, ports: (u16, u16)) -> Dawai {
        Dawai::try_start(place, &both(&place.at(data), ports)).unwrap_or_else(|why| panic!("{why}"))
    }

    /// One that plays a song for tests, on a clock that only moves when it's told to.
    pub fn stepped(place: &Place, data: &str, song: u32) -> Dawai {
        Dawai::with_song(place, data, song, &["--stepped"])
    }

    /// One with a song that's kept, on a clock that only moves when it's told to. `more` says which song.
    pub fn keeps(place: &Place, data: &str, more: &[&str]) -> Dawai {
        let words = with(&place.at(data), (0, 0), &[more, &["--stepped"]].concat());
        Dawai::start_with(place, &words, Stdio::piped()).unwrap_or_else(|why| panic!("{why}"))
    }

    /// The folder of the song it has open.
    pub fn song(&self) -> PathBuf {
        let said: serde_json::Value = serde_json::from_str(&self.said).expect("one line");
        said["song"].as_str().expect("it's kept").into()
    }

    /// One that wasn't started to be asked anything.
    pub fn deaf(place: &Place, data: &str, song: u32) -> Dawai {
        Dawai::with_song(place, data, song, &[])
    }

    fn with_song(place: &Place, data: &str, song: u32, more: &[&str]) -> Dawai {
        let song = song.to_string();
        let words = with(
            &place.at(data),
            (0, 0),
            &[&["--test-song", &*song], more].concat(),
        );
        let started = Dawai::start_with(place, &words, Stdio::piped());
        started.unwrap_or_else(|why| panic!("{why}"))
    }

    pub fn try_start(place: &Place, words: &[OsString]) -> Result<Dawai, String> {
        Dawai::start_with(place, words, Stdio::null())
    }

    fn start_with(place: &Place, words: &[OsString], input: Stdio) -> Result<Dawai, String> {
        let mut command = place.command(words);
        command
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut dawai = Dawai::of(command.spawn().expect("it starts"));
        let mut out = BufReader::new(dawai.child.stdout.take().expect("its output"));
        let mut said = String::new();
        out.read_line(&mut said).expect("it's text");
        if said.is_empty() {
            let mut why = String::new();
            let err = dawai.child.stderr.as_mut().expect("its errors");
            err.read_to_string(&mut why).expect("it's text");
            let how = dawai.child.wait().expect("it ends");
            assert!(matches!(how.code(), Some(2 | 3)), "{how}: {why}");
            return Err(why);
        }
        assert!(dawai.hears(&said), "{said}");
        // Nobody reads what it says from here on, as when whoever started it is gone.
        dawai.child.stderr = None;
        dawai.talks = dawai.child.stdin.take().map(|asks| (asks, out));
        Ok(dawai)
    }

    /// Sends it one line, and doesn't wait for an answer.
    pub fn asks(&mut self, line: &str) {
        let (asks, _) = self.talks.as_mut().expect("it can be asked");
        writeln!(asks, "{line}").expect("it's still there");
    }

    /// Sends it one line, and gives what it answers.
    pub fn answers(&mut self, line: &str) -> serde_json::Value {
        self.asks(line);
        let (_, answers) = self.talks.as_mut().expect("it can be asked");
        let mut answer = String::new();
        answers.read_line(&mut answer).expect("it's text");
        serde_json::from_str(&answer).expect("it's one answer")
    }

    /// The same, for what it can do.
    pub fn does(&mut self, line: &str) -> serde_json::Value {
        let answer = self.answers(line);
        assert_eq!(answer["ok"], true, "{line}: {answer}");
        answer
    }

    /// What else it said, once it has stopped.
    pub fn rest(&mut self) -> String {
        let (_, answers) = self.talks.as_mut().expect("it can be read");
        let mut rest = String::new();
        answers.read_to_string(&mut rest).expect("it's text");
        rest
    }

    /// Nobody asks it anything any more.
    pub fn is_left_alone(&mut self) {
        self.talks = None;
    }

    /// Takes the ports from what it said. False if that isn't the line that says it's ready.
    pub fn hears(&mut self, said: &str) -> bool {
        let line: serde_json::Value = serde_json::from_str(said).unwrap_or_default();
        let port = |name: &str| {
            line[name]
                .as_u64()
                .and_then(|port| u16::try_from(port).ok())
        };
        // Without agents it says why.
        let none = line["no_agents"].is_string().then_some(0);
        let (Some(agents), Some(window)) = (port("agents_port").or(none), port("window_port"))
        else {
            return false;
        };
        (self.agents, self.window, self.said) = (agents, window, said.into());
        line["ready"] == true
    }

    /// Whether the line in the folder is what it said, with the two secrets as well, which aren't the same.
    pub fn said_in(&self, line: &str) -> bool {
        let read = |line: &str| serde_json::from_str::<serde_json::Value>(line).ok();
        let (Some(said), Some(mut in_folder)) = (read(&self.said), read(line)) else {
            return false;
        };
        let secrets = ["app_secret", "window_secret"].map(|whose| {
            let secret = in_folder.as_object_mut()?.remove(whose)?;
            Some(secret.as_str()?.to_string()).filter(|secret| !secret.is_empty())
        });
        let [Some(app), Some(window)] = secrets else {
            return false;
        };
        line.ends_with('\n') && app != window && in_folder == said
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().expect("it can be asked").is_none()
    }

    /// Tells it to stop, and it does so properly.
    pub fn stops(&mut self, signal: &str) {
        assert!(self.is_running());
        assert!(send(signal, self.child.id()));
        until("it stopped", || !self.is_running());
        let how = self.child.wait().expect("it ended");
        assert_eq!(how.code(), Some(0), "{signal}: {how}");
    }

    /// Ends it the hard way, as a crash would.
    pub fn dies(&mut self) {
        self.child.kill().expect("it's ours");
        self.child.wait().expect("it ended");
    }
}

impl Drop for Dawai {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
