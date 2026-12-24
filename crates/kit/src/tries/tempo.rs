//! Which beat a test is at on which sample, with a tempo that may move.

/// Pieces that follow each other. In each the tempo stays, or goes evenly with the beats to that of the next.
#[derive(Clone, Debug)]
pub(super) struct Tempo {
    pieces: Vec<Piece>,
    /// Samples in a second.
    rate: f64,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    /// Where it begins. The first also goes for everything before it.
    beat: f64,
    sample: f64,
    bpm: f64,
    /// How much faster it gets with every beat.
    rises: f64,
}

/// From this beat it goes to that many beats a minute, by the second beat.
#[derive(Clone, Copy, Debug)]
pub(super) struct Glide {
    pub from: f64,
    pub bpm: f64,
    pub to: f64,
}

impl Piece {
    fn samples(&self, beat: f64, rate: f64) -> f64 {
        let beats = beat - self.beat;
        let samples = match self.rises {
            0.0 => beats / self.each(rate),
            rises => (rises * beats / self.bpm).ln_1p() * 60.0 / rises * rate,
        };
        self.sample + samples
    }

    fn beat(&self, sample: f64, rate: f64) -> f64 {
        let samples = sample - self.sample;
        let beats = match self.rises {
            0.0 => samples * self.each(rate),
            rises => (rises * samples / rate / 60.0).exp_m1() * self.bpm / rises,
        };
        self.beat + beats
    }

    /// How many beats a sample lasts, while the tempo stays.
    fn each(&self, rate: f64) -> f64 {
        self.bpm / 60.0 / rate
    }
}

impl Tempo {
    pub fn new(from: f64, bpm: f64, rate: f64, glides: &[Glide]) -> Tempo {
        let first = Piece {
            beat: from,
            sample: 0.0,
            bpm,
            rises: 0.0,
        };
        let mut pieces = vec![first];
        for glide in glides {
            let last = pieces[pieces.len() - 1];
            assert!(
                last.beat <= glide.from && glide.from <= glide.to,
                "a tempo can only move after the test begins and once the one before is done. At beat {} it isn't",
                glide.from
            );
            let mut piece = Piece {
                beat: glide.from,
                sample: last.samples(glide.from, rate),
                ..last
            };
            if glide.to > glide.from {
                piece.rises = (glide.bpm - piece.bpm) / (glide.to - glide.from);
                pieces.push(piece);
                piece.sample = piece.samples(glide.to, rate);
            }
            pieces.push(Piece {
                beat: glide.to,
                bpm: glide.bpm,
                rises: 0.0,
                ..piece
            });
        }
        Tempo { pieces, rate }
    }

    /// The beat on this sample. Below 0 it's before the test.
    pub fn beat(&self, sample: i64) -> f64 {
        self.pieces[self.piece_at(sample)].beat(sample as f64, self.rate)
    }

    /// How many beats go by from one sample to another. While the tempo stays that's worked out from how many samples it is,
    /// so it's the same wherever they are.
    pub fn beats(&self, from: i64, to: i64) -> f64 {
        let (piece, last) = (self.piece_at(from), self.piece_at(to));
        let piece = (piece == last).then_some(&self.pieces[piece]);
        match piece.filter(|piece| piece.rises == 0.0) {
            Some(piece) => (to - from) as f64 * piece.each(self.rate),
            None => self.beat(to) - self.beat(from),
        }
    }

    fn piece_at(&self, sample: i64) -> usize {
        let found = self
            .pieces
            .iter()
            .rposition(|piece| piece.sample <= sample as f64);
        found.unwrap_or(0)
    }

    /// The sample this beat falls on, mostly between two.
    pub fn sample(&self, beat: f64) -> f64 {
        let mut before = self.pieces.iter().rev();
        let piece = before.find(|piece| piece.beat <= beat);
        piece.unwrap_or(&self.pieces[0]).samples(beat, self.rate)
    }

    /// The first sample that something at this beat is heard on, allowing for a little rounding.
    pub fn lands(&self, beat: f64) -> i64 {
        (self.sample(beat) - 1e-6).ceil() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beat_and_its_sample_are_the_same_place_both_ways() {
        let glides = [(4.0, 90.0, 8.0), (8.0, 150.0, 8.0), (9.5, 120.0, 9.6)];
        let glides = glides.map(|(from, bpm, to)| Glide { from, bpm, to });
        let tempo = Tempo::new(1.0, 120.0, 48_000.0, &glides);
        for beat in [-3.0, 1.0, 2.0, 4.0, 5.5, 8.0, 8.1, 9.55, 20.0] {
            let sample = tempo.sample(beat);
            let nearest = tempo.beat(sample.round() as i64);
            assert!((nearest - beat).abs() < 1e-4, "{beat}, not {nearest}");
        }
        assert_eq!(tempo.sample(3.0), 48_000.0);
        // Added up in small steps: 4 beats that slow down from 120 to 90.
        let each =
            |n: i32| 60.0 / (120.0 - 30.0 * (f64::from(n) + 0.5) / 10_000.0) * 4.0 / 10_000.0;
        let seconds: f64 = (0..10_000).map(each).sum();
        let long = tempo.sample(8.0) - tempo.sample(4.0);
        assert!((long / 48_000.0 - seconds).abs() < 1e-6);
        // After the step it's 150 at once.
        assert!((tempo.sample(9.0) - tempo.sample(8.0) - 48_000.0 * 60.0 / 150.0).abs() < 1e-6);
    }
}
