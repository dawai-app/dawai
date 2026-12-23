//! Whether a node sounds the same at two sample rates. Only pitch, length and level are compared: no two rates
//! give the same samples.
use super::{base, music, play, same};
use kit::describe::{Def, Input, Moves, Setting, Unit};
use kit::*;

/// The usual rate, and one that a Mac can also be set to. At twice the rate, a node that takes no notice is an octave
/// or half its length out. 44,100 is only 8 % away, which is much harder to hear.
const RATES: [usize; 2] = [48_000, 96_000];

/// How long each test is, in beats and in seconds.
const BEATS: f64 = 2.0;
const END: f32 = 1.0;

/// Where sound is measured, each with half an octave to either side. Higher than this, the rate itself makes a
/// difference.
const PITCHES: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

/// How many pieces of each kind there are in a second. How loud it is at each moment shows how long things last, down to
/// a short fade. Longer moments show a small change while it's loud, such as a compressor's attack. Each pitch is
/// compared over longer: at one moment in a reverb's tail it can be far louder or quieter only because its echoes add up
/// differently. A number that's shown comes only once in each block.
const MOMENTS: usize = 400;
const LOUD: usize = 100;
const PITCHED: usize = 5;
const CONTROLS: usize = 100;
const SHOWS: usize = 25;

/// What two plays may differ by, and it's still down to the rate itself. The first three are in dB. `LOUDER` is a share of
/// the loudest moment, `CONTROL` of how far the control moves, and `SHOWN` of the meter's range. The last is in seconds.
/// The nodes in `rules_notice.rs` that go by their rate come nowhere near, but for the reverb: 4 dB at a moment.
const OVER_ALL: f32 = 1.5;
const AT_A_MOMENT: f32 = 6.0;
const AT_A_PITCH: f32 = 3.0;
const LOUDER: f32 = 0.1;
const CONTROL: f32 = 0.15;
const SHOWN: f32 = 0.1;
const FINISHED: f32 = 0.02;

/// How many plays with random numbers of their own are averaged, to hear the node and not its luck.
const PLAYS: u32 = 8;

pub fn it_sounds_the_same_at_another_rate(def: &Def) {
    for (when, setup) in setups(def) {
        let (apart, random) = at_both_rates(&setup, def);
        let noise = if random {
            " For noise that's heard, use `io.noise()`, not `io.random()`"
        } else {
            ""
        };
        let most = apart.iter().max_by(|a, b| a.by.total_cmp(&b.by));
        if let Some(most) = most.filter(|most| most.by > 1.0) {
            panic!(
                "it sounds different at another sample rate{when}: {}. Work out every length, speed and pitch from the rate that `new` is given, and never from a number of samples.{noise}",
                most.what
            );
        }
    }
}

/// How far apart it is at the two rates, in each way, and whether random numbers matter in it.
fn at_both_rates(setup: &Try, def: &Def) -> (Vec<Apart>, bool) {
    let at = |rate: usize, random| play(&setup.rate(rate as f64).random(random), BEATS);
    let outline = |rate, random| Outline::of(&at(rate, random), def, rate);
    let [usual, twice] = RATES;
    let apart = outline(usual, 0).apart(&outline(twice, 0));
    let near = apart.iter().all(|apart| apart.by <= 1.0);
    if near || same(&at(usual, 0), &at(usual, 1)) {
        return (apart, false);
    }
    // It uses random numbers, and gets others at another rate. So it's compared by the average of a few plays, and may
    // differ by what's left of its luck: what yet other random numbers change, all else the same.
    let average = |rate, from: u32| {
        Outline::average((from..from + PLAYS).map(|random| outline(rate, random)))
    };
    let all = average(usual, 0);
    let mut apart = all.apart(&average(twice, 0));
    for (apart, luck) in apart.iter_mut().zip(all.apart(&average(usual, PLAYS))) {
        apart.by /= 1.0 + 2.0 * luck.by;
    }
    (apart, true)
}

/// What to try, and when that is, in words. Each setting goes from low to high while it plays, so that whatever takes
/// time to follow it is heard too. A setting that needs others to be heard has them in `test_with`, or
/// `every_setting_matters` would have said so.
fn setups(def: &Def) -> Vec<(String, Try)> {
    // One voice is enough, and quicker: another rule says it's like one of eight.
    let mut base = base(def).alone();
    if def.takes(Input::Notes) {
        base = base.note(57.0, 1.4); // so that it's still held for a while after the step
    }
    let mut setups = vec![(String::new(), base.clone())];
    if def.takes(Input::Trigger) {
        setups.push((
            " with a trigger".into(),
            base.trigger_wave(|t| music(t + 0.2)[0]),
        ));
    }
    for s in def.settings {
        for (from, to) in pairs(s) {
            let moving = base.set(s.id, from).then(0.88, s.id, to); // in a loud part of the music
            setups.push((
                format!(
                    " when {} goes from {} to {}",
                    s.id,
                    s.written(from),
                    s.written(to)
                ),
                moving,
            ));
        }
    }
    for s in def.list.iter().flat_map(|list| list.each) {
        for (one, other) in pairs(s) {
            let both = base.no_entries().entry(&[(s.id, one)]);
            setups.push((
                format!(
                    " when {} in its list is {} and {}",
                    s.id,
                    s.written(one),
                    s.written(other)
                ),
                both.entry(&[(s.id, other)]),
            ));
        }
    }
    setups
}

