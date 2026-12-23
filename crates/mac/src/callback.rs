//! What runs on the audio thread. Nothing in here reserves or frees memory, or waits.
use crate::counts::{Counts, Done};
use engine::Player;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How many samples are worked out at a time. The device may ask for any number.
const PIECE: usize = 512;

/// What the device is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// Silence. The song plays and is measured all the same.
    Muted,
    /// The song, for everyone in the room to hear.
    Aloud,
}

/// Gives a device its sound, each time it asks.
pub struct Callback {
    player: Player,
    out: Out,
    rate: u32,
    counts: Arc<Counts>,
    sound: Box<[[f32; 2]; PIECE]>,
    /// What the device's clock should say next.
    due: Option<f64>,
}

impl Callback {
    pub(crate) fn new(player: Player, out: Out, rate: u32, counts: Arc<Counts>) -> Self {
        Callback {
            player,
            out,
            rate,
            counts,
            sound: Box::new([[0.0; 2]; PIECE]),
            due: None,
        }
    }

    pub fn counts(&self) -> Arc<Counts> {
        self.counts.clone()
    }

    /// Fills the device's samples, which have a number for each channel in turn. `clock` is how many samples the
    /// device has played by the first of these. If it had to go on without us, that's more than we gave.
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
        let mut song = 0.0;
        for piece in to.chunks_mut(PIECE * channels) {
            let sound = &mut self.sound[..piece.len() / channels];
            self.player.fill(sound);
            song = loudest(sound.as_flattened(), song);
            if self.out == Out::Aloud {
                for (to, &[left, right]) in piece.chunks_exact_mut(channels).zip(&*sound) {
                    match to {
                        [one] => *one = (left + right) / 2.0,
                        [l, r, ..] => (*l, *r) = (left, right),
                        [] => {}
                    }
                }
            }
        }
        let dropout = match (clock, self.due) {
            (Some(now), Some(due)) => (now - due).abs() >= 1.0,
            _ => false,
        };
        self.due = clock.map(|now| now + samples as f64);
        self.counts.add(Done {
            samples: samples as u32,
            allowed: Duration::from_secs_f64(samples as f64 / self.rate as f64),
            dropout,
            song,
            // Read from the device's own memory, so it's what goes out.
            out: loudest(to, 0.0),
            memory: kit::CountMemory::uses() - memory,
            took: began.elapsed(),
        });
    }
}

fn loudest(sound: &[f32], so_far: f32) -> f32 {
    sound.iter().fold(so_far, |most, x| most.max(x.abs()))
}
