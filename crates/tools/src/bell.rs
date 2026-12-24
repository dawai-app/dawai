//! How an agent waits for something to change without asking the song again and again: it sleeps until whoever has the
//! song says that there's a new change.
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long closing waits for replies that are under way.
const GOODBYE: Duration = Duration::from_millis(500);

/// Every clone is the same bell.
#[derive(Clone, Default)]
pub struct Bell(Arc<Inside>);

#[derive(Default)]
struct Inside {
    state: Mutex<State>,
    rang: Condvar,
}

#[derive(Default)]
struct State {
    /// The newest change there is.
    newest: u64,
    is_closing: bool,
    /// How many requests are being answered.
    busy: usize,
}

/// Why a wait is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Woken {
    Changed,
    InTime,
    Closing,
}

/// A request is being answered for as long as this is there.
pub(crate) struct Busy(Bell);

impl Bell {
    /// The newest change in the song has this number now. It costs next to nothing if that's not new.
    pub fn rings(&self, newest: u64) {
        let mut state = self.state();
        if state.newest != newest {
            state.newest = newest;
            self.0.rang.notify_all();
        }
    }

    /// dawai stops: whoever waits is told now, and has a moment to pass that on. Never on the thread that has the song,
    /// because a reply can still need that.
    pub fn closes(&self) {
        let mut state = self.state();
        state.is_closing = true;
        self.0.rang.notify_all();
        let done = self
            .0
            .rang
            .wait_timeout_while(state, GOODBYE, |state| state.busy > 0);
        drop(done);
    }

    pub(crate) fn is_closing(&self) -> bool {
        self.state().is_closing
    }

    pub(crate) fn newest(&self) -> u64 {
        self.state().newest
    }

    /// Until there's a newer change than this, or until then.
    pub(crate) fn wait(&self, newest: u64, until: Instant) -> Woken {
        let left = until.saturating_duration_since(Instant::now());
        let same = |state: &mut State| !state.is_closing && state.newest == newest;
        let waited = self.0.rang.wait_timeout_while(self.state(), left, same);
        let (state, _) = waited.unwrap_or_else(PoisonError::into_inner);
        match (state.is_closing, state.newest == newest) {
            (true, _) => Woken::Closing,
            (_, false) => Woken::Changed,
            _ => Woken::InTime,
        }
    }

    pub(crate) fn busy(&self) -> Busy {
        self.state().busy += 1;
        Busy(self.clone())
    }

    /// Nothing in here can be half done, so a panic elsewhere doesn't matter.
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.state().busy -= 1;
        self.0.0.rang.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn soon() -> Instant {
        Instant::now() + Duration::from_millis(20)
    }

    fn late() -> Instant {
        Instant::now() + Duration::from_secs(20)
    }

    #[test]
    fn it_wakes_whoever_waits_and_only_for_something_new() {
        let bell = Bell::default();
        bell.rings(4);
        assert_eq!(bell.wait(4, soon()), Woken::InTime);
        // It rang between looking at the song and waiting.
        assert_eq!(bell.wait(3, late()), Woken::Changed);
        let all: Vec<_> = (0..10)
            .map(|_| {
                let bell = bell.clone();
                thread::spawn(move || bell.wait(4, late()))
            })
            .collect();
        bell.rings(4);
        bell.rings(5);
        for one in all {
            assert_eq!(one.join().unwrap(), Woken::Changed);
        }
    }

    #[test]
    fn closing_ends_every_wait_and_lets_a_reply_go_out() {
        let bell = Bell::default();
        let (waits, busy) = (bell.clone(), bell.busy());
        let one = thread::spawn(move || {
            let woken = waits.wait(0, late());
            drop(busy);
            woken
        });
        let began = Instant::now();
        bell.closes();
        assert!(began.elapsed() < GOODBYE);
        assert_eq!(one.join().unwrap(), Woken::Closing);
        assert_eq!(bell.wait(0, late()), Woken::Closing);
        // A reply that never ends doesn't keep dawai from stopping.
        let _busy = bell.busy();
        let began = Instant::now();
        bell.closes();
        assert!(began.elapsed() < Duration::from_secs(5));
    }
}
