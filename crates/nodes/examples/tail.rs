//! Throwaway, for #2404: what nodes cost after a sound (`tail`), while music plays (`steady`), and what they sound like, for
//! comparing two builds (`sound`, `compare`).
use kit::describe::{Def, Input, Unit, find, nodes};
use kit::engine::{Given, Runner, mix};
use kit::*;
use nodes as _;
use std::hint::black_box;
use std::io::{BufReader, BufWriter, Read, Write};
use std::process::{Command, Stdio};

unsafe extern "C" {
    /// The processor time this process has used, in millionths of a second.
    safe fn clock() -> std::ffi::c_long;
}

const RATE: usize = 48_000;
const BLOCKS: usize = RATE / BLOCK;

/// What a node hears: nothing ever, 0.1 s of sound at its start and then nothing, or sound all the time.
#[derive(Clone, Copy, PartialEq)]
enum Hears {
    Nothing,
    Burst(f32),
    Always,
}

fn random(seed: u32, i: u32) -> f32 {
    mix(seed, i) as f32 / u32::MAX as f32
}

fn tone(i: usize) -> f32 {
    (i as f32 / RATE as f32 * 220.0 * std::f32::consts::TAU).sin() * 0.3
        + (random(i as u32, 7) - 0.5) * 0.4
}

struct Run<const V: usize> {
    def: &'static Def,
    runner: Box<dyn Runner<V>>,
    from: Vec<f32>,
    set: Vec<f32>,
    block: usize,
}

impl<const V: usize> Run<V> {
    fn new(def: &'static Def, runner: Box<dyn Runner<V>>, set: Vec<f32>) -> Self {
        Run {
            def,
            runner,
            from: set.clone(),
            set,
            block: 0,
        }
    }

    /// One block. `sound` gives each sample that comes in, as sound and as the trigger. `note` begins one.
    fn next<'a>(
        &mut self,
        sound: impl Fn(usize) -> f32,
        note: Option<f32>,
        held: bool,
        io: &mut Io<'a, V>,
        trigger: &'a mut Sound<V>,
    ) {
        let each = 2.0 / RATE as f64;
        *trigger = std::array::from_fn(|i| {
            let x = sound(i);
            // Each side and each voice a little different.
            let wide = Wide(std::array::from_fn(|v| x * (1.0 - 0.05 * v as f32)));
            Stereo {
                left: wide,
                right: wide * 0.8,
            }
        });
        if self.def.takes(Input::Sound) {
            io.sound = *trigger;
        }
        if self.def.takes(Input::Trigger) {
            io.trigger = Some(&*trigger);
        }
        io.beats = (each * BLOCK as f64) as f32;
        io.song = Clock {
            beat: [(self.block * BLOCK) as f64 * each; V],
            each,
        };
        io.age = io.song;
        io.pace = each;
        io.jumped = self.block == 0;
        if self.def.takes(Input::Notes) {
            let pitch = note.unwrap_or(57.0);
            io.note.number = Wide::all(pitch);
            io.note.pitch = Value::sliding(Wide::all(pitch), Wide::all(pitch));
            io.note.velocity = Wide::all(0.8);
            io.note.luck = Wide::all(0.3);
            io.note.held = if held { Which::ALL } else { Which::NONE };
            io.started = if note.is_some() {
                Which::ALL
            } else {
                Which::NONE
            };
        }
        io.seed(
            [mix(0, 1); V],
            [self.block as u32; V],
            SampleRate(RATE as f32),
        );
        let given: [Given<V>; 16] = std::array::from_fn(|k| match self.def.settings.get(k) {
            Some(s) => Given::moving(
                s.gets(Wide::all(self.from[k])),
                s.gets(Wide::all(self.set[k])),
            ),
            None => Given::still(Wide::ZERO),
        });
        self.runner
            .play(black_box(&given[..self.def.settings.len()]), &[], io);
        self.from.copy_from_slice(&self.set);
        self.block += 1;
    }

    /// One second.
    fn second(&mut self, hears: Hears, first: bool, out: &mut impl FnMut(&Io<V>)) {
        for b in 0..BLOCKS {
            let mut trigger = [Stereo::SILENCE; BLOCK];
            let mut io = Io::quiet();
            let sound = |i: usize| {
                let i = b * BLOCK + i;
                match hears {
                    Hears::Nothing => 0.0,
                    Hears::Burst(loud) if first && i < RATE / 10 => {
                        tone(i) * loud * (1.0 - i as f32 / (RATE / 10) as f32)
                    }
                    Hears::Burst(_) => 0.0,
                    Hears::Always => tone(i),
                }
            };
            let note = (b == 0 && (hears == Hears::Always || (first && hears != Hears::Nothing)))
                .then_some(45.0);
            self.next(
                sound,
                note,
                hears == Hears::Always || b < 150,
                &mut io,
                &mut trigger,
            );
            out(black_box(&io));
        }
    }
}

