//! Writes what the muted device would have been given to a file, for a test to look at. The audio thread only copies it:
//! see `Hands::keep` in `speakers`. Here a thread of its own takes it from there, so a slow disk holds up nobody.
use crate::RATE;
use sound_files::NewWav;
use speakers::{Kept, Progress};
use std::path::{Path, PathBuf};
use std::thread::{Builder, JoinHandle, sleep};
use std::time::{Duration, SystemTime};
use time::{BarBeat, Course, TimeMap};

/// The most that can be kept at once, in seconds.
pub const MOST: u32 = 60;

/// How often it's written down. The line has room for much more.
const OFTEN: Duration = Duration::from_millis(20);

pub struct Keeping {
    file: PathBuf,
    rate: u32,
    progress: Progress,
    players: Vec<Player>,
    /// Nothing once it has said how it went.
    writes: Option<JoinHandle<Result<(), String>>>,
    went: Option<Result<(), String>>,
}

/// One that was handed to the device, and where it began.
pub struct Player {
    pub number: u64,
    /// How many samples the song's clock had gone on.
    pub since: i64,
    /// Where the song is on that clock, each from where it began on. There's always one.
    pub courses: Vec<Course>,
    pub time: TimeMap,
}

/// How it goes, for whoever asked for it.
#[derive(Clone, Debug, PartialEq)]
pub struct WhatsKept {
    pub file: PathBuf,
    pub is: Is,
    /// Samples a second, and how many there are so far.
    pub rate: u32,
    pub samples: u64,
    /// Nothing until a song plays.
    pub first: Option<First>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Is {
    /// No song has played since it was asked for.
    Waiting,
    GoingOn,
    /// The file is there.
    Done,
    /// There's no file, and why.
    Failed(String),
}

/// Where the file's first sample is.
#[derive(Clone, Debug, PartialEq)]
pub struct First {
    /// When the device asked for it.
    pub asked: SystemTime,
    /// On the song's own clock, which has [`RATE`] samples a second, and in the song.
    pub sample: i64,
    pub place: BarBeat,
}

impl Keeping {
    /// `wav` will be the file `to`, and `plays` is what plays now, if anything does.
    pub fn new(
        to: &Path,
        mut wav: NewWav,
        mut kept: Kept,
        plays: Option<Player>,
    ) -> Result<Keeping, String> {
        let (rate, progress) = (kept.rate(), kept.progress());
        let file = to.to_path_buf();
        let write = move || {
            let no = |e| format!("{} couldn't be written: {e}", file.display());
            while !kept.take(|sound| wav.add(sound)).map_err(no)?? {
                sleep(OFTEN);
            }
            // Nothing in it is over 0 dB: it was held there before it was turned down.
            wav.finish().map(|_| ()).map_err(no)
        };
        let writes = Builder::new().name("keeps what plays".into()).spawn(write);
        Ok(Keeping {
            file: to.into(),
            rate,
            progress,
            players: plays.into_iter().collect(),
            writes: Some(writes.map_err(|e| format!("it can't be written: {e}"))?),
            went: None,
        })
    }

    /// Another player was handed over. Only the one it begins with has to be known, and that can be this one: the device may
    /// have asked for sound in between.
    pub fn starts(&mut self, player: Player) {
        let began = self.progress.began();
        if began.is_none_or(|began| self.players.iter().all(|it| it.number != began.player)) {
            self.players.push(player);
        }
    }

    pub fn has_ended(&mut self) -> bool {
        if self.writes.as_ref().is_some_and(JoinHandle::is_finished) {
            self.wait();
        }
        self.went.is_some()
    }

    /// Until it's written, or has failed. Only once nothing more comes, or this takes as long as was asked for.
    pub fn wait(&mut self) {
        if let Some(writes) = self.writes.take() {
            let fault = |_| Err("what writes it stopped because of a fault in dawai".into());
            self.went = Some(writes.join().unwrap_or_else(fault));
        }
    }

    pub fn how_is_it(&mut self) -> WhatsKept {
        self.has_ended();
        let began = self.progress.began();
        let first = began.and_then(|began| {
            let mut players = self.players.iter();
            let player = players.find(|player| player.number == began.player)?;
            let later = began.sample as f64 / f64::from(self.rate);
            let sample = player.since + (later * f64::from(RATE)).round() as i64;
            let mut courses = player.courses.iter().rev();
            let course = courses.find(|course| course.began() <= sample);
            let at = course
                .or(player.courses.first())?
                .next(sample, &player.time)
                .tick;
            Some(First {
                asked: began.asked,
                sample,
                place: player.time.bar_beat(at),
            })
        });
        WhatsKept {
            file: self.file.clone(),
            is: match &self.went {
                Some(Ok(())) => Is::Done,
                Some(Err(why)) => Is::Failed(why.clone()),
                None if began.is_none() => Is::Waiting,
                None => Is::GoingOn,
            },
            rate: self.rate,
            samples: self.progress.samples(),
            first,
        }
    }
}
