//! Keeps what a device would have been given if it weren't muted, for a test to look at.
//!
//! The audio thread copies it into a line that was made beforehand, and whoever has the other end writes it down. If they
//! fall behind until the line is full, it ends and says so: a gap would look like a fault in the sound.
use rtrb::chunks::ChunkError;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{
    AtomicI64, AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
    fence,
};
use std::time::{Duration, Instant, SystemTime};

/// How far whoever writes it down can be behind.
const LINE: usize = 10; // seconds

const GOES_ON: u8 = 0;
const WHOLE: u8 = 1;
const FULL: u8 = 2;
const OTHER_RATE: u8 = 3;

/// Not begun yet, as the place where it began.
const NOWHERE: i64 = -1;

struct Shared {
    /// The same moment by two clocks: the audio thread only reads the first.
    made: (Instant, SystemTime),
    /// When the device asked for the first sample, in billionths of a second after that.
    asked: AtomicU64,
    /// How many it has so far.
    samples: AtomicU64,
    /// Which player played first, and how much of it had been heard by then.
    player: AtomicU64,
    sample: AtomicI64,
    ended: AtomicU8,
}

/// The audio thread's end.
pub(crate) struct Keep {
    line: Producer<[f32; 2]>,
    left: usize,
    rate: u32,
    /// It begins with this player, or one that was handed over later.
    from: u64,
    shared: Arc<Shared>,
}

/// The other end: the sound, left and right, as it comes.
pub struct Kept {
    line: Consumer<[f32; 2]>,
    rate: u32,
    shared: Arc<Shared>,
}

/// How far it has got.
#[derive(Clone)]
pub struct Progress(Arc<Shared>);

/// Where the first sample of it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Began {
    /// The player's [`number`](crate::Heard::number), and how many samples of it the device had been given.
    pub player: u64,
    pub sample: i64,
    /// When the device asked for it.
    pub asked: SystemTime,
}

/// `seconds` of sound, from the next sample of the player with the number `from`, or of a later one. All its memory is touched here, so the audio
/// thread never meets a new page of it.
pub(crate) fn keep(seconds: u32, rate: u32, from: u64) -> (Keep, Kept) {
    let long = LINE * rate as usize;
    let (mut to, mut from) = RingBuffer::new(long);
    if let Ok(all) = to.write_chunk(long) {
        all.commit_all();
    }
    if let Ok(all) = from.read_chunk(long) {
        all.commit_all();
    }
    let shared = Arc::new(Shared {
        made: (Instant::now(), SystemTime::now()),
        asked: AtomicU64::new(0),
        samples: AtomicU64::new(0),
        player: AtomicU64::new(0),
        sample: AtomicI64::new(NOWHERE),
        ended: AtomicU8::new(GOES_ON),
    });
    let keep = Keep {
        line: to,
        left: seconds as usize * rate as usize,
        rate,
        from,
        shared: shared.clone(),
    };
    let kept = Kept {
        line: from,
        rate,
        shared,
    };
    (keep, kept)
}

impl Keep {
    pub fn has_begun(&self) -> bool {
        self.shared.sample.load(Relaxed) != NOWHERE
    }

    /// Whether it can begin with this player.
    pub fn waits_for(&self, player: u64) -> bool {
        player >= self.from
    }

    /// It's whole, or it can't go on, or nobody wants it any more.
    pub fn has_ended(&self) -> bool {
        self.shared.ended.load(Relaxed) != GOES_ON || self.line.is_abandoned()
    }

    /// The next samples come from this player, of which the device had been given so many.
    pub fn begins(&self, player: u64, sample: i64, asked: Instant) {
        let after = asked.saturating_duration_since(self.shared.made.0);
        (self.shared.asked).store(after.as_nanos() as u64, Relaxed);
        self.shared.player.store(player, Relaxed);
        self.shared.sample.store(sample, Release);
    }

    pub fn is_for(&self, rate: u32) {
        if self.rate != rate && !self.has_ended() {
            self.ends(OTHER_RATE);
        }
    }

