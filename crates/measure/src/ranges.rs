//! What a number did over a while, such as how far a compressor turned the sound down.

/// Its range is counted in so many steps.
const STEPS: usize = 200;

/// What a number did, over all the moments that were added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranged {
    /// The middle value, and not the average: half of the time it was more, and half of the time less. It's right to a
    /// quarter of a hundredth of the range, and exact where the number never moved.
    pub usual: f32,
    /// Both exact, also outside the range.
    pub least: f32,
    pub most: f32,
}

/// Takes in a number moment by moment, and says what it usually was, the least and the most. However long that goes on, it
/// needs no more room.
///
/// ```
/// use measure::RangeMeter;
///
/// let mut meter = RangeMeter::new(0.0, 24.0);
/// assert_eq!(meter.finish(), None);
/// for turned_down in [0.0, 3.0, 3.0, 3.0, 7.1] {
///     meter.add([turned_down; 2]);
/// }
/// let did = meter.finish().unwrap();
/// assert_eq!((did.usual, did.least, did.most), (3.0, 0.0, 7.1));
/// ```
#[derive(Clone, Debug)]
pub struct RangeMeter {
    lowest: f32,
    wide: f32,
    /// How often it was nearest to each step, the two ends of the range among them.
    counts: [u64; STEPS + 1],
    ends: Option<[f32; 2]>,
}

impl RangeMeter {
    /// A number outside the range counts at its end. `highest` is above `lowest`.
    pub fn new(lowest: f32, highest: f32) -> RangeMeter {
        RangeMeter {
            lowest,
            wide: highest - lowest,
            counts: [0; STEPS + 1],
            ends: None,
        }
    }

    /// The least and the most in the next moment, which are the same if there was only one. Both count. Every moment is taken to be
    /// equally long. What isn't a number is left out.
    pub fn add(&mut self, [least, most]: [f32; 2]) {
        if !least.is_finite() || !most.is_finite() {
            return;
        }
        for x in [least, most] {
            // One below the range is at 0: that's how Rust makes a whole number of it.
            let at = ((x - self.lowest) / self.wide * STEPS as f32).round() as usize;
            self.counts[at.min(STEPS)] += 1;
        }
        let [low, high] = self.ends.unwrap_or([least, most]);
        self.ends = Some([low.min(least), high.max(most)]);
    }

    /// Nothing if nothing was added.
    pub fn finish(&self) -> Option<Ranged> {
        let [least, most] = self.ends?;
        let half = self.counts.iter().sum::<u64>().div_ceil(2);
        let mut so_far = 0;
        let middle = self.counts.iter().position(|count| {
            so_far += count;
            so_far >= half
        });
        let part = self.wide * middle.unwrap_or_default() as f32 / STEPS as f32;
        let usual = self.lowest + part;
        Some(Ranged {
            usual: usual.clamp(least, most),
            least,
            most,
        })
    }
}
