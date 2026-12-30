//! Where a stereo sound sits between left and right, and whether it moves. Every place is in `pan`'s own numbers: from
//! −100, all left, to 100, all right.

use crate::swings::{Often, often};
use crate::{UnusableRate, usable};
use std::f64::consts::FRAC_PI_2;

/// The sound is cut into windows this long, in seconds, one after the other.
const WINDOW: f64 = 0.05;

/// A window this part as loud as the loudest, or less, says nothing about where the sound is: −30 dB.
const QUIET: f64 = 0.001;

/// Two unrelated sides flicker from window to window, a low and narrow sound by 10 dB. So the less alike the sides are, the
/// more windows each place is taken over: up to this many.
const SMOOTHED: f64 = 8.0;

/// Places that are this many points of pan apart differ enough to be told. It moves if from the 5th to the 95th of 100
/// windows, in order of place, there are at least this many,
pub const SPAN: f64 = 10.0;
/// and this many dB between left and right for each part that the two sides are unlike, but never more than the next. For
/// one sound on both sides, any. A chorus or several detuned saws on a bass really do swing by up to 8 dB, and a room by
/// half that: those aren't told, and neither is a wide sound whose pan moves less than that.
const SPAN_UNLIKE: f64 = 12.0;
const SPAN_MOST: f64 = 8.5;
/// It sits to one side if the middle window is at least this far out, the windows don't go further to the other side than that,
const OFF: f64 = 4.95;
/// and this many dB from the centre for two unrelated sides.
const OFF_WIDE: f64 = 1.0;

/// A side with nothing on it counts as this far down, in dB.
const NOTHING: f64 = 40.0;

/// What's found of a sound that isn't simply in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Sits(f64),
    /// It only goes one way.
    Goes {
        from: f64,
        to: f64,
    },
    /// It goes there and back. `often` is None if it never comes round twice.
    Moves {
        left: f64,
        right: f64,
        often: Option<Often>,
    },
}

/// Where it is in some part of the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Silent,
    At(f64),
    /// It moves by itself within the part.
    From(f64, f64),
}

/// Measures a stereo sound handed over in pieces. Their lengths never change the answer.
///
/// ```
/// use measure::{Side, SideMeter};
///
/// // A second of a tone that's only on the left.
/// let sound: Vec<[f32; 2]> = (0..48_000)
///     .map(|i| [0.5 * (i as f32 * 0.13).sin(), 0.0])
///     .collect();
/// let mut meter = SideMeter::new(48_000)?;
/// meter.add(&sound);
/// assert_eq!(meter.finish().side(), Some(Side::Sits(-100.0)));
/// # Ok::<(), measure::UnusableRate>(())
/// ```
#[derive(Debug)]
pub struct SideMeter {
    /// Samples in a window.
    long: usize,
    rate: f64,
    filled: usize,
    now: Energy,
    windows: Vec<Energy>,
}

/// Left², right² and left × right, added up.
type Energy = [f64; 3];

fn added<'a>(all: impl IntoIterator<Item = &'a Energy>) -> Energy {
    let add = |a: Energy, b: &Energy| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    all.into_iter().fold([0.0; 3], add)
}

impl SideMeter {
    /// `rate` is samples a second, from 8,000 to 384,000.
    pub fn new(rate: u32) -> Result<SideMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        Ok(SideMeter {
            long: (f64::from(rate) * WINDOW).round() as usize,
            rate: f64::from(rate),
            filled: 0,
            now: [0.0; 3],
            windows: Vec::new(),
        })
    }

    pub fn add(&mut self, piece: &[[f32; 2]]) {
        for sample in piece {
            let [left, right] = sample.map(|x| f64::from(usable(x)));
            self.now = added([&self.now, &[left * left, right * right, left * right]]);
            self.filled += 1;
            if self.filled == self.long {
                self.windows.push(std::mem::take(&mut self.now));
                self.filled = 0;
            }
        }
    }

    pub fn finish(mut self) -> Sides {
        // Half a window or more still says where it is.
        if self.filled * 2 >= self.long {
            self.windows.push(self.now);
        }
        let windows = self.windows;
        let (mut unlike, mut all) = (0.0, 0.0);
        for &[left, right, both] in &windows {
            if left > 0.0 && right > 0.0 {
                let alike = (both / (left * right).sqrt()).clamp(-1.0, 1.0);
                unlike += (1.0 - alike * alike).max(0.0).sqrt() * (left + right);
            }
            all += left + right;
        }
        let unlike = if all > 0.0 { unlike / all } else { 0.0 };
        let loudest = windows
            .iter()
            .fold(0f64, |most, at| most.max(at[0] + at[1]));
        let over = (1 + ((SMOOTHED - 1.0) * unlike).round() as usize).min(windows.len().max(1));
        let places = (0..windows.len()).map(|at| {
            let from = at.saturating_sub(over / 2).min(windows.len() - over);
            let [left, right, _] = added(&windows[from..from + over]);
            let is_heard = left + right > 0.0 && (left + right) / over as f64 >= loudest * QUIET;
            is_heard.then(|| place(left, right))
        });
        Sides {
            places: places.collect(),
            unlike,
            window: self.long as f64 / self.rate,
            windows,
        }
    }
}

