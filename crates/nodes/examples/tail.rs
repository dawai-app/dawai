//! Throwaway, for #2400: what an echo costs while it dies away, second by second, against one that never heard anything.
use kit::describe::find;
use kit::engine::{Given, Runner, mix};
use kit::*;
use nodes as _;
use std::hint::black_box;

unsafe extern "C" {
    /// The processor time this process has used, in millionths of a second, as crates/players/src/helper.rs takes it.
    safe fn clock() -> std::ffi::c_long;
}

const RATE: usize = 48_000;
const BLOCKS: usize = RATE / BLOCK;
/// Silence first, so that all of the echo's memory has been written once before anything is timed.
const WARM: usize = 14;
const SECONDS: usize = 90;
const REPEATS: usize = 9;

/// 0.1 s of a low tone and noise.
fn burst(i: usize) -> f32 {
    if i >= RATE / 10 {
        return 0.0;
    }
    let noise = (mix(i as u32, 7) as f32 / u32::MAX as f32) - 0.5;
    ((i as f32 / RATE as f32 * 220.0 * std::f32::consts::TAU).sin() * 0.3 + noise * 0.4)
        * (1.0 - i as f32 / (RATE / 10) as f32)
}

struct Run {
    runner: Box<dyn Runner<1>>,
    given: Vec<Given<'static, 1>>,
    block: usize,
}

impl Run {
    fn new(feedback: f32, tone: f32) -> Self {
        let def = find("echo").unwrap();
        let given = def
            .settings
            .iter()
            .map(|s| {
                let x = match s.id {
                    "feedback" => feedback,
                    "tone" => tone,
                    _ => s.start,
                };
                Given::still(s.gets(Wide::all(x)))
            })
            .collect();
        Run {
            runner: (def.one)(SampleRate(RATE as f32)),
            given,
            block: 0,
        }
    }

    /// One second. `hears` says whether the burst comes at its start.
    fn second(&mut self, hears: bool, out: &mut impl FnMut(f32, f32)) {
        let each = 2.0 / RATE as f64;
        for b in 0..BLOCKS {
            let mut io = Io::quiet();
            if hears && b * BLOCK < RATE / 10 {
                io.sound = std::array::from_fn(|i| Stereo::both(Wide::all(burst(b * BLOCK + i))));
            }
            io.beats = (each * BLOCK as f64) as f32;
            io.song = Clock {
                beat: [(self.block * BLOCK) as f64 * each],
                each,
            };
            io.age = io.song;
            io.jumped = self.block == 0;
            io.seed([mix(0, 1)], [self.block as u32], SampleRate(RATE as f32));
            self.runner.play(black_box(&self.given), &[], &mut io);
            black_box(&io);
            for s in &io.sound {
                out(s.left.0[0], s.right.0[0]);
            }
            self.block += 1;
        }
    }
}

/// Does this processor slow down on very small numbers at all? The same sum, held at a usual size and at a tiny one.
fn control(held: f32) -> f64 {
    let (keep, add) = (black_box(0.5f32), black_box(held * 0.5));
    let mut x = black_box(held);
    let began = clock();
    for _ in 0..20_000_000 {
        x = black_box(x * keep + add);
    }
    (clock() - began) as f64 / 1000.0
}

fn main() {
    for _ in 0..3 {
        println!(
            "control: 20 million small sums took {:.1} ms at 0.001, {:.1} ms at 1e-40 (subnormal: {})",
            control(1e-3),
            control(1e-40),
            1e-40f32.is_subnormal()
        );
    }
    // The name, feedback, tone, and whether it hears the burst.
    let cases = [
        ("silence", 50.0, 5000.0, false),
        (
            "echo as it comes: feedback 50, tone 5000",
            50.0,
            5000.0,
            true,
        ),
        ("long echo: feedback 90, tone 5000", 90.0, 5000.0, true),
        (
            "long echo, tone all the way up: feedback 90, tone 20000",
            90.0,
            20000.0,
            true,
        ),
    ];
    let mut took = vec![vec![vec![0f64; REPEATS]; SECONDS]; cases.len()];
    // In turns, so that whatever else the computer does falls on all alike.
    for repeat in 0..REPEATS {
        for (c, &(_, feedback, tone, hears)) in cases.iter().enumerate() {
            let mut run = Run::new(feedback, tone);
            for _ in 0..WARM {
                run.second(false, &mut |_, _| {});
            }
            for s in 0..SECONDS {
                let began = clock();
                run.second(hears && s == 0, &mut |l, r| {
                    black_box((l, r));
                });
                took[c][s][repeat] = (clock() - began) as f64;
            }
        }
    }
    for (c, &(name, feedback, tone, hears)) in cases.iter().enumerate() {
        println!("\n## {name}");
        println!(
            "second | processor µs per second of sound: median (least..most of {REPEATS}) | times silence | loudest out, dB | subnormal samples out"
        );
        let mut run = Run::new(feedback, tone);
        for _ in 0..WARM {
            run.second(false, &mut |_, _| {});
        }
        for s in 0..SECONDS {
            let (mut loudest, mut tiny) = (0f32, 0usize);
            run.second(hears && s == 0, &mut |l, r| {
                loudest = loudest.max(l.abs()).max(r.abs());
                tiny += l.is_subnormal() as usize + r.is_subnormal() as usize;
            });
            let sorted = |c: usize| {
                let mut v = took[c][s].clone();
                v.sort_by(f64::total_cmp);
                v
            };
            let (here, quiet) = (sorted(c), sorted(0));
            let level = if loudest == 0.0 {
                "exactly 0".into()
            } else {
                format!("{:.0}", 20.0 * (loudest as f64).log10())
            };
            println!(
                "{:>2} | {:>7.0} ({:.0}..{:.0}) | {:.2} | {level} | {tiny}",
                s + 1,
                here[REPEATS / 2],
                here[0],
                here[REPEATS - 1],
                here[REPEATS / 2] / quiet[REPEATS / 2]
            );
        }
    }
}
