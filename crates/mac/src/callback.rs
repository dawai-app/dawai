//! What runs on the audio thread. Nothing in here reserves or frees memory, or waits.
use crate::counts::{Counts, Done, SILENT};
use crate::keeper::Device;
use crate::voice::Voice;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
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

/// What the device is given: the song, for everyone in the room to hear, if it was handed over to be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Out {
    /// What Volume begins at: how far from the song's own level, which is 0. Below that is quieter, and below -60 it's off.
    /// It's never made louder, and whatever is over what a device can play is held there first. From then on it's as
    /// [`Speakers::turn`](crate::Speakers::turn) says.
    pub db: f32,
    /// It takes this long to get there, each time a device is opened, and at least 5 ms. A song that hasn't begun yet waits
    /// for the device in silence, and it gets louder during that. So if this is short, the song begins whole.
    pub rises: Duration,
    /// Nobody knows how loud a device is turned up before they hear it. So the first sound that's heard on one begins 20 dB
    /// below that, and takes this long to get up to it. Only what can be heard counts, and only another device does it
    /// again. With no time at all, it doesn't.
    pub eases: Duration,
    /// The device gets silence. That's the very last step: up to there everything is as if it were heard, and is measured.
    pub muted: bool,
}

impl Out {
    /// Silence, at the song's own level before that.
    pub const MUTED: Out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: true,
    };

    /// Which part of the way up each heard sample is.
    fn eases(self, rate: u32) -> f64 {
        if self.eases.is_zero() {
            return 1.0;
        }
        1.0 / (self.eases.as_secs_f64() * rate as f64)
    }
}

/// How far below its level the first sound on a device begins, in dB.
const BELOW: f32 = 20.0;

/// How far the first sound that's heard on a device has got up to its level. It goes from device to device with the voice.
#[derive(Default)]
pub(crate) struct Ease {
    /// The last device that somebody heard something on.
    device: Option<u32>,
    /// From 0 to 1, in time, because the rate can change on the way.
    way: f64,
}

