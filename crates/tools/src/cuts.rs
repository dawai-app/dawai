//! Where a sample is cut into slices, as an agent reads and writes it: a plain number from the sample's start, in beats if
//! the song knows how many it has, and otherwise in seconds. Everything that shows or reads one goes through here, so a
//! number that's shown can always be sent back.
use song::{Id, Records};

/// How long a sample is, both ways.
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    frames: i64,
    /// In beats or in seconds.
    pub long: f64,
    in_beats: bool,
}

impl Measure {
    pub fn of(records: &Records, sample: Id) -> Measure {
        let field = |field| records.value(sample, field);
        let whole = |name| field(name).and_then(|value| value.whole()).unwrap_or(1);
        let (frames, rate) = (whole("frames").max(1), whole("rate").max(1));
        let beats = field("beats").and_then(|beats| beats.number());
        Measure {
            frames,
            long: beats.unwrap_or(frames as f64 / rate as f64),
            in_beats: beats.is_some(),
        }
    }

    /// The number that's shown for a frame.
    pub fn shown(&self, frame: i64) -> f64 {
        rounded(frame as f64 * self.long / self.frames as f64)
    }

    /// The nearest frame to a number from 0 to just under how long it is.
    pub fn frame(&self, place: f64) -> i64 {
        let frame = (place * self.frames as f64 / self.long).round();
        (frame as i64).clamp(0, self.frames - 1)
    }

    /// Where each of this many equal parts begins. A very short sample has fewer.
    pub fn equal(&self, parts: i64) -> Vec<i64> {
        let (frames, parts) = (i128::from(self.frames), i128::from(parts));
        let place = |n: i128| i64::try_from((frames * n * 2 + parts) / (parts * 2));
        let mut all: Vec<i64> = (0..parts).filter_map(|n| place(n).ok()).collect();
        all.dedup();
        all.retain(|at| *at < self.frames);
        all
    }

    /// `beats` or `seconds`.
    pub fn unit(&self) -> &'static str {
        if self.in_beats { "beats" } else { "seconds" }
    }

    /// `0.75 beats`, or `1 beat`.
    pub fn written(&self, place: f64) -> String {
        let unit = self.unit();
        let unit = if place == 1.0 {
            unit.trim_end_matches('s')
        } else {
            unit
        };
        format!("{place} {unit}")
    }
}

/// With three decimals at most.
pub fn rounded(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_shown_is_nearest_to_its_own_frame() {
        for (frames, long, in_beats) in [
            (66_150, 1.5, false),
            (96_001, 7.0, true),
            (1, 0.001, true),
            (3, 1e6, true),
        ] {
            let measure = Measure {
                frames,
                long,
                in_beats,
            };
            for frame in (0..frames).step_by(1 + frames as usize / 500) {
                // Three decimals are half a thousandth off at most.
                let off = (measure.frame(measure.shown(frame)) - frame).abs();
                let most = 0.0005 * frames as f64 / long + 1.0;
                assert!(off as f64 <= most, "{frame} of {frames} is {off} off");
            }
        }
    }

    #[test]
    fn equal_parts_begin_at_the_nearest_frame() {
        let of = |frames| Measure {
            frames,
            long: 4.0,
            in_beats: true,
        };
        assert_eq!(of(1000).equal(8), [0, 125, 250, 375, 500, 625, 750, 875]);
        assert_eq!(of(100).equal(3), [0, 33, 67]);
        assert_eq!(of(3).equal(8), [0, 1, 2]);
        assert_eq!(of(1).equal(64), [0]);
        assert_eq!(of(1 << 52).equal(2), [0, 1 << 51]);
    }

    #[test]
    fn one_is_written_as_one() {
        let beats = |in_beats| Measure {
            frames: 100,
            long: 4.0,
            in_beats,
        };
        assert_eq!(beats(true).written(1.0), "1 beat");
        assert_eq!(beats(true).written(0.75), "0.75 beats");
        assert_eq!(beats(false).written(1.0), "1 second");
        assert_eq!(beats(false).written(0.0), "0 seconds");
    }
}
