//! What plays: the player that was handed over last. It outlives any device, so the song goes on with its echoes when
//! only the device changes.
//!
//! Players come in on one line and go back on another, and neither side ever waits for the other. So the audio thread
//! never frees one.
use crate::callback::Ease;
use crate::copied::{Copied, Copies, copies};
use crate::keep::{Keep, Kept, keep};
use crate::volume::{Volume, Wanted};
use engine::Player;
use kit::BLOCK;
use rtrb::{Consumer, Producer, PushError, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How many can be on their way at once. They're taken with each callback, and freed ten times a second.
const WAITING: usize = 64;
/// How long the one before fades when another takes over, so that nothing clicks. The new one begins whole. And how long
/// it takes to turn one's sound on or off while it plays.
const FADES: Duration = Duration::from_millis(5);

/// A player on its way to the device.
pub(crate) struct Handed {
    /// Which one it is, counted from 1.
    number: u64,
    player: Player,
    /// It can only play on a device with this many samples a second.
    rate: u32,
    /// Its first block, and how much of that hasn't been handed over.
    first: [[f32; 2]; BLOCK],
    kept: usize,
    heard: Arc<AtomicI64>,
    /// How many had been heard when its song last began.
    song_began: Arc<AtomicI64>,
    /// Whether anyone may hear it, and how far that has got: from 0 to 1.
    aloud: Arc<AtomicBool>,
    loud: f32,
    /// Whether it was let go, so that it only fades.
    cut: Cut,
}

impl Handed {
    /// Its first block is played here. So whatever playing touches for the first time is touched on this thread, and not
    /// on the audio thread at the first beat (#318).
    fn new(number: u64, mut player: Player, rate: u32, aloud: bool, cut: Cut) -> Handed {
        let mut first = [[0.0; 2]; BLOCK];
        player.fill(&mut first);
        Handed {
            number,
            player,
            rate,
            first,
            kept: BLOCK,
            heard: Arc::default(),
            song_began: Arc::default(),
            aloud: Arc::new(AtomicBool::new(aloud)),
            loud: if aloud { 1.0 } else { 0.0 },
            cut,
        }
    }

    fn fill(&mut self, to: &mut [[f32; 2]]) {
        let kept = self.kept.min(to.len());
        let (now, later) = to.split_at_mut(kept);
        now.copy_from_slice(&self.first[BLOCK - self.kept..][..kept]);
        self.kept -= kept;
        self.player.fill(later);
        self.heard.fetch_add(to.len() as i64, Relaxed);
    }

    /// Adds what may be heard of what it gave to what the device gets. `stays` if it goes on after this, and otherwise it
    /// fades to nothing.
    fn add(&mut self, sound: &[[f32; 2]], heard: &mut [[f32; 2]], stays: bool) {
        let step = 1.0 / (FADES.as_secs_f32() * self.rate as f32);
        let aloud = stays && self.aloud.load(Relaxed);
        for (to, from) in heard.iter_mut().zip(sound) {
            // One that begins aloud is whole from its first sample.
            self.loud = match aloud {
                true => (self.loud + step).min(1.0),
                false => (self.loud - step).max(0.0),
            };
            if self.loud > 0.0 {
                // What isn't sound mustn't spoil the other one.
                let part = |x: f32| if x.is_finite() { x * self.loud } else { 0.0 };
                *to = [to[0] + part(from[0]), to[1] + part(from[1])];
            }
        }
    }

    fn has_begun(&self) -> bool {
        self.heard.load(Relaxed) > 0
    }

    fn is_gone(&self) -> bool {
        self.cut.has(self.number)
    }
}

/// One player that was handed over, seen from the other side.
pub struct Heard {
    number: u64,
    samples: Arc<AtomicI64>,
    song_began: Arc<AtomicI64>,
    aloud: Arc<AtomicBool>,
}

impl Heard {
    /// Which player it is, of all that were handed over. See [`Began`](crate::Began).
    pub fn number(&self) -> u64 {
        self.number
    }

    /// How much of it the device has been given, in samples of the rate it was made for. It stands still while there's no
    /// device, and until a new one runs evenly. The player itself is up to a block further.
    pub fn samples(&self) -> i64 {
        self.samples.load(Relaxed)
    }

    /// Whether anyone may hear it. A device that's muted stays silent whatever this says.
    pub fn is_aloud(&self) -> bool {
        self.aloud.load(Relaxed)
    }

    /// After a pause its song begins again, and this sample is the first that's heard of it.
    pub fn song_begins(&self, sample: i64) {
        self.song_began.store(sample, Relaxed);
    }

    /// The first sample that's heard of its song, since that last began.
    pub(crate) fn song_began(&self) -> i64 {
        self.song_began.load(Relaxed)
    }

    /// The one with this number, for a test that has no player.
    #[cfg(test)]
    pub(crate) fn pretend(number: u64) -> Heard {
        Heard {
            number,
            samples: Arc::default(),
            song_began: Arc::default(),
            aloud: Arc::default(),
        }
    }

    /// Turns its sound on while it plays.
    pub fn let_it_be_heard(&self) {
        self.aloud.store(true, Relaxed);
    }
}

/// Lets go of what plays, from any thread and without waiting for one: it fades to nothing in 5 ms, with everything that rings
/// in it. That's the only way a player is let go.
///
/// It's by number, so nothing has to be switched back: a player that's handed over later has a higher one, and is heard.
#[derive(Clone, Default)]
pub struct Cut {
    /// The number of the last player. It's here before that is handed over, so a cut in that moment doesn't miss it.
    last: Arc<AtomicU64>,
    /// Every player up to this number is let go. It only ever goes up.
    up_to: Arc<AtomicU64>,
}

impl Cut {
    /// Whatever plays now, or is on its way.
    pub fn now(&self) {
        self.up_to.fetch_max(self.last.load(Relaxed), Relaxed);
    }

    /// The same, and nothing is heard after it either, whatever is handed over.
    pub fn for_good(&self) {
        self.up_to.fetch_max(u64::MAX, Relaxed);
    }

    fn has(&self, number: u64) -> bool {
        number <= self.up_to.load(Relaxed)
    }
}

/// Hands players over, and takes them back. Keep it on any thread but the audio one.
pub struct Hands {
    next: Producer<Box<Handed>>,
    old: Consumer<Box<Handed>>,
    /// How many there have been, also those that couldn't be handed over.
    count: u64,
    /// The one that was handed over last. 0 before the first.
    last: u64,
    cut: Cut,
    /// For [`keep`](Hands::keep), there and back.
    keeps: Producer<Box<Keep>>,
    kept: Consumer<Box<Keep>>,
    copied: Copied,
    rest: Arc<Rest>,
    volume: Wanted,
}

impl Hands {
    /// From the next callback on this one plays, and the one before fades out in 5 ms. If another is still fading then, it
    /// waits for that first. `rate` is what it was made for. On a device with another rate it waits in silence, until one is
    /// handed over that fits. Unless it's `aloud`, it plays and is measured, and nobody hears it.
    pub fn play(&mut self, player: Player, rate: u32, aloud: bool) -> Result<Heard, String> {
        self.tidy();
        self.count += 1;
        let handed = Handed::new(self.count, player, rate, aloud, self.cut.clone());
        let handed = Box::new(handed);
        let heard = Heard {
            number: handed.number,
            samples: handed.heard.clone(),
            song_began: handed.song_began.clone(),
            aloud: handed.aloud.clone(),
        };
        let full = |_| "the sound device hasn't kept up with what it was asked to play";
        self.cut.last.store(self.count, Relaxed);
        self.next.push(handed).map_err(full)?;
        self.last = self.count;
        self.rest.now.store(false, Relaxed);
        Ok(heard)
    }

    /// What was handed over last fades to nothing in 5 ms, with everything that rings in it, and then comes back to be freed.
    /// Nothing takes its place, as before the first one. Says whether there was one that hadn't been let go. Whoever has its
    /// [`Heard`] drops that.
    pub fn let_go(&mut self) -> bool {
        let was_there = !self.is_let_go();
        self.cut.now();
        was_there
    }

    /// Whether what was handed over last has been let go, by whichever thread. Also if there was none.
    pub fn is_let_go(&self) -> bool {
        self.cut.has(self.last)
    }

    /// For whoever can't wait for the thread that has this.
    pub fn cut(&self) -> Cut {
        self.cut.clone()
    }

    /// The song stands still. What still rings goes on, and a minute after the last sound the device is closed.
    pub fn rest(&self) {
        self.rest.new.store(true, Relaxed);
        self.rest.now.store(true, Relaxed);
    }

    /// The song stands still, and somebody may soon want to hear something. A device that was closed is opened again,
    /// for another minute after the last sound.
    pub fn wake(&self) {
        self.rest.wakes.store(true, Relaxed);
        self.rest();
    }

    /// The song goes on with the player that was handed over last.
    pub fn go_on(&self) {
        self.rest.now.store(false, Relaxed);
    }

    /// How loud a person wants to hear it here, in dB from the song's own level. Upward it follows at 30 dB a second at most,
    /// whatever is asked for and however often, and downward in 5 ms. Nothing is above 0. Below -60, and what isn't a number, is off.
    pub fn turn(&self, db: f32) {
        self.volume.set(db);
    }

    /// Where it was turned last, or began. Endlessly low if it's off.
    pub fn volume(&self) -> f32 {
        self.volume.db()
    }

    /// Keeps so many seconds of what the device would be given if it weren't muted. It begins with the player that was
    /// handed over last if that `plays`, and otherwise with the next one, so not with what still rings after a pause.
    /// From there on it has everything, and what nobody may hear is silent in it. It has to be the device's rate.
    pub fn keep(&mut self, seconds: u32, rate: u32, plays: bool) -> Result<Kept, String> {
        self.tidy();
        let from = if plays { self.last } else { self.count + 1 };
        let (keep, kept) = keep(seconds, rate, from);
        let full = |_| "the sound device hasn't let go of what was kept before";
        self.keeps.push(Box::new(keep)).map_err(full)?;
        Ok(kept)
    }

    /// Hands over what this player has played since this was last called: the song's own sound, before Volume and whether or not
    /// anyone may hear it. `None` says there's a gap, so what comes next doesn't follow on: something was dropped because
    /// nobody took it in time, or the song began again. Without a player there's only that.
    pub fn copied(&mut self, of: Option<&Heard>, to: impl FnMut(Option<&[[f32; 2]]>)) {
        self.copied.take(of, to);
    }

    /// Frees the players that are done with. An echo can have many megabytes.
    pub fn tidy(&mut self) {
        while self.old.pop().is_ok() {}
        while self.kept.pop().is_ok() {}
    }
}

/// Whether anybody needs the device.
pub(crate) struct Rest {
    now: AtomicBool,
    /// It was paused, and that hasn't been seen yet.
    new: AtomicBool,
    /// It's to be open again although the song stands still, and that hasn't been seen yet.
    wakes: AtomicBool,
}

impl Rest {
    pub fn is_on(&self) -> bool {
        self.now.load(Relaxed)
    }

    /// Whether the song was paused since this was last asked.
    pub fn is_new(&self) -> bool {
        self.new.swap(false, Relaxed)
    }

    /// Whether a closed device is wanted again since this was last asked.
    pub fn wakes(&self) -> bool {
        self.wakes.swap(false, Relaxed)
    }
}

pub(crate) struct Voice {
    pub ease: Ease,
    pub volume: Volume,
    now: Option<Box<Handed>>,
    /// The one before, while it fades.
    leaves: Option<Box<Handed>>,
    next: Consumer<Box<Handed>>,
    old: Producer<Box<Handed>>,
    keep: Option<Box<Keep>>,
    keeps: Consumer<Box<Keep>>,
    kept: Producer<Box<Keep>>,
    copies: Copies,
}

/// `db`: what Volume begins at.
pub(crate) fn connect(db: f32) -> (Voice, Hands, Arc<Rest>) {
    let (hand, next) = RingBuffer::new(WAITING);
    // Room for all of those, for the one that plays and for the one that leaves.
    let (give, old) = RingBuffer::new(WAITING + 2);
    let (keep, keeps) = RingBuffer::new(1);
    let (done, kept) = RingBuffer::new(1);
    let (copies, copied) = copies();
    // Nothing plays yet.
    let rest = Arc::new(Rest {
        now: AtomicBool::new(true),
        new: AtomicBool::new(false),
        wakes: AtomicBool::new(false),
    });
    let volume = Wanted::new(db);
    let voice = Voice {
        ease: Ease::default(),
        volume: Volume::new(volume.clone()),
        now: None,
        leaves: None,
        next,
        old: give,
        keep: None,
        keeps,
        kept: done,
        copies,
    };
    let hands = Hands {
        next: hand,
        old,
        count: 0,
        last: 0,
        cut: Cut::default(),
        keeps: keep,
        kept,
        copied,
        rest: rest.clone(),
        volume,
    };
    (voice, hands, rest)
}

impl Voice {
    /// Takes over whatever was handed over last, on a device with this rate. What it replaces fades out, if the device has
    /// been `playing`. While that only gets silence yet, nobody has heard it there, so nothing has to fade.
    ///
    /// Only one fades at a time. If what plays has only just replaced another, the next one waits for that, 5 ms at most.
    pub fn take(&mut self, rate: u32, playing: bool) {
        if !playing && let Some(left) = self.leaves.take() {
            self.give_back(left);
        }
        // Each can send one back, and the one that leaves needs a place too.
        while self.old.slots() >= 2 {
            let was = self.now.as_ref().filter(|_| playing);
            let fades =
                was.is_some_and(|was| was.has_begun() && was.rate == rate && was.loud > 0.0);
            if fades && self.leaves.is_some() {
                break;
            }
            let Ok(new) = self.next.pop() else { break };
            match self.now.replace(new) {
                Some(was) if fades => self.leaves = Some(was),
                Some(was) => self.give_back(was),
                None => {}
            }
        }
        // One that was let go stays until it has faded, unless nobody hears it here anyway. The one before it
        // fades first, because nothing is asked for once there's no player.
        let is_over = |now: &mut Box<Handed>| {
            let fades = playing && now.has_begun() && now.rate == rate && now.loud > 0.0;
            now.is_gone() && !fades
        };
        if self.leaves.is_none()
            && self.old.slots() > 0
            && let Some(gone) = self.now.take_if(is_over)
        {
            self.give_back(gone);
        }
    }

    /// There's always room, because it's looked at first. If there weren't, it would be kept and not freed here.
    fn give_back(&mut self, old: Box<Handed>) {
        if let Err(PushError::Full(old)) = self.old.push(old) {
            self.leaves = Some(old);
        }
    }

    /// Takes over what was asked to be kept, and gives back what has ended.
    pub fn take_keep(&mut self, rate: u32) {
        if let Some(keep) = self.keep.take_if(|keep| keep.has_ended())
            && let Err(PushError::Full(keep)) = self.kept.push(keep)
        {
            self.keep = Some(keep);
        }
        if self.keep.is_none() {
            self.keep = self.keeps.pop().ok();
        }
        if let Some(keep) = &self.keep {
            keep.is_for(rate);
        }
    }

    /// What the device would be given now, by what plays. `begun` is how much of that it had been given before, and `asked`
    /// when it asked for this.
    pub fn keep(&mut self, begun: i64, heard: &[[f32; 2]], asked: Instant) {
        let (Some(keep), Some(now)) = (&mut self.keep, &self.now) else {
            return;
        };
        if !keep.has_begun() {
            if !keep.waits_for(now.number) {
                return;
            }
            keep.begins(now.number, begun, asked);
        }
        keep.add(heard.iter().copied());
    }

    /// Copies what plays now gave by itself, for whoever measures it. `begun` is how much of it had been heard before.
    pub fn copy(&mut self, begun: i64, sound: &[[f32; 2]]) {
        if let Some(now) = &self.now {
            self.copies.add(now.number, begun, sound);
        }
    }

    /// The device is given so many samples of silence, because no song plays.
    pub fn keep_silence(&mut self, samples: usize) {
        if let Some(keep) = self.keep.as_mut().filter(|keep| keep.has_begun()) {
            keep.add(std::iter::repeat_n([0.0; 2], samples));
        }
    }

    /// Whether there's something to play on a device with this rate.
    pub fn plays(&self, rate: u32) -> bool {
        self.now.as_ref().is_some_and(|now| now.rate == rate)
    }

    /// Whether what plays now goes on from a place where it has been heard before.
    pub fn goes_on(&self) -> bool {
        self.now.as_ref().is_some_and(|now| now.has_begun())
    }

    /// How many samples of what plays now the device has been given.
    pub fn begun(&self) -> i64 {
        self.now.as_ref().map_or(0, |now| now.heard.load(Relaxed))
    }

    /// The same since its song last began. It's below 0 until then.
    pub fn since_play(&self) -> i64 {
        let now = self.now.as_ref();
        now.map_or(0, |now| self.begun() - now.song_began.load(Relaxed))
    }

    /// The next part of it, if it [`plays`](Voice::plays): its own sound, and in `heard` what may be heard of it, with the end of the one before. Both are
    /// as long as each other, and `spare` at least that long.
    pub fn fill(
        &mut self,
        rate: u32,
        sound: &mut [[f32; 2]],
        heard: &mut [[f32; 2]],
        spare: &mut [[f32; 2]],
    ) {
        heard.fill([0.0; 2]);
        if let Some(now) = &mut self.now {
            let stays = !now.is_gone();
            now.fill(sound);
            now.add(sound, heard, stays);
        }
        if let Some(mut left) = self.leaves.take() {
            if left.loud > 0.0 && left.rate == rate {
                let spare = &mut spare[..heard.len()];
                left.fill(spare);
                left.add(spare, heard, false);
            } else {
                left.loud = 0.0;
            }
            match left.loud > 0.0 {
                true => self.leaves = Some(left),
                false => self.give_back(left),
            }
        }
    }
}
