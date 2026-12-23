//! Whether a node sounds the same at two sample rates. Only pitch, length and level are compared: no two rates
//! give the same samples.
use super::{base, music, play};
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
/// a short fade. Longer moments show a small change while it's loud, such as a compressor's attack. Each pitch is compared over longer: at one moment in a reverb's tail it can be far louder or quieter only
/// because its echoes add up differently. A number that's shown comes only once in each block.
const MOMENTS: usize = 400;
const LOUD: usize = 100;
const PITCHED: usize = 5;
const CONTROLS: usize = 100;
const SHOWS: usize = 25;

/// What two plays may differ by, and it's still down to the rate itself. `LOUDER` is a share of the loudest, the two
/// before it are in dB, and the last is in seconds. The nodes in `rules_notice.rs` that go by their rate come nowhere near, but for the reverb: 4 dB at a moment.
const AT_A_MOMENT: f32 = 6.0;
const AT_A_PITCH: f32 = 3.0;
const LOUDER: f32 = 0.1;
const CONTROL: f32 = 0.15;
const SHOWN: f32 = 0.1;
const FINISHED: f32 = 0.02;

/// Noise is spread over all the pitches there are, so at twice the rate there's 3 dB less at each: as much again.
const NOISE: f32 = 1.0;

pub fn it_sounds_the_same_at_another_rate(def: &Def) {
    for (when, setup) in setups(def) {
        let [usual, other] =
            RATES.map(|rate| Outline::of(&play(&setup.rate(rate as f64), BEATS), def, rate));
        let mut apart = usual.apart(&other);
        if apart.iter().all(|apart| apart.by <= 1.0) {
            continue;
        }
        // A node that uses random numbers gets others at another rate. So it may differ by what they change: hardly more
        // when they're only a trace in its sound, and by all that noise does when they're most of it.
        let again = Outline::of(&play(&setup.other_random(), BEATS), def, RATES[0]);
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
            moments: sides.map(|side| strength(side.iter().copied(), rate / MOMENTS)),
            pitches: sides
                .map(|side| PITCHES.map(|pitch| strength(only(pitch, side, rate), rate / PITCHED))),
            control: averages(&heard.control, rate / CONTROLS),
            shown: shown.collect(),
            finished: heard.finished.map(|sample| sample as f32 / rate as f32),
        }
    }

    /// Always as many, in the same order, for one node.
    fn apart(&self, other: &Outline) -> Vec<Apart> {
        let (mut moment, mut loud, mut pitched) = (Apart::none(), Apart::none(), Apart::none());
        for (side, (a, b)) in self.moments.iter().zip(&other.moments).enumerate() {
            // 40 dB below the loudest, nobody hears a difference. Nor in what's all but silent.
            let floor = a.iter().chain(b).fold(0f32, |a, b| a.max(*b)) * 1e-4 + 1e-9;
            let db = |a: f32, b: f32| 10.0 * ((b + floor) / (a + floor)).log10();
            for (t, (a, b)) in a.iter().zip(b).enumerate() {
                moment.or(db(*a, *b), AT_A_MOMENT, |by| {
                    format!("{} at {}", louder(by), seconds(t, MOMENTS))
                });
            }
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
        for (t, (a, b)) in self.control.iter().zip(&other.control).enumerate() {
            control.or(b - a, CONTROL, |_| {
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
        // Never is as good as at the end of the test, which is where the test recording ends too.
        let [a, b] = [self, other].map(|outline| outline.finished.unwrap_or(END));
        finished.or(b - a, FINISHED, |_| {
            let [when, not] = [other, self].map(|outline| match outline.finished {
                Some(x) => format!("after {x:.2} s"),
                None => "never".into(),
            });
            format!("it says it has finished {when}, not {not}")
        });
        vec![moment, loud, pitched, control, shown, finished]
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

/// Only what's around this pitch. It's the usual band-pass filter, one octave wide.
fn only(pitch: f64, sound: &[f32], rate: usize) -> impl Iterator<Item = f32> {
    let turn = std::f64::consts::TAU * pitch / rate as f64;
    let wide = turn.sin() / (2.0 * std::f64::consts::SQRT_2);
    let (gain, back, back2) = (
        wide / (1.0 + wide),
        2.0 * turn.cos() / (1.0 + wide),
        (1.0 - wide) / (1.0 + wide),
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    sound.iter().map(move |x| {
        let x = *x as f64;
        let y = gain * (x - x2) + back * y1 - back2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        y as f32
    })
}
