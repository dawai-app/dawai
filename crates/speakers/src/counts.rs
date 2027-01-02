//! What happens on the audio thread, counted where any thread can read it.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// -100 dB. An echo gets ever quieter, and nobody hears it below this.
pub(crate) const SILENT: f32 = 0.000_01;

/// From this part of its time on a callback is slow: the next ones may come too late.
const SLOW: f64 = 0.85;

/// How many tenths of a second are measured one by one after each Play.
pub const TENTHS: usize = 20;

/// Only one callback runs at a time, so only one thread writes most of these. They can be read at any moment, each by
/// itself.
#[derive(Default)]
pub struct Counts {
    callbacks: AtomicU64,
    samples: AtomicU32,
    most: AtomicU32,
    /// In billionths of a second.
    played: AtomicU64,
    dropouts: AtomicU64,
    /// A device is open, and the song waits for it to run evenly.
    waiting: AtomicBool,
    /// Something plays, and isn't waiting.
    plays: AtomicBool,
    /// How long the song has been silent, in billionths of a second.
    quiet: AtomicU64,
    /// Those of the dropouts and overloads that came while nothing played.
    early_dropouts: AtomicU64,
    early_overloads: AtomicU64,
    /// Whether the device tells us of overloads at all.
    tells: AtomicBool,
    overloads: AtomicU64,
    over_time: AtomicU64,
    /// The same of all callbacks with a song to play, in billionths of a second: see [`Numbers::took`].
    took: AtomicU64,
    allowed: AtomicU64,
    /// How much sound was asked for since the device was opened, in billionths of a second.
    open: AtomicU64,
    /// The bits of an f64: see [`Counts::warns_as_if`]. 0 stands for all of it.
    part: AtomicU64,
    over_part: AtomicU64,
    slow: AtomicU64,
    sounds: AtomicU64,
    /// How long it took, and how long it could have, in billionths of a second. Both in one, so they belong together.
    longest: AtomicU64,
    memory: AtomicU64,
    /// These are an f32's bits.
    song: AtomicU32,
    would: AtomicU32,
    out: AtomicU32,
    /// See [`Numbers::after_play`].
    after_play: [AtomicU32; TENTHS],
}

/// All of it so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    /// How often the device has asked for sound.
    pub callbacks: u64,
    /// How many samples it asked for the last time.
    pub samples: u32,
    /// The most samples it has asked for at once since it was opened. Not every device asks for what it was set to.
    pub most: u32,
    /// How much sound it has been given, with the silence before the song begins.
    pub played: Duration,
    /// How often the device's clock had moved on by more or less than the sound it was given.
    pub dropouts: u64,
    /// How often the Mac itself said that sound didn't come in time. The same fault can be in both. Nothing if it
    /// doesn't say.
    pub overloads: Option<u64>,
    /// Those of the dropouts and overloads that came before a song began, or with none to play. Nobody can hear them,
    /// because the device was only getting silence.
    pub early_dropouts: u64,
    pub early_overloads: Option<u64>,
    /// How many callbacks took longer than the sound they gave lasts.
    pub over_time: u64,
    pub longest: Option<Longest>,
    /// How long all callbacks took in which there was a song to play, also one that stands still and only rings, and how long they
    /// could have. Together they say how much of the time there is a song uses.
    pub took: Duration,
    pub allowed: Duration,
    /// How long the device has been open, by the sound it asked for.
    pub open: Duration,
    /// For trying a warning without a busy Mac: the part of the time that it goes by, which is 1 if nobody asked for another, and how
    /// many callbacks with a song to play took longer than that. Nothing else here goes by it.
    pub part: f64,
    pub over_part: u64,
    /// How many callbacks with a song to play took more than 85 % of that part.
    pub slow: u64,
    /// In how many the song gave any sound.
    pub sounds: u64,
    /// How often a callback reserved or freed memory. Nothing if this program isn't built to count that, with
    /// `kit::CountMemory`.
    pub memory: Option<u64>,
    /// The loudest sample of the song, before it was muted. 1 is the most a device can play.
    pub song: f32,
    /// The loudest sample the device was given, or would have been if it weren't muted.
    pub would: f32,
    /// The loudest sample the device was given.
    pub out: f32,
    /// As `would`, but only since the song last began to play: in each tenth of a second, from its first sample.
    pub after_play: [f32; TENTHS],
}

