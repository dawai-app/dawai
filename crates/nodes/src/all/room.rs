use kit::*;

node! {
    id: "room", name: "Room",
    about: "Puts the sound in a space, from a small room to a huge hall.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {
        size:  Percent(0.0..100.0) = 50.0,   "How big the room is. Small is tight, large is a hall.";
        decay: Ms(100.0..20000.0)  = 1800.0, "How long it takes to fade by 60 dB.";
        tone:  Hz(500.0..20000.0)  = 6000.0, "Sounds above this fade sooner, so it gets duller as it goes.";
        wait:  Ms(0.1..500.0)      = 10.0,   "How long before the room answers. 0.1 ms means at once.";
        mix:   Percent(0.0..100.0) = 30.0,   "How much of the room is heard, against the sound as it came.";
    }
}

/// The sound goes round in eight lines at once, and at the end of each it's mixed into all of them. This is how long
/// they are in the largest room, in ms. No two share a beat, so no pitch fits several of them.
const LINES_MS: [f32; 8] = [61.3, 68.9, 76.1, 84.7, 93.7, 103.9, 113.3, 127.1];
/// How many times shorter they are in the smallest room, as a power of 2: five times.
const SMALLEST: f32 = 2.321_928;
/// When `size` turns, the longest line changes by this many samples in each sample. That bends what's ringing by a third
/// of a semitone, and takes about 5 s from one end to the other.
const TURNS: f32 = 0.02;

/// Each line sways a little by itself, so a pitch that fits it now doesn't in a moment: how far in ms, and how often in
/// a second. Each one after the first is faster by `FASTER`, and begins `APART` of a turn further on.
const SWAY_MS: f32 = 0.333;
const SWAYS_HZ: f32 = 0.7;
const FASTER: f32 = 0.13;
const APART: f32 = 0.06;

/// Before the lines, the sound is spread out over a few ms, or a drum would come back as separate knocks.
const SPREAD_MS: [f32; 4] = [3.3, 5.3, 8.3, 12.7];
const SPREAD: f32 = 0.6;

/// How long it takes from one `wait` to the next.
const FADE_MS: f32 = 30.0;

/// Highs fade by this many times as many dB as the rest.
const DULLER: f32 = 4.0;
/// Makes a steady noise about as loud in the room as it came.
const LOUDNESS: f32 = 1.4;

/// All that's worked out once in a block. It slides from one block's to the next's.
#[derive(Clone, Copy)]
struct Now<const V: usize> {
    /// How long each line is, in samples.
    far: [Wide<V>; 8],
    /// What's left after going through each, and what's left of its highs.
    left: [Wide<V>; 8],
    highs: [Wide<V>; 8],
    /// How quickly what's kept of the lows follows, which is where highs begin.
    split: Wide<V>,
    /// How much goes into the lines, and how much of each is heard.
    comes: Wide<V>,
    dry: Wide<V>,
    room: Wide<V>,
}

