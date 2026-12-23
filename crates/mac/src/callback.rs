//! What runs on the audio thread. Nothing in here reserves or frees memory, or waits.
use crate::counts::{Counts, Done};
use engine::Player;
use kit::BLOCK;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How many samples are worked out at a time. The device may ask for any number.
const PIECE: usize = 512;
/// The least it takes to get as loud as it was asked to be, so that nothing clicks.
const RISES: Duration = Duration::from_millis(5);
/// How long it takes to fall silent when it's stopped.
const FALLS: Duration = Duration::from_millis(50);
/// On the Mac, a device that's just been opened can miss some sound in its first half second (#318). The Mac blames
/// memory that wasn't at hand on the audio thread, and some of that is probably the Mac's own. So the device gets
/// silence, and the song waits, until it has run this long without a fault. The faults seen were up to 0.1 s apart.
const EVEN: Duration = Duration::from_millis(250);
/// A device that never runs evenly gets the song anyway, after this much silence.
const LONGEST: Duration = Duration::from_secs(2);

/// What the device is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    /// Silence. The song plays and is measured all the same.
    Muted,
    /// The song, for everyone in the room to hear. 0 dB is the level it was made at, and below that is quieter. It's
    /// never made louder, and whatever is over what a device can play is held there first.
    ///
    /// It takes `rises` to get there, each time a device is opened, and at least 5 ms.
    Aloud { db: f32, rises: Duration },
}

impl Out {
    /// What the song is multiplied by.
    fn level(self) -> f32 {
        match self {
            Out::Aloud { db, .. } if db <= 0.0 => 10_f32.powf(db / 20.0),
            Out::Aloud { db, .. } if db > 0.0 => 1.0,
            _ => 0.0, // muted, or not a number
        }
    }

    fn rises(self) -> Duration {
        match self {
            Out::Aloud { rises, .. } => rises.max(RISES),
            Out::Muted => RISES,
        }
    }
}

/// Asks a callback to fall silent before its device is closed.
#[derive(Default)]
pub(crate) struct Hush {
    pub asked: AtomicBool,
    /// The last callback gave nothing but silence, or ended in it.
    pub done: AtomicBool,
}

/// A device that hasn't run evenly for long enough yet. Both are in samples.
#[derive(Default)]
struct Settling {
    /// What it has been given since the last fault, and since it was opened.
    even: u64,
    given: u64,
    /// How many overloads there had been.
    overloads: u64,
}

impl Settling {
    /// Whether the song can begin with the samples it asks for now. `dropout` is nothing if the device has no clock.
    fn is_over(
        &mut self,
        samples: usize,
        rate: u32,
        dropout: Option<bool>,
        counts: &Counts,
    ) -> bool {
        let overloads = counts.overloads();
        if dropout == Some(true) || overloads != self.overloads {
            (self.even, self.overloads) = (0, overloads);
        }
        let long = |x: Duration| x.as_millis() as u64 * rate as u64 / 1_000;
        let known = dropout.is_some() || counts.is_told_of_overloads();
        let over = !known || self.even >= long(EVEN) || self.given >= long(LONGEST);
        self.even += samples as u64;
        self.given += samples as u64;
        over
    }
}

/// Gives a device its sound, each time it asks.
pub struct Callback {
    player: Player,
    out: Out,
    /// What the song is multiplied by now, and by how much that changes with each sample.
    level: f32,
    rises: f32,
    falls: f32,
    hush: Arc<Hush>,
    rate: u32,
    counts: Arc<Counts>,
    sound: Box<[[f32; 2]; PIECE]>,
    /// What the device's clock should say next.
    due: Option<f64>,
    /// Nothing once the song has begun.
    settling: Option<Settling>,
    /// The song's first block, and how much of it hasn't been handed over. It's played during the silence, so whatever
    /// playing touches for the first time is touched then, on this thread, and not on the first beat.
    first: [[f32; 2]; BLOCK],
    kept: usize,
}

impl Callback {
    pub(crate) fn new(
        player: Player,
        out: Out,
        rate: u32,
        counts: Arc<Counts>,
        hush: Arc<Hush>,
    ) -> Self {
        counts.waits();
        let settling = Settling {
            overloads: counts.overloads(),
            ..Settling::default()
        };
        let each = |long: Duration| out.level() / (long.as_secs_f32() * rate as f32);
        Callback {
            player,
            out,
            level: 0.0,
            rises: each(out.rises()),
            falls: each(FALLS),
            hush,
            rate,
            counts,
            sound: Box::new([[0.0; 2]; PIECE]),
            due: None,
            settling: Some(settling),
            first: [[0.0; 2]; BLOCK],
            kept: 0,
        }
    }

