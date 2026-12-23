//! How loud each voice is: the Notes box's own envelope.
use kit::{BLOCK, SampleRate, Which, Wide};

/// How far below its end a fall aims, as a share of its height. So it falls quickly and then ever more gently, as a
/// struck string does, but gets there when it says. The `envelope` node falls in the same way.
const BEYOND: f32 = 0.05;
/// How many times `glide`'s time that takes: ln((1 + BEYOND) / BEYOND).
const FALLS_IN: f32 = 3.044_522_5;

/// How long a note that begins partway takes to come in, so that it doesn't click.
const COMES_IN_MS: f32 = 5.0;

/// The box's settings for it in one block.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    /// In ms.
    pub attack: f32,
    pub decay: f32,
    /// From 0 to 1, at the start of the block and at its end.
    pub sustain: (f32, f32),
    pub release: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Loudness<const V: usize> {
    rise: Wide<V>,
    rising: Which<V>,
    /// How much is left of the fall it's in, from 1 to 0.
    left: Wide<V>,
    let_go: Which<V>,
    /// How loud it was when it was let go.
    from: Wide<V>,
    now: Wide<V>,
    /// How far a note that began partway has come in, from 0 to 1. For any other it's 1 from the start.
    come: Wide<V>,
}

impl<const V: usize> Loudness<V> {
    pub fn new() -> Self {
        Loudness {
            rise: Wide::ZERO,
            rising: Which::NONE,
            left: Wide::ZERO,
            let_go: Which::ALL,
            from: Wide::ZERO,
            now: Wide::ZERO,
            come: Wide::ONE,
        }
    }

    /// These voices are silent until they begin, whatever they played before.
    pub fn forget(&mut self, which: Which<V>) {
        self.now.clear(which);
        self.left.clear(which);
    }

    /// One block. A voice that begins rises from silence, or is where it would be after so many seconds of its note.
    pub fn block(
        &mut self,
        (begins, since): (Which<V>, [f64; V]),
        held: Which<V>,
        shape: Shape,
        rate: SampleRate,
    ) -> [Wide<V>; BLOCK] {
        self.rise.clear(begins);
        self.now.clear(begins);
        self.rising = self.rising.or(begins).and(held);
        self.let_go = Which(std::array::from_fn(|v| self.let_go.0[v] && !begins.0[v]));
        let goes = Which(std::array::from_fn(|v| !held.0[v] && !self.let_go.0[v]));
        self.from = goes.pick(self.now, self.from);
        self.left = begins.or(goes).pick(1.0, self.left);
        self.let_go = self.let_go.or(goes);
        self.come = begins.pick(1.0, self.come);
        for v in (0..V).filter(|v| begins.0[*v] && since[*v] > 0.0) {
            self.begin_partway(v, (since[v] * 1000.0) as f32, &shape);
        }

        let rise = 1000.0 / (shape.attack * rate.0);
        let falls = self.let_go.pick(shape.release, shape.decay);
        let fall = rate.glide(falls / FALLS_IN);
        let comes = 1000.0 / (COMES_IN_MS * rate.0);
        let (from, to) = shape.sustain;
        std::array::from_fn(|i| {
            let sustain = from + (to - from) * ((i + 1) as f32 / BLOCK as f32);
            let rising = self.rising;
            self.rise = rising.pick((self.rise + rise).min(1.0), self.rise);
            self.rising = rising.and(self.rise.below(1.0));
            let left = (self.left - (self.left + BEYOND) * fall).max(0.0);
            self.left = rising.pick(1.0, left);
            let rests = self.left * (1.0 - sustain) + sustain;
            let held = rising.pick(self.rise, rests);
            self.now = self.let_go.pick(self.from * self.left, held);
            self.come = (self.come + comes).min(1.0);
            self.now * self.come
        })
    }

    /// Puts a voice where it would be this many ms after its note began.
    fn begin_partway(&mut self, v: usize, ms: f32, shape: &Shape) {
        self.come.0[v] = 0.0;
        if ms < shape.attack {
            self.rise.0[v] = ms / shape.attack;
            return;
        }
        self.rising.0[v] = false;
        let left = (-(ms - shape.attack) * FALLS_IN / shape.decay).exp();
        self.left.0[v] = ((1.0 + BEYOND) * left - BEYOND).max(0.0);
    }

    /// Where each voice is at the end of the last block.
    pub fn now(&self) -> Wide<V> {
        self.now
    }

