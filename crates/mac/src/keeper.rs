//! Keeps the song playing whatever happens to the sound device.
use crate::callback::{Callback, Home, Hush, Out};
use crate::counts::Counts;
use crate::voice::{Hands, Rest, connect};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

// These count looks, and `Speakers` does one that counts ten times a second.

/// How many go by without a callback before the device counts as stopped.
const STOPPED: u32 = 10;
/// The same before its first callback. Bluetooth headphones can take seconds over that.
const NEVER_BEGAN: u32 = 50;
/// How many go by before it tries again to open a device that couldn't be.
const REFUSED: u32 = 10;
/// The last two are twice as long each time in a row that nothing came of it, but no more often than this.
const DOUBLED: u32 = 3;

/// How long the device stays open, on silence, when the song is paused and nothing rings any more. Play is instant until
/// then.
const RESTS: Duration = Duration::from_secs(60);

/// A device, and how many samples a second it plays now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: u32,
    pub rate: u32,
}

/// Where sound can go: the Mac's own devices, or a test's pretend ones.
pub trait Devices {
    /// A device that's playing. Once this is dropped, the callback isn't running and never will again.
    type Playing;

    /// The one that sound should go to now, if there is any.
    fn current(&mut self) -> Option<Device>;

    /// Starts it. From then on it asks the callback for sound, on a thread of its own.
    fn open(&mut self, device: Device, callback: Callback) -> Result<Self::Playing, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// It's open, and no song can begin yet: it hasn't asked for sound, or doesn't run evenly yet.
    Starting(Device),
    /// It runs, and whatever is handed over is played at once.
    Playing(Device),
    /// It's closed, because nothing has played for a while. It's opened again for the next Play.
    Resting(Device),
    /// There's no sound device. The song goes on once there is.
    NoDevice,
    /// It couldn't be opened. It's tried again without being asked.
    Failed(String),
}

impl State {
    /// The device that plays, or that would.
    pub fn device(&self) -> Option<Device> {
        match self {
            State::Starting(device) | State::Playing(device) | State::Resting(device) => {
                Some(*device)
            }
            State::NoDevice | State::Failed(_) => None,
        }
    }
}

/// Keeps the right device open, as long as somebody keeps calling [`look`](Keeper::look).
pub struct Keeper<D: Devices> {
    devices: D,
    out: Out,
    counts: Arc<Counts>,
    /// What plays, while no device has it.
    home: Home,
    rest: Arc<Rest>,
    /// A minute, unless a test says otherwise.
    pub rests: Duration,
    /// It was closed because nothing played.
    resting: bool,
    open: Option<Open<D::Playing>>,
    /// The device that couldn't be opened, and why.
    refused: Option<(Device, String)>,
    /// How many callbacks there had been at the last look, and how many looks ago that changed.
    callbacks: u64,
    quiet: u32,
    /// How many times in a row nothing came of opening this device.
    in_vain: u32,
    hush: Arc<Hush>,
}

struct Open<P> {
    device: Device,
    /// It has asked for sound.
    began: bool,
    playing: P,
}

impl<D: Devices> Keeper<D> {
    /// [`Hands`] is for handing it something to play.
    pub fn new(devices: D, out: Out, counts: Arc<Counts>) -> (Self, Hands) {
        let (voice, hands, rest) = connect(out.db);
        let keeper = Keeper {
            devices,
            out,
            counts,
            home: Arc::new(Mutex::new(Some(voice))),
            rest,
            rests: RESTS,
            resting: false,
            open: None,
            refused: None,
            callbacks: 0,
            quiet: 0,
            in_vain: 0,
            hush: Arc::default(),
        };
        (keeper, hands)
    }

    /// Looks whether the right device is open, and sees to it if it isn't. This is the look that's counted, so it's done ten times
    /// a second and no more.
    pub fn look(&mut self) -> State {
        self.quiet += 1;
        self.look_early()
    }

    /// The same at any other time. However often that is, no time goes by with it.
    pub fn look_early(&mut self) -> State {
        let current = self.devices.current();
        let callbacks = self.counts.callbacks();
        let came = callbacks != self.callbacks;
        self.callbacks = callbacks;
        if came {
            self.quiet = 0;
        }

        // Before the other, so that a device that's opened now counts its minute from now.
        let wakes = self.rest.wakes();
        if self.rest.is_new() || wakes {
            self.counts.heard_now();
        }
        self.resting &= self.rest.is_on() && !wakes;
        if self.open.is_some() && self.rest.is_on() && self.counts.quiet() >= self.rests {
            self.close();
            self.resting = true;
        }
        if self.resting {
            return current.map_or(State::NoDevice, State::Resting);
        }

        if let Some(open) = &mut self.open {
            if came {
                (open.began, self.in_vain) = (true, 0);
            }
            let patience = match open.began {
                true => STOPPED,
                false => NEVER_BEGAN << self.in_vain.min(DOUBLED),
            };
            let state = match open.began && !self.counts.is_waiting() {
                true => State::Playing(open.device),
                false => State::Starting(open.device),
            };
            if current != Some(open.device) {
                self.in_vain = 0;
            } else if self.quiet < patience {
                return state;
            } else if !open.began {
                self.in_vain += 1;
            }
            self.close();
        }

        let Some(device) = current else {
            (self.refused, self.in_vain) = (None, 0);
            return State::NoDevice;
        };
        match &self.refused {
            Some((refused, why)) if *refused == device => {
                let longer = (self.in_vain - 1).min(DOUBLED);
                if self.quiet < REFUSED << longer {
                    return State::Failed(why.clone());
                }
            }
            Some(_) => self.in_vain = 0,
            None => {}
        }
        self.quiet = 0;
        match self.open(device) {
            Ok(open) => {
                (self.open, self.refused) = (Some(open), None);
                State::Starting(device)
            }
            Err(why) => {
                self.in_vain += 1;
                self.refused = Some((device, why.clone()));
                State::Failed(why)
            }
        }
    }

    /// Asks for silence before the end, without a click. Keep calling this until it says there's nothing left to hear.
    /// From then on nothing is heard, and `look` isn't needed any more.
    pub fn hush(&mut self) -> bool {
        self.hush.asked.store(true, Relaxed);
        let heard = !self.out.muted && self.open.is_some();
        !heard || self.hush.done.load(Relaxed)
    }

    fn open(&mut self, device: Device) -> Result<Open<D::Playing>, String> {
        let voice = {
            let mut home = self.home.lock().unwrap_or_else(PoisonError::into_inner);
            home.take()
                .ok_or("the device before this one still plays")?
        };
        let (home, counts, hush) = (self.home.clone(), self.counts.clone(), self.hush.clone());
        let callback = Callback::new(voice, home, self.out, device, counts, hush);
        Ok(Open {
            device,
            began: false,
            playing: self.devices.open(device, callback)?,
        })
    }

    fn close(&mut self) {
        let Some(open) = self.open.take() else { return };
        drop(open.playing);
        // The last of its callbacks may be newer than this look, and the next device hasn't begun by them.
        self.callbacks = self.counts.callbacks();
    }
}