    pub fn counts(&self) -> Arc<Counts> {
        self.counts.clone()
    }

    /// Fills the device's samples, which have a number for each channel in turn. `clock` is how many samples the
    /// device has played by the first of these. If it had to go on without us, that's more than we gave.
    ///
    /// It's silence at first, until the device runs evenly. The song begins after that, and loses nothing.
    ///
    /// With one channel, both sides go into it. With more than two, the first two are used.
    pub fn fill(&mut self, to: &mut [f32], channels: usize, clock: Option<f64>) {
        let began = Instant::now();
        // On the Mac, a thread's first look at this may itself reserve a little. So it comes before any sound.
        let memory = kit::CountMemory::uses();
        // Whatever happens below, nothing old is heard.
        to.fill(0.0);
        let channels = channels.max(1);
        let samples = to.len() / channels;
        if samples == 0 {
            return;
        }
        let hush = self.hush.asked.load(Relaxed);
        let dropout = clock.map(|now| self.due.is_some_and(|due| (now - due).abs() >= 1.0));
        self.due = clock.map(|now| now + samples as f64);
        // A fault seen now came before these samples.
        let early = self.settling.is_some();
        if let Some(settling) = &mut self.settling
            && settling.is_over(samples, self.rate, dropout, &self.counts)
            && !hush
        {
            self.settling = None;
            self.counts.begins();
        }
        let song_plays = self.settling.is_none();
        if !song_plays && self.kept == 0 {
            self.player.fill(&mut self.first);
            self.kept = BLOCK;
        }
        let most = self.out.level();
        let mut song = 0.0;
        for piece in to.chunks_mut(PIECE * channels).filter(|_| song_plays) {
            let sound = &mut self.sound[..piece.len() / channels];
            let kept = self.kept.min(sound.len());
            let (now, later) = sound.split_at_mut(kept);
            now.copy_from_slice(&self.first[BLOCK - self.kept..][..kept]);
            self.kept -= kept;
            self.player.fill(later);
            song = loudest(sound.as_flattened(), song);
            if self.out != Out::Muted {
                for (to, sides) in piece.chunks_exact_mut(channels).zip(&*sound) {
                    self.level = match hush {
                        true => (self.level - self.falls).max(0.0),
                        false => (self.level + self.rises).min(most),
                    };
                    let [left, right] = sides.map(|x| held(x) * self.level);
                    match to {
                        [one] => *one = (left + right) / 2.0,
                        [l, r, ..] => (*l, *r) = (left, right),
                        [] => {}
                    }
                }
            }
        }
        if hush && self.level == 0.0 {
            self.hush.done.store(true, Relaxed);
        }
        self.counts.add(Done {
            samples: samples as u32,
            allowed: Duration::from_secs_f64(samples as f64 / self.rate as f64),
            dropout: dropout == Some(true),
            early,
            song,
            // Read from the device's own memory, so it's what goes out.
            out: loudest(to, 0.0),
            memory: kit::CountMemory::uses() - memory,
            took: began.elapsed(),
        });
    }
}

/// No louder than a device can play, whatever a node does. The engine lets through anything up to 120 dB, and a level
/// alone would only turn that down to something that's still far too loud.
fn held(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn loudest(sound: &[f32], so_far: f32) -> f32 {
    sound.iter().fold(so_far, |most, x| most.max(x.abs()))
}

#[cfg(test)]
mod tests {
    use super::held;

    /// The engine stops what isn't a number or is endless, so no song can bring one here. This is for when it doesn't.
    #[test]
    fn what_isnt_a_number_or_is_endless_is_silent_and_nothing_is_over_full_scale() {
        assert_eq!(held(f32::NAN), 0.0);
        for (gives, heard) in [
            (f32::INFINITY, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (f32::MAX, 1.0),
            (1.001, 1.0),
            (-1_000.0, -1.0),
            (0.999, 0.999),
            (-0.25, -0.25),
        ] {
            assert_eq!(held(gives), heard);
        }
    }
}
