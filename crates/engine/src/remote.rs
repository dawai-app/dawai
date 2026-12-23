//! Speaks with a [`Player`](crate::Player) from another thread. Neither ever waits for the other.
use crate::place::Start;
use crate::plan::{CableId, NodeId};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

/// How many things can be asked for before the player gets to them.
const ASKS: usize = 1024;

/// What a player is asked while it plays.
pub(crate) enum Ask {
    /// Which of the cables that can be shut, and whether to.
    Shut(usize, bool),
    Stop,
}

/// A node that was switched off because it went wrong. Sound passes round it from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub node: NodeId,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It gave something that isn't a number, or is far too large to be sound.
    NotSound,
    /// Its code stopped with a mistake.
    Stopped,
}

/// The other end of a player. Keep it on any thread but the audio one.
pub struct Remote {
    asks: Producer<Ask>,
    failed: Consumer<Failed>,
    /// Those that can be shut, in order.
    cables: Vec<CableId>,
    /// The tick the player has got to.
    at: Arc<AtomicI64>,
    start: Start,
}

/// The player's end.
pub(crate) struct Line {
    pub asks: Consumer<Ask>,
    pub failed: Producer<Failed>,
    pub at: Arc<AtomicI64>,
}

/// `nodes` is how many could fail. Each does so once at most, so there's always room to say so.
pub(crate) fn connect(cables: Vec<CableId>, nodes: usize, start: Start) -> (Line, Remote) {
    let (ask, asks) = RingBuffer::new(ASKS);
    let (fail, failed) = RingBuffer::new(nodes);
    let at = Arc::new(AtomicI64::new(start.at.0));
    let line = Line {
        asks,
        failed: fail,
        at: at.clone(),
    };
    let remote = Remote {
        asks: ask,
        failed,
        cables,
        at,
        start,
    };
    (line, remote)
}

impl Remote {
    /// Shuts a sound cable between two tracks, or opens it again, from the next block on. It fades over 5 ms, but
    /// what's shut before the first block starts shut.
    /// Nothing else changes: whatever comes before it goes on playing.
    pub fn shut(&mut self, cable: CableId, shut: bool) -> Result<(), String> {
        let Ok(cable) = self.cables.binary_search(&cable) else {
            return Err(format!(
                "cable {} doesn't take sound from one track to another, so it can't be shut",
                cable.0
            ));
        };
        self.ask(Ask::Shut(cable, shut))
    }

    /// Stops the song a few milliseconds from now, and it stands still there. Every note is let go, and the player goes on
    /// giving what still rings.
    pub fn stop(&mut self) -> Result<(), String> {
        self.ask(Ask::Stop)
    }

    fn ask(&mut self, ask: Ask) -> Result<(), String> {
        let asked = self.asks.push(ask);
        asked.map_err(|_| "the player hasn't kept up with what it was asked".into())
    }

    /// Where in the song the sound is that the player hands over next, not counting what nodes delay. It's the first
    /// tick that hasn't been heard, so another player that starts there leaves none out and repeats none.
    pub fn place(&self) -> Start {
        let mut place = self.start;
        place.at.0 = self.at.load(Ordering::Relaxed);
        place
    }

    /// The next node that failed since this was last asked.
    pub fn failed(&mut self) -> Option<Failed> {
        self.failed.pop().ok()
    }
}
