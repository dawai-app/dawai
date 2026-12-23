//! Playing a song from start to end, as fast as it goes. [`OpenSong::to_render`](crate::OpenSong::to_render) makes one of
//! these, and that's quick. The rest takes a while and can be done on any thread, so that whoever has the song can go on
//! answering.
use crate::{Off, RATE};
use engine::{Plan, Ready, Start};
use sound_files::NewWav;
use std::path::Path;
use time::Ticks;

/// How long it goes on after the last clip on the timeline, for what still rings.
const TAIL: i64 = 2 * RATE as i64;

/// A render that hasn't begun. It has all it needs, so what's done to the song from now on isn't in it.
pub struct Render {
    plan: Plan,
    samples: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub samples: usize,
    pub off: Vec<Off>,
}

impl Render {
    /// `end` is where the last clip ends.
    pub(crate) fn new(plan: Plan, end: Ticks) -> Render {
        let end = plan.time.seconds(end).nearest_sample(RATE.into());
        Render {
            plan,
            samples: (end + TAIL) as usize,
        }
    }

    /// Plays all of it and hands over the sound in pieces.
    pub fn run(self, take: impl FnMut(&[[f32; 2]])) -> Result<Rendered, String> {
        let ready = Ready::new(self.plan, RATE)?;
        let failed = engine::render(ready, Start::at(Ticks(0)), self.samples, take)?;
        Ok(Rendered {
            samples: self.samples,
            off: failed.into_iter().map(Off::from).collect(),
        })
    }

    /// The same, as a WAV. It refuses a file that's already there. `to` must be known to be ours: see
    /// [`folder::ours`](crate::folder::ours).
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