fn starts(def: &Def) -> Vec<f32> {
    let mut set: Vec<f32> = def.settings.iter().map(|s| s.start).collect();
    for (id, value) in def.test_with {
        let k = def.settings.iter().position(|s| s.id == *id).unwrap();
        set[k] = value();
    }
    set
}

fn with(def: &Def, more: &[(&str, f32)]) -> Vec<f32> {
    let mut set = starts(def);
    for (id, value) in more {
        let k = def.settings.iter().position(|s| s.id == *id);
        set[k.unwrap_or_else(|| panic!("{} has no {id}", def.id))] = *value;
    }
    set
}

type Case = (&'static str, &'static [(&'static str, f32)]);
/// Every node that remembers a sound or how loud one was, as it comes and where it rings the longest or works in another way.
const CASES: &[Case] = &[
    ("echo", &[("time", 0.75)]),
    ("echo", &[("time", 0.75), ("feedback", 90.0)]),
    (
        "echo",
        &[("time", 0.75), ("feedback", 90.0), ("tone", 20_000.0)],
    ),
    ("delay", &[]),
    (
        "delay",
        &[("time", 100.0), ("feedback", 90.0), ("tone", 2000.0)],
    ),
    ("chorus", &[]),
    ("chorus", &[("feedback", 90.0)]),
    ("room", &[]),
    ("room", &[("decay", 400.0)]),
    ("room", &[("decay", 5000.0), ("size", 100.0)]),
    ("phaser", &[]),
    ("phaser", &[("feedback", 90.0), ("centre", 200.0)]),
    ("phaser", &[("feedback", -60.0), ("dips", 6.0)]),
    ("filter", &[]),
    ("filter", &[("resonance", 100.0), ("cutoff", 50.0)]),
    ("filter", &[("resonance", 100.0), ("cutoff", 20.0)]),
    ("filter", &[("resonance", 90.0), ("cutoff", 30.0)]),
    ("filter", &[("resonance", 60.0), ("cutoff", 20.0)]),
    ("filter", &[("kind", 1.0), ("resonance", 60.0)]),
    ("filter", &[("kind", 2.0), ("cutoff", 8000.0)]),
    ("eq", &[]),
    (
        "eq",
        &[
            ("low_cut", 80.0),
            ("low_mid", -12.0),
            ("low_mid_width", 1.0),
        ],
    ),
    ("drive", &[]),
    ("drive", &[("tone", 3000.0), ("mix", 50.0)]),
    ("drive", &[("shape", 2.0), ("tone", 300.0)]),
    ("drive", &[("shape", 3.0), ("tone", 3000.0)]),
    ("compressor", &[]),
    ("compressor", &[("release", 1000.0), ("makeup", 6.0)]),
    ("limiter", &[]),
    ("limiter", &[("release", 800.0), ("push", 20.0)]),
    ("gate", &[]),
    ("follow", &[]),
    ("stutter", &[]),
    ("stutter", &[("fade", 10.0), ("slice", 0.03125)]),
    ("stutter", &[("fade", 60.0)]),
    ("stutter", &[("fade", 99.0), ("slice", 1.0)]),
    ("pluck", &[]),
    ("pluck", &[("decay", 20_000.0)]),
    ("kick", &[]),
    ("metal_noise", &[]),
    ("envelope", &[]),
    ("grains", &[]),
    ("sampler", &[]),
    ("noise", &[("kind", 1.0)]),
    ("noise", &[("kind", 2.0)]),
];

fn named((id, more): Case) -> String {
    let more: Vec<_> = more.iter().map(|(id, x)| format!("{id}={x}")).collect();
    format!("{id} {}", more.join(" "))
}

/// For each case, each second's time as times what it is in the one that never heard anything.
fn tail(seconds: usize, repeats: usize) {
    for &case in CASES {
        let (id, more) = case;
        let def = find(id).unwrap();
        for loud in [1.0, 1e-25] {
            let mut took = vec![[vec![], vec![]]; seconds];
            let (mut loudest, mut tiny) = (vec![0f32; seconds], vec![0usize; seconds]);
            for _ in 0..repeats {
                for (h, hears) in [Hears::Nothing, Hears::Burst(loud)].into_iter().enumerate() {
                    let mut run =
                        Run::new(def, (def.one)(SampleRate(RATE as f32)), with(def, more));
                    // So that all its memory has been written once. The stutter listens from its first sample.
                    if id != "stutter" {
                        for _ in 0..8 {
                            run.second(Hears::Nothing, false, &mut |_| {});
                        }
                    }
                    for s in 0..seconds {
                        let began = clock();
                        run.second(hears, s == 0, &mut |_| {});
                        took[s][h].push((clock() - began) as f64);
                    }
                    // Once more, unmeasured, to look at what comes out.
                    if h == 1 && tiny[0] == 0 && loudest[0] == 0.0 {
                        let mut run =
                            Run::new(def, (def.one)(SampleRate(RATE as f32)), with(def, more));
                        for s in 0..seconds {
                            run.second(hears, s == 0, &mut |io| {
                                for i in 0..BLOCK {
                                    for x in [
                                        io.sound[i].left.0[0],
                                        io.sound[i].right.0[0],
                                        io.controls[i].0[0],
                                    ] {
                                        loudest[s] = loudest[s].max(x.abs());
                                        tiny[s] += x.is_subnormal() as usize;
                                    }
                                }
                            });
                        }
                    }
                }
            }
            let middle = |v: &[f64]| {
                let mut v = v.to_vec();
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let quiet = middle(&took.iter().map(|t| middle(&t[0])).collect::<Vec<_>>());
            let times: Vec<f64> = took.iter().map(|t| middle(&t[1]) / quiet).collect();
            let most = (0..seconds)
                .max_by(|a, b| times[*a].total_cmp(&times[*b]))
                .unwrap();
            let some = [0, 1, 2, 4, 9, 19, 29, 44, 59, 89]
                .into_iter()
                .filter(|s| *s < seconds);
            let some: Vec<_> = some.map(|s| format!("{}:{:.2}", s + 1, times[s])).collect();
            let some = if times[most] > 1.3 {
                let all = times.iter().enumerate().filter(|(_, x)| **x > 1.3);
                all.map(|(s, x)| format!("{}:{x:.2}", s + 1)).collect()
            } else {
                some
            };
            let ends = (0..seconds)
                .rev()
                .find(|s| loudest[*s] != 0.0)
                .map_or(0, |s| s + 1);
            println!(
                "{}{} | {:.0} us/s | most {:.2} at {} | {} | out nonzero until s {ends}, tiny out {} | last loudest {:e}",
                if times[most] > 1.5 { "SLOW " } else { "" },
                format!("{} x{loud:e}", named(case)),
                quiet,
                times[most],
                most + 1,
                some.join(" "),
                tiny.iter().sum::<usize>(),
                loudest[seconds - 1],
            );
        }
    }
}

/// What each costs while music plays, in ns for one sample: for one voice, and for eight together.
fn steady() {
    for &case in CASES {
        let def = find(case.0).unwrap();
        fn time<const V: usize>(
            def: &'static Def,
            runner: Box<dyn Runner<V>>,
            set: Vec<f32>,
        ) -> f64 {
            let mut run = Run::new(def, runner, set);
            run.second(Hears::Always, true, &mut |_| {});
            let mut best = f64::INFINITY;
            for _ in 0..5 {
                let began = clock();
                run.second(Hears::Always, false, &mut |_| {});
                best = best.min((clock() - began) as f64);
            }
            best * 1000.0 / RATE as f64
        }
        let rate = SampleRate(RATE as f32);
        println!(
            "{}/1\t{}",
            named(case),
            time(def, (def.one)(rate), with(def, case.1))
        );
        if let Some(eight) = def.eight {
            println!(
                "{}/8\t{}",
                named(case),
                time(def, eight(rate), with(def, case.1))
            );
        }
    }
}

fn put(out: &mut impl Write, name: &str, numbers: &[f32]) {
    out.write_all(&(name.len() as u32).to_le_bytes()).unwrap();
    out.write_all(name.as_bytes()).unwrap();
    out.write_all(&(numbers.len() as u32).to_le_bytes())
        .unwrap();
    for x in numbers {
        out.write_all(&x.to_le_bytes()).unwrap();
    }
}

/// Every node with random settings that move, and sounds of every loudness that come and go.
fn sound(part: u32, parts: u32, out: &mut impl Write) {
    for def in nodes().into_iter().filter(|def| !def.holds_nodes) {
        for seed in (0..12u32).filter(|seed| seed % parts == part) {
            fn play<const V: usize>(
                def: &'static Def,
                runner: Box<dyn Runner<V>>,
                seed: u32,
            ) -> Vec<f32> {
                let any = |t: u32| -> Vec<f32> {
                    def.settings
                        .iter()
                        .enumerate()
                        .map(|(k, s)| {
                            let x = random(seed * 977 + t, k as u32 + 1);
                            let x = match s.unit {
                                _ if seed % 4 == 0 && x < 0.6 => s.start,
                                Unit::Choice | Unit::Switch | Unit::Count => {
                                    (s.lowest + x * (s.highest - s.lowest)).round()
                                }
                                _ if s.lowest > 0.0 => s.lowest * (s.highest / s.lowest).powf(x),
                                _ => s.lowest + x * (s.highest - s.lowest),
                            };
                            x.clamp(s.lowest, s.highest)
                        })
                        .collect()
                };
                let mut run = Run::new(def, runner, any(0));
                let mut all = vec![];
                // 24 parts of a quarter of a second. Settings move at the start of some, and two in three are silent.
                for part in 0..24u32 {
                    if random(seed, part + 500) < 0.3 {
                        run.set = any(part + 1);
                    }
                    // From full level down to -240 dB.
                    let loud = 10f32.powf(-12.0 * random(seed, part + 900).powi(2));
                    let plays = part % 3 == 0;
                    for b in 0..BLOCKS / 4 {
                        let mut trigger = [Stereo::SILENCE; BLOCK];
                        let mut io = Io::quiet();
                        let note =
                            (b == 0 && plays).then_some(36.0 + (random(seed, part) * 40.0).floor());
                        let sound = |i: usize| {
                            if plays {
                                tone(b * BLOCK + i) * loud * 3.0
                            } else {
                                0.0
                            }
                        };
                        run.next(sound, note, plays, &mut io, &mut trigger);
                        for i in 0..BLOCK {
                            for v in [0, V - 1] {
                                all.extend([
                                    io.sound[i].left.0[v],
                                    io.sound[i].right.0[v],
                                    io.controls[i].0[v],
                                ]);
                            }
                        }
                    }
                }
                all
            }
            let rate = SampleRate(if seed % 3 == 2 { 44_100.0 } else { 48_000.0 });
            put(out, def.id, &play(def, (def.one)(rate), seed));
            if let Some(eight) = def.eight {
                put(
                    out,
                    &format!("{} x8", def.id),
                    &play(def, eight(rate), seed),
                );
            }
        }
    }
}

/// Runs two programs that write `put`s, and says where they differ.
fn compare(one: &str, other: &str) {
    let mut sides = [one, other].map(|command| {
        let went = Command::new("sh")
            .args(["-c", command])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        BufReader::with_capacity(1 << 20, went.stdout.unwrap())
    });
    fn four(from: &mut impl Read) -> Option<u32> {
        let mut four = [0; 4];
        from.read_exact(&mut four).ok()?;
        Some(u32::from_le_bytes(four))
    }
    #[derive(Default, Clone)]
    struct Of {
        all: usize,
        differ: usize,
        most: f32,
        by: f32,
        sounds: f32,
    }
    let mut found: Vec<(String, Of)> = vec![];
    loop {
        let read = sides.each_mut().map(|side| {
            let long = four(side)?;
            let mut name = vec![0; long as usize];
            side.read_exact(&mut name).unwrap();
            let many = four(side).unwrap();
            let mut bytes = vec![0; many as usize * 4];
            side.read_exact(&mut bytes).unwrap();
            let numbers: Vec<f32> = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|x| f32::from_le_bytes(*x))
                .collect();
            Some((String::from_utf8(name).unwrap(), numbers))
        });
        let ((name, a), (same, b)) = match read {
            [Some(one), Some(other)] => (one, other),
            [None, None] => break,
            _ => panic!("one of them stopped sooner"),
        };
        assert_eq!((&name, a.len()), (&same, b.len()));
        if found.last().is_none_or(|(last, _)| *last != name) {
            found.push((name, Of::default()));
        }
        let of = &mut found.last_mut().unwrap().1;
        for (a, b) in a.iter().zip(&b) {
            of.all += 1;
            of.sounds = of.sounds.max(a.abs());
            if a != b && !(a.is_nan() && b.is_nan()) {
                of.differ += 1;
                let by = (a - b).abs();
                of.by = if by.is_nan() {
                    f32::INFINITY
                } else {
                    of.by.max(by)
                };
                of.most = of.most.max(a.abs().max(b.abs()));
            }
        }
    }
    assert!(!found.is_empty(), "nothing was compared");
    for (name, of) in found {
        let too_much = if of.by > 1e-15 { "TOO MUCH " } else { "" };
        println!(
            "{too_much}{name}: {} of {} differ, by {:e} at most, where the sound is {:e} at most (loudest of all {:.2})",
            of.differ, of.all, of.by, of.most, of.sounds
        );
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["tail", seconds, repeats] => tail(seconds.parse().unwrap(), repeats.parse().unwrap()),
        ["steady"] => steady(),
        ["sound", part, parts] => sound(
            part.parse().unwrap(),
            parts.parse().unwrap(),
            &mut BufWriter::with_capacity(1 << 20, std::io::stdout().lock()),
        ),
        ["compare", one, other] => compare(one, other),
        _ => panic!("tail <seconds> <repeats>, steady, sound, or compare <command> <command>"),
    }
}
