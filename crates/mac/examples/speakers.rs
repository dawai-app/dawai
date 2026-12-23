//! Plays a short song round and round through the Mac's sound device, stops by itself, and says how it went.
//!
//!     cargo run --release -p mac --example speakers -- 20
//!
//! That's 20 seconds, **muted**: the device gets silence, and what's measured is the song before that. Anywhere but on
//! a Mac it plays on a pretend device. Ctrl-C stops it early.
//!
//! Only `--play-aloud` makes it heard. It's then quiet, 24 dB below the song's own level, and takes a second to get
//! there. `--louder` after it is 12 dB below, and `--full-level` is the song's own level. Nothing goes above that.
//!
//! Either way the song waits, in silence, until the device has run evenly for a quarter of a second.
//!
//! With `--press-play` it begins the song again every second, and says how long that took to be handed to the device.
//!
//! It fails if the device never asked for sound, the song was silent, or something got out while it was muted.
#![allow(clippy::needless_range_loop)] // as nodes are written
use engine::*;
use kit::describe::find;
use mac::*;
use nodes as _;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use time::*;

/// So that what's reserved in a callback is counted.
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

/// A plucked saw. The engine can't play notes yet, so its switch says when, and its pitch says what.
mod pluck {
    use kit::*;
    node! {
        id: "example_pluck", name: "Pluck", about: "A plucked saw.", takes: [], gives: Sound,
        settings: {
            hit: Switch = false, "Each change is a note.";
            pitch: Hz(20.0..8000.0) = 110.0, "How high it is.";
            length: Ms(20.0..5000.0) = 300.0, "How long it rings.";
        }
    }
    pub struct State<const V: usize> {
        rate: f32,
        turn: f32,
        loud: f32,
        smooth: f32,
        was: bool,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                rate: rate.0,
                turn: 0.0,
                loud: 0.0,
                smooth: 0.0,
                was: false,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let by = set.pitch.end().0[0] / self.rate;
            let fade = (-1000.0 / (set.length.end().0[0] * self.rate)).exp();
            for i in 0..BLOCK {
                if set.hit.at(i) != self.was {
                    (self.was, self.loud) = (set.hit.at(i), 0.5);
                }
                self.turn = (self.turn + by).fract();
                self.loud *= fade;
                self.smooth += (self.loud - self.smooth) * 0.01;
                io.sound[i] = Stereo::both(Wide::all((self.turn * 2.0 - 1.0) * self.smooth));
            }
        }
    }
}

const STEP: i64 = TICKS_PER_QUARTER / 4;
/// Four bars.
const STEPS: i64 = 64;

/// What's played, one note after another: the step, and how many semitones above the lowest A.
fn pluck(notes: impl Iterator<Item = (i64, f32)>, length: f32) -> Vec<(&'static str, Set)> {
    let hold = |step, value| Point {
        at: Ticks(step * STEP),
        value,
        then: Then::Hold,
    };
    let (mut hits, mut pitches) = (vec![hold(-1, 0.0)], vec![]);
    for (i, (step, note)) in notes.enumerate() {
        hits.push(hold(step, (i % 2) as f32));
        pitches.push(hold(step, 27.5 * (note / 12.0).exp2()));
    }
    vec![
        (
            "hit",
            Set::Curve(Curve {
                points: hits.into(),
                patterns: vec![],
            }),
        ),
        (
            "pitch",
            Set::Curve(Curve {
                points: pitches.into(),
                patterns: vec![],
            }),
        ),
        ("length", Set::Still(length)),
    ]
}

