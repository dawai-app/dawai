//! Numbers are set aside on disk before they're given out, so that none is ever given out twice, not even after a
//! crash: cues, landings and private tries use some that nothing else saves.
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The last of each count: changes, which share theirs with cues and landings, and ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbers {
    pub changes: u64,
    pub ids: u64,
}

/// How many are set aside at a time. The next lot is asked for when half of one is left, so a paste of 50,000 notes
/// doesn't have to wait.
pub(crate) const LOT: Numbers = Numbers {
    changes: 1_000,
    ids: 100_000,
};

/// The longest anything waits for the disk, if more are needed at once than are set aside.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

impl Numbers {
    pub fn plus(self, more: Numbers) -> Numbers {
        Numbers {
            changes: self.changes + more.changes,
            ids: self.ids + more.ids,
        }
    }

    pub fn max(self, other: Numbers) -> Numbers {
        Numbers {
            changes: self.changes.max(other.changes),
            ids: self.ids.max(other.ids),
        }
    }

    pub fn is_within(self, other: Numbers) -> bool {
        self.changes <= other.changes && self.ids <= other.ids
    }
}

const HALF: Numbers = Numbers {
    changes: LOT.changes / 2,
    ids: LOT.ids / 2,
};

/// What the song and whoever saves it both know.
#[derive(Debug, Default)]
pub(crate) struct Counts {
    known: Mutex<Known>,
    moved: Condvar,
}

#[derive(Debug, Default)]
struct Known {
    /// How far each is taken, on disk.
    on_disk: Numbers,
    /// How far each should be.
    wanted: Numbers,
    /// The disk can't, or takes too long. Then nothing waits for it: whoever's there is told that nothing is being saved.
    without: bool,
}

impl Counts {
    /// `wanted` is how far they should be. If that isn't on disk yet, it couldn't be.
    pub fn new(on_disk: Numbers, wanted: Numbers) -> Counts {
        let known = Known {
            on_disk,
            wanted,
            without: on_disk != wanted,
        };
        Counts {
            known: Mutex::new(known),
            moved: Condvar::new(),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What to set aside now, if anything.
    pub fn to_set_aside(&self) -> Option<Numbers> {
        let known = self.known();
        (!known.wanted.is_within(known.on_disk)).then_some(known.wanted)
    }

    pub fn are_on_disk(&self, numbers: Numbers) {
        let mut known = self.known();
        (known.on_disk, known.without) = (numbers, false);
        self.moved.notify_all();
    }

    /// From here on nothing waits for the disk, until it works again.
    pub fn go_without(&self) {
        self.known().without = true;
        self.moved.notify_all();
    }
}

/// The song's end of it.
#[derive(Clone)]
pub(crate) struct Aside {
    counts: Arc<Counts>,
    /// Wakes whoever sets them aside.
    ask: Arc<dyn Fn() + Send + Sync>,
    /// Up to here there's nothing to ask for.
    fine: Numbers,
}

impl std::fmt::Debug for Aside {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Aside({:?})", self.counts)
    }
}

impl Aside {
    pub fn new(counts: Arc<Counts>, ask: Arc<dyn Fn() + Send + Sync>) -> Aside {
        Aside {
            counts,
            ask,
            fine: Numbers::default(),
        }
    }

    /// These are about to be given out. Asks for more well before they run out, and only waits if they have.
    pub fn reach(&mut self, given: Numbers) {
        if given.is_within(self.fine) {
            return;
        }
        let mut known = self.counts.known();
        if !given.plus(HALF).is_within(known.wanted) {
            known.wanted = known.wanted.max(given.plus(LOT));
            // It takes a lock of its own.
            drop(known);
            (self.ask)();
            known = self.counts.known();
        }
        let since = Instant::now();
        while !given.is_within(known.on_disk) && !known.without {
            let Some(left) = LONGEST_WAIT.checked_sub(since.elapsed()) else {
                known.without = true;
                break;
            };
            let waited = self.counts.moved.wait_timeout(known, left);
            known = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        let less = |have: u64, half: u64| have.saturating_sub(half);
        self.fine = Numbers {
            changes: less(known.on_disk.changes, HALF.changes),
            ids: less(known.on_disk.ids, HALF.ids),
        };
    }
}
