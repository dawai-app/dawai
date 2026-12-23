//! A dawai that's running, and a place of its own to run it in.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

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

    /// Everything in it. Links aren't followed.
    pub fn all(&self) -> Vec<PathBuf> {
        let mut all = vec![];
        let mut to_go = vec![self.0.clone()];
        while let Some(folder) = to_go.pop() {
            for found in fs::read_dir(folder).expect("a folder") {
                let found = found.expect("it's there");
                if found.file_type().expect("it's there").is_dir() {
                    to_go.push(found.path());
                }
                all.push(found.path());
            }
        }
        all.sort();
        all
    }

    pub fn command(&self, words: &[OsString]) -> Command {
        let mut command = Command::new(DAWAI);
        command
            .args(words)
            .env("HOME", &self.0)
            .current_dir(&self.0);
        command
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The words to start it with: a folder, then the ports for agents and the window.
pub fn both(data: &Path, (agents, window): (u16, u16)) -> Vec<OsString> {
    vec![
        "--data".into(),
        data.into(),
        "--agents-port".into(),
        agents.to_string().into(),
        "--window-port".into(),
        window.to_string().into(),
    ]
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
    pub agents: u16,
    pub window: u16,
    /// The line it said when it was ready.
    pub said: String,
}

impl Dawai {
    pub fn of(child: Child) -> Dawai {
        Dawai {
            child,
            agents: 0,
            window: 0,
            said: String::new(),
        }
    }

    pub fn start(place: &Place, data: &str, ports: (u16, u16)) -> Dawai {
        Dawai::try_start(place, &both(&place.at(data), ports)).unwrap_or_else(|why| panic!("{why}"))
    }

    pub fn try_start(place: &Place, words: &[OsString]) -> Result<Dawai, String> {
        let mut command = place.command(words);
        command
            .stdin(Stdio::null())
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
            assert_eq!(how.code(), Some(2), "{why}");
            return Err(why);
        }
        assert!(dawai.hears(&said), "{said}");
        // Nobody reads what it says from here on, as when whoever started it is gone.
        dawai.child.stderr = None;
        Ok(dawai)
    }

    /// Takes the ports from what it said. False if that isn't the line that says it's ready.
    pub fn hears(&mut self, said: &str) -> bool {
        let line: serde_json::Value = serde_json::from_str(said).unwrap_or_default();
        let port = |name: &str| {
            line[name]
                .as_u64()
                .and_then(|port| u16::try_from(port).ok())
        };
        let (Some(agents), Some(window)) = (port("agents_port"), port("window_port")) else {
            return false;
        };
        (self.agents, self.window, self.said) = (agents, window, said.into());
        line["ready"] == true
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().expect("it can be asked").is_none()
    }

    /// Asks it to stop, and it does so properly.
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

/// A process someone else started, by its number. It's killed when this is dropped.
pub struct Orphan(pub u32);

impl Drop for Orphan {
    fn drop(&mut self) {
        send("KILL", self.0);
    }
}