impl<const V: usize> Now<V> {
    /// Exactly this one at 0, and exactly the other at 1.
    fn towards(&self, other: &Self, part: Wide<V>) -> Self {
        let slide = |a: Wide<V>, b: Wide<V>| a * (1.0 - part) + b * part;
        let mut now = *self;
        for j in 0..8 {
            now.far[j] = slide(self.far[j], other.far[j]);
            now.left[j] = slide(self.left[j], other.left[j]);
            now.highs[j] = slide(self.highs[j], other.highs[j]);
        }
        now.split = slide(self.split, other.split);
        now.comes = slide(self.comes, other.comes);
        now.dry = slide(self.dry, other.dry);
        now.room = slide(self.room, other.room);
        now
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    /// These voices begin with this block, so nothing slides from where it was.
    begins: Which<V>,
    was: Now<V>,
    /// How long the lines are against the largest room's, and how far each is through its sway.
    scale: Wide<V>,
    sways: [Wide<V>; 8],
    /// `wait` fades from one distance to another. This is how far it has got, from 0 to 1.
    waits: Line<V>,
    from: Wide<V>,
    to: Wide<V>,
    part: Wide<V>,
    spreads: [(usize, Line<V>); 4],
    lines: [Line<V>; 8],
    /// What's kept of the lows at the end of each line.
    lows: [Stereo<V>; 8],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            begins: Which::ALL,
            was: Now {
                far: [Wide::ZERO; 8],
                left: [Wide::ZERO; 8],
                highs: [Wide::ZERO; 8],
                split: Wide::ZERO,
                comes: Wide::ZERO,
                dry: Wide::ZERO,
                room: Wide::ZERO,
            },
            scale: Wide::ZERO,
            sways: [Wide::ZERO; 8],
            waits: Line::new(rate.samples(500.0)),
            from: Wide::ZERO,
            to: Wide::ZERO,
            part: Wide::ONE,
            spreads: SPREAD_MS.map(|ms| (rate.samples(ms), Line::new(rate.samples(ms)))),
            lines: LINES_MS.map(|ms| Line::new(rate.samples(ms + 1.0))),
            lows: [Stereo::SILENCE; 8],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let now = self.work_out(set);
        self.next_wait(set.wait.end());
        let was = self.was.towards(&now, self.begins.pick(1.0, 0.0));
        self.begins = Which::NONE;
        self.was = now;
        let fades = 1.0 / self.rate.samples(FADE_MS) as f32;

        for i in 0..BLOCK {
            let now = was.towards(&now, Wide::all((i + 1) as f32 / BLOCK as f32));
            let came = io.sound[i];
            self.waits.push(came);
            let mut x = self.waits.between(self.from);
            if self.part.below(1.0).any() {
                x = x * (1.0 - self.part) + self.waits.between(self.to) * self.part;
                self.part = (self.part + fades).min(1.0);
            }

            // Each of these lets every pitch through as loud as it came, and only spreads it in time. Every other one is
            // turned over on the right, so a sound that's the same on both sides isn't any more.
            for (j, (late, line)) in self.spreads.iter_mut().enumerate() {
                let sign = |side: usize| if side * j % 2 == 1 { -SPREAD } else { SPREAD };
                // Before the push, the newest is already one sample old.
                let old = line.ago(*late - 1);
                let goes = x + old.each(|side, y| y * sign(side));
                line.push(goes);
                x = old + goes.each(|side, y| y * -sign(side));
            }

            let mut ends = [Stereo::SILENCE; 8];
            let mut heard = Stereo::SILENCE;
            for j in 0..8 {
                let end = self.lines[j].between(now.far[j] - 1.0);
                self.lows[j] = self.lows[j] + less(end, self.lows[j]) * now.split;
                ends[j] = end * now.highs[j] + self.lows[j] * (now.left[j] - now.highs[j]);
                heard = heard + signs(ends[j], j & 1, j & 2);
            }
            io.sound[i] = came * now.dry + heard * (now.room * 0.5);

            mix(&mut ends);
            x = x * now.comes;
            for (j, line) in self.lines.iter_mut().enumerate() {
                // A quarter turn between the sides. With the mix before it, it's as loud as it was: 1 over the square
                // root of 16.
                let Stereo { left, right } = ends[j];
                let turned = Stereo {
                    left: left + right,
                    right: right - left,
                };
                line.push(turned * 0.25 + signs(x, j & 1, j & 4));
            }
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.begins = self.begins.or(which);
        self.waits.clear(which);
        for (_, line) in &mut self.spreads {
            line.clear(which);
        }
        for j in 0..8 {
            self.lines[j].clear(which);
            self.lows[j].left.clear(which);
            self.lows[j].right.clear(which);
            self.sways[j].clear(which);
        }
    }
}

impl<const V: usize> State<V> {
    fn work_out(&mut self, set: &Settings<V>) -> Now<V> {
        let ms = self.rate.0 / 1000.0;
        let want = ((set.size.end() / 100.0 - 1.0) * SMALLEST).pow2();
        let most = BLOCK as f32 * TURNS / (LINES_MS[7] * ms);
        let turned = self.scale + (want - self.scale).max(-most).min(most);
        self.scale = self.begins.pick(want, turned);

        let mut now = self.was;
        let mut kept = Wide::ZERO;
        for j in 0..8 {
            let speed = SWAYS_HZ * (1.0 + FASTER * j as f32);
            self.sways[j] = (self.sways[j] + speed * BLOCK as f32 / self.rate.0).fract();
            let sway = ((self.sways[j] + APART * j as f32) * TAU).sin() * SWAY_MS;
            let long = self.scale * LINES_MS[j];
            now.far[j] = (long + sway) * ms;
            // Each by its own length, so that all of them fade together.
            let fades = long / set.decay.end() * -60.0;
            now.left[j] = fades.from_db();
            now.highs[j] = (fades * DULLER).from_db();
            kept += now.left[j] * now.left[j] / 8.0;
        }
        now.split = self.rate.glide(1000.0 / (set.tone.end() * TAU));
        // The longer it rings, the more is in it at once.
        now.comes = (1.0 - kept).map(f32::sqrt) * LOUDNESS;
        // A quarter of a turn, so it's as loud all the way. At 0 it's exactly the sound as it came.
        let turn = set.mix.end() / 100.0 * (PI / 2.0);
        now.dry = (PI / 2.0 - turn).sin();
        now.room = turn.sin();
        now
    }

