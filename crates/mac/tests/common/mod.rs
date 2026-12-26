//! A pretend sound device, and a song whose every sample says where in the song it is.
#![allow(dead_code)] // each test program uses some of this
use engine::*;
use kit::describe::find;
use mac::*;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use time::*;

/// So that what's reserved in a callback is counted.
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

/// How many beats into the song each sample ends on the left, in 1024ths. A steady level on the right.
mod place {
    use kit::*;
    choices!(Fault: No, Stops, Reserves, TooLoud = "Too loud", NotANumber = "Not a number");
    node! {
        id: "test_where", name: "Where", about: "Says where the song is.", takes: [], gives: Sound,
        settings: { fault: Choice(Fault) = Fault::No, "How it goes wrong."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            match set.fault.end() {
                Fault::No | Fault::TooLoud | Fault::NotANumber => {}
                Fault::Stops => panic!("it's meant to"),
                Fault::Reserves => drop(std::hint::black_box(Box::new(1))),
            }
            for i in 0..BLOCK {
                io.sound[i].left = io.song.turn_at(i, Wide::all(1_024.0));
                io.sound[i].right = Wide::all(-0.25);
                if set.fault.end() == Fault::NotANumber {
                    io.sound[i] = Stereo::both(Wide::all(f32::NAN));
                }
                if set.fault.end() == Fault::TooLoud {
                    io.sound[i] =
                        Stereo::both(Wide::all(if i % 2 == 0 { 1_000.0 } else { -1_000.0 }));
                }
            }
        }
    }
}

/// It takes a second to get this loud.
pub const fn aloud(db: f32) -> Out {
    Out {
        db,
        rises: Duration::from_secs(1),
        eases: Duration::ZERO,
        muted: false,
    }
}
/// As loud as the song is.
pub const ALOUD: Out = aloud(0.0);
pub const RIGHT: f32 = -0.25;
pub const STOPS: f32 = 1.0;
pub const RESERVES: f32 = 2.0;
/// It gives 1,000 and -1,000 in turn: 60 dB too loud, and not enough for the engine to stop it.
pub const TOO_LOUD: f32 = 3.0;
pub const NOT_A_NUMBER: f32 = 4.0;

/// At 120 beats a minute.
pub fn song(fault: f32) -> Plan {
    let id = NodeId(1);
    let node = plan::Node {
        set: vec![("fault", Set::Still(fault))],
        ..plan::Node::new(id, find("test_where").unwrap())
    };
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = TempoChange {
        at: Ticks(0),
        bpm: 120.0,
        glides: false,
    };
    Plan {
        time: TimeMap::new(&[signature], &[tempo]).unwrap(),
        tracks: vec![Track {
            nodes: vec![node],
            ..Track::default()
        }],
        cables: vec![],
        heard: id,
    }
}

/// Gets a plan ready for a rate.
pub type Make = Box<dyn FnMut(u32) -> Result<Ready, String>>;

pub fn make(rate: u32) -> Result<Ready, String> {
    Ready::new(song(0.0), rate)
}

/// Does what dawai's song thread does: makes a player for the device's rate, hands it over, and makes another from the
/// same place when the rate changes.
pub struct Song {
    pub keeper: Keeper<Pretend>,
    pub hands: Hands,
    pub make: Make,
    /// Where it goes on from.
    start: Start,
    pub now: Option<Now>,
    failed: Vec<Failed>,
}

pub struct Now {
    remote: Remote,
    pub heard: Heard,
    rate: u32,
}

impl Song {
    pub fn new(
        devices: Pretend,
        make: impl FnMut(u32) -> Result<Ready, String> + 'static,
        start: Start,
        out: Out,
        counts: Arc<Counts>,
    ) -> Song {
        let (keeper, hands) = Keeper::new(devices, out, counts);
        Song {
            keeper,
            hands,
            make: Box::new(make),
            start,
            now: None,
            failed: vec![],
        }
    }

    /// Only the device.
    pub fn look_after(&mut self) -> State {
        self.keeper.look()
    }

    /// The device, and that there's a player that fits it.
    pub fn look(&mut self) -> State {
        let state = self.look_after();
        if let Some(now) = &mut self.now {
            self.failed
                .extend(std::iter::from_fn(|| now.remote.failed()));
        }
        let Some(device) = state.device() else {
            return state;
        };
        if self.now.as_ref().is_some_and(|now| now.rate == device.rate) {
            return state;
        }
        if let Some(now) = &self.now
            && now.heard.samples() > 0
        {
            self.start = now.remote.place();
        }
        match self.play_from(self.start, device.rate, true) {
            Ok(()) => state,
            Err(why) => State::Failed(why),
        }
    }