    /// The voices that have faded to nothing since they were let go.
    pub fn over(&self) -> Which<V> {
        Which(std::array::from_fn(|v| {
            self.let_go.0[v] && self.left.0[v] == 0.0
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape {
        attack: 10.0,
        decay: 100.0,
        sustain: (0.5, 0.5),
        release: 50.0,
    };

    /// One voice from its start, let go after so many samples.
    fn play(shape: Shape, held: usize, long: usize, rate: f32) -> (Vec<f32>, Option<usize>) {
        let (mut loud, mut all, mut over) = (Loudness::<1>::new(), vec![], None);
        for i in (0..long).step_by(BLOCK) {
            let (begins, held) = (Which([i == 0]), Which([i < held]));
            let block = loud.block((begins, [0.0]), held, shape, SampleRate(rate));
            all.extend(block.map(|x| x.0[0]));
            if loud.over().0[0] {
                over.get_or_insert(i + BLOCK);
            }
        }
        (all, over)
    }

    #[test]
    fn it_rises_falls_rests_and_fades_when_it_says() {
        for (rate, ms) in [(48_000.0, 48), (96_000.0, 96)] {
            let (heard, over) = play(SHAPE, 200 * ms, 300 * ms, rate);
            let at = |time: usize| heard[time * ms - 1];
            assert!((at(5) - 0.5).abs() < 0.01 && (at(10) - 1.0).abs() < 0.01);
            assert!(at(105) > 0.5 && (0.55..0.7).contains(&at(60)), "{}", at(60));
            assert!(
                heard[112 * ms..200 * ms]
                    .iter()
                    .all(|x| (x - 0.5).abs() < 1e-5)
            );
            assert!(at(245) > 0.0 && (0.05..0.2).contains(&at(225)));
            assert_eq!(at(252), 0.0);
            let over = over.unwrap();
            assert!((250 * ms..252 * ms).contains(&over), "{over}");
            let most = heard
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            assert!(most < 1.01 / (10 * ms) as f32, "it jumped by {most}");
        }
    }

    #[test]
    fn let_go_while_it_rises_or_falls_it_fades_from_there() {
        for held in [2, 30] {
            let (heard, _) = play(SHAPE, held * 48, 6_000, 48_000.0);
            let from = heard[(held * 48).next_multiple_of(BLOCK) - 1];
            assert!(from < 0.95);
            let after = &heard[(held * 48).next_multiple_of(BLOCK)..];
            assert!(after[0] < from && after[0] > from * 0.99);
            assert!(after.windows(2).all(|w| w[1] <= w[0]));
            assert_eq!(after[50 * 48 + 2], 0.0);
        }
    }

    #[test]
    fn a_voice_that_begins_again_owes_nothing_to_what_it_did() {
        let mut loud = Loudness::<2>::new();
        let both = [Which([true, false]), Which([false, true])];
        let play = |loud: &mut Loudness<2>, begins, held| {
            loud.forget(begins);
            loud.block((begins, [0.0; 2]), held, SHAPE, SampleRate(48_000.0))
        };
        let first = play(&mut loud, both[0], both[0]);
        let silent = play(&mut loud, both[1], Which::ALL);
        assert_eq!(first.map(|x| x.0[0]), silent.map(|x| x.0[1]));
        let again = play(&mut loud, both[0], both[0]);
        assert_eq!(first.map(|x| x.0[0]), again.map(|x| x.0[0]));
        // One that begins some blocks after it's chosen is silent until then, though it was held when it was cut off.
        loud.forget(both[0]);
        for _ in 0..3 {
            let silent = loud.block(
                (Which::NONE, [0.0; 2]),
                both[1],
                SHAPE,
                SampleRate(48_000.0),
            );
            assert!(silent.iter().all(|x| x.0[0] == 0.0));
        }
        let late = loud.block((both[0], [0.0; 2]), both[0], SHAPE, SampleRate(48_000.0));
        assert_eq!(first.map(|x| x.0[0]), late.map(|x| x.0[0]));
    }

    #[test]
    fn partway_it_is_where_it_would_be_and_comes_in_over_5_ms() {
        let (whole, _) = play(SHAPE, 9_600, 14_400, 48_000.0);
        // While it rises, at its top, while it falls and once it rests.
        for from in [96, 320, 480, 512, 2_400, 6_400] {
            let mut loud = Loudness::<1>::new();
            let mut rest = vec![];
            for i in (from..14_400 - BLOCK).step_by(BLOCK) {
                let begins = (Which([i == from]), [from as f64 / 48_000.0]);
                let held = Which([i < 9_600]);
                let block = loud.block(begins, held, SHAPE, SampleRate(48_000.0));
                rest.extend(block.map(|x| x.0[0]));
            }
            for (i, x) in rest.iter().enumerate() {
                let come = ((i + 1) as f32 / 240.0).min(1.0);
                let wants = whole[from + i] * come;
                assert!(
                    (x - wants).abs() < 1e-3,
                    "from {from}, at {i}: {x}, not {wants}"
                );
            }
        }
    }

    #[test]
    fn an_ordinary_note_after_one_that_was_coming_in_is_as_quick_as_ever() {
        let begin = |loud: &mut Loudness<1>, since| {
            let begins = (Which::ALL, [since]);
            loud.block(begins, Which::ALL, SHAPE, SampleRate(48_000.0))
        };
        let mut loud = Loudness::<1>::new();
        let first = begin(&mut loud, 0.0);
        begin(&mut loud, 0.5);
        assert_eq!(begin(&mut loud, 0.0).map(|x| x.0), first.map(|x| x.0));
    }
}