    /// Where `wait` goes next. A fade that has begun is finished first.
    fn next_wait(&mut self, wait: Wide<V>) {
        let want = wait.map(|ms| self.rate.samples(ms) as f32);
        let fading = self.part.below(1.0);
        self.from = fading.pick(self.from, self.to);
        self.to = fading.pick(self.to, want);
        let moves = self.to.above(self.from).or(self.to.below(self.from));
        self.part = fading.pick(self.part, moves.pick(0.0, 1.0));
        self.from = self.begins.pick(want, self.from);
        self.to = self.begins.pick(want, self.to);
        self.part = self.begins.pick(1.0, self.part);
    }
}

fn less<const V: usize>(a: Stereo<V>, b: Stereo<V>) -> Stereo<V> {
    a + b * -1.0
}

/// Turned over on the left if the first isn't 0, and on the right if the second isn't.
fn signs<const V: usize>(x: Stereo<V>, left: usize, right: usize) -> Stereo<V> {
    x.each(|side, x| if [left, right][side] == 0 { x } else { -x })
}

/// Every line into every other, as much of each. It comes out louder by the square root of 8.
fn mix<const V: usize>(x: &mut [Stereo<V>; 8]) {
    for apart in [1, 2, 4] {
        for j in 0..8 {
            if j & apart == 0 {
                let (a, b) = (x[j], x[j + apart]);
                x[j] = a + b;
                x[j + apart] = less(a, b);
            }
        }
    }
}

/// Only the room, answering as soon as it can, and with its highs lasting as long as the rest.
#[cfg(test)]
fn bare() -> Try {
    let room = Try::node("room").alone().set("mix", 100.0);
    room.set("wait", 0.1).set("tone", 20_000.0)
}

/// Seven tones at once, well below `tone`, for this many seconds. One alone could fall between the pitches a room is
/// loudest at.
#[cfg(test)]
fn tones(lasts: f64) -> impl Fn(f64) -> f32 {
    const HZ: [f64; 7] = [311.0, 353.0, 401.0, 449.0, 499.0, 557.0, 613.0];
    move |t| {
        if t >= lasts {
            return 0.0;
        }
        let sum: f64 = HZ.iter().map(|hz| (t * hz * TAU as f64).sin()).sum();
        sum as f32 / 7.0
    }
}

/// A single click, one sample long.
#[cfg(test)]
fn click(t: f64) -> f32 {
    if t == 0.0 { 1.0 } else { 0.0 }
}

/// Something new in every sample, and always the same.
#[cfg(test)]
fn hiss(t: f64) -> f32 {
    let mut x = (t * 48_000.0).round() as u32;
    for _ in 0..2 {
        x = (x ^ (x >> 16)).wrapping_mul(0x45d9_f3b5).wrapping_add(1);
    }
    (x ^ (x >> 16)) as f32 / u32::MAX as f32 - 0.5
}

/// How loud a stretch is, given in seconds.
#[cfg(test)]
fn loud(side: &[f32], rate: f64, from: f64, lasts: f64) -> f64 {
    let place = |t: f64| (t * rate).round() as usize;
    let part = &side[place(from)..place(from + lasts)];
    let sum: f64 = part.iter().map(|x| (*x as f64).powi(2)).sum();
    (sum / part.len() as f64).sqrt()
}

#[cfg(test)]
fn both(heard: &Heard, rate: f64, from: f64, lasts: f64) -> f64 {
    let [left, right] = [&heard.sound, &heard.right].map(|x| loud(x, rate, from, lasts));
    left.hypot(right)
}

/// How far down it goes, in dB.
#[cfg(test)]
fn down(from: f64, to: f64) -> f64 {
    20.0 * (from / to).log10()
}

#[test]
fn it_fades_by_60_db_in_as_long_as_decay_says() {
    let ways = [
        (0.0, 0.3, 48_000.0),
        (100.0, 0.3, 48_000.0),
        (0.0, 2.0, 48_000.0),
        (100.0, 2.0, 48_000.0),
        (50.0, 2.0, 96_000.0),
        (0.0, 20.0, 48_000.0),
        (100.0, 20.0, 48_000.0),
    ];
    for (size, decay, rate) in ways {
        // The first 30 dB, or the first 20 of a long one. Each level is taken over a tenth of the decay, or a longer
        // stretch than the longest line's half in a short one.
        let far = if decay > 5.0 {
            decay / 3.0
        } else {
            decay / 2.0
        };
        let (from, lasts) = (0.2, (decay * 0.1).max(0.06));
        let room = bare().set("size", size).set("decay", decay as f32 * 1000.0);
        let heard = room
            .rate(rate)
            .wave(tones(0.1))
            .play((from + far + lasts + 0.01) * 2.0);
        let fell = down(
            both(&heard, rate, from, lasts),
            both(&heard, rate, from + far, lasts),
        );
        let took = far * 60.0 / fell;
        assert!(
            (took / decay - 1.0).abs() < 0.1,
            "size {size}, decay {decay} s, at {rate}: it took {took} s"
        );
    }
}

/// How far the loudest pitch from 200 to 1,200 Hz is above the average, in dB, from 1 to 2 seconds after a click. The fade is
/// taken back first, so the end counts as much as the beginning. For plain hiss it's 8 to 9.
#[cfg(test)]
fn rings(side: &[f32], decay: f64) -> f64 {
    let n = 48_000;
    let part: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let near = 0.5 - 0.5 * (t * TAU as f64).cos();
            side[n + i] as f64 * near * 10f64.powf(3.0 * t / decay)
        })
        .collect();
    let power = |hz: usize| {
        let twice = 2.0 * (hz as f64 * TAU as f64 / n as f64).cos();
        let (mut one, mut two) = (0.0, 0.0);
        for x in &part {
            (one, two) = (x + twice * one - two, one);
        }
        one * one + two * two - twice * one * two
    };
    let powers: Vec<f64> = (200..1200).map(power).collect();
    let most = powers.iter().fold(0.0, |most: f64, x| most.max(*x));
    10.0 * (most / (powers.iter().sum::<f64>() / powers.len() as f64)).log10()
}

