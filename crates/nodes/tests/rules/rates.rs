//! Whether a node sounds the same at two sample rates. Only pitch, length and level are compared, a hundredth of a
//! second at a time: no two rates give the same samples.
use super::{base, play};
use kit::describe::{Def, Input, Moves, Setting, Unit};
use kit::*;

/// The usual rate, and one that a Mac can also be set to. At twice the rate, a node that takes no notice is an octave
/// or half its length out. 44,100 is only 8 % away, which is much harder to hear.
const RATES: [usize; 2] = [48_000, 96_000];

/// Where sound is measured, each with half an octave to either side. Higher than this, the rate itself makes a
/// difference.
const PITCHES: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

/// How long each measured piece is, in parts of a second. It's a whole number of blocks at both rates.
const PIECES: usize = 100;

/// How many pieces each pitch is compared over: a fifth of a second.
const LONG: usize = 20;

/// What two plays may differ by, and it's still down to the rate itself.
const DB: f32 = 3.0;
const CONTROL: f32 = 0.15;
const SHOWN: f32 = 0.1;
const FINISHED: f32 = 0.02;

/// Noise is spread over all the pitches there are, so at twice the rate there's 3 dB less at each: as much again.
const NOISE: f32 = 1.0;

pub fn it_sounds_the_same_at_another_rate(def: &Def) {
    for (when, setup) in setups(def) {
        let [usual, other] =
            RATES.map(|rate| Outline::of(&play(&setup.rate(rate as f64), 2.0), def, rate));
        let mut apart = usual.apart(&other);
        if apart.iter().all(|apart| apart.by <= 1.0) {
            continue;
        }
        // A node that uses random numbers gets others at another rate. So it may differ by what they change: hardly more
        // when they're only a trace in its sound, and by all that noise does when they're most of it.
        let again = Outline::of(&play(&setup.other_random(), 2.0), def, RATES[0]);
        for (apart, by_chance) in apart.iter_mut().zip(usual.apart(&again)) {
            if by_chance.by > 0.0 {
                apart.by /= 1.0 + 2.0 * by_chance.by + (10.0 * by_chance.by).min(NOISE);
            }
        }
        if let Some(most) = apart
            .iter()
            .filter(|apart| apart.by > 1.0)
            .max_by(|a, b| a.by.total_cmp(&b.by))
        {
            panic!(
                "it sounds different at another sample rate{when}: {}. Work out every length, speed and pitch from the rate that `new` is given, and never from a number of samples",
                most.what
            );
        }
    }
}

