use kit::*;

choices!(Shape: Soft, Hard, Fold, Crush);

node! {
    id: "drive", name: "Drive",
    about: "Distortion or saturation: makes a sound warmer, dirty or broken. In a Notes box each note is bent by itself, and after one all of them together.",
    takes: [sound],
    gives: Sound,
    settings: {
        shape:  Choice(Shape) = Shape::Soft, "How it bends the sound. Soft rounds the tops off, Hard cuts them off, Fold turns them back down, and Crush, a bitcrusher, makes it coarser, not louder, and adds false pitches.";
        amount: Db(0.0..36.0) fast  = 12.0,    "How hard the sound is pushed into it. That also makes it louder: turning this up from 12 dB to 36 dB adds about 6 to 9 dB, so take level down as you do. With Crush, it's how coarse the sound gets, and hardly louder.";
        tone:   Hz(200.0..20000.0)  = 20000.0, "Takes the highs off afterwards. At the top it does nothing.";
        mix:    Percent(0.0..100.0) = 100.0,   "How much of the bent sound is heard, against the sound as it came.";
        level:  Level(-60.0..6.0)   = -9.0,    "How loud it is afterwards.";
    }
}

/// How long one shape takes to give way to another. At once, it would click.
const TURN_MS: f32 = 5.0;
/// Over the last of `tone`'s range the filter is faded out, because even wide open it can pass the top by a little.
const TOP: f32 = 20_000.0;
const FADES_FROM: f32 = 16_000.0;
/// How late the clipping is, in samples. The sound as it came is held back by as many, so nothing cancels between them.
const LATE: f32 = 1.5;
/// Below this many dB, Crush is mixed with the sound as it came, so that it begins from nothing.
const CRUSH_FROM: f32 = 3.0;
/// Where Crush begins: how many times a second it takes the sound, and what it rounds it to.
const OFTEN: f32 = 40_000.0;
const FINEST: f32 = 1.0 / 16_384.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    came: Line<V>,
    clip: Clip<V>,
    crush: Crusher<V>,
    filter: Filter<V>,
    /// How much of each shape is heard, from 0 to 1. Nothing of any, for a voice that's new.
    heard: [Wide<V>; 4],
}

/// Takes the sound only now and then, rounds it to a few steps, and holds that until the next time.
///
/// When that is goes by time, and mostly falls between two samples. So what comes out is the average over each sample, which
/// makes it the same at any rate. That's half a sample late.
struct Crusher<const V: usize> {
    last: Stereo<V>,
    held: Stereo<V>,
    /// How far it is to the next time, from 0 to 1.
    turn: Wide<V>,
}

impl<const V: usize> Crusher<V> {
    fn clear(&mut self, which: Which<V>) {
        self.last = self.last.each(|_, x| which.pick(0.0, x));
        self.held = self.held.each(|_, x| which.pick(0.0, x));
        self.turn.clear(which);
    }

    /// `each` is how much of the way to the next time one sample is, at most 1, and `step` is what it's rounded to.
    fn next(&mut self, x: Stereo<V>, each: Wide<V>, step: Wide<V>) -> Stereo<V> {
        let turn = self.turn + each;
        let now = turn.above(1.0);
        self.turn = now.pick(turn - 1.0, turn);
        // How long ago that was, as a part of a sample.
        let ago = now.pick(self.turn / each, 0.0);
        let mut out = Stereo::SILENCE;
        for (out, x, last, held) in [
            (
                &mut out.left,
                x.left,
                &mut self.last.left,
                &mut self.held.left,
            ),
            (
                &mut out.right,
                x.right,
                &mut self.last.right,
                &mut self.held.right,
            ),
        ] {
            let there = x + (*last - x) * ago;
            let new = now.pick((there / step + 0.5).map(f32::floor) * step, *held);
            *out = *held + (new - *held) * ago;
            (*last, *held) = (x, new);
        }
        out
    }
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            came: Line::new(LATE.ceil() as usize),
            clip: Clip::new(),
            crush: Crusher {
                last: Stereo::SILENCE,
                held: Stereo::SILENCE,
                turn: Wide::ZERO,
            },
            filter: Filter::new(),
            heard: [Wide::ZERO; 4],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // A new voice has its shape from the start.
        let any = self.heard.iter().fold(Wide::ZERO, |sum, x| sum + *x);
        let new = any.below(1e-6);
        let first = set.shape.at(0) as usize;
        self.heard[first] = new.pick(1.0, self.heard[first]);