/// The callback that used up most of the time it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Longest {
    pub took: Duration,
    pub allowed: Duration,
}

/// What one callback did.
pub(crate) struct Done {
    pub samples: u32,
    pub took: Duration,
    pub allowed: Duration,
    pub dropout: bool,
    /// The song hadn't begun when it came.
    pub early: bool,
    /// There's a song to play.
    pub plays: bool,
    pub memory: u64,
    pub song: f32,
    pub would: f32,
    pub out: f32,
}

impl Counts {
    /// Whether the device that's opened now will say when sound didn't come in time.
    pub fn tells_of_overloads(&self, tells: bool) {
        self.tells.store(tells, Relaxed);
    }

    /// It does say so. Fine on any thread.
    pub fn overload(&self) {
        let early = !self.plays.load(Relaxed);
        self.early_overloads.fetch_add(early as u64, Relaxed);
        self.overloads.fetch_add(1, Relaxed);
    }

    /// Whoever warns of too little time goes by this part of it. It changes no other number, and no sound.
    pub fn warns_as_if(&self, part: f64) {
        self.part.store(part.to_bits(), Relaxed);
    }

    fn part(&self) -> f64 {
        match self.part.load(Relaxed) {
            0 => 1.0,
            bits => f64::from_bits(bits),
        }
    }

    pub(crate) fn overloads(&self) -> u64 {
        self.overloads.load(Relaxed)
    }

    pub(crate) fn is_told_of_overloads(&self) -> bool {
        self.tells.load(Relaxed)
    }

    /// A device is about to be opened, and the song waits for it.
    pub(crate) fn waits(&self) {
        self.waiting.store(true, Relaxed);
        self.most.store(0, Relaxed);
        self.open.store(0, Relaxed);
        self.plays.store(false, Relaxed);
        self.heard_now();
    }

    pub(crate) fn begins(&self) {
        self.waiting.store(false, Relaxed);
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.waiting.load(Relaxed)
    }

    /// Whether a song is playing on the device from now on.
    pub(crate) fn plays(&self, plays: bool) {
        self.plays.store(plays, Relaxed);
    }

    /// How long it's been since there was anything to hear, muted or not.
    pub(crate) fn quiet(&self) -> Duration {
        Duration::from_nanos(self.quiet.load(Relaxed))
    }

    /// As if there had been something just now.
    pub(crate) fn heard_now(&self) {
        self.quiet.store(0, Relaxed);
    }

    pub(crate) fn callbacks(&self) -> u64 {
        self.callbacks.load(Relaxed)
    }

    pub(crate) fn add(&self, done: Done) {
        self.samples.store(done.samples, Relaxed);
        self.most.fetch_max(done.samples, Relaxed);
        self.played.fetch_add(billionths(done.allowed), Relaxed);
        self.dropouts.fetch_add(done.dropout as u64, Relaxed);
        let early = done.dropout && done.early;
        self.early_dropouts.fetch_add(early as u64, Relaxed);
        let over = done.took > done.allowed;
        self.over_time.fetch_add(over as u64, Relaxed);
        self.open.fetch_add(billionths(done.allowed), Relaxed);
        if done.plays {
            self.took.fetch_add(billionths(done.took), Relaxed);
            self.allowed.fetch_add(billionths(done.allowed), Relaxed);
            let part = done.allowed.as_secs_f64() * self.part();
            let took = done.took.as_secs_f64();
            self.over_part.fetch_add((took > part) as u64, Relaxed);
            self.slow.fetch_add((took > part * SLOW) as u64, Relaxed);
            self.sounds.fetch_add((done.song > SILENT) as u64, Relaxed);
        }
        self.memory.fetch_add(done.memory, Relaxed);
        if done.song > SILENT {
            self.heard_now();
        } else {
            self.quiet.fetch_add(billionths(done.allowed), Relaxed);
        }
        louder(&self.song, done.song);
        louder(&self.would, done.would);
        louder(&self.out, done.out);
        let (most, had) = apart(self.longest.load(Relaxed));
        let (took, allowed) = (short(done.took), short(done.allowed));
        // Which of them used up more of its time, without dividing.
        if had == 0 || took as u64 * had as u64 > most as u64 * allowed as u64 {
            let both = (took as u64) << 32 | allowed as u64;
            self.longest.store(both, Relaxed);
        }
        self.callbacks.fetch_add(1, Relaxed);
    }