impl Ease {
    /// What the next sample is multiplied by. `by` is which part of the way it is.
    fn next(&mut self, device: u32, by: f64, sides: [f32; 2]) -> f32 {
        if by >= 1.0 || self.device == Some(device) && self.way >= 1.0 {
            return 1.0;
        }
        // Before that nobody can hear it, so it doesn't matter what it's multiplied by, and it doesn't count.
        if sides.iter().all(|x| x.abs() <= SILENT) {
            return 1.0;
        }
        if self.device != Some(device) {
            *self = Ease {
                device: Some(device),
                way: 0.0,
            };
        }
        let now = 10_f32.powf(BELOW / 20.0 * (self.way as f32 - 1.0));
        self.way = (self.way + by).min(1.0);
        now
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

/// Where the voice is while no device has it. The audio thread never looks.
pub(crate) type Home = Arc<Mutex<Option<Voice>>>;

/// Gives a device its sound, each time it asks. When this is dropped, the voice goes home, to be given to the next device.
pub struct Callback {
    /// Always there, until it's dropped.
    voice: Option<Voice>,
    home: Home,
    out: Out,
    /// How far this device has got from silence to Volume, from 0 to 1, and by how much that changes with each sample.
    level: f32,
    rises: f32,
    falls: f32,
    eases: f64,
    hush: Arc<Hush>,
    device: u32,
    rate: u32,
    counts: Arc<Counts>,
    sound: Box<[[f32; 2]; PIECE]>,
    heard: Box<[[f32; 2]; PIECE]>,
    spare: Box<[[f32; 2]; PIECE]>,
    /// What the device's clock should say next.
    due: Option<f64>,
    /// Nothing once the device has run evenly.
    settling: Option<Settling>,
}

impl Drop for Callback {
    fn drop(&mut self) {
        let mut home = self.home.lock().unwrap_or_else(PoisonError::into_inner);
        *home = self.voice.take();
    }
}

impl Callback {
    pub(crate) fn new(
        voice: Voice,
        home: Home,
        out: Out,
        device: Device,
        counts: Arc<Counts>,
        hush: Arc<Hush>,
    ) -> Self {
        let Device { id, rate } = device;
        counts.waits();
        let settling = Settling {
            overloads: counts.overloads(),
            ..Settling::default()
        };
        let each = |long: Duration| 1.0 / (long.as_secs_f32() * rate as f32);
        Callback {
            voice: Some(voice),
            home,
            out,
            level: 0.0,
            rises: each(out.rises.max(RISES)),
            falls: each(FALLS),
            eases: out.eases(rate),
            device: id,
            hush,
            rate,
            counts,
            sound: Box::new([[0.0; 2]; PIECE]),
            heard: Box::new([[0.0; 2]; PIECE]),
            spare: Box::new([[0.0; 2]; PIECE]),
            due: None,
            settling: Some(settling),
        }
    }

    pub fn counts(&self) -> Arc<Counts> {
        self.counts.clone()
    }

    /// Fills the device's samples, which have a number for each channel in turn. `clock` is how many samples the
    /// device has played by the first of these. If it had to go on without us, that's more than we gave.
    ///
    /// It's silence at first, until the device runs evenly, and whenever there's nothing to play. A song that comes before
    /// that waits for it, and loses nothing. One that comes later begins with these very samples.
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
        let Some(voice) = &mut self.voice else { return };
        // A fault seen now came before these samples.
        let early = self.settling.is_some() || !voice.plays(self.rate);
        voice.take(self.rate, self.settling.is_none());
        voice.take_keep(self.rate);
        if let Some(settling) = &mut self.settling
            && settling.is_over(samples, self.rate, dropout, &self.counts)
            && !hush
        {
            self.settling = None;
            self.counts.begins();
        }
        let goes = voice.volume.goes(self.rate);
        // One that leaves has always had another after it, so it needs no look of its own.
        let song_plays = self.settling.is_none() && voice.plays(self.rate);
        if !song_plays {
            voice.keep_silence(samples);
            // Nobody hears it move meanwhile.
            for _ in 0..samples {
                voice.volume.next(&goes);
            }
            if hush {
                self.level = 0.0;
            } else if !voice.goes_on() {
                // What goes on from the middle of a sound has to fade in, once it's heard. A new song hasn't.
                self.level = (self.level + self.rises * samples as f32).min(1.0);
            }
        }
        self.counts.plays(song_plays);
        let (mut song, mut would) = (0.0, 0.0);
        for piece in to.chunks_mut(PIECE * channels).filter(|_| song_plays) {
            let sound = &mut self.sound[..piece.len() / channels];
            let heard = &mut self.heard[..sound.len()];
            let (begun, since_play) = (voice.begun(), voice.since_play());
            voice.fill(self.rate, sound, heard, &mut self.spare[..]);
            voice.copy(begun, sound);
            song = loudest(sound.as_flattened(), song);
            for (n, sides) in heard.iter_mut().enumerate() {
                self.level = match hush {
                    true => (self.level - self.falls).max(0.0),
                    false => (self.level + self.rises).min(1.0),
                };
                let whole = sides.map(held);
                let volume = voice.volume.next(&goes);
                // While it's off nobody hears how loud the device is.
                let there = if volume > 0.0 { whole } else { [0.0; 2] };
                let ease = voice.ease.next(self.device, self.eases, there);
                let level = self.level * volume * ease;
                *sides = whole.map(|x| x * level);
                self.counts
                    .after_play(since_play + n as i64, self.rate, *sides);
            }
            would = loudest(heard.as_flattened(), would);
            voice.keep(begun, heard, began);
            // The very last step, so whatever is measured above is what would be heard. The sound is worked out beside the
            // device's own memory and never in it, so when it's muted there's nothing in there to wipe.
            if self.out.muted {
                continue;
            }
            for (to, sides) in piece.chunks_exact_mut(channels).zip(&*heard) {
                let [left, right] = *sides;
                match to {
                    [one] => *one = (left + right) / 2.0,
                    [l, r, ..] => (*l, *r) = (left, right),
                    [] => {}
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
            plays: song_plays,
            song,
            would,
            // Read from the device's own memory, so it's what goes out.
            out: given(to),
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

/// The loudest that went out. What isn't a number or is endless counts as the loudest there is, because nobody knows what a
/// device makes of it, and it must never look like silence.
fn given(sound: &[f32]) -> f32 {
    match sound.iter().all(|x| x.is_finite()) {
        true => loudest(sound, 0.0),
        false => f32::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::{Ease, given, held};

    /// [`held`] lets none through. This is for when it does.
    #[test]
    fn what_isnt_a_number_never_counts_as_silence() {
        assert_eq!(given(&[0.0, -0.0]), 0.0);
        assert_eq!(given(&[0.0, -0.5, 0.25]), 0.5);
        for wrong in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(given(&[0.0, wrong, 0.5]), f32::MAX);
        }
    }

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

    const HALF: f64 = 0.5;
    const QUIET: [f32; 2] = [0.0, 0.000_005];
    const SOUND: [f32; 2] = [0.0, -0.1];

    #[track_caller]
    fn near(x: f32, wanted: f32) {
        assert!((x - wanted).abs() < 0.000_1, "{x}, not {wanted}");
    }

    #[test]
    fn it_rises_evenly_from_20_db_below_once_somebody_hears_something() {
        let mut ease = Ease::default();
        for _ in 0..10 {
            ease.next(1, HALF, QUIET);
        }
        near(ease.next(1, HALF, SOUND), 0.1);
        for _ in 0..10 {
            ease.next(1, HALF, QUIET);
        }
        near(ease.next(1, HALF, SOUND), 0.316_23);
        for _ in 0..3 {
            assert_eq!(ease.next(1, HALF, SOUND), 1.0);
        }
    }

    #[test]
    fn only_a_device_that_was_heard_last_is_known() {
        let mut ease = Ease::default();
        for _ in 0..3 {
            ease.next(1, HALF, SOUND);
        }
        // Nothing was heard on the second one, so the first is still known.
        ease.next(2, HALF, QUIET);
        assert_eq!(ease.next(1, HALF, SOUND), 1.0);
        near(ease.next(2, HALF, SOUND), 0.1);
        near(ease.next(1, HALF, SOUND), 0.1);
    }

    #[test]
    fn without_any_time_it_never_rises() {
        assert_eq!(Ease::default().next(1, 1.0, SOUND), 1.0);
    }
}