/// Two values far apart, but not at the ends, where a node may well be at its limit. Every choice comes up once.
fn pairs(s: &Setting) -> Vec<(f32, f32)> {
    let choices = s.choices.len();
    if choices > 0 {
        (0..choices)
            .step_by(2)
            .map(|i| (i as f32, ((i + 1) % choices) as f32))
            .collect()
    } else if s.unit.moves() == Moves::Never && s.unit != Unit::Pitch {
        vec![]
    } else {
        vec![(s.at_place(0.25), s.at_place(0.75))]
    }
}

/// What a person would notice of what came out.
struct Outline {
    /// How strong the sound is on each side, in each piece.
    moments: [Vec<f32>; 2],
    /// The same for each pitch.
    pitches: [[Vec<f32>; PITCHES.len()]; 2],
    /// The average of what a control gave, in each piece.
    control: Vec<f32>,
    /// The same for each number it shows, as a part of its range.
    shown: Vec<(&'static str, Vec<f32>)>,
    /// When it said it had nothing left to play, in seconds. Never is as good as at the end of the test, which is where
    /// the test recording ends too.
    finished: f32,
}

/// How far apart two outlines are in one way. `by` is 1 at the most that the rate itself may change.
struct Apart {
    by: f32,
    what: String,
}

impl Outline {
    fn of(heard: &Heard, def: &Def, rate: usize) -> Self {
        let sides = [&heard.sound, &heard.right];
        let shown = def.shows.iter().enumerate().map(|(i, show)| {
            let numbers: Vec<_> = heard
                .all_shown
                .iter()
                .map(|all| show.place(all[i]))
                .collect();
            (show.id, averages(&numbers, rate / BLOCK / SHOWS))
        });
        Outline {
            // From half a piece in, so that no moment begins just where the music gets louder or quieter: a sample
            // more or less would make all the difference there.
            moments: sides.map(|side| {
                let from_half = audible(side, rate).skip(rate / MOMENTS / 2);
                strength(from_half, rate / MOMENTS)
            }),
            pitches: sides
                .map(|side| PITCHES.map(|pitch| strength(only(pitch, side, rate), rate / PITCHED))),
            control: averages(&heard.control, rate / CONTROLS),
            shown: shown.collect(),
            finished: heard
                .finished
                .map_or(END, |sample| sample as f32 / rate as f32),
        }
    }

    /// Of several plays at one rate.
    fn average(mut outlines: impl Iterator<Item = Outline>) -> Outline {
        let mut sum = outlines.next().expect("at least one play");
        for mut one in outlines {
            for (sum, one) in sum.numbers().zip(one.numbers()) {
                *sum += *one;
            }
        }
        sum.numbers().for_each(|x| *x /= PLAYS as f32);
        sum
    }

    /// Every number in it, always in the same order.
    fn numbers(&mut self) -> impl Iterator<Item = &mut f32> {
        let sound = self
            .moments
            .iter_mut()
            .chain(self.pitches.iter_mut().flatten());
        let shown = self.shown.iter_mut().map(|(_, numbers)| numbers);
        let all = sound.chain([&mut self.control]).chain(shown).flatten();
        all.chain([&mut self.finished])
    }