        // What nothing is heard of in this block isn't worked out. It's cleared instead, so that a voice sounds the same
        // whatever the others beside it do.
        let shape = set.shape.end();
        let [soft, hard, fold, crush] = self.heard;
        let coming = |is: bool| Wide::all(if is { 1.0 } else { 0.0 });
        let clips = (soft + hard + fold + coming(shape != Shape::Crush)).above(0.0);
        let crushes = (crush + coming(shape == Shape::Crush)).above(0.0);
        let shut = |i: usize| {
            ((TOP - set.tone.at(i)) / (TOP - FADES_FROM))
                .max(0.0)
                .min(1.0)
        };
        let filters = (shut(0) + shut(BLOCK - 1)).above(0.0);
        let mixes = set.mix.at(0).min(set.mix.end()).below(100.0);
        let needs_dry = crushes.any() || mixes.any();

        let turn = 1000.0 / (TURN_MS * self.rate.0);
        for i in 0..BLOCK {
            let shape = set.shape.at(i) as usize;
            for (k, heard) in self.heard.iter_mut().enumerate() {
                let to = if k == shape { 1.0 } else { 0.0 };
                *heard = *heard + (to - *heard).max(-turn).min(turn);
            }

            let amount = set.amount.at(i);
            self.came.push(io.sound[i]);
            let dry = if needs_dry {
                self.came.between(Wide::all(LATE))
            } else {
                Stereo::SILENCE
            };
            let mut bent = Stereo::SILENCE;
            if clips.any() {
                let pushed = io.sound[i] * amount.from_db();
                let before = self.clip.clone();
                let mut done = false;
                // Each starts from the same memory, and leaves the same behind. So one always has to be done.
                for (k, heard) in self.heard[..3].iter().enumerate() {
                    if !heard.above(0.0).any() && (done || k < 2) {
                        continue;
                    }
                    done = true;
                    self.clip = before.clone();
                    let out = match k {
                        0 => self.clip.soft(pushed),
                        1 => self.clip.hard(pushed),
                        _ => self.clip.fold(pushed),
                    };
                    bent = bent + out * *heard;
                }
            }
            if crushes.any() {
                // Every 6 dB halves how often: from 40,000 times a second to 634. Every 3 dB doubles the steps, from ones
                // nobody hears to a quarter.
                let each = ((-amount).from_db() * (OFTEN / self.rate.0)).min(1.0);
                let step = (amount * 2.0).from_db() * FINEST;
                // One sample ago and half a sample late, it's as late as the others.
                let out = self.crush.next(self.came.ago(1), each, step);
                let part = (amount / CRUSH_FROM).min(1.0);
                bent = bent + (dry * (1.0 - part) + out * part) * self.heard[3];
            }
            // It's 1, but for when a third shape is chosen before the second is all there.
            let all = self.heard.iter().fold(Wide::ZERO, |sum, x| sum + *x);
            bent = bent * (1.0 / all);

            if filters.any() {
                let edge = Edge::new(self.rate, set.tone.at(i), Wide::all(0.5f32.sqrt()));
                let low = self.filter.next(bent, &edge).low;
                let shut = shut(i);
                bent = bent * (1.0 - shut) + low * shut;
            }
            let mix = set.mix.at(i) / 100.0;
            io.sound[i] = (dry * (1.0 - mix) + bent * mix) * set.level.at(i);
        }

        let not = |which: Which<V>| which.pick(0.0, 1.0).above(0.5);
        self.clip.clear(not(clips));
        self.crush.clear(not(crushes));
        self.filter.clear(not(filters));
    }

    fn clear(&mut self, which: Which<V>) {
        self.came.clear(which);
        self.clip.clear(which);
        self.crush.clear(which);
        self.filter.clear(which);
        for heard in &mut self.heard {
            heard.clear(which);
        }
    }
}

#[cfg(test)]
const SHAPES: [Shape; 4] = [Shape::Soft, Shape::Hard, Shape::Fold, Shape::Crush];

#[cfg(test)]
fn tone(hz: f64, loud: f32) -> impl Fn(f64) -> f32 + Send + Sync + Copy + 'static {
    move |t| (t * hz * TAU as f64).sin() as f32 * loud
}

