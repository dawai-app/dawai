//! What a person has measured in a window: the numbers `hear` gives, from the same code, as data. Or the push that `hear` with
//! `aim` finds, which is only found here: [`OpenSong`](crate::OpenSong) sets it, if it still may. There's one at a time, on a
//! thread of its own beside the song, and a new one takes the place of the one before.
//!
//! It stands still while someone waits for a render, as `hear` does. It never waits for an export, nor an export for it.
use crate::Off;
use crate::render::{Render, Rendering, Renders};
use link::{
    Broke, Clash, End, FoundPush, Measured, Measurement, MeasurementIs, OfTrack, ToMeasure,
};
use song::{Hold, Id, Records, Value};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use time::Ticks;
use tools::{Find, Found, Measuring, NotLoaded, Push, Reach, Silence, Sound, Stretch};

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
    /// The push of this is looked for, to reach this loudness. Then nothing else is measured.
    pub aim: Option<((Id, &'static str), f64)>,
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

    /// Says so at once, and the work stops within a moment. A push that was just found is never set then.
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        let mut now = self.how();
        if now.goes_on() || matches!(*now, MeasurementIs::Found(_)) {
            *now = MeasurementIs::Cancelled;
        }
    }

    /// What has ended stays as it is.
    fn becomes(&self, how: MeasurementIs) {
        let mut now = self.how();
        if now.goes_on() {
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
                aim: asked.aim.map(|(_, aim)| aim),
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
        let (not_loaded, aim) = (asked.not_loaded, asked.aim);
        self.thread.ask(move || {
            let went = catch_unwind(AssertUnwindSafe(|| match aim {
                Some(aim) => finds_push(&one, render, bars, aim, &first),
                None => measure(&one, render, (bars, &not_loaded), &first),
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
    let far = |done| {
        let goes_on = waits(one, first);
        one.becomes(MeasurementIs::Going(done));
        goes_on
    };
    let mut listened = Listened::new(rendering, &far);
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

/// On the thread for it. The first try is the song as it is.
fn finds_push(
    one: &One,
    mut render: Render,
    bars: Stretch,
    (limiter, aim): ((Id, &'static str), f64),
    first: &Renders,
) -> MeasurementIs {
    if !waits(one, first) {
        return MeasurementIs::Cancelled;
    }
    match Measuring::bars(&render.song, bars, &[]) {
        Ok(measuring) => render.what = measuring.to_hear().clone().into(),
        Err(why) => return fails(why),
    }
    let far = |nth, done| {
        let goes_on = waits(one, first);
        one.becomes(MeasurementIs::Trying { nth, done });
        goes_on
    };
    let (now, off) = match render.loudness_of(render.song.clone(), &|done| far(1, done)) {
        Ok(Some(heard)) => heard,
        Ok(None) => return MeasurementIs::Cancelled,
        Err(why) => return fails(why),
    };
    if let Some(off) = off.first() {
        return broke(&render.song, off.node);
    }
    // Nobody waits for an answer, so it has all the time it needs.
    const PLENTY: Duration = Duration::from_secs(1_000_000);
    let find = Find {
        limiter,
        aim,
        now,
        done_by: Instant::now() + PLENTY,
        is_wanted: &|| one.goes_on(),
    };
    match render.find_push_while(&find, &|nth, done| far(nth + 1, done)) {
        Ok(Push::Found {
            push,
            loudness,
            how,
        }) => MeasurementIs::Found(FoundPush {
            push,
            loudness,
            is_reached: how == Reach::Reached,
            end: end(&render.song, limiter, push),
        }),
        Ok(Push::Nothing) => fails("the song is too quiet to measure".into()),
        Ok(Push::OutOfTime) => MeasurementIs::Cancelled,
        Ok(Push::Broke(nodes)) => match nodes.first() {
            Some(node) => broke(&render.song, *node),
            None => fails("something broke on the way".into()),
        },
        Err(why) => fails(why),
    }
}

fn broke(song: &Records, node: Id) -> MeasurementIs {
    let name = song.name(node).unwrap_or("something").to_string();
    MeasurementIs::Failed {
        why: format!("{name} broke on the way"),
        broke: Some(Broke {
            node,
            name,
            track: song.track_of(node),
        }),
    }
}

/// Which end of its range that push is at, in the tenths it's found in.
fn end(song: &Records, (limiter, setting): (Id, &str), push: f64) -> Option<End> {
    let is = song.value(limiter, "is");
    let is = is.as_ref().and_then(Value::text)?;
    let Hold::Number { low, high } = song.nodes().get(is)?.setting(setting)?.holds else {
        return None;
    };
    if push > high - 0.1 {
        Some(End::Up)
    } else if push < low + 0.1 {
        Some(End::Down)
    } else {
        None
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
        // The window has no words for an end that's set yet (#2074).
        Silence::Broke(_) | Silence::AfterTheEnd | Silence::Unclear => "unclear",
    }
}

/// A render that says how far it is, and ends early once it's stopped or something in it breaks.
pub(crate) struct Listened<'a> {
    rendering: Rendering,
    /// Hears how far it is, from 0 to 1, before each piece. False stops it.
    goes_on: &'a dyn Fn(f64) -> bool,
    /// It has given some sound. What broke is only told with that, so a break before it doesn't end it yet.
    has_begun: bool,
    was_stopped: bool,
}

impl<'a> Listened<'a> {
    pub fn new(rendering: Rendering, goes_on: &'a dyn Fn(f64) -> bool) -> Listened<'a> {
        Listened {
            rendering,
            goes_on,
            has_begun: false,
            was_stopped: false,
        }
    }

    /// What broke in it. Nothing if it was stopped, because then its numbers are of only a part.
    pub fn off(mut self) -> Option<Vec<Off>> {
        (!self.was_stopped).then(|| self.rendering.off().to_vec())
    }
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
        if broke {
            return None;
        }
        let (done, of) = self.rendering.how_far();
        if !(self.goes_on)(done as f64 / of.max(1) as f64) {
            self.was_stopped = true;
            return None;
        }
        self.has_begun = true;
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
