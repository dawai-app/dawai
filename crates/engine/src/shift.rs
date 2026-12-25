//! Another timing for a cable. When something late comes or goes, what has to be in time with it waits longer or shorter. So
//! what's heard goes there slowly, at a speed that nobody hears as another pitch. If it's too far for that, it fades over.
use crate::out::Out;
use kit::{BLOCK, SampleRate, Sound};

/// How far it goes, in milliseconds a second. That's 2 cents.
const SPEED: f64 = 1.2;

/// What takes longer than this many milliseconds to slide would be out of time for too long.
const LONGEST_SLIDE_MS: f64 = 4_000.0;

/// How long the fade takes for what's further.
const FADE_MS: f32 = 20.0;

/// To read between two samples, one more is needed on each side.
const AROUND: usize = 2;

#[derive(Clone, Debug)]
pub(crate) struct Shift {
    /// No two shifts or fades of a player have the same.
    pub serial: u64,
    /// The other thread knows that it's over.
    pub told: bool,
    goal: usize,
    /// How many samples ago it's heard from, at the end of the last block and of this one.
    from: f64,
    to: f64,
    fading: Option<Fading>,
    /// How far it slides in one block, and the furthest it slides at all.
    each: f64,
    furthest: f64,
    /// How many blocks a fade takes.
    blocks: usize,
    /// How many samples back there's sound to be had, and how many it can need. What waited for nothing has kept nothing.
    kept: usize,
    needs: usize,
}

/// It fades from where it stands to another place.
#[derive(Clone, Copy, Debug)]
struct Fading {
    to: usize,
    /// How many blocks of it there have been, this one too.
    gone: usize,
}

impl Shift {
    /// `from` is how long it waited until now.
    pub fn new(serial: u64, from: usize, goal: usize, rate: SampleRate) -> Self {
        let slid = SPEED / 1_000.0;
        Shift {
            serial,
            told: false,
            goal,
            from: from as f64,
            to: from as f64,
            fading: None,
            each: slid * BLOCK as f64,
            furthest: slid * LONGEST_SLIDE_MS / 1_000.0 * f64::from(rate.0),
            blocks: (rate.samples(FADE_MS) / BLOCK).max(1),
            kept: from,
            needs: from.max(goal) + AROUND,
        }
    }

    /// Another plan takes over in the middle of it. It goes on from where it is, to where that plan wants it.
    pub fn go_on_from(&mut self, was: &Shift) {
        (self.from, self.to, self.fading) = (was.from, was.to, was.fading);
        self.kept = was.kept;
    }

    /// Once before every block.
    pub fn next(&mut self) {
        self.from = self.to;
        self.kept = (self.kept + BLOCK).min(self.needs.max(self.kept));
        if let Some(fading) = &mut self.fading {
            if fading.gone < self.blocks {
                fading.gone += 1;
                return;
            }
            (self.from, self.to) = (fading.to as f64, fading.to as f64);
            self.fading = None;
        }
        let left = self.goal as f64 - self.to;
        if left.abs() > self.furthest {
            // Until then it stays where it is, or it would fade to silence.
            if self.kept < self.goal + AROUND {
                return;
            }
            self.fading = Some(Fading {
                to: self.goal,
                gone: 1,
            });
        } else if left.abs() <= self.each {
            self.to = self.goal as f64;
        } else {
            self.to += self.each.copysign(left);
        }
    }

    /// It has got to where it was going, and stays there.
    pub fn is_there(&self) -> bool {
        let goal = self.goal as f64;
        self.fading.is_none() && self.from == goal && self.to == goal
    }

    /// Adds what comes from there in this block.
    pub fn add(&self, out: &Out, sound: &mut Sound<1>, extra: usize) {
        if self.is_there() {
            out.add_to(sound, self.goal + extra);

            return;
        }
        let each = (self.to - self.from) / BLOCK as f64;
        let extra = extra as f64;
        let Some(fading) = self.fading else {
            out.add_between(sound, |i| (extra + self.from + each * (i + 1) as f64, 1.0));
            return;
        };
        let all = (self.blocks * BLOCK) as f32;
        let gone = |i: usize| ((fading.gone - 1) * BLOCK + i + 1) as f32 / all;
        out.add_between(sound, |i| (extra + self.from, 1.0 - gone(i)));
        out.add_between(sound, |i| (extra + fading.to as f64, gone(i)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: SampleRate = SampleRate(48_000.0);

    fn blocks(shift: &mut Shift) -> usize {
        let mut count = 0;
        while !shift.is_there() {
            shift.next();
            count += 1;
            assert!(count < 10_000, "it never gets there");
        }
        count
    }

    #[test]
    fn it_slides_at_one_speed_and_fades_over_what_is_too_far() {
        // 3 ms take 2.5 seconds, and one block more in which it's seen to be there.
        for (from, goal) in [(0, 144), (144, 0)] {
            let took = blocks(&mut Shift::new(1, from, goal, RATE));
            assert!((3_750..=3_752).contains(&took), "{took}");
        }
        // 4.8 ms are 230.4 samples.
        assert!(blocks(&mut Shift::new(1, 0, 230, RATE)) > 5_900);
        assert!(blocks(&mut Shift::new(1, 0, 231, RATE)) <= 32 + 8);
    }

    #[test]
    fn it_goes_on_from_where_it_is() {
        let mut first = Shift::new(1, 0, 200, RATE);
        (0..1_000).for_each(|_| first.next());
        let mut second = Shift::new(1, 200, 0, RATE);
        second.go_on_from(&first);
        // As long back as it had gone.
        assert!((1_000..=1_002).contains(&blocks(&mut second)));
        // A fade isn't broken off.
        let mut first = Shift::new(1, 0, 500, RATE);
        (0..30).for_each(|_| first.next());
        let mut second = Shift::new(1, 500, 0, RATE);
        second.go_on_from(&first);
        assert!((45..=48).contains(&blocks(&mut second)));
    }

    #[test]
    fn a_fade_waits_until_there_is_sound_to_fade_to() {
        let mut first = Shift::new(1, 0, 500, RATE);
        // 502 samples are 16 blocks.
        for _ in 0..15 {
            first.next();
            assert!(first.fading.is_none() && first.to == 0.0);
        }
        first.next();
        assert!(first.fading.is_some());
        // Another plan comes meanwhile, and wants it further back. It has five blocks already, and needs 19.
        let mut first = Shift::new(1, 0, 500, RATE);
        (0..5).for_each(|_| first.next());
        let mut second = Shift::new(1, 500, 600, RATE);
        second.go_on_from(&first);
        for _ in 0..13 {
            second.next();
            assert!(second.fading.is_none() && second.to == 0.0);
        }
        second.next();
        assert!(second.fading.is_some());
    }
}