/// What to try, and when that is, in words. Each setting goes from low to high while it plays, so that whatever takes
/// time to follow it is heard too. A setting that needs others to be heard has them in `test_with`, or
/// `every_setting_matters` would have said so.
fn setups(def: &Def) -> Vec<(String, Try)> {
    // One voice is enough, and quicker: another rule says it's like one of eight.
    let base = base(def).alone();
    let mut setups = vec![(String::new(), base.clone())];
    if def.takes(Input::Trigger) {
        setups.push((" with a trigger".into(), base.trigger(1.0)));
    }
    for s in def.settings {
        for (from, to) in pairs(s) {
            let moving = base.set(s.id, from).then(0.5, s.id, to);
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
    /// How strong each pitch is on each side, in each piece.
    pitches: Vec<Vec<f32>>,
    /// The average of what a control gave, in each piece.
    control: Vec<f32>,
    /// The same for each number it shows, as a part of its range.
    shown: Vec<(&'static str, Vec<f32>)>,
    /// When it said it had nothing left to play, in seconds.
    finished: Option<f32>,
}

/// How far apart two outlines are in one way. `by` is 1 at the most that the rate itself may change.
struct Apart {
    by: f32,
    what: String,
}

impl Outline {
    fn of(heard: &Heard, def: &Def, rate: usize) -> Self {
        let piece = rate / PIECES;
        let mut pitches = vec![];
        for side in [&heard.sound, &heard.right] {
            pitches.extend(PITCHES.map(|pitch| strength(side, pitch, rate)));
        }
        let shown = def.shows.iter().enumerate().map(|(i, show)| {
            let numbers: Vec<_> = heard
                .all_shown
                .iter()
                .map(|all| show.place(all[i]))
                .collect();
            // Longer pieces than for sound, because it's only one number for each block.
            (show.id, averages(&numbers, 4 * piece / BLOCK))
        });
        Outline {
            pitches,
            control: averages(&heard.control, piece),
            shown: shown.collect(),
            finished: heard.finished.map(|sample| sample as f32 / rate as f32),
        }
    }

    fn sides(&self) -> impl Iterator<Item = &[Vec<f32>]> {
        self.pitches.chunks(PITCHES.len())
    }

    /// Always as many, in the same order, for one node.
    fn apart(&self, other: &Outline) -> Vec<Apart> {
        let loudest = |outline: &Outline| {
            outline
                .pitches
                .iter()
                .flatten()
                .fold(0f32, |a, b| a.max(*b))
        };
        // 45 dB below the loudest piece, nobody hears a difference. Nor in what's all but silent.
        let floor = (loudest(self).max(loudest(other)) * 10f32.powf(-4.5)).max(1e-9);
        let db = |a: f32, b: f32| 10.0 * ((b + floor) / (a + floor)).log10();
        // Every pitch together at each moment, for how long things last. Then each pitch over a longer time: at one
        // moment in a reverb's tail it can be far louder or quieter only because its echoes add up differently.
        let (mut moment, mut pitch) = (Apart::none(), Apart::none());
        for (a, b) in self.sides().zip(other.sides()) {
            for (t, (a, b)) in together(a).iter().zip(&together(b)).enumerate() {
                moment.or(db(*a, *b), DB, |by| {
                    format!("{} at {}", louder(by), seconds(t, 1))
                });
            }
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                for (t, (a, b)) in averages(a, LONG).iter().zip(&averages(b, LONG)).enumerate() {
                    pitch.or(db(*a, *b), DB, |by| {
                        format!(
                            "{} around {} Hz at {}",
                            louder(by),
                            PITCHES[i],
                            seconds(t, LONG)
                        )
                    });
                }
            }
        }
        let mut control = Apart::none();
        for (t, (a, b)) in self.control.iter().zip(&other.control).enumerate() {
            control.or(b - a, CONTROL, |_| {
                format!("at {} it gives {b:.2}, not {a:.2}", seconds(t, 1))
            });
        }
        let mut shown = Apart::none();
        for ((id, a), (_, b)) in self.shown.iter().zip(&other.shown) {
            for (t, (a, b)) in a.iter().zip(b).enumerate() {
                shown.or(b - a, SHOWN, |by| {
                    format!(
                        "{id} is {:.0} % of its range away at {}",
                        by.abs() * 100.0,
                        seconds(t, 4)
                    )
                });
            }
        }
        let mut finished = Apart::none();
        let never = 2.0; // later than any test
        let (a, b) = (
            self.finished.unwrap_or(never),
            other.finished.unwrap_or(never),
        );
        finished.or(b - a, FINISHED, |_| {
            let when = |x| {
                if x == never {
                    "never".into()
                } else {
                    format!("after {x:.2} s")
                }
            };
            format!("it says it has finished {}, not {}", when(b), when(a))
        });
        vec![moment, pitch, control, shown, finished]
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

fn seconds(piece: usize, long: usize) -> String {
    format!("{:.2} s", (piece * long) as f32 / PIECES as f32)
}

fn together(pitches: &[Vec<f32>]) -> Vec<f32> {
    (0..pitches[0].len())
        .map(|t| pitches.iter().map(|pitch| pitch[t]).sum())
        .collect()
}

fn averages(numbers: &[f32], long: usize) -> Vec<f32> {
    let average = |piece: &[f32]| piece.iter().sum::<f32>() / piece.len() as f32;
    numbers.chunks_exact(long).map(average).collect()
}

/// How strong the sound is around one pitch, in each piece. It's the usual band-pass filter, one octave wide.
fn strength(sound: &[f32], pitch: f64, rate: usize) -> Vec<f32> {
    let turn = std::f64::consts::TAU * pitch / rate as f64;
    let wide = turn.sin() / (2.0 * std::f64::consts::SQRT_2);
    let (gain, back, back2) = (
        wide / (1.0 + wide),
        2.0 * turn.cos() / (1.0 + wide),
        (1.0 - wide) / (1.0 + wide),
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    let mut piece = |piece: &[f32]| {
        let mut sum = 0.0;
        for x in piece {
            let x = *x as f64;
            let y = gain * (x - x2) + back * y1 - back2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            sum += y * y;
        }
        (sum / piece.len() as f64) as f32
    };
    sound.chunks_exact(rate / PIECES).map(&mut piece).collect()
}