/// A bass, and three voices of chords through a filter that an LFO moves, into a limiter.
fn song() -> Result<Plan, String> {
    let (mut tracks, mut cables, mut ids) = (vec![], vec![], 0);
    let mut cable = |from, to, into| {
        let id = CableId(cables.len() as u64);
        cables.push(Cable { id, from, to, into });
    };
    let mut node = |track: &mut Track, is, set| {
        ids += 1;
        let id = NodeId(ids);
        let is = find(is).ok_or(format!("there's no node called {is}"))?;
        track.nodes.push(plan::Node {
            set,
            ..plan::Node::new(id, is)
        });
        Ok::<NodeId, String>(id)
    };
    let mut mix = Track::default();
    let arrives = node(&mut mix, "in", vec![])?;
    let limiter = node(&mut mix, "limiter", vec![])?;
    cable(arrives, limiter, Goes::Sound);
    tracks.push(mix);

    let roots = [8.0, 4.0, 11.0, 6.0]; // F, D flat, A flat, E flat
    let root = move |step: i64| roots[(step / 16) as usize];
    let bass = (0..STEPS)
        .filter(|step| [0, 3, 6, 8, 11, 14].contains(&(step % 16)))
        .map(|step| (step, root(step) + 12.0));
    let mut parts = vec![(pluck(bass, 180.0), 500.0, -6.0)];
    for above in [0.0, 7.0, 12.0] {
        let chord = (0..STEPS)
            .filter(|step| step % 8 == 4)
            .map(|step| (step, root(step) + 36.0 + above));
        parts.push((pluck(chord, 500.0), 1_500.0, -14.0));
    }
    for (set, cutoff, level) in parts {
        let mut track = Track::default();
        let sound = node(&mut track, "example_pluck", set)?;
        let filter = node(&mut track, "filter", vec![("cutoff", Set::Still(cutoff))])?;
        let lfo = node(&mut track, "lfo", vec![])?;
        let level = node(&mut track, "level", vec![("level", Set::Still(level))])?;
        let out = node(&mut track, "out", vec![])?;
        for (from, to) in [
            (sound, filter),
            (filter, level),
            (level, out),
            (out, arrives),
        ] {
            cable(from, to, Goes::Sound);
        }
        cable(lfo, filter, Goes::Setting("cutoff", 12.0));
        tracks.push(track);
    }
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = TempoChange {
        at: Ticks(0),
        bpm: 118.0,
        glides: false,
    };
    let time = TimeMap::new(&[signature], &[tempo]).map_err(|e| e.to_string())?;
    Ok(Plan {
        time,
        tracks,
        cables,
        heard: limiter,
    })
}

const QUIET: Out = Out {
    db: -24.0,
    rises: Duration::from_secs(1),
    eases: Duration::from_secs(1),
    muted: false,
};

/// How long to play, whether it may be heard, and whether it begins again and again. Anything it doesn't know is refused, so a slip never plays aloud.
fn asked() -> Result<(Duration, Out, bool), String> {
    let (mut seconds, mut aloud, mut louder, mut presses) = (20, false, None, false);
    for word in std::env::args().skip(1) {
        match (word.as_str(), word.parse()) {
            ("--play-aloud", _) => aloud = true,
            ("--press-play", _) => presses = true,
            ("--louder", _) if louder.is_none() => louder = Some(-12.0),
            ("--full-level", _) if louder.is_none() => louder = Some(0.0),
            ("--louder" | "--full-level", _) => {
                return Err("Give it --louder or --full-level, not both.".into());
            }
            (_, Ok(number @ 1..=600)) => seconds = number,
            _ => {
                return Err(format!(
                    "It doesn't know {word:?}. Give it 1 to 600 seconds, and --play-aloud if everyone may hear it."
                ));
            }
        }
    }
    let out = match (aloud, louder) {
        (false, None) => Out {
            muted: true,
            ..QUIET
        },
        (false, Some(_)) => {
            return Err("It's muted without --play-aloud, so it can't be louder.".into());
        }
        (true, db) => Out {
            db: db.unwrap_or(QUIET.db),
            ..QUIET
        },
    };
    Ok((Duration::from_secs(seconds), out, presses))
}

static STOP: AtomicBool = AtomicBool::new(false);

/// Ctrl-C ends it as if the time were up, so the sound fades out and the numbers are still printed. A second one ends it
/// at once.
fn stop_on_ctrl_c() {
    const CTRL_C: i32 = 2;
    const AS_USUAL: usize = 0;
    unsafe extern "C" {
        fn signal(number: i32, then: usize) -> usize;
    }
    extern "C" fn stop(_: i32) {
        STOP.store(true, Relaxed);
        // SAFETY: this may be called in here, and changes only what the next Ctrl-C does.
        unsafe { signal(CTRL_C, AS_USUAL) };
    }
    // SAFETY: `stop` takes what a handler takes, and does only what one may.
    unsafe { signal(CTRL_C, stop as extern "C" fn(i32) as usize) };
}