/// How strong this pitch is in the second half of one second. A full tone is 1.
#[cfg(test)]
fn strength(heard: &Heard, hz: f64, rate: f64) -> f32 {
    let half = &heard.sound[heard.sound.len() / 2..];
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in half.iter().enumerate() {
        let (sin, cos) = (i as f64 * hz / rate * TAU as f64).sin_cos();
        (a, b) = (a + *x as f64 * sin, b + *x as f64 * cos);
    }
    ((a * a + b * b).sqrt() * 2.0 / half.len() as f64) as f32
}

#[cfg(test)]
fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

/// The loudest sample.
#[cfg(test)]
fn top(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

#[test]
fn hard_never_passes_its_level() {
    let loud = Try::node("drive")
        .set("shape", Shape::Hard)
        .set("amount", 36.0);
    // Something new at every sample, and as loud as can be.
    let noise = |t: f64| ((t * 48_000.0).round() * 0.618_034).fract() as f32 * 2.0 - 1.0;
    for sound in [
        loud.wave(tone(110.0, 1.0)),
        loud.wave(tone(5000.0, 1.0)),
        loud.wave(noise),
    ] {
        for level in [-6.0, 0.0] {
            let heard = sound.set("level", level).play(1.0);
            let level = 10f32.powf(level / 20.0);
            let top = top(&heard.sound);
            assert!(top <= level * 1.000_001, "{top} is over {level}");
            assert!(top > level * 0.99, "{top}: it isn't pushed to the top");
        }
    }
}

#[test]
fn without_mix_it_comes_out_as_it_came_and_halfway_nothing_cancels() {
    for shape in SHAPES {
        let quiet = Try::node("drive")
            .set("shape", shape)
            .set("amount", 0.0)
            .set("level", 0.0);
        for hz in [100.0, 1000.0, 10_000.0] {
            for mix in [0.0, 50.0] {
                // Holding it back by half a sample dulls 10,000 Hz by 0.54 dB.
                let heard = quiet.set("mix", mix).wave(tone(hz, 0.05)).play(2.0);
                let off = db(strength(&heard, hz, 48_000.0) / 0.05);
                assert!(
                    off.abs() < 0.55,
                    "{shape:?}, {mix} %: {hz} Hz is {off} dB out"
                );
            }
        }
    }
    // Not only as strong, but the sound itself: between its first and second sample from now.
    let dry = Try::node("drive").set("mix", 0.0).set("level", 0.0);
    let wave = tone(300.0, 0.9);
    let heard = dry.wave(wave).play(0.1).sound;
    for (i, x) in heard.iter().enumerate().skip(4) {
        let came = wave((i as f64 - LATE as f64) / 48_000.0);
        assert!((x - came).abs() < 1e-3, "at {i}: {x}, not {came}");
    }
}

#[test]
fn crush_does_nothing_at_0() {
    let crush = Try::node("drive")
        .set("shape", Shape::Crush)
        .set("amount", 0.0)
        .set("level", 0.0)
        .wave(tone(700.0, 0.8));
    let (bent, dry) = (crush.play(0.5), crush.set("mix", 0.0).play(0.5));
    assert!(top(&dry.sound) > 0.6);
    assert_eq!(bent.sound, dry.sound);
}

#[test]
fn crush_goes_by_time() {
    // At 24 dB it takes the sound about 2,500 times a second, so 1,000 Hz also comes out at about 1,500 and 3,500.
    let often = OFTEN as f64 * 10f64.powf(-24.0 / 20.0);
    let crush = Try::node("drive")
        .set("shape", Shape::Crush)
        .set("amount", 24.0)
        .set("level", 0.0)
        .wave(tone(1000.0, 0.5));
    let [usual, twice] = [48_000.0, 96_000.0].map(|rate| {
        let heard = crush.rate(rate).play(2.0);
        [1000.0, often - 1000.0, often + 1000.0].map(|hz| strength(&heard, hz, rate))
    });
    for (a, b) in usual.into_iter().zip(twice) {
        assert!(a > 0.05 && db(b / a).abs() < 0.5, "{usual:?}, {twice:?}");
    }
}

#[test]
fn crush_gets_coarser_all_the_way() {
    let crush = Try::node("drive")
        .set("shape", Shape::Crush)
        .set("level", 0.0)
        .wave(tone(200.0, 0.5));
    let false_pitches = [6.0, 12.0, 18.0, 24.0, 30.0, 36.0].map(|amount| {
        let heard = crush.set("amount", amount).play(2.0);
        let half = &heard.sound[heard.sound.len() / 2..];
        let all = half.iter().map(|x| x * x).sum::<f32>() / half.len() as f32;
        all - strength(&heard, 200.0, 48_000.0).powi(2) / 2.0
    });
    assert!(
        false_pitches.is_sorted_by(|a, b| *a * 1.5 < *b),
        "{false_pitches:?}"
    );
}

#[test]
fn the_tone_takes_the_highs_off() {
    let drive = Try::node("drive")
        .set("amount", 0.0)
        .set("level", 0.0)
        .wave(tone(4000.0, 0.05));
    let loud = |tone: f32| strength(&drive.set("tone", tone).play(2.0), 4000.0, 48_000.0) / 0.05;
    assert_near(loud(TOP), 1.0);
    assert_near(loud(4000.0), 0.5f32.sqrt());
    assert!(loud(500.0) < 0.02);
}

/// The largest step from one sample to the next may be as large as before and after the change, and no larger.
#[test]
fn turning_anything_makes_no_click() {
    let step = |sound: &[f32]| {
        let steps = sound.windows(2).map(|two| (two[1] - two[0]).abs());
        steps.fold(0.0, f32::max)
    };
    let low = Try::node("drive").wave(tone(60.0, 0.9));
    let mut tries = vec![];
    for (id, from, to) in [
        ("amount", 0.0, 36.0),
        ("tone", 20_000.0, 200.0),
        ("tone", 19_000.0, 15_000.0),
        ("mix", 0.0, 100.0),
        ("level", -60.0, 6.0),
    ] {
        tries.push((id, low.clone(), from, to));
        tries.push((id, low.clone(), to, from));
    }
    // Crush makes steps by itself, so only a fine one says anything.
    let fine = low.set("amount", 8.0);
    for from in SHAPES {
        for to in SHAPES {
            tries.push(("shape", fine.clone(), from.number(), to.number()));
        }
    }
    for (id, base, from, to) in tries {
        // Near the top of the tone, inside a block, where the shapes are furthest apart.
        let when = 0.4 + 0.25 / 60.0 * 2.0;
        let changed = base.set(id, from).then(when, id, to).play(0.8);
        let still = [from, to].map(|x| step(&base.set(id, x).play(0.8).sound));
        let most = still[0].max(still[1]) + 0.012;
        let largest = step(&changed.sound);
        assert!(
            largest < most,
            "{id} from {from} to {to}: {largest}, not {most}"
        );
    }
}

#[test]
fn a_sound_moves_the_amount_at_every_sample() {
    let step = |sound: &[f32]| {
        let steps = sound.windows(2).map(|two| (two[1] - two[0]).abs());
        steps.fold(0.0, f32::max)
    };
    let low = Try::node("drive").wave(tone(60.0, 0.9));
    for shape in [Shape::Soft, Shape::Hard, Shape::Fold] {
        let drive = low.set("shape", shape);
        // From 0 to 24 dB and back, 90 times a second. In one block that's up to 4.5 dB, so once a block would click.
        let moved = drive
            .moves("amount", 12.0, |t| tone(90.0, 1.0)(t))
            .play(0.8);
        let most = step(&drive.set("amount", 24.0).play(0.8).sound) + 0.02;
        let largest = step(&moved.sound);
        assert!(largest < most, "{shape:?}: {largest}, not {most}");
        // The sound of both is there: 60 Hz moved by 90 also gives 30.
        assert!(strength(&moved, 30.0, 48_000.0) > 0.02, "{shape:?}");
    }
}

/// The shared rules only try this with the shape and the tone it starts with.
#[test]
fn a_used_voice_is_like_a_new_one_with_every_shape() {
    for shape in SHAPES {
        let note = Try::node("drive")
            .set("shape", shape)
            .set("tone", 18_000.0)
            .set("mix", 70.0)
            .wave(tone(220.0, 0.7))
            .note(57.0, 1.0);
        let new = note.play(0.5);
        assert!(new.sound == note.reused(0.5).play(0.5).sound, "{shape:?}");
        let beside_others = note.others_start(0.2).play(0.5);
        assert!(new.sound == beside_others.sound, "{shape:?} beside others");
    }
}