/// Where a sound was found, window by window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sides {
    windows: Vec<Energy>,
    /// For each window, if it's loud enough to say: its pan, and how many dB the right side is over the left.
    places: Vec<Option<(f64, f64)>>,
    /// How unlike the two sides are: 0 is one sound on both, 1 is two unrelated ones.
    unlike: f64,
    /// Seconds.
    window: f64,
}

/// The pan and the dB of this much on each side. `level` turns only the far side down, by the cosine of the pan.
fn place(left: f64, right: f64) -> (f64, f64) {
    let (quieter, louder) = (left.min(right), left.max(right));
    let pan = 100.0 * (quieter / louder).sqrt().acos() / FRAC_PI_2;
    let decibels = (10.0 * (right / left).log10()).clamp(-NOTHING, NOTHING);
    (if right >= left { pan } else { -pan }, decibels)
}

/// The 5th, the middle and the 95th of these places, in order of place.
fn spread(places: &[Option<(f64, f64)>]) -> Option<[(f64, f64); 3]> {
    let mut all: Vec<(f64, f64)> = places.iter().flatten().copied().collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    let last = all.len().checked_sub(1)?;
    Some([0.05, 0.5, 0.95].map(|part| all[(last as f64 * part).round() as usize]))
}

impl Sides {
    fn is_moving(&self, [low, _, high]: [(f64, f64); 3]) -> bool {
        let least = (SPAN_UNLIKE * self.unlike).min(SPAN_MOST);
        high.0 - low.0 >= SPAN && high.1 - low.1 >= least
    }

    /// Nothing for one that's in the middle and stays there.
    pub fn side(&self) -> Option<Side> {
        let spread = spread(&self.places)?;
        let [low, middle, high] = spread;
        if !self.is_moving(spread) {
            // One that swings far to the other side doesn't sit anywhere, though it's more on one side on the whole.
            let other = if middle.0 < 0.0 { high.0 } else { -low.0 };
            let is_off = middle.0.abs() >= OFF
                && middle.1.abs() >= OFF_WIDE * self.unlike
                && other <= middle.0.abs();
            return is_off.then_some(Side::Sits(middle.0));
        }
        let half = (high.0 - low.0) / 2.0;
        // Where it's too quiet to tell, it's where it was.
        let mut here = None;
        let course = self.places.iter().filter_map(|at| {
            here = at.map(|at| at.0).or(here);
            here
        });
        let course: Vec<f64> = course.collect();
        // The furthest it goes back against a way.
        let back = |way: f64| {
            let each = course.iter().scan(f64::NEG_INFINITY, |most, &at| {
                *most = most.max(way * at);
                Some(*most - way * at)
            });
            each.fold(0.0, f64::max)
        };
        let (left, right) = (low.0, high.0);
        Some(if back(1.0) < half {
            Side::Goes {
                from: left,
                to: right,
            }
        } else if back(-1.0) < half {
            Side::Goes {
                from: right,
                to: left,
            }
        } else {
            Side::Moves {
                left,
                right,
                often: often(&[course], half, self.window),
            }
        })
    }

    /// Where it is from one second of the sound to another. It's the average by energy.
    pub fn spot(&self, from: f64, to: f64) -> Spot {
        // The windows whose middle is in there.
        let at = |second: f64| {
            let window = (second / self.window - 0.5).ceil().max(0.0) as usize;
            window.min(self.windows.len())
        };
        let part = at(from)..at(to).max(at(from));
        let places = &self.places[part.clone()];
        let heard = self.windows[part].iter().zip(places);
        let [left, right, _] = added(heard.filter_map(|(window, at)| at.map(|_| window)));
        if left + right <= 0.0 {
            return Spot::Silent;
        }
        match spread(places) {
            Some(spread) if self.is_moving(spread) => {
                let [low, _, high] = spread.map(|at| at.0);
                let mut each = places.iter().flatten().map(|at| at.0);
                let first = each.next().unwrap_or(low);
                let last = each.next_back().unwrap_or(first);
                match first <= last {
                    true => Spot::From(low, high),
                    false => Spot::From(high, low),
                }
            }
            _ => Spot::At(place(left, right).0),
        }
    }
}
