//! Playing some of the song as fast as it goes, without a sound device. **It's the one render there is:** `dawai render`,
//! what agents hear and what's turned into a recording all go through it.
//!
//! [`OpenSong`](crate::OpenSong) hands over a [`Render`], and that's quick, because it's only a copy of what's written. All
//! the work is done elsewhere, usually by [`Renders`], so whoever has the song can go on answering.
use crate::{Off, RATE};
use ends::Ends;
use engine::{Note, Ready, Start};
use song::{Id, Kind, Part, Records};
use sound_files::NewWav;
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use time::{BarBeat, Seconds, Ticks, TimeMap};
use translator::{Playing, Recordings, Translator, node_id, shut_all_but};

mod ends;

/// Some bars are played from the last bar line that's at least this long before them, and that part is thrown away. So
/// echoes and held notes from before are in them.
const RUN_IN: f64 = 4.0; // seconds

/// A render that hasn't begun. It has all it needs, so what's done to the song from now on isn't in it.
pub struct Render {
    pub(crate) song: Records,
    pub(crate) recordings: Recordings,
    pub(crate) what: What,
}

/// What's played, and what's listened to beside the final mix.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// All of the timeline from its start, and on until what rings has died away: 2 to 30 seconds after the last clip.
    Song,
    /// From one place on the timeline to before another, as when a person presses Play a little before it. That's what a
    /// render of the whole song has there too, except for what depends on where playing began: how far a Free LFO is in its
    /// round, which noise there is outside a Notes box, and an echo from longer ago than the run-in.
    Bars {
        from: Ticks,
        to: Ticks,
        /// Each of these is handed over by itself too, after its level.
        tracks: Vec<Id>,
        /// Only these are in the final mix. The others play too, so that a bass still ducks, but nobody hears them. It's
        /// refused if there are none.
        only_these: bool,
    },
}

/// A render that's going on. It's asked for each next piece, so it can wait between two, or be dropped.
pub struct Rendering {
    engine: engine::Render,
    notes: Vec<Vec<Note>>,
    ends: Ends,
    done: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub samples: usize,
    /// The song never went quiet after its last clip, so it was faded out after 30 seconds.
    pub still_sounding: bool,
    pub off: Vec<Off>,
}

impl Render {
    /// Works out all that's needed to play it. This takes a while: do it away from the song.
    pub fn begin(self) -> Result<Rendering, String> {
        let plan = Translator::default().plan(&self.song, &Playing::new(), &self.recordings)?;
        let time = plan.time.clone();
        let sample = |at: Ticks| time.seconds(at).nearest_sample(RATE.into());
        let (begins, from, ends, tracks, only) = match self.what {
            What::Song => {
                let clips = sample(end(&self.song)) as usize;
                (Ticks(0), Ticks(0), Ends::once_quiet(clips), vec![], &[][..])
            }
            What::Bars {
                from,
                to,
                ref tracks,
                only_these,
            } => {
                if only_these && tracks.is_empty() {
                    return Err("it isn't said which tracks to hear".into());
                }
                if from < Ticks(0) || to <= from {
                    return Err("there's nothing between those two places".into());
                }
                let ends = Ends::At((sample(to) - sample(from)) as usize);
                let places = tracks.iter().map(|&track| place(&self.song, track));
                let places: Vec<_> = places.collect::<Result<_, _>>()?;
                let only = if only_these { &tracks[..] } else { &[] };
                (run_in(from, &time), from, ends, places, only)
            }
        };
        let to = match self.what {
            What::Song => Ticks(i64::MAX),
            What::Bars { to, .. } => to,
        };
        let shut = shut_all_but(&self.song, only);
        let ready = Ready::new(plan, RATE)?;
        let notes = tracks
            .iter()
            .map(|(track, _)| ready.notes(*track, from, to));
        let notes = notes.collect();
        let places: Vec<_> = tracks.iter().map(|(_, out)| node_id(*out)).collect();
        let mut engine = engine::Render::new(ready, Start::at(begins), &places, &shut)?;
        engine.skip((sample(from) - sample(begins)) as usize);
        Ok(Rendering {
            engine,
            notes,
            ends,
            done: 0,
        })
    }

    /// Plays all of it and hands over the final mix in pieces.
    pub fn run(self, mut take: impl FnMut(&[[f32; 2]])) -> Result<Rendered, String> {
        let mut rendering = self.begin()?;
        while let Some(pieces) = rendering.next() {
            pieces.first().into_iter().for_each(|mix| take(mix));
        }
        Ok(rendering.finish())
    }

