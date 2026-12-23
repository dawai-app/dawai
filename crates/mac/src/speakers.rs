//! Plays a song, and keeps an eye on it from a thread of its own.
use crate::callback::Out;
use crate::counts::{Counts, Numbers};
use crate::keeper::{Devices, Keeper, State};
use engine::{Failed, Ready, Start};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle, sleep};
use std::time::{Duration, Instant};

/// How often it looks whether the device or its rate has changed, and whether it still plays.
const LOOK: Duration = Duration::from_millis(100);

/// Stopping waits this long at most for the sound to fade out. A device that has stopped asking never does.
const FADES: Duration = Duration::from_millis(500);
/// And then this long for the device to play what it was given last.
const LAST: Duration = Duration::from_millis(50);

/// A song that's playing. Dropping this stops it, with a short fade.
pub struct Speakers {
    counts: Arc<Counts>,
    seen: Arc<Mutex<Seen>>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Seen {
    /// Nothing before the first look.
    state: Option<State>,
    failed: Vec<Failed>,
}

impl Speakers {
    /// Plays from `start` on. `make` gets the plan ready for a sample rate, on another thread, and is called again when
    /// the device changes. Having no sound device isn't a mistake: [`state`](Speakers::state) says so.
    pub fn play<D: Devices + Send + 'static>(
        devices: D,
        make: impl FnMut(u32) -> Result<Ready, String> + Send + 'static,
        start: Start,
        out: Out,
    ) -> Result<Speakers, String> {
        let counts = Arc::new(Counts::default());
        let seen = Arc::new(Mutex::new(Seen::default()));
        let (stop, stopped) = channel();
        let (its_counts, its_seen) = (counts.clone(), seen.clone());
        let run = move || {
            let mut keeper = Keeper::new(devices, make, start, out, its_counts);
            loop {
                let state = keeper.look();
                let mut seen = lock(&its_seen);
                seen.state = Some(state);
                seen.failed.extend(keeper.failed());
                drop(seen);
                if stopped.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
                    break;
                }
            }
            if !keeper.hush() {
                let began = Instant::now();
                while !keeper.hush() && began.elapsed() < FADES {
                    sleep(Duration::from_millis(5));
                }
                sleep(LAST);
            }
        };
        let thread = Builder::new().name("speakers".into()).spawn(run);
        let thread = thread.map_err(|e| format!("The sound couldn't be started: {e}"))?;
        Ok(Speakers {
            counts,
            seen,
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    /// How it was at the last look. Nothing right after the start.
    pub fn state(&self) -> Option<State> {
        lock(&self.seen).state.clone()
    }

    pub fn numbers(&self) -> Numbers {
        self.counts.numbers()
    }

    /// The nodes that went wrong and were switched off, since this was last asked.
    pub fn failed(&self) -> Vec<Failed> {
        std::mem::take(&mut lock(&self.seen).failed)
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take() {
            // If it stopped with a mistake, there's nothing left to stop.
            let _ = thread.join();
        }
    }
}

/// The audio thread never takes this.
fn lock(seen: &Mutex<Seen>) -> MutexGuard<'_, Seen> {
    seen.lock().unwrap_or_else(PoisonError::into_inner)
}