/// Whoever has the song makes its players. This one starts at once, and makes another when the device's rate changes.
struct Song {
    start: Start,
    now: Option<(Remote, Heard, u32)>,
    failed: Vec<Failed>,
    /// For each time Play was pressed with the device running: until the player was made, and until the device was given
    /// its first sample.
    plays: Vec<(Duration, Duration)>,
}

impl Song {
    /// From the start again, with a new player, as dawai does.
    fn press_play(&mut self, speakers: &mut Speakers, from: Start) -> Result<(), String> {
        let Some(State::Playing(Device { rate, .. })) = speakers.state() else {
            return Ok(());
        };
        let pressed = Instant::now();
        let (player, remote) = Player::new(Ready::new(song()?, rate)?, from)?;
        let made = pressed.elapsed();
        let heard = speakers.play(player, rate, true)?;
        while heard.samples() == 0 && pressed.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_micros(100));
        }
        self.plays.push((made, pressed.elapsed()));
        self.now = Some((remote, heard, rate));
        Ok(())
    }

    fn fits(&mut self, speakers: &mut Speakers) -> Result<(), String> {
        speakers.tidy();
        if let Some((remote, heard, _)) = &mut self.now {
            self.failed.extend(std::iter::from_fn(|| remote.failed()));
            if heard.samples() > 0 {
                self.start = remote.place();
            }
        }
        let device = speakers.state().and_then(|state| state.device());
        let made_for = self.now.as_ref().map(|(_, _, rate)| *rate);
        if let Some(Device { rate, .. }) = device
            && made_for != Some(rate)
        {
            let (player, remote) = Player::new(Ready::new(song()?, rate)?, self.start)?;
            // Whether anyone hears it is up to the speakers, which are muted unless they're asked not to be.
            self.now = Some((remote, speakers.play(player, rate, true)?, rate));
        }
        Ok(())
    }
}

