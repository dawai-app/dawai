//! How much of each sample there is in what's read between two of them.
use std::array::from_fn;
use std::f64::consts::PI;

/// How many places between two samples the shares are worked out for. Between those they go in a straight line.
pub(super) const PLACES: usize = 128;

/// The curve that goes through every sample and holds nothing above a cut, faded out over `POINTS` samples: half before the
/// place that's read and half after it. (A Kaiser window on a sinc.) This is the window. It takes a while to work out.
pub(super) struct Fades<const POINTS: usize>(Vec<[f64; POINTS]>);

impl<const POINTS: usize> Fades<POINTS> {
    /// `steep` is how steep the cut is, against how much gets past it.
    pub fn new(steep: f64) -> Self {
        let fades = (0..=PLACES).map(|place| {
            from_fn(|i| {
                let x = Self::away(i, place) / (POINTS / 2) as f64;
                bessel(steep * (1.0 - x * x).max(0.0).sqrt())
            })
        });
        Fades(fades.collect())
    }

    /// For each place from one sample to the next, both of them too. A `cut` of 1 leaves everything in. Lower, it's that much
    /// of what there is room for.
    pub fn shares(&self, cut: f64) -> Vec<[f32; POINTS]> {
        let fades = self.0.iter().enumerate();
        let shares = fades.map(|(place, fade)| {
            let each: [f64; POINTS] = from_fn(|i| {
                let x = Self::away(i, place);
                let y = x * cut * PI;
                if x == 0.0 {
                    fade[i]
                } else if cut == 1.0 && x.fract() == 0.0 {
                    0.0 // exactly, so that a whole sample comes out just as it is
                } else {
                    y.sin() / y * fade[i]
                }
            });
            let all: f64 = each.iter().sum();
            each.map(|x| (x / all) as f32)
        });
        shares.collect()
    }

    /// How far the point `i` is from a place between the two in the middle, in samples.
    fn away(i: usize, place: usize) -> f64 {
        i as f64 - ((POINTS / 2) as f64 - 1.0) - place as f64 / PLACES as f64
    }
}

/// The curve that a Kaiser window is made of: the modified Bessel function of order 0.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-12 * sum {
        term *= (x / 2.0 / k).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}