    pub fn add(&mut self, sound: impl ExactSizeIterator<Item = [f32; 2]>) {
        if self.has_ended() {
            return;
        }
        let much = self.left.min(sound.len());
        match self.line.write_chunk_uninit(much) {
            Ok(room) => {
                room.fill_from_iter(sound);
                self.left -= much;
                self.shared.samples.fetch_add(much as u64, Relaxed);
                if self.left == 0 {
                    self.ends(WHOLE);
                }
            }
            Err(ChunkError::TooFewSlots(_)) => self.ends(FULL),
        }
    }

    /// Whoever sees this sees all the sound that came before it.
    fn ends(&self, how: u8) {
        self.shared.ended.store(how, Release);
    }
}

impl Kept {
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn progress(&self) -> Progress {
        Progress(self.shared.clone())
    }

    /// Hands over what has come by now. Says whether that was all of it, or why there won't be more.
    pub fn take<E>(
        &mut self,
        mut to: impl FnMut(&[[f32; 2]]) -> Result<(), E>,
    ) -> Result<Result<bool, &'static str>, E> {
        // First, so that nothing can come between this and the last of the sound.
        let gone = self.line.is_abandoned();
        if gone {
            fence(Acquire); // rtrb leaves this to us
        }
        let ended = self.shared.ended.load(Acquire);
        if let Ok(sound) = self.line.read_chunk(self.line.slots()) {
            let (one, two) = sound.as_slices();
            to(one)?;
            to(two)?;
            sound.commit_all();
        }
        Ok(match ended {
            WHOLE => Ok(true),
            FULL => Err("the disk was too slow, so some of the sound would be missing"),
            OTHER_RATE => Err("the sound device plays at another rate now"),
            _ if gone => Err("the sound device was closed before it was whole"),
            _ => Ok(false),
        })
    }
}

impl Progress {
    /// Nothing until a song plays.
    pub fn began(&self) -> Option<Began> {
        let sample = self.0.sample.load(Acquire);
        (sample != NOWHERE).then(|| Began {
            player: self.0.player.load(Relaxed),
            sample,
            asked: self.0.made.1 + Duration::from_nanos(self.0.asked.load(Relaxed)),
        })
    }

    /// How many samples there are so far.
    pub fn samples(&self) -> u64 {
        self.0.samples.load(Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    fn taken(kept: &mut Kept) -> (Vec<[f32; 2]>, Result<bool, &'static str>) {
        let mut all = vec![];
        let went = kept.take(|piece| {
            all.extend_from_slice(piece);
            Ok::<(), ()>(())
        });
        (all, went.unwrap())
    }

    fn some(n: usize) -> impl ExactSizeIterator<Item = [f32; 2]> {
        (0..n).map(|i| [i as f32, 1.0])
    }

    #[test]
    fn it_ends_once_its_whole_and_takes_no_more() {
        let (mut keep, mut kept) = keep(2, RATE, 1);
        keep.add(some(1_500));
        assert_eq!(taken(&mut kept), (some(1_500).collect(), Ok(false)));
        keep.add(some(1_500));
        keep.add(some(1_500));
        assert_eq!(taken(&mut kept), (some(500).collect(), Ok(true)));
    }

    #[test]
    fn if_nobody_takes_it_in_time_it_says_so() {
        let (mut keep, mut kept) = keep(60, RATE, 1);
        for _ in 0..10 {
            keep.add(some(1_000));
        }
        assert!(!keep.has_ended());
        keep.add(some(1));
        let (sound, went) = taken(&mut kept);
        assert_eq!(sound.len(), 10_000);
        assert!(went.unwrap_err().contains("too slow"));
        keep.add(some(1));
        assert_eq!(taken(&mut kept).0.len(), 0, "nothing after a gap");
    }

    #[test]
    fn another_rate_or_a_closed_device_ends_it() {
        let (keep_it, mut kept) = keep(1, RATE, 1);
        keep_it.is_for(RATE);
        assert_eq!(taken(&mut kept).1, Ok(false));
        keep_it.is_for(44_100);
        assert!(taken(&mut kept).1.unwrap_err().contains("another rate"));
        let (keep_it, mut kept) = keep(1, RATE, 1);
        drop(keep_it);
        assert!(taken(&mut kept).1.unwrap_err().contains("closed"));
    }
}
