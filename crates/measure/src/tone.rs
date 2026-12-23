//! What a sound is made of, over its whole length: balance, brightness and width.

use crate::spectrum::{LOWEST, Spectrum, brightness};

/// The parts of the range that balance is given in, in Hz: from the first up to, not including, the
/// second.
pub const BANDS: [(f64, f64); 6] = [
    (LOWEST, 60.0),
    (60.0, 250.0),
    (250.0, 500.0),
    (500.0, 2_000.0),
    (2_000.0, 6_000.0),
    (6_000.0, f64::INFINITY),
];

/// Windows start a quarter of a window apart, so every moment is in four of them and, with their
/// fades, counts the same as every other.
const STEPS: usize = 4;

pub(crate) struct Tone {
    rate: u32,
    spectrum: Spectrum,
    /// The samples of the window being filled. It starts as silence, so that the first samples of
    /// the sound are in as many windows as any others.
    window: Vec<[f32; 2]>,
    filled: usize,
    /// How many samples of the sound have been added.
    added: u64,
    /// Energy at each frequency, added up over every window.
    energy: Vec<f64>,
    /// The energy of what differs between left and right, and of that plus what they share.
    differs: f64,
    all: f64,
}

pub(crate) struct Found {
    pub(crate) balance: [Option<f64>; 6],
    pub(crate) brightness: Option<f64>,
    pub(crate) width: Option<f64>,
}

impl Tone {
    pub(crate) fn new(rate: u32) -> Tone {
        // About 170 ms, so that 60 Hz can be told from its neighbours.
        let length = (rate as usize / 6).next_power_of_two();
        Tone {
            rate,
            spectrum: Spectrum::new(length, length),
            window: vec![[0.0; 2]; length],
            filled: length - length / STEPS,
            added: 0,
            energy: vec![0.0; length / 2 + 1],
            differs: 0.0,
            all: 0.0,
        }
    }

    /// Every value must be a number.
    pub(crate) fn add(&mut self, piece: &[[f32; 2]]) {
        for &[left, right] in piece {
            let differs = (left as f64 - right as f64).powi(2);
            self.differs += differs;
            self.all += differs + (left as f64 + right as f64).powi(2);
        }
        self.added += piece.len() as u64;
        self.fill(piece);
    }

    fn fill(&mut self, mut piece: &[[f32; 2]]) {
        while !piece.is_empty() {
            let take = piece.len().min(self.window.len() - self.filled);
            self.window[self.filled..self.filled + take].copy_from_slice(&piece[..take]);
            self.filled += take;
            piece = &piece[take..];
            if self.filled == self.window.len() {
                let found = self.spectrum.of(&self.window);
                for (sum, energy) in self.energy.iter_mut().zip(found) {
                    *sum += energy;
                }
                let step = self.window.len() / STEPS;
                self.window.copy_within(step.., 0);
                self.filled -= step;
            }
        }
    }

    /// What was found. There must have been some sound that isn't 0.
    pub(crate) fn finish(mut self) -> Found {
        // Silence after the sound, until its last samples have been in all four windows too.
        let step = self.window.len() / STEPS;
        let short = (self.added % step as u64) as usize;
        let after = (STEPS - 1) * step + (step - short) % step;
        self.fill(&vec![[0.0; 2]; after]);

        let apart = self.rate as f64 / self.window.len() as f64;
        let whole: f64 = self.energy.iter().sum();
        let mut bands = [0.0; 6];
        for (i, &energy) in self.energy.iter().enumerate() {
            let hz = i as f64 * apart;
            if let Some(band) = BANDS.iter().position(|&(a, b)| (a..b).contains(&hz)) {
                bands[band] += energy;
            }
        }
        Found {
            balance: bands.map(|band| (band > 0.0).then(|| 10.0 * (band / whole).log10())),
            brightness: brightness(&self.energy, apart),
            width: (self.all > 0.0).then(|| 100.0 * self.differs / self.all),
        }
    }
}