    pub fn play_from(&mut self, start: Start, rate: u32, aloud: bool) -> Result<(), String> {
        let (player, remote) = Player::new((self.make)(rate)?, start)?;
        let heard = self.hands.play(player, rate, aloud)?;
        self.now = Some(Now {
            remote,
            heard,
            rate,
        });
        Ok(())
    }

    pub fn failed(&mut self) -> Vec<Failed> {
        std::mem::take(&mut self.failed)
    }

    pub fn hush(&mut self) -> bool {
        self.keeper.hush()
    }
}

/// The beat a sample of the song says it's on, however quiet it was made.
pub fn beat(sides: &[f32]) -> f64 {
    assert!(sides[1] < 0.0, "that's silence");
    (sides[0] as f64 / sides[1] as f64) * RIGHT as f64 * 1_024.0
}

/// The world of pretend devices. Every copy is the same one, so a test can change it while it's in use.
///
/// Whoever waits for it comes next. A test that asks for sound in a loop would otherwise take it again at once, and the
/// thread that looks after the device could wait for seconds (#433).
#[derive(Clone, Default)]
pub struct Pretend {
    /// Held only while waiting for the world.
    next: Arc<Mutex<()>>,
    world: Arc<Mutex<World>>,
}

#[derive(Default)]
pub struct World {
    /// The one in use.
    pub device: Option<Device>,
    /// What it says instead of opening.
    pub refuses: Option<&'static str>,
    /// The next time it opens, that takes until something comes here or the other end is dropped.
    pub hangs: Option<Receiver<()>>,
    /// It asks once more while it's being closed, as a real one may.
    pub asks_as_it_stops: bool,
    /// It gives its clock from the first time it asks, so the song waits until it runs evenly. Otherwise it gives none
    /// that first time, and then nothing says how it runs, so the song begins at once.
    pub settles: bool,
    /// Every device that was opened, or that refused.
    pub tried: Vec<Device>,
    /// The device that's playing, and how many samples it has played.
    playing: Option<(Callback, f64)>,
    /// It has asked since it was opened.
    asked: bool,
}

pub struct Playing(Pretend);

impl Drop for Playing {
    fn drop(&mut self) {
        let mut world = self.0.world();
        let (mut callback, clock) = world.playing.take().expect("it was closed twice");
        if world.asks_as_it_stops {
            callback.fill(&mut [0.0; 256], 2, Some(clock));
        }
    }
}

impl Devices for Pretend {
    type Playing = Playing;

    fn current(&mut self) -> Option<Device> {
        self.world().device
    }

    fn open(&mut self, device: Device, callback: Callback) -> Result<Playing, String> {
        let hangs = {
            let mut world = self.world();
            world.tried.push(device);
            world.hangs.take()
        };
        // Meanwhile a test can look at the world.
        if let Some(hangs) = hangs {
            let _ = hangs.recv();
        }
        let mut world = self.world();
        if let Some(why) = world.refuses {
            return Err(why.into());
        }
        assert_eq!(world.device, Some(device), "that one isn't in use");
        assert!(world.playing.is_none(), "two at once");
        world.asked = false;
        world.playing = Some((callback, 0.0));
        drop(world);
        Ok(Playing(self.clone()))
    }
}

impl Pretend {
    pub fn with(id: u32, rate: u32) -> Pretend {
        let it = Pretend::default();
        it.switch(id, rate);
        it
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        let _next = self.next.lock().unwrap();
        self.world.lock().unwrap()
    }

    /// Another device is in use from now on, or the same one at another rate.
    pub fn switch(&self, id: u32, rate: u32) {
        self.world().device = Some(Device { id, rate });
    }

    pub fn tried(&self) -> usize {
        self.world().tried.len()
    }

    pub fn is_playing(&self) -> bool {
        self.world().playing.is_some()
    }

    /// The device asks for this many samples. What was in its memory before is noise.
    pub fn ask(&self, samples: usize, channels: usize) -> Vec<f32> {
        let sound = self.ask_if_open(samples, channels);
        sound.expect("no device is playing")
    }

    /// The same, if it's open.
    pub fn ask_if_open(&self, samples: usize, channels: usize) -> Option<Vec<f32>> {
        let mut world = self.world();
        let tells = world.settles || world.asked;
        world.asked = true;
        let (callback, clock) = world.playing.as_mut()?;
        let mut sound = vec![0.9; samples * channels];
        callback.fill(&mut sound, channels, tells.then_some(*clock));
        *clock += samples as f64;
        Some(sound)
    }

    /// The device goes on without us for this many samples.
    pub fn skip(&self, samples: f64) {
        self.world().playing.as_mut().unwrap().1 += samples;
    }
}