fn main() -> Result<(), String> {
    let (long, out, presses) = asked()?;
    let how = match out.muted {
        true => "Muted".into(),
        false => format!("Aloud at {} dB", out.db),
    };
    println!("speakers: {how} for {} s, on {DEVICE}", long.as_secs());
    stop_on_ctrl_c();
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(STEPS * STEP))),
    };
    let mut speakers = Speakers::open(devices()?, out)?;
    let mut song = Song {
        start,
        now: None,
        failed: vec![],
        plays: vec![],
    };
    let began = Instant::now();
    let mut state = None;
    let mut faults = (0, 0);
    let mut pressed = began;
    while began.elapsed() < long && !STOP.load(Relaxed) {
        // The callback only counts. When each one came is worked out here, so it's right to about 20 ms.
        let n = speakers.numbers();
        let now = (n.dropouts, n.overloads.unwrap_or(0));
        if now != faults {
            let (dropouts, overloads) = (now.0 - faults.0, now.1 - faults.1);
            let at = began.elapsed().as_secs_f64();
            println!("{at:6.2} s: {dropouts} dropouts and {overloads} overloads more");
            faults = now;
        }
        song.fits(&mut speakers)?;
        if presses && pressed.elapsed() >= Duration::from_secs(1) {
            pressed = Instant::now();
            song.press_play(&mut speakers, start)?;
        }
        let now = speakers.state();
        if now != state {
            if let Some(now) = &now {
                println!("{:6.2} s: {now:?}", began.elapsed().as_secs_f64());
            }
            state = now;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let (ran, n, failed) = (began.elapsed(), speakers.numbers(), song.failed);
    let plays = song.plays;
    drop(speakers); // it fades out first
    if STOP.load(Relaxed) {
        println!("Stopped by Ctrl-C.");
    }

    let ms = |x: Duration| x.as_secs_f64() * 1e3;
    let db = |x: f32| 20.0 * x.log10();
    let known = |x: Option<u64>| x.map_or("not known".into(), |x| x.to_string());
    println!("started:            {}", n.callbacks > 0);
    println!("ran for:            {:.2} s", ran.as_secs_f64());
    println!("sound given:        {:.2} s", n.played.as_secs_f64());
    println!("callbacks:          {}", n.callbacks);
    println!("samples in the last {}", n.samples);
    println!("dropouts:           {}", n.dropouts);
    println!(
        "overloads:          {} (what the Mac itself counted)",
        known(n.overloads)
    );
    println!(
        "before the song:    {} of those dropouts and {} of those overloads, in silence",
        n.early_dropouts,
        known(n.early_overloads)
    );
    if presses {
        let longest = |which: fn(&(Duration, Duration)) -> Duration| {
            ms(plays.iter().map(which).max().unwrap_or_default())
        };
        let (made, given) = (longest(|play| play.0), longest(|play| play.1));
        println!(
            "Play was pressed:   {} times. Longest until the device had it: {given:.1} ms, {made:.1} ms of that to make the player",
            plays.len()
        );
    }
    println!("over time:          {}", n.over_time);
    if let Some(Longest { took, allowed }) = n.longest {
        let (took, allowed) = (ms(took), ms(allowed));
        let part = took / allowed * 100.0;
        println!("longest callback:   {took:.3} ms of {allowed:.3} ms allowed ({part:.0} %)");
    }
    println!("memory in callback: {}", known(n.memory));
    println!("nodes that failed:  {failed:?}");
    println!("song before mute:   {:.1} dB at its loudest", db(n.song));
    println!("would be given:     {:.1} dB at its loudest", db(n.would));
    println!("given to device:    {:.1} dB at its loudest", db(n.out));

    match () {
        _ if n.callbacks == 0 => Err("the device never asked for sound".into()),
        _ if n.song == 0.0 && matches!(state, Some(State::Starting(_))) => {
            Err("the song hadn't begun yet: the device wasn't running evenly".into())
        }
        _ if n.song == 0.0 => Err("the song itself was silent".into()),
        _ if out.muted && n.out != 0.0 => Err("sound got out while it was muted".into()),
        _ => Ok(()),
    }
}

#[cfg(target_os = "macos")]
const DEVICE: &str = "the Mac's sound device";
#[cfg(target_os = "macos")]
fn devices() -> Result<CoreAudio, String> {
    CoreAudio::new()
}

#[cfg(not(target_os = "macos"))]
use pretend::{DEVICE, devices};
#[cfg(not(target_os = "macos"))]
mod pretend {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::thread::{JoinHandle, sleep, spawn};

    pub const DEVICE: &str = "a pretend device, because this isn't a Mac";

    pub fn devices() -> Result<Pretend, String> {
        Ok(Pretend)
    }

    /// Asks for 128 samples whenever they are due, at 48,000 a second.
    pub struct Pretend;

    pub struct Playing(Arc<AtomicBool>, Option<JoinHandle<()>>);

    impl Drop for Playing {
        fn drop(&mut self) {
            self.0.store(true, Relaxed);
            if let Some(thread) = self.1.take() {
                let _ = thread.join();
            }
        }
    }

    impl Devices for Pretend {
        type Playing = Playing;

        fn current(&mut self) -> Option<Device> {
            Some(Device {
                id: 1,
                rate: 48_000,
            })
        }

        fn open(&mut self, device: Device, mut callback: Callback) -> Result<Playing, String> {
            let stop = Arc::new(AtomicBool::new(false));
            let stopped = stop.clone();
            let thread = spawn(move || {
                let (began, mut played) = (Instant::now(), 0.0);
                let mut sound = [0.0; 256];
                while !stopped.load(Relaxed) {
                    callback.fill(&mut sound, 2, Some(played));
                    played += 128.0;
                    let due = Duration::from_secs_f64(played / device.rate as f64);
                    sleep(due.saturating_sub(began.elapsed()));
                }
            });
            Ok(Playing(stop, Some(thread)))
        }
    }
}