    /// One sample that's given to the device, or would be: which one it is since the song began to play. Below 0 it only waits
    /// for that.
    pub(crate) fn after_play(&self, sample: i64, rate: u32, sides: [f32; 2]) {
        if sample == 0 {
            for tenth in &self.after_play {
                tenth.store(0, Relaxed);
            }
        }
        let tenth = sample.max(0) as u64 * 10 / rate.max(1) as u64;
        let tenth = self.after_play.get(tenth as usize);
        if let Some(most) = tenth.filter(|_| sample >= 0) {
            louder(most, sides[0].abs().max(sides[1].abs()));
        }
    }

    pub fn numbers(&self) -> Numbers {
        let (took, allowed) = apart(self.longest.load(Relaxed));
        let told = |x: &AtomicU64| self.is_told_of_overloads().then(|| x.load(Relaxed));
        let loud = |x: &AtomicU32| f32::from_bits(x.load(Relaxed));
        Numbers {
            callbacks: self.callbacks(),
            samples: self.samples.load(Relaxed),
            most: self.most.load(Relaxed),
            played: Duration::from_nanos(self.played.load(Relaxed)),
            dropouts: self.dropouts.load(Relaxed),
            overloads: told(&self.overloads),
            early_dropouts: self.early_dropouts.load(Relaxed),
            early_overloads: told(&self.early_overloads),
            over_time: self.over_time.load(Relaxed),
            longest: (allowed > 0).then(|| Longest {
                took: Duration::from_nanos(took as u64),
                allowed: Duration::from_nanos(allowed as u64),
            }),
            took: Duration::from_nanos(self.took.load(Relaxed)),
            allowed: Duration::from_nanos(self.allowed.load(Relaxed)),
            open: Duration::from_nanos(self.open.load(Relaxed)),
            part: self.part(),
            over_part: self.over_part.load(Relaxed),
            slow: self.slow.load(Relaxed),
            sounds: self.sounds.load(Relaxed),
            memory: counts_memory().then(|| self.memory.load(Relaxed)),
            song: loud(&self.song),
            would: loud(&self.would),
            out: loud(&self.out),
            after_play: std::array::from_fn(|i| loud(&self.after_play[i])),
        }
    }
}

/// Whether this program is built to count memory. It reserves a little to find out.
fn counts_memory() -> bool {
    let before = kit::CountMemory::uses();
    drop(std::hint::black_box(Box::new(0_u8)));
    kit::CountMemory::uses() > before
}

fn louder(most: &AtomicU32, now: f32) {
    if now > f32::from_bits(most.load(Relaxed)) {
        most.store(now.to_bits(), Relaxed);
    }
}

fn billionths(long: Duration) -> u64 {
    long.as_nanos().min(u64::MAX as u128) as u64
}

/// Up to about 4 seconds.
fn short(long: Duration) -> u32 {
    long.as_nanos().min(u32::MAX as u128) as u32
}

fn apart(both: u64) -> (u32, u32) {
    ((both >> 32) as u32, both as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn took(counts: &Counts, took: u64, allowed: u64) {
        counts.add(Done {
            samples: 1,
            took: Duration::from_micros(took),
            allowed: Duration::from_micros(allowed),
            dropout: false,
            early: false,
            plays: true,
            memory: 0,
            song: 0.0,
            would: 0.0,
            out: 0.0,
        });
    }

    #[test]
    fn the_longest_is_the_one_that_used_most_of_its_time() {
        let counts = Counts::default();
        assert_eq!(counts.numbers().longest, None);
        for (this, allowed, longest) in [
            (100, 1_000, (100, 1_000)),
            (300, 9_000, (100, 1_000)), // longer, but it had far more time
            (90, 500, (90, 500)),
            (80, 500, (90, 500)),
            (6_000_000, 5_000, (4_294_967, 5_000)), // as long as it can say
        ] {
            took(&counts, this, allowed);
            let Longest { took, allowed } = counts.numbers().longest.unwrap();
            let heard = (took.as_micros(), allowed.as_micros());
            assert_eq!(heard, longest);
        }
        assert_eq!(counts.numbers().played, Duration::from_micros(16_000));
    }

    #[test]
    fn only_what_took_too_long_is_over_time() {
        let counts = Counts::default();
        for this in [2_666, 2_667, 2_668, 9_000] {
            took(&counts, this, 2_667);
        }
        assert_eq!(counts.numbers().over_time, 2);
    }
}