    /// How far apart they are in each way: always as many, in the same order.
    fn apart(&self, other: &Outline) -> Vec<Apart> {
        let mut whole = Apart::none();
        let (mut moment, mut loud, mut pitched) = (Apart::none(), Apart::none(), Apart::none());
        for side in 0..2 {
            let (a, b) = (&self.moments[side], &other.moments[side]);
            // 40 dB below the loudest, nobody hears a difference. Nor in what's all but silent.
            let floor = a.iter().chain(b).fold(0f32, |a, b| a.max(*b)) * 1e-4 + 1e-9;
            let db = |a: f32, b: f32| 10.0 * ((b + floor) / (a + floor)).log10();
            for (t, (a, b)) in a.iter().zip(b).enumerate() {
                moment.or(db(*a, *b), AT_A_MOMENT, |by| {
                    format!("{} at {}", louder(by), seconds(t, MOMENTS))
                });
            }
            let mean = |side: &[f32]| side.iter().sum::<f32>() / side.len() as f32;
            whole.or(db(mean(a), mean(b)), OVER_ALL, |by| {
                format!("{} over all", louder(by))
            });
            let [a, b] = [a, b].map(|side| averages(side, MOMENTS / LOUD));
            let most = a.iter().chain(&b).fold(1e-9f32, |a, b| a.max(*b)).sqrt();
            for (t, (a, b)) in a.iter().zip(&b).enumerate() {
                loud.or((b.sqrt() - a.sqrt()) / most, LOUDER, |_| {
                    format!("{} at {}", louder(db(*a, *b)), seconds(t, LOUD))
                });
            }
            for (i, pitch) in PITCHES.iter().enumerate() {
                let (a, b) = (&self.pitches[side][i], &other.pitches[side][i]);
                for (t, (a, b)) in a.iter().zip(b).enumerate() {
                    pitched.or(db(*a, *b), AT_A_PITCH, |by| {
                        format!(
                            "{} around {pitch} Hz from {}",
                            louder(by),
                            seconds(t, PITCHED)
                        )
                    });
                }
            }
        }
        let mut control = Apart::none();
        let ends =
            |f: fn(f32, f32) -> f32| self.control.iter().chain(&other.control).copied().reduce(f);
        let moves = ends(f32::max).unwrap_or(0.0) - ends(f32::min).unwrap_or(0.0);
        for (t, (a, b)) in self.control.iter().zip(&other.control).enumerate() {
            control.or(b - a, CONTROL * moves.clamp(0.05, 1.0), |_| {
                format!("at {} it gives {b:.2}, not {a:.2}", seconds(t, CONTROLS))
            });
        }
        let mut shown = Apart::none();
        for ((id, a), (_, b)) in self.shown.iter().zip(&other.shown) {
            for (t, (a, b)) in a.iter().zip(b).enumerate() {
                shown.or(b - a, SHOWN, |by| {
                    format!(
                        "{id} is {:.0} % of its range away at {}",
                        by.abs() * 100.0,
                        seconds(t, SHOWS)
                    )
                });
            }
        }
        let mut finished = Apart::none();
        finished.or(other.finished - self.finished, FINISHED, |_| {
            let [when, not] = [other, self].map(|outline| match outline.finished {
                END => "never".into(),
                x => format!("after {x:.2} s"),
            });
            format!("it says it has finished {when}, not {not}")
        });
        vec![whole, moment, loud, pitched, control, shown, finished]
    }
}

impl Apart {
    fn none() -> Self {
        Apart {
            by: 0.0,
            what: String::new(),
        }
    }

    /// Keeps whichever is further apart.
    fn or(&mut self, by: f32, most: f32, what: impl Fn(f32) -> String) {
        if by.abs() / most > self.by {
            *self = Apart {
                by: by.abs() / most,
                what: what(by),
            };
        }
    }
}

fn louder(by: f32) -> String {
    let way = if by > 0.0 { "louder" } else { "quieter" };
    format!("at {} Hz it's {:.0} dB {way}", RATES[1], by.abs())
}

fn seconds(piece: usize, in_a_second: usize) -> String {
    format!("{:.2} s", piece as f32 / in_a_second as f32)
}

fn averages(numbers: &[f32], long: usize) -> Vec<f32> {
    let average = |piece: &[f32]| piece.iter().sum::<f32>() / piece.len() as f32;
    numbers.chunks_exact(long).map(average).collect()
}

/// How strong the sound is in each piece of this many samples: the average of its square.
fn strength(sound: impl Iterator<Item = f32>, long: usize) -> Vec<f32> {
    let squares: Vec<_> = sound.map(|x| x * x).collect();
    averages(&squares, long)
}

/// Without what's above about 10,000 Hz. Nobody hears the most of it, and there's more of it at a higher rate.
fn audible(sound: &[f32], rate: usize) -> impl Iterator<Item = f32> {
    let g = (std::f64::consts::PI * 10_000.0 / rate as f64).tan();
    let root = std::f64::consts::SQRT_2;
    let all = 1.0 + root * g + g * g;
    let gain = g * g / all;
    let back = [2.0 * (1.0 - g * g) / all, (1.0 - root * g + g * g) / all];
    filtered(sound, [gain, 2.0 * gain, gain], back)
}

/// Only what's around this pitch. It's the usual band-pass filter, one octave wide.
fn only(pitch: f64, sound: &[f32], rate: usize) -> impl Iterator<Item = f32> {
    let turn = std::f64::consts::TAU * pitch / rate as f64;
    let wide = turn.sin() / (2.0 * std::f64::consts::SQRT_2);
    let gain = wide / (1.0 + wide);
    let back = [2.0 * turn.cos() / (1.0 + wide), (1.0 - wide) / (1.0 + wide)];
    filtered(sound, [gain, 0.0, -gain], back)
}

/// Each sample made from the last three that came in and the last two that came out.
fn filtered(sound: &[f32], from: [f64; 3], back: [f64; 2]) -> impl Iterator<Item = f32> {
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    sound.iter().map(move |x| {
        let x = *x as f64;
        let y = from[0] * x + from[1] * x1 + from[2] * x2 + back[0] * y1 - back[1] * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        y as f32
    })
}
