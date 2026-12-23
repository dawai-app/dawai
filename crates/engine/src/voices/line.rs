//! A straight line from one number to another, in time: a pitch that glides, or a loudness that changes.

#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    from: f32,
    pub to: f32,
    /// The sample it begins on, and how many it takes. None, and it's there at once.
    starts: i64,
    long: f64,
}

impl Line {
    pub const fn still(at: f32) -> Self {
        Line {
            from: at,
            to: at,
            starts: 0,
            long: 0.0,
        }
    }

    pub fn new(from: f32, to: f32, starts: i64, long: f64) -> Self {
        Line {
            from,
            to,
            starts,
            long,
        }
    }

    /// Where it is just before this sample.
    pub fn at(&self, sample: i64) -> f32 {
        let gone = (sample - self.starts) as f64;
        if gone >= self.long {
            return self.to;
        }
        self.from + (self.to - self.from) * (gone / self.long).max(0.0) as f32
    }
}

#[test]
fn it_is_there_exactly_when_it_says() {
    let line = Line::new(60.0, 48.0, 100, 480.0);
    let at = [0, 100, 220, 340, 580, 9_000].map(|sample| line.at(sample));
    assert_eq!(at, [60.0, 60.0, 57.0, 54.0, 48.0, 48.0]);
    assert_eq!(Line::new(60.0, 48.0, 100, 0.0).at(100), 48.0);
}
