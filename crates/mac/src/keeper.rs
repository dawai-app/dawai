//! Keeps the song playing whatever happens to the sound device.
use crate::callback::{Callback, Hush, Out};
use crate::counts::Counts;
use engine::{Failed, Player, Ready, Remote, Start};
use std::iter::from_fn;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

// These count looks, and `Speakers` looks ten times a second.

/// How many go by without a callback before the device counts as stopped.
const STOPPED: u32 = 10;
/// The same before its first callback. Bluetooth headphones can take seconds over that.
const NEVER_BEGAN: u32 = 50;
/// How many go by before it tries again to open a device that couldn't be.
const REFUSED: u32 = 10;
/// The last two are twice as long each time in a row that nothing came of it, but no more often than this.
const DOUBLED: u32 = 3;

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
    /// It's open, and the song hasn't begun: it hasn't asked for sound yet, or doesn't run evenly yet.
    Starting(Device),
    Playing(Device),
    /// There's no sound device. The song goes on once there is.
    NoDevice,
    /// It couldn't be opened, or the plan couldn't be made for it. It's tried again without being asked.
    Failed(String),
}

/// Has the song played by whichever device is in use, as long as somebody keeps calling [`look`](Keeper::look).
pub struct Keeper<D: Devices, M> {
    devices: D,
    make: M,
    /// Where to go on from.
    start: Start,
    out: Out,
    counts: Arc<Counts>,
    open: Option<Open<D::Playing>>,
    /// The device that couldn't be opened, and why.
    refused: Option<(Device, String)>,
    /// How many callbacks there had been at the last look, and how many looks ago that changed.
    callbacks: u64,
    quiet: u32,
    /// How many times in a row nothing came of opening this device.
    in_vain: u32,
    failed: Vec<Failed>,
    hush: Arc<Hush>,
}

struct Open<P> {
    device: Device,
    remote: Remote,
    /// It has asked for sound.
    began: bool,
    playing: P,
}

impl<D: Devices, M: FnMut(u32) -> Result<Ready, String>> Keeper<D, M> {
    /// `make` gets the plan ready for a sample rate. It's called again each time a device is opened.
    pub fn new(devices: D, make: M, start: Start, out: Out, counts: Arc<Counts>) -> Self {
        Keeper {
            devices,
            make,
            start,
            out,
            counts,
            open: None,
            refused: None,
            callbacks: 0,
            quiet: 0,
            in_vain: 0,
            failed: vec![],
            hush: Arc::default(),
        }
    }

    /// Looks whether the song is playing on the right device, and sees to it if it isn't.
    pub fn look(&mut self) -> State {
        let current = self.devices.current();
        let callbacks = self.counts.callbacks();
        let came = callbacks != self.callbacks;
        self.callbacks = callbacks;
        self.quiet = if came { 0 } else { self.quiet + 1 };

        if let Some(open) = &mut self.open {
            self.failed.extend(from_fn(|| open.remote.failed()));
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

    /// The nodes that went wrong and were switched off, since this was last asked.
    pub fn failed(&mut self) -> Vec<Failed> {
        std::mem::take(&mut self.failed)
    }

    /// Asks for silence before the end, without a click. Keep calling this until it says there's nothing left to hear.
    /// From then on nothing is heard, and `look` isn't needed any more.
    pub fn hush(&mut self) -> bool {
        self.hush.asked.store(true, Relaxed);
        let heard = self.out != Out::Muted && self.open.is_some();
        !heard || self.hush.done.load(Relaxed)
    }

    fn open(&mut self, device: Device) -> Result<Open<D::Playing>, String> {
        let ready = (self.make)(device.rate)?;
        let (player, remote) = Player::new(ready, self.start)?;
        let (counts, hush) = (self.counts.clone(), self.hush.clone());
        let callback = Callback::new(player, self.out, device.rate, counts, hush);
        Ok(Open {
            device,
            remote,
            began: false,
            playing: self.devices.open(device, callback)?,
        })
    }

    fn close(&mut self) {
        let Some(open) = self.open.take() else { return };
        let mut remote = open.remote;
        // First, so that nothing plays on after its place is read.
        drop(open.playing);
        // While it waited, only the first block was played, and nobody heard it.
        if !self.counts.is_waiting() {
            self.start = remote.place();
        }
        self.failed.extend(from_fn(|| remote.failed()));
        // The last of its callbacks may be newer than this look, and the next device hasn't begun by them.
        self.callbacks = self.counts.callbacks();
    }
}
