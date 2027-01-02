use kit::*;

node! {
    id: "room", name: "Room",
    about: "A reverb: puts the sound in a space, from a small room to a huge hall.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {
        size:  Percent(0.0..100.0) = 50.0,   "How big the room is. Small is tight, large is a hall.";
        decay: Ms(100.0..20000.0)  = 1800.0, "How long it takes to fade by 60 dB.";
        tone:  Hz(500.0..20000.0)  = 6000.0, "Sounds above this fade sooner, so it gets duller as it goes.";
        wait as "Pre-delay": Ms(0.1..500.0) = 10.0, "How long the sound waits before it goes into the room. The first echo comes a little later: 12 ms in a small room, 61 in a large one.";
        mix:   Percent(0.0..100.0) = 30.0,   "How much of the room is heard, against the sound as it came.";
    }
}

/// The sound goes round in eight lines at once, and at the end of each it's mixed into all of them. This is how long
/// they are in the largest room, in ms. No two share a beat, so no pitch fits several of them.
const LINES_MS: [f32; 8] = [61.3, 68.9, 76.1, 84.7, 93.7, 103.9, 113.3, 127.1];
/// How many times shorter they are in the smallest room, as a power of 2: five times.
const SMALLEST: f32 = 2.321_928;
/// When `size` turns, each line fades from its old length to its new one. Sliding there would bend what's ringing, a little
/// more on every trip through the line, and by octaves in the end. A fade doesn't touch the pitch. It's a straight line: one
/// that's as loud all the way for two strangers would make a low note grow, which is alike in both places.
const TURN_MS: f32 = 5.0;
/// They take turns, and one begins this often. So the room as a whole hardly dips, and it glides. Each fade costs a little of
/// what rings, so they don't come more often.
const EVERY_MS: f32 = 50.0;
/// The first one waits for this many fades, so that `size` has got to where it was turned.
const IDLE: f32 = -SETTLES_MS / TURN_MS;

/// Each line sways a little by itself, so a pitch that fits it now doesn't in a moment: how far in ms, and how often in
/// a second. They go in four pairs, each pair faster than the one before by `FASTER`. The two of a pair are always half a turn
/// apart, so when one bends the pitch up, the other bends it down.
const SWAY_MS: f32 = 0.333;
const SWAYS_HZ: f32 = 0.7;
const FASTER: f32 = 0.26;

/// Before the lines, the sound is spread out over a few ms, or a drum would come back as separate knocks.
/// At the usual rate these are 157, 257, 397 and 613 samples: whole ones, so that it's the same room at twice the rate.
const SPREAD_MS: [f32; 4] = [157.0 / 48.0, 257.0 / 48.0, 397.0 / 48.0, 613.0 / 48.0];
const SPREAD: f32 = 0.6;
/// They ring for a while themselves, up to 170 ms. With a short `decay` they spread less, so that they've faded by 60 dB
/// after this much of it.
const SPREAD_FADES: f32 = 0.5;

/// How long it takes from one `wait` to the next.
const FADE_MS: f32 = 30.0;
/// How long a setting takes to get to where it was turned.
const SETTLES_MS: f32 = 5.0;

/// Highs fade by this many times as many dB as the rest.
const DULLER: f32 = 4.0;
/// Makes a steady sound below `tone` as loud in the room as it came, by sums: 1 over the square root of 2. What goes round
/// adds up to 1 / (1 - what's kept), and `comes` takes that back.
const LOUDNESS: f32 = 0.707_106_77;