    /// The same, as a WAV. It refuses a file that's already there. `to` must be known to be ours: see
    /// [`song::folders::ours`].
    pub fn write(self, to: &Path) -> Result<Rendered, String> {
        let couldnt = |e| format!("it couldn't write {}: {e}", to.display());
        let mut wav = NewWav::create(to, RATE).map_err(couldnt)?;
        let mut added = Ok(());
        let rendered = self.run(|piece| {
            if added.is_ok() {
                added = wav.add(piece);
            }
        })?;
        added.and_then(|()| wav.finish()).map_err(couldnt)?;
        Ok(rendered)
    }
}

impl Rendering {
    /// The next piece: the final mix, and then each track that was asked for, in that order. They're all from the same
    /// moment and equally long. Nothing once it's over. It fades nothing, except the last
    /// moment of what's [`still_sounding`](Rendered::still_sounding): whoever measures a piece cut out of a song does that.
    #[allow(clippy::should_implement_trait)] // what it gives is lent
    pub fn next(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        let left = self.ends.at() - self.done;
        if left == 0 {
            return None;
        }
        let pieces = self.engine.next(left);
        self.ends.hears(self.done, pieces);
        self.done += pieces.first().map_or(0, Vec::len);
        Some(pieces)
    }

    /// How many samples it has given, and how many there are. That can become more while the whole song rings out.
    pub fn how_far(&self) -> (usize, usize) {
        (self.done, self.ends.at())
    }

    /// The notes that each of those tracks plays in there. One that's held from before begins right at the start.
    pub fn notes(&self) -> &[Vec<Note>] {
        &self.notes
    }

    /// How it went, up to where it is.
    pub fn finish(mut self) -> Rendered {
        let off = std::iter::from_fn(|| self.engine.failed());
        Rendered {
            off: off.map(Off::from).collect(),
            samples: self.done,
            still_sounding: self.ends.is_cut(),
        }
    }
}

/// Where the last clip on the timeline ends.
fn end(song: &Records) -> Ticks {
    let ends = song.of(Kind::Clip).filter_map(|(_, clip)| {
        let time = |field| clip.get(field).and_then(song::Value::time);
        Some(Ticks(time("at")?.0 + time("for")?.0))
    });
    ends.max().unwrap_or_default()
}

/// Which of the plan's tracks this is, and the node where its sound leaves it.
fn place(song: &Records, track: Id) -> Result<(usize, Id), String> {
    let gone = || format!("{track} isn't a track in this song");
    let mut tracks = song.of(Kind::Track).map(|(id, _)| id);
    // The first is what's in the song itself.
    let at = 1 + tracks.position(|id| id == track).ok_or_else(gone)?;
    Ok((at, song.own_node(track, Part::Out).ok_or_else(gone)?))
}

/// The last bar line that's early enough, or the start of the song.
fn run_in(from: Ticks, time: &TimeMap) -> Ticks {
    let early = Seconds(time.seconds(from).0 - RUN_IN);
    let early = Ticks(time.ticks_at_seconds(early).0.floor() as i64);
    if early <= Ticks(0) {
        return Ticks(0);
    }
    let bar = time.bar_beat(early).bar;
    let line = time.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
    line.unwrap_or_default()
}

type Job = Box<dyn FnOnce() + Send>;

/// A thread for slow work: one thing at a time, in the order they were asked for. It gives way to the sound. One of these
/// renders, and another does what an edit waits for, such as finding hits. A clone asks the same one.
#[derive(Clone)]
pub struct Renders(Sender<Job>);

impl Renders {
    /// With what it does as its name.
    pub fn start(name: &str) -> Result<Renders, String> {
        let (ask, asked) = channel::<Job>();
        let work = move || {
            let _ = mac::gives_way(); // if it's refused it only gives way less
            for job in asked {
                // A fault in one is told to whoever asked for it, by nothing coming, and the next one goes on.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
        };
        let started = thread::Builder::new().name(name.into()).spawn(work);
        started.map_err(|e| format!("it couldn't start the thread for {name}: {e}"))?;
        Ok(Renders(ask))
    }

    /// Does this once everything asked before is done. It doesn't wait for it.
    pub fn ask(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.0.send(Box::new(job)); // it only ends with the last of these
    }
}