#[test]
fn no_pitch_rings_on_above_the_rest() {
    for (size, decay) in [(0.0, 1.5), (50.0, 1.8), (100.0, 6.0)] {
        let room = bare().set("size", size).set("decay", decay as f32 * 1000.0);
        let heard = room.wave(click).play(4.1);
        for side in [&heard.sound, &heard.right] {
            let by = rings(side, decay);
            assert!(by < 17.0, "size {size}: one pitch is {by} dB above");
        }
    }
}

#[test]
fn highs_fade_sooner() {
    let fell = |hz: f64| {
        let tone = move |t: f64| {
            if t < 0.1 {
                (t * hz * TAU as f64).sin() as f32
            } else {
                0.0
            }
        };
        let room = Try::node("room").alone().set("mix", 100.0);
        let heard = room.set("tone", 2000.0).wave(tone).play(2.0);
        down(
            both(&heard, 48_000.0, 0.2, 0.2),
            both(&heard, 48_000.0, 0.6, 0.2),
        )
    };
    // 0.4 s of 1.8 is 13 dB.
    let [low, high] = [fell(200.0), fell(8000.0)];
    assert!((low - 13.3).abs() < 3.0, "200 Hz fell by {low} dB");
    assert!(high > 2.5 * low, "8 kHz fell by {high} dB, 200 Hz by {low}");
}

