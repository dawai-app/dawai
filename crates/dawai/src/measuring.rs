//! What a person has measured in a window: the numbers `hear` gives, from the same code, as data. There's one at a time, on a
//! thread of its own beside the song, and a new one takes the place of the one before.
//!
//! It stands still while someone waits for a render, as `hear` does. It never waits for an export, nor an export for it.
use crate::render::{Render, Rendering, Renders};
use link::{Broke, Clash, Measured, Measurement, MeasurementIs, OfTrack, ToMeasure};
use song::{Id, Records};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use time::Ticks;
use tools::{Found, Measuring, NotLoaded, Silence, Sound, Stretch};

/// Belongs to the program, so that no number comes twice. What was measured belongs to the song.
pub(crate) struct Measurements {
    /// A thread of its own.
    thread: Renders,
    /// What goes first: the renders that someone waits for.
    first: Renders,
    begun: u64,
    now: Option<Arc<One>>,
}

/// What's known when it's asked for.
pub(crate) struct Asked {
    /// With a copy of the song. What's rendered of it is worked out later.
    pub render: Render,
    pub what: ToMeasure,
    pub bars: Stretch,
    pub after: u64,
    pub not_landed: Vec<u64>,
    pub not_loaded: Vec<NotLoaded>,
}

/// Only this one is ever written to by its own work. So what comes late of one that has been replaced is never seen.
struct One {
    /// How it was when it was begun.
    is: Measurement,
    how: Mutex<MeasurementIs>,
    cancelled: AtomicBool,
}

impl One {
    fn how(&self) -> MutexGuard<'_, MeasurementIs> {
        self.how.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn goes_on(&self) -> bool {
        !self.cancelled.load(Ordering::Relaxed)
    }

    /// Says so at once, and the work stops within a moment.
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.becomes(MeasurementIs::Cancelled);
    }

    /// What has ended stays as it is.
    fn becomes(&self, how: MeasurementIs) {
        let mut now = self.how();
        if matches!(*now, MeasurementIs::Waiting | MeasurementIs::Going(_)) {
            *now = how;
        }
    }
}

impl Measurements {
    pub fn start(first: Renders) -> Result<Measurements, String> {
        Ok(Measurements {
            thread: Renders::start("measuring")?,
            first,
            begun: 0,
            now: None,
        })
    }

    pub fn now(&self) -> Option<Measurement> {
        let one = self.now.as_ref()?;
        Some(Measurement {
            how: one.how().clone(),
            ..one.is.clone()
        })
    }

    /// Takes the place of the one before at once, and gives its number.
    pub fn begin(&mut self, asked: Asked) -> u64 {
        self.forget();
        self.begun += 1;
        let one = Arc::new(One {
            is: Measurement {
                number: self.begun,
                what: asked.what,
                bars: (asked.bars.first, asked.bars.last),
                after: asked.after,
                not_landed: asked.not_landed,
                missing: { asked.not_loaded.iter() }
                    .map(|one| one.name.clone())
                    .collect(),
                how: MeasurementIs::Waiting,
            },
            how: Mutex::new(MeasurementIs::Waiting),
            cancelled: AtomicBool::new(false),
        });
        self.now = Some(one.clone());
        let (render, bars, first) = (asked.render, asked.bars, self.first.clone());
        let not_loaded = asked.not_loaded;
        self.thread.ask(move || {
            let went = catch_unwind(AssertUnwindSafe(|| {
                measure(&one, render, (bars, &not_loaded), &first)
            }));
            one.becomes(went.unwrap_or_else(|_| fails("there was a fault in dawai".into())));
        });
        self.begun
    }

    /// Whether it's the one there is.
    pub fn cancel(&self, number: u64) -> bool {
        let one = self.now.as_ref().filter(|one| one.is.number == number);
        one.inspect(|one| one.cancel()).is_some()
    }

    /// What was measured was another song.
    pub fn forget(&mut self) {
        if let Some(one) = self.now.take() {
            one.cancel();
        }
    }

    /// Before dawai ends. Once it's forgotten, this waits until nothing goes on any more, but not past that moment.
    pub fn is_over_by(&self, latest: Instant) {
        self.thread.when_free(|| Instant::now() < latest);
    }
}

fn fails(why: String) -> MeasurementIs {
    MeasurementIs::Failed { why, broke: None }
}