/// All that's worked out once in a block. It slides from one block's to the next's.
#[derive(Clone, Copy)]
struct Now<const V: usize> {
    /// How long each line is, in samples, how long it's going to be, and how far it has faded there, from 0 to 1.
    far: [Wide<V>; 8],
    next: [Wide<V>; 8],
    turned: [Wide<V>; 8],
    /// What's left after going through each, and what's left of its highs.
    left: [Wide<V>; 8],
    highs: [Wide<V>; 8],
    /// How quickly what's kept of the lows follows, which is where highs begin.
    split: Wide<V>,
    /// How strongly each of the first four spreads the sound.
    spread: [Wide<V>; 4],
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
            now.next[j] = slide(self.next[j], other.next[j]);
            now.turned[j] = slide(self.turned[j], other.turned[j]);
            now.left[j] = slide(self.left[j], other.left[j]);
            now.highs[j] = slide(self.highs[j], other.highs[j]);
        }
        for j in 0..4 {
            now.spread[j] = slide(self.spread[j], other.spread[j]);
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
    /// How long each line is against its length in the largest room, and how long it's going to be.
    scale: [Wide<V>; 8],
    next: [Wide<V>; 8],
    /// Whose turn it is to fade, and how far it has got, from 0 to 1. Below 0 it's waiting.
    turn: [usize; V],
    turned: Wide<V>,
    /// How far each is through its sway.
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
                next: [Wide::ZERO; 8],
                turned: [Wide::ZERO; 8],
                left: [Wide::ZERO; 8],
                highs: [Wide::ZERO; 8],
                split: Wide::ZERO,
                spread: [Wide::ZERO; 4],
                comes: Wide::ZERO,
                dry: Wide::ZERO,
                room: Wide::ZERO,
            },
            scale: [Wide::ZERO; 8],
            next: [Wide::ZERO; 8],
            turn: [0; V],
            turned: Wide::ZERO,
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
        let turns: [bool; 8] = [0, 1, 2, 3, 4, 5, 6, 7].map(|j: usize| {
            let [before, after] = [was.turned[j], now.turned[j]].map(|x| x.above(0.0));
            before.or(after).any()
        });

        for i in 0..BLOCK {
            let now = was.towards(&now, Wide::all((i + 1) as f32 / BLOCK as f32));
            let came = io.sound[i];
            self.waits.push(came);
            let mut x = self.waits.between(self.from);
            if self.part.below(1.0).any() {
                let part = self.part.max(0.0);
                x = x * (1.0 - part) + self.waits.between(self.to) * part;
                self.part = (self.part + fades).min(1.0);
                // It can get there in the middle of a block, and the rest of the block is read from the new place.
                self.from = self.part.below(1.0).pick(self.from, self.to);
            }

            // Each of these lets every pitch through as loud as it came, and only spreads it in time. Every other one is
            // turned over on the right, so a sound that's the same on both sides isn't any more.
            for (j, (late, line)) in self.spreads.iter_mut().enumerate() {
                let much = now.spread[j];
                let sign = |side: usize| if side * j % 2 == 1 { -much } else { much };
                // Before the push, the newest is already one sample old.
                let old = line.ago(*late - 1);
                let goes = x + old.each(|side, y| y * sign(side));
                line.push(goes);
                x = old + goes.each(|side, y| y * -sign(side));
            }

            let mut ends = [Stereo::SILENCE; 8];
            let mut heard = Stereo::SILENCE;
            for j in 0..8 {
                let mut end = self.lines[j].between(now.far[j] - 1.0);
                if turns[j] {
                    let next = self.lines[j].between(now.next[j] - 1.0);
                    end = end * (1.0 - now.turned[j]) + next * now.turned[j];
                }
                self.lows[j] = self.lows[j] + less(end, self.lows[j]) * now.split;
                ends[j] = end * now.highs[j] + self.lows[j] * (now.left[j] - now.highs[j]);
                // Heard before it's turned down, or a short `decay` in a large room would be silent.
                heard = heard + signs(end, j & 1, j & 2);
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

        for (_, line) in &mut self.spreads {
            line.settle();
        }
        for (line, low) in self.lines.iter_mut().zip(&mut self.lows) {
            line.settle();
            *low = low.unless_tiny();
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
        let starts = self.next_size(want);

        let mut now = self.was;
        let mut kept = Wide::ZERO;
        for j in 0..8 {
            let speed = SWAYS_HZ * (1.0 + FASTER * (j / 2) as f32);
            self.sways[j] = (self.sways[j] + speed * BLOCK as f32 / self.rate.0).fract();
            let begins = (j / 2) as f32 / 8.0 + (j % 2) as f32 / 2.0;
            let sway = ((self.sways[j] + begins) * TAU).sin() * SWAY_MS;
            now.far[j] = (self.scale[j] * LINES_MS[j] + sway) * ms;
            now.next[j] = (self.next[j] * LINES_MS[j] + sway) * ms;
            // A new length is there from the first sample of its fade.
            self.was.next[j] = starts[j].pick(now.next[j], self.was.next[j]);
            let its = Which(self.turn.map(|turn| turn == j));
            now.turned[j] = its.pick(self.turned.max(0.0).min(1.0), 0.0);
            let scale = self.scale[j] * (1.0 - now.turned[j]) + self.next[j] * now.turned[j];
            // Each by its own length, so that all of them fade together.
            let fades = scale * LINES_MS[j] / set.decay.end() * -60.0;
            now.left[j] = fades.from_db();
            now.highs[j] = (fades * DULLER).from_db();
            kept += now.left[j] * now.left[j] / 8.0;
        }
        for (spread, ms) in now.spread.iter_mut().zip(SPREAD_MS) {
            let fades = ms / (set.decay.end() * SPREAD_FADES) * -60.0;
            *spread = fades.from_db().min(SPREAD);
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

    /// Which line fades to where `size` is now. It gives the voices in which each line starts to.
    fn next_size(&mut self, want: Wide<V>) -> [Which<V>; 8] {
        let step = BLOCK as f32 / self.rate.samples(TURN_MS) as f32;
        let mut starts = [Which::NONE; 8];
        for v in 0..V {
            let want = want.0[v];
            if self.begins.0[v] {
                for j in 0..8 {
                    self.scale[j].0[v] = want;
                    self.next[j].0[v] = want;
                }
                self.turned.0[v] = IDLE;
                self.turn[v] = 0;
                continue;
            }
            if self.turned.0[v] >= 1.0 {
                // A fade ended with the last block: the new length is the length now.
                let j = self.turn[v];
                self.scale[j].0[v] = self.next[j].0[v];
                self.was.far[j].0[v] = self.was.next[j].0[v];
                self.was.turned[j].0[v] = 0.0;
                self.turn[v] = (j + 1) % 8;
                // What's past the end counts for the next, or their pace would go by the length of a block.
                self.turned.0[v] -= EVERY_MS / TURN_MS;
            }
            let fading = self.turned.0[v] > 0.0;
            // The next one that isn't there yet.
            let mut after = (0..8).map(|k| (self.turn[v] + k) % 8);
            let next = after.find(|j| self.scale[*j].0[v] != want);
            if !fading && self.turned.0[v] >= IDLE && next.is_none() {
                self.turned.0[v] = IDLE;
                continue;
            }
            self.turned.0[v] += step;
            if fading || self.turned.0[v] <= 0.0 {
                continue;
            }
            if let Some(j) = next {
                self.turn[v] = j;
                self.next[j].0[v] = want;
                starts[j].0[v] = true;
            } else {
                self.turned.0[v] = IDLE;
            }
        }
        starts
    }

    /// Where `wait` goes next. A fade that has begun is finished first, and one that's about to begin waits below 0, so that
    /// `wait` has got to where it was turned.
    fn next_wait(&mut self, wait: Wide<V>) {
        for v in 0..V {
            let want = self.rate.samples(wait.0[v]) as f32;
            let [from, to, part] =
                [&mut self.from, &mut self.to, &mut self.part].map(|x| &mut x.0[v]);
            if self.begins.0[v] {
                (*from, *to, *part) = (want, want, 1.0);
            } else if *part >= 1.0 && *to != want {
                (*from, *to, *part) = (*to, want, -SETTLES_MS / FADE_MS);
            } else if *part <= 0.0 {
                *to = want;
            }
        }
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
    let ways: [(f32, f64, f64); 8] = [
        (0.0, 0.1, 48_000.0),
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
        // The tones stop at 0.1 s, and the last of them comes out of the longest line at about 0.13. By 0.2 s the shortest
        // decay would be over.
        let (from, lasts) = if decay < 0.2 {
            (0.14, 0.03)
        } else {
            (0.2, (decay * 0.1).max(0.06))
        };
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
            println!("size {size}, decay {decay} s: {by:.1} dB");
            assert!(by < 17.0, "size {size}: one pitch is {by} dB above");
        }
    }
}

/// Hiss that's mostly below 4,000 Hz: a new value that often, and straight lines between them.
#[cfg(test)]
fn rumble(t: f64) -> f32 {
    let place = t * 4000.0;
    let at = |i: f64| hiss(i / 48_000.0);
    let part = (place - place.floor()) as f32;
    at(place.floor()) * (1.0 - part) + at(place.floor() + 1.0) * part
}

#[test]
fn the_room_is_as_loud_as_the_sound_below_tone() {
    // The third would be all but silent if each line were turned down before it's heard.
    for (size, decay) in [
        (50.0, 1.8),
        (0.0, 0.3),
        (100.0, 0.1),
        (0.0, 4.0),
        (100.0, 4.0),
    ] {
        let room = Try::node("room").alone().set("mix", 100.0);
        let room = room.set("size", size).set("decay", decay as f32 * 1000.0);
        let heard = room.wave(rumble).play((decay + 2.1) * 2.0);
        let came: Vec<f32> = (0..96_000)
            .map(|i| rumble(decay + i as f64 / 48_000.0))
            .collect();
        let came = loud(&came, 48_000.0, 0.0, 2.0);
        for side in [&heard.sound, &heard.right] {
            let by = -down(came, loud(side, 48_000.0, decay, 2.0));
            println!("size {size}, decay {decay} s: {by:.1} dB");
            assert!(by.abs() < 2.0, "size {size}, decay {decay} s: {by} dB");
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
fn a_new_wait_is_reached_in_the_middle_of_a_block_without_a_click() {
    // At 44,100 a fade is 1,323 samples, which is no whole number of blocks. The two waits are half a cycle apart, so a
    // single sample from the old one is as far off as it can be. It starts a quarter of a cycle after 2 s, so that both are
    // at their furthest from 0 when the fade ends.
    let slow = |t: f64| (t * 50.0 * TAU as f64).sin() as f32;
    let room = bare().set("wait", 10.0).rate(44_100.0).wave(slow);
    let heard = room.then(4.01, "wait", 20.0).play(6.0);
    // The room is louder for a while after this turn, so its steps say little. A slow tone is all but straight from one
    // sample to the next, however loud, and a single wrong sample bends it by 0.15.
    let bends = heard.sound[44_100..].windows(3);
    let most = bends.fold(0f32, |most, w| most.max((w[2] - 2.0 * w[1] + w[0]).abs()));
    assert!(most < 0.002, "it bends by {most}");
}

#[test]
fn turning_size_leaves_what_rings_at_its_pitch() {
    // From the largest to the smallest while a tone rings on. Sliding there, it would be three semitones up in a second.
    let short = |t: f64| {
        if t < 0.5 {
            (t * 440.0 * TAU as f64).sin() as f32
        } else {
            0.0
        }
    };
    let room = bare().set("size", 100.0).set("decay", 10_000.0).wave(short);
    let heard = room.then(1.0, "size", 0.0).play(5.0);
    let part = &heard.sound[72_000..120_000];
    let strength = |hz: f64| {
        let turn = |i: usize| (i as f64 / 48_000.0 * hz * TAU as f64).sin_cos();
        let both = part.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, x)| {
            let (sin, cos) = turn(i);
            (a + *x as f64 * sin, b + *x as f64 * cos)
        });
        both.0.hypot(both.1) * 2.0 / part.len() as f64
    };
    // The smallest lines hold about 18 ms each, and so short a piece of a tone is spread over some 50 Hz. So it's the middle of
    // it all that counts. Sliding would have moved that past 520 Hz by now.
    let each = (300..=900).map(|hz| (hz as f64, strength(hz as f64).powi(2)));
    let (sum, all) = each.fold((0.0, 0.0), |(sum, all), (hz, x)| (sum + hz * x, all + x));
    let middle = sum / all;
    println!("the middle is at {middle:.1} Hz");
    assert!((middle - 440.0).abs() < 15.0, "it's at {middle} Hz now");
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
        let fell = down(each[0], each[10]);
        println!("{hz} Hz: {fell:.1} dB in ten seconds");
        // Ten seconds of twenty is 30 dB, and each fade takes a little more.
        assert!(
            (26.0..70.0).contains(&fell),
            "{hz} Hz: it fell by {fell} dB"
        );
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