#[test]
fn turning_size_and_wait_never_clicks_or_cuts() {
    // A click is a step far steeper than any that the tones make by themselves, for how loud they are just then.
    let steepest = |heard: &Heard| {
        let steps = heard.sound[24_000..].windows(2);
        steps.fold(0f32, |most, w| most.max((w[1] - w[0]).abs()))
    };
    let quietest = |heard: &Heard| {
        let parts = (5..38).map(|n| both(heard, 48_000.0, n as f64 * 0.1, 0.2));
        parts.fold(f64::MAX, f64::min)
    };
    let room = bare().set("wait", 50.0).wave(tones(9.0));
    let still = room.play(8.0);
    let goes = |hz: f64| move |t: f64| (t * hz * TAU as f64).sin() as f32;
    let size = room.moves("size", 50.0, goes(0.7));
    let wait = room.moves("wait", 8.0, goes(0.9));
    let steps = room.then(3.0, "size", 0.0).then(4.0, "wait", 400.0);
    let ways = [("size", size), ("wait", wait), ("in steps", steps)];
    for (what, turned) in ways {
        let heard = turned.play(8.0);
        let (most, usual) = (steepest(&heard), steepest(&still));
        assert!(most < usual * 1.6, "{what}: steps of {most}, not {usual}");
        let (least, usual) = (quietest(&heard), quietest(&still));
        assert!(least > usual * 0.4, "{what}: down to {least} from {usual}");
    }
}

#[test]
fn turning_size_never_makes_it_grow() {
    let up_and_down = |hz: f64| move |t: f64| (t * hz * TAU as f64).sin() as f32;
    for hz in [0.1, 0.5, 3.0] {
        let room = bare().set("decay", 20_000.0).wave(tones(1.0));
        let heard = room.moves("size", 50.0, up_and_down(hz)).play(24.0);
        let each: Vec<f64> = (1..12)
            .map(|t| both(&heard, 48_000.0, t as f64, 1.0))
            .collect();
        assert!(each.windows(2).all(|w| w[1] < w[0]), "{hz} Hz: {each:?}");
        // Ten seconds of twenty is 30 dB.
        let fell = down(each[0], each[10]);
        assert!((fell - 30.0).abs() < 4.0, "{hz} Hz: it fell by {fell} dB");
    }
}

#[test]
fn it_is_wide_from_a_sound_that_is_the_same_on_both_sides() {
    let heard = bare().wave(hiss).play(8.0);
    let [left, right] = [&heard.sound, &heard.right].map(|x| loud(x, 48_000.0, 2.0, 2.0));
    assert!(down(left, right).abs() < 2.0, "{left} and {right}");
    let pairs = heard.sound[96_000..].iter().zip(&heard.right[96_000..]);
    let same: f64 = pairs.map(|(l, r)| *l as f64 * *r as f64).sum::<f64>() / 96_000.0;
    // 1 would be the same on both, and 0 is nothing in common.
    let same = same / (left * right);
    assert!(same.abs() < 0.3, "they share {same}");
}

#[test]
fn mix_goes_from_the_sound_as_it_came_to_only_the_room() {
    let hits = |t: f64| if t < 0.01 { hiss(t) } else { 0.0 };
    let sides = move |t: f64| [hits(t), hits(t) * -0.3];
    let room = Try::node("room").alone().stereo(sides);
    let dry = room.set("mix", 0.0).play(1.0);
    for (i, [left, right]) in (0..24_000).map(|i| (i, sides(i as f64 / 48_000.0))) {
        assert_eq!((dry.sound[i], dry.right[i]), (left, right));
    }
    // With only the room, none of the sound itself is left, and the room comes later.
    let wet = room.set("mix", 100.0).play(1.0);
    assert!(wet.sound[..480].iter().all(|x| *x == 0.0));
    assert!(wet.loud(0.1, 1.0) > 0.001);
}

#[test]
fn wait_is_how_much_later_the_room_answers() {
    for rate in [48_000.0, 96_000.0] {
        let answers = |wait: f32| {
            let heard = bare().set("wait", wait).rate(rate).wave(click).play(1.4);
            let first = heard.sound.iter().position(|x| x.abs() > 1e-3);
            first.map_or(f64::MAX, |i| i as f64 / rate * 1000.0)
        };
        // Each line sways by up to a third of a ms, so it isn't exact.
        let later = answers(300.0) - answers(0.1);
        assert!((later - 299.9).abs() < 1.0, "at {rate}: {later} ms");
    }
}