/// On the thread for it.
fn measure(
    one: &One,
    mut render: Render,
    (bars, not_loaded): (Stretch, &[NotLoaded]),
    first: &Renders,
) -> MeasurementIs {
    if !waits(one, first) {
        return MeasurementIs::Cancelled;
    }
    let measuring = match Measuring::bars(&render.song, bars, not_loaded) {
        Ok(measuring) => measuring,
        Err(why) => return fails(why),
    };
    render.what = measuring.to_hear().clone().into();
    let rendering = match render.begin() {
        Ok(rendering) => rendering,
        Err(why) => return fails(why),
    };
    let mut listened = Listened {
        rendering,
        one,
        first,
        has_begun: false,
    };
    let found = measuring.measure(&mut listened);
    if !one.goes_on() {
        return MeasurementIs::Cancelled;
    }
    match found {
        Err(why) => fails(why),
        Ok(found) => match &found.broken[..] {
            [] => MeasurementIs::Done(Box::new(told(&measuring, found))),
            [broke, ..] => MeasurementIs::Failed {
                why: format!("{} broke on the way", broke.name),
                broke: Some(Broke {
                    node: broke.node,
                    name: broke.name.clone(),
                    track: broke.track,
                }),
            },
        },
    }
}

/// Waits for the renders that go first. False once it's cancelled.
fn waits(one: &One, first: &Renders) -> bool {
    first.when_free(|| one.goes_on());
    one.goes_on()
}

fn told(measuring: &Measuring, found: Found) -> Measured {
    let ids: Vec<Id> = found.tracks.iter().map(|track| track.id).collect();
    let at = |&(from, to): &(f64, f64)| (measuring.at(from), measuring.at(to));
    let clashes = found.clashes.map(|worst| {
        let each = worst.into_iter().map(|clash| Clash {
            tracks: clash.tracks.map(|place| ids[place]),
            hz: clash.hz,
            at: clash.beats.iter().map(at).collect(),
        });
        each.collect()
    });
    let tracks = found.tracks.iter().map(|track| OfTrack {
        id: track.id,
        silent: track.silent.map(called),
        notes: track.notes.map_or(0, |(many, ..)| many),
        on_kick: track.on_kick,
        goes_nowhere: track.goes_nowhere,
    });
    Measured {
        loudness: found.mix.loudness,
        peak: found.mix.peak,
        over: found.mix.over,
        balance: found.mix.balance,
        tracks: tracks.collect(),
        clashes,
    }
}

/// As app/link/messages.ts has it.
fn called(silence: Silence) -> &'static str {
    match silence {
        Silence::Muted => "muted",
        Silence::LevelOff => "level_off",
        Silence::NoNotesBox => "no_notes_box",
        Silence::NoClip => "no_clip",
        Silence::NoNotes => "no_notes",
        Silence::OutsideBoxes => "outside_boxes",
        Silence::NoRecording => "no_recording",
        Silence::NotLoaded => "not_loaded",
        // If something broke, there are no numbers.
        Silence::Broke(_) | Silence::Unclear => "unclear",
    }
}

/// A render that says how far it is, and ends early once it's cancelled or something in it breaks.
struct Listened<'a> {
    rendering: Rendering,
    one: &'a One,
    first: &'a Renders,
    /// It has given some sound. What broke is only told with that, so a break before it doesn't end it yet.
    has_begun: bool,
}

impl Sound for Listened<'_> {
    fn rate(&self) -> u32 {
        self.rendering.rate()
    }

    fn samples(&self) -> usize {
        self.rendering.samples()
    }

    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        let broke = self.has_begun && !self.rendering.off().is_empty();
        if broke || !waits(self.one, self.first) {
            return None;
        }
        self.has_begun = true;
        let (done, of) = self.rendering.how_far();
        let far = MeasurementIs::Going(done as f64 / of.max(1) as f64);
        self.one.becomes(far);
        self.rendering.piece()
    }

    fn still_sounding(&self) -> bool {
        Sound::still_sounding(&self.rendering)
    }

    fn broken(&mut self) -> Vec<Id> {
        self.rendering.broken()
    }

    fn song(&self) -> &Records {
        Sound::song(&self.rendering)
    }

    fn pitches(&self) -> Vec<Vec<i64>> {
        self.rendering.pitches()
    }

    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)> {
        self.rendering.starts()
    }
}
