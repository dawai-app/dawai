//! A bass and chords on dawai's real saw, envelope and filter, with drums and a bell on
//! its real sampler, and its limiter at the end. Only made to be heard, so it lives on a branch of its own.
//! `cargo run --release -p engine --example first_instruments -- first-instruments.wav`
//!
//! The engine can't run a Notes box yet, so `demo_part` stands in for one: it plays the notes below on eight voices of
//! the real nodes, and `demo_drum` for one around the sampler. The recordings are made here in code.
#![allow(clippy::needless_range_loop)] // as nodes are written
use engine::*;
use kit::describe::find;
use nodes as _;
use std::io::Write;
use time::*;

const BPM: f64 = 104.0;
const BARS: i64 = 10;

/// A note: when it starts and how long it's held, in sixteenths, its key, and how hard it's played.
type Played = (i64, f64, f32, f32);

fn chords() -> Vec<Played> {
    let each = [
        [53.0, 57.0, 60.0, 64.0], // D minor 9
        [53.0, 57.0, 59.0, 64.0], // G 13
        [52.0, 55.0, 59.0, 62.0], // C major 9
        [52.0, 55.0, 59.0, 60.0], // A minor 9
    ];
    let mut all = vec![];
    for bar in 0..BARS - 1 {
        let hits: &[(i64, f64, f32)] = match bar {
            0 | 1 => &[(0, 14.0, 0.7)],
            _ if bar % 2 == 0 => &[
                (0, 3.0, 0.9),
                (3, 1.0, 0.5),
                (6, 3.5, 0.8),
                (11, 1.0, 0.5),
                (14, 1.5, 0.7),
            ],
            _ => &[(0, 2.0, 0.9), (6, 5.0, 0.8), (12, 1.0, 0.5), (13, 2.5, 0.7)],
        };
        for (step, long, hard) in hits {
            all.extend(each[(bar % 4) as usize].map(|key| (bar * 16 + step, *long, key, *hard)));
        }
    }
    all.extend([50.0, 53.0, 57.0, 60.0, 64.0].map(|key| ((BARS - 1) * 16, 12.0, key, 0.9)));
    all
}

fn bass() -> Vec<Played> {
    let roots = [38.0, 31.0, 36.0, 33.0];
    let mut all = vec![];
    for bar in 2..BARS - 1 {
        let (root, next) = (roots[(bar % 4) as usize], roots[((bar + 1) % 4) as usize]);
        for (step, long, key, hard) in [
            (0, 2.5, root, 1.0),
            (3, 0.8, root, 0.6),
            (6, 1.5, root + 12.0, 0.8),
            (8, 1.0, root, 0.9),
            (10, 1.6, root + 7.0, 0.8),
            (13, 0.7, root + 12.0, 0.6),
            (14, 1.6, next + if next > root { -1.0 } else { 1.0 }, 0.8),
        ] {
            all.push((bar * 16 + step, long, key, hard));
        }
    }
    all.push(((BARS - 1) * 16, 12.0, 26.0, 1.0));
    all
}

fn drum(which: usize) -> Vec<Played> {
    if which == 3 {
        // The bell: one recording, at many pitches.
        let tune = [
            (0, 76.0, 1.0),
            (3, 74.0, 0.6),
            (6, 72.0, 0.8),
            (11, 69.0, 0.5),
            (16, 71.0, 0.9),
            (22, 76.0, 0.6),
            (27, 74.0, 0.5),
            (32, 79.0, 1.0),
            (35, 76.0, 0.6),
            (38, 74.0, 0.8),
            (43, 71.0, 0.5),
            (48, 72.0, 0.9),
            (54, 76.0, 0.6),
            (56, 81.0, 0.7),
        ];
        let notes = |bar: i64| tune.map(|(step, key, hard)| (bar * 16 + step, 1.0, key, hard));
        let mut all = notes(4).to_vec();
        all.extend(notes(8).into_iter().take_while(|n| n.0 < (BARS - 1) * 16));
        all.push(((BARS - 1) * 16, 1.0, 81.0, 0.8));
        return all;
    }
    let mut all = vec![];
    let mut hit = |step, hard| all.push((step, 1.0, 60.0, hard));
    for bar in 0..BARS - 1 {
        let steps: &[(i64, f32)] = match (which, bar) {
            (0, 4..) => &[(0, 1.0), (7, 0.7), (10, 0.9)],
            (0, 2..) => &[(0, 0.8), (10, 0.7)],
            (1, 7) => &[(4, 1.0), (12, 1.0), (14, 0.5), (15, 0.7)],
            (1, 4..) => &[(4, 1.0), (12, 1.0), (15, 0.25)],
            (2, 4..) => &[
                (0, 0.6),
                (2, 1.0),
                (3, 0.3),
                (4, 0.5),
                (6, 1.0),
                (7, 0.35),
                (8, 0.6),
                (10, 1.0),
                (12, 0.5),
                (14, 1.0),
                (15, 0.5),
            ],
            (2, 2..) => &[(2, 0.7), (6, 0.7), (10, 0.7), (14, 0.7)],
            _ => &[],
        };
        for (step, hard) in steps {
            hit(bar * 16 + step, *hard);
        }
    }
    if which < 2 {
        hit((BARS - 1) * 16, 1.0);
    }
    all
}

/// The drums: a kick, a snare and a hat, each made from tones and noise.
fn recording(which: usize) -> Vec<f32> {
    let long = [0.45, 0.3, 0.09, 1.6][which];
    let (mut turn, mut low, mut lower) = (0f32, 0f32, 0f32);
    let count = (long * 48_000.0) as u32;
    (0..count)
        .map(|i| {
            let t = i as f32 / 48_000.0;
            let noise = kit::engine::mix(which as u32 + 1, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += (noise - low) * 0.5;
            let high = noise - low;
            lower += (high - lower) * 0.5;
            let hz = [
                48.0 + 140.0 * (-t * 40.0).exp() + 500.0 * (-t * 350.0).exp(),
                185.0 + 60.0 * (-t * 60.0).exp(),
                0.0,
                0.0,
            ][which];
            turn = (turn + hz / 48_000.0).fract();
            let tone = (turn * kit::TAU).sin();
            if which == 3 {
                // A C4: a tone that a higher one shakes, which rings and dulls like a struck bar.
                let turn = t * 261.625_57 * kit::TAU;
                let shake = (turn * 3.5).sin() * 1.6 * (-t * 7.0).exp();
                let ring = (turn + shake).sin() * (-t * 4.0).exp()
                    + (turn * 4.0).sin() * 0.25 * (-t * 14.0).exp();
                return ring * 0.6 * (t * 1500.0).min(1.0) * ((long - t) * 20.0).min(1.0);
            }
            let x = match which {
                0 => (tone * 1.6).tanh() * (-t * 9.0).exp(),
                1 => tone * 0.5 * (-t * 24.0).exp() + high * 0.9 * (-t * 17.0).exp(),
                _ => (high - lower) * (-t * 45.0).exp(),
            };
            x * (t * 3000.0).min(1.0) * ((long - t) * 200.0).min(1.0)
        })
        .collect()
}

/// The real sampler, with eight voices, playing one of the recordings above.
mod drum {
    use kit::describe::find;
    use kit::engine::{Cell, Given, Row, Runner};
    use kit::*;
    node! {
        id: "demo_drum", name: "Drum", about: "Plays one recording on the real sampler.", takes: [], gives: Sound, runs: Once,
        settings: { which: Count(0.0..3.0) = 0.0, "Kick, snare, hat or bell."; }
    }
    pub struct State<const V: usize> {
        all: Vec<(Vec<super::Played>, Audio)>,
        sampler: Box<dyn Runner<8>>,
        next: usize,
        /// The key each voice plays, and how hard.
        keys: Wide<8>,
        hard: Wide<8>,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            let audio = |which| Audio {
                rate: 48_000.0,
                root: 60.0,
                beats: None,
                loops: None,
                sound: super::recording(which)
                    .into_iter()
                    .map(|x| [x; 2])
                    .collect(),
            };
            State {
                all: (0..4)
                    .map(|which| (super::drum(which), audio(which)))
                    .collect(),
                sampler: (find("sampler").unwrap().eight.unwrap())(rate),
                next: 0,
                keys: Wide::all(60.0),
                hard: Wide::ZERO,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let (hits, audio) = &self.all[set.which.end().0[0] as usize];
            let end = io.song.beat[0] + io.song.each * BLOCK as f64;
            let mut started = Which::NONE;
            while let Some((step, _, key, hard)) =
                hits.get(self.next).filter(|n| (n.0 as f64) / 4.0 < end)
            {
                let v = self.next % 8;
                (self.keys.0[v], self.hard.0[v], started.0[v]) = (*key, *hard, true);
                let _ = step;
                self.next += 1;
            }
            self.sampler.clear_voices(started);
            let mut played = Io::<8>::quiet();
            played.note.number = self.keys;
            played.note.pitch = Value::sliding(self.keys, self.keys);
            played.note.held = Which::ALL;
            played.started = started;
            let def = find("sampler").unwrap();
            let mut given = [Given::still(Wide::ZERO); 3];
            for (given, s) in given.iter_mut().zip(def.settings) {
                *given = Given::still(s.gets(Wide::all(s.start)));
            }
            let mut values = [Cell::Number(0.0); 5];
            for (value, s) in values.iter_mut().zip(def.list.as_ref().unwrap().each) {
                *value = if s.id == "sample" {
                    Cell::Sample(Some(audio))
                } else {
                    Cell::Number(s.start)
                };
            }
            self.sampler.play(
                &given,
                &[Row {
                    id: 1,
                    values: &values,
                }],
                &mut played,
            );
            for i in 0..BLOCK {
                let x = played.sound[i] * self.hard;
                io.sound[i] = Stereo {
                    left: Wide::all(x.left.0.iter().sum()),
                    right: Wide::all(x.right.0.iter().sum()),
                };
            }
        }
    }
}

/// Eight voices of real nodes: two saws a little apart, a filter that an envelope opens, and an envelope for loudness.
mod part {
    use kit::describe::find;
    use kit::engine::{Given, Runner};
    use kit::*;
    node! {
        id: "demo_part", name: "Part", about: "Plays notes on real nodes.", takes: [], gives: Sound, runs: Once,
        settings: {
            which: Count(0.0..1.0) = 0.0, "The bass or the chords.";
            cutoff: Hz(20.0..20000.0) = 300.0, "Where the filter begins.";
            opens: Semitones(0.0..96.0) = 30.0, "How far the envelope opens it.";
            resonance: Percent(0.0..100.0) = 25.0, "How much it rings.";
            apart: Semitones(0.0..1.0) = 0.1, "How far apart the saws are.";
            decay: Ms(1.0..5000.0) = 250.0, "How quickly the filter shuts.";
            stays: Percent(0.0..100.0) = 20.0, "How far open it stays.";
            attack: Ms(0.1..5000.0) = 2.0, "How long it takes to rise.";
            release: Ms(1.0..5000.0) = 120.0, "How long it takes to fade.";
        }
    }
    const VOICES: usize = 8;
    struct Real {
        id: &'static str,
        run: Box<dyn Runner<VOICES>>,
    }
    impl Real {
        fn new(id: &'static str, rate: SampleRate) -> Self {
            Real {
                id,
                run: (find(id).unwrap().eight.unwrap())(rate),
            }
        }
        /// One block, with every setting where it starts but for these.
        fn play(
            &mut self,
            set: &[(&str, f32)],
            every: Option<&[Wide<VOICES>; BLOCK]>,
            io: &mut Io<VOICES>,
        ) {
            let all = find(self.id).unwrap().settings;
            let mut given = [Given::still(Wide::ZERO); 8];
            for (given, s) in given.iter_mut().zip(all) {
                let x = set.iter().find(|x| x.0 == s.id).map_or(s.start, |x| x.1);
                *given = Given::still(s.gets(Wide::all(x)));
                if s.id == "cutoff" {
                    given.every = every;
                }
            }
            self.run.play(&given[..all.len()], &[], io);
        }
    }
    #[derive(Clone, Copy)]
    struct Voice {
        /// In beats.
        start: f64,
        end: f64,
        key: f32,
        hard: f32,
        luck: f32,
    }
    pub struct State<const V: usize> {
        rate: SampleRate,
        parts: [Vec<super::Played>; 2],
        saws: [Real; 2],
        filter: Real,
        opening: Real,
        loudness: Real,
        voices: [Voice; VOICES],
        next: usize,
        blocks: u32,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            let silent = Voice {
                start: 0.0,
                end: -9.0,
                key: 60.0,
                hard: 0.0,
                luck: 0.0,
            };
            State {
                rate,
                parts: [super::bass(), super::chords()],
                saws: ["saw"; 2].map(|id| Real::new(id, rate)),
                filter: Real::new("filter", rate),
                opening: Real::new("envelope", rate),
                loudness: Real::new("envelope", rate),
                voices: [silent; VOICES],
                next: 0,
                blocks: 0,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let (beat, each) = (io.song.beat[0], io.song.each);
            let get = |x: &Value<V>| x.end().0[0];
            let part = &self.parts[get(&set.which) as usize];
            let mut started = Which::NONE;
            while let Some((step, long, key, hard)) = part
                .get(self.next)
                .filter(|n| n.0 as f64 / 4.0 < beat + each * BLOCK as f64)
            {
                // Whichever was let go longest ago.
                let free = (0..VOICES)
                    .min_by(|a, b| self.voices[*a].end.total_cmp(&self.voices[*b].end))
                    .unwrap();
                let start = *step as f64 / 4.0;
                let luck = kit::engine::mix(5, self.next as u32) as f32 / u32::MAX as f32;
                self.voices[free] = Voice {
                    start,
                    end: start + long / 4.0,
                    key: *key,
                    hard: *hard,
                    luck,
                };
                started.0[free] = true;
                self.next += 1;
            }
            self.blocks += 1;
            let voices = self.voices;
            let fresh = |n: u32| {
                let mut io = Io::<VOICES>::quiet();
                let each_voice = |f: fn(&Voice) -> f32| Wide(voices.each_ref().map(f));
                io.note.number = each_voice(|v| v.key);
                io.note.pitch = Value::sliding(io.note.number, io.note.number);
                io.note.velocity = each_voice(|v| v.hard);
                io.note.held = Which(voices.map(|v| beat < v.end));
                io.note.luck = (each_voice(|v| v.luck) + n as f32 * 0.37).fract();
                io.started = started;
                io.beats = (each * BLOCK as f64) as f32;
                io.age = Clock {
                    beat: voices.map(|v| (beat - v.start).max(0.0)),
                    each,
                };
                io.song = Clock {
                    beat: [beat; VOICES],
                    each,
                };
                io
            };
            for real in self.saws.iter_mut().chain([
                &mut self.filter,
                &mut self.opening,
                &mut self.loudness,
            ]) {
                real.run.clear_voices(started);
            }
            let mut opening = fresh(0);
            self.opening.play(
                &[
                    ("attack", 1.0),
                    ("decay", get(&set.decay)),
                    ("sustain", get(&set.stays)),
                    ("release", get(&set.release)),
                ],
                None,
                &mut opening,
            );
            let mut loudness = fresh(0);
            self.loudness.play(
                &[
                    ("attack", get(&set.attack)),
                    ("decay", 1500.0),
                    ("sustain", 70.0),
                    ("release", get(&set.release)),
                ],
                None,
                &mut loudness,
            );
            let hard = opening.note.velocity;
            let cutoff = std::array::from_fn(|i| {
                let up = opening.controls[i] * get(&set.opens) * (hard * 0.5 + 0.5);
                ((up / 12.0).pow2() * set.cutoff.at(i).0[0]).min(20_000.0)
            });
            let mut sound = fresh(0);
            for (n, saw) in self.saws.iter_mut().enumerate() {
                let mut one = fresh(n as u32);
                let side = n as f32 * 2.0 - 1.0;
                saw.play(&[("tune", side * get(&set.apart) / 2.0)], None, &mut one);
                for i in 0..BLOCK {
                    // The bass is in the middle, and the chords have a saw to each side.
                    let wide = if get(&set.which) > 0.5 { 0.7 } else { 0.0 };
                    let x = one.sound[i].left;
                    sound.sound[i] = sound.sound[i]
                        + Stereo {
                            left: x * (1.0 - side * wide),
                            right: x * (1.0 + side * wide),
                        };
                }
            }
            self.filter.play(
                &[("resonance", get(&set.resonance))],
                Some(&cutoff),
                &mut sound,
            );
            for i in 0..BLOCK {
                let x = sound.sound[i] * (loudness.controls[i] * hard * 0.5);
                io.sound[i] = Stereo {
                    left: Wide::all(x.left.0.iter().sum()),
                    right: Wide::all(x.right.0.iter().sum()),
                };
            }
            let _ = self.rate;
        }
    }
}

const STEP: i64 = TICKS_PER_QUARTER / 4;

fn line(points: &[(i64, f32)]) -> Set {
    let points = points.iter().map(|&(bar, value)| Point {
        at: Ticks(bar * 16 * STEP),
        value,
        then: Then::Line,
    });
    Set::Curve(Curve {
        points: points.collect(),
    })
}

#[derive(Default)]
struct Patch {
    tracks: Vec<Track>,
    cables: Vec<Cable>,
    nodes: u64,
}

impl Patch {
    fn node(&mut self, is: &str, set: Vec<(&'static str, Set)>) -> NodeId {
        self.nodes += 1;
        let id = NodeId(self.nodes);
        let node = plan::Node {
            set,
            ..plan::Node::new(id, find(is).unwrap())
        };
        self.tracks.last_mut().unwrap().nodes.push(node);
        id
    }
    fn cable(&mut self, from: NodeId, to: NodeId, into: Goes) {
        let id = CableId(self.cables.len() as u64 + 1);
        self.cables.push(Cable { id, from, to, into });
    }
    fn chain(&mut self, nodes: &[NodeId]) {
        for pair in nodes.windows(2) {
            self.cable(pair[0], pair[1], Goes::Sound);
        }
    }
}

fn main() {
    let still = Set::Still;
    let mut p = Patch::default();

    p.tracks.push(Track::default()); // the final mix
    let mix = p.node("in", vec![]);
    let out = p.node("level", vec![]);
    let limiter = p.node("limiter", vec![("push", still(1.0))]);
    p.chain(&[mix, limiter, out]);

    p.tracks.push(Track::default()); // drums
    let mut drums = vec![];
    for (which, level, pan) in [
        (0.0, -3.0, 0.0),
        (1.0, -6.0, -8.0),
        (2.0, -9.0, 25.0),
        (3.0, -12.0, -20.0),
    ] {
        let drum = p.node("demo_drum", vec![("which", still(which))]);
        let level = p.node("level", vec![("level", still(level)), ("pan", still(pan))]);
        p.chain(&[drum, level, mix]);
        drums.push(drum);
    }
    let duck = |threshold, ratio, release| {
        vec![
            ("threshold", still(threshold)),
            ("ratio", still(ratio)),
            ("attack", still(3.0)),
            ("release", still(release)),
        ]
    };

    p.tracks.push(Track::default()); // bass
    let bass = p.node(
        "demo_part",
        vec![
            ("which", still(0.0)),
            (
                "cutoff",
                line(&[(0, 90.0), (4, 120.0), (8, 220.0), (9, 110.0)]),
            ),
            ("opens", still(38.0)),
            ("resonance", still(45.0)),
            ("apart", still(0.08)),
            ("decay", still(260.0)),
            ("stays", still(15.0)),
            ("release", still(70.0)),
        ],
    );
    let bass_duck = p.node("compressor", duck(-24.0, 3.0, 110.0));
    let bass_level = p.node("level", vec![("level", still(-2.0))]);
    p.chain(&[bass, bass_duck, bass_level, mix]);
    p.cable(drums[0], bass_duck, Goes::Trigger);

    p.tracks.push(Track::default()); // chords
    let chords = p.node(
        "demo_part",
        vec![
            ("which", still(1.0)),
            (
                "cutoff",
                line(&[
                    (0, 180.0),
                    (2, 420.0),
                    (4, 380.0),
                    (8, 1100.0),
                    (9, 500.0),
                    (10, 250.0),
                ]),
            ),
            ("opens", still(28.0)),
            ("resonance", still(30.0)),
            ("apart", still(0.16)),
            ("decay", still(420.0)),
            ("stays", still(25.0)),
            ("attack", still(4.0)),
            ("release", still(260.0)),
        ],
    );
    let chords_duck = p.node("compressor", duck(-22.0, 3.0, 160.0));
    let chords_level = p.node("level", vec![("level", still(-7.0))]);
    let sway = p.node("lfo", vec![("cycle", still(3.0))]);
    p.chain(&[chords, chords_duck, chords_level, mix]);
    p.cable(drums[0], chords_duck, Goes::Trigger);
    p.cable(sway, chords, Goes::Setting("cutoff", 4.0));

    let time = TimeMap::new(
        &[SignatureChange {
            at: Ticks(0),
            top: 4,
            bottom: 4,
        }],
        &[TempoChange {
            at: Ticks(0),
            bpm: BPM,
            glides: false,
        }],
    )
    .unwrap();
    let long = time.seconds(Ticks(BARS * 16 * STEP)).0 + 0.5;
    let plan = Plan {
        time,
        tracks: p.tracks,
        cables: p.cables,
        heard: out,
    };
    let mut sound: Vec<[f32; 2]> = vec![];
    let ready = Ready::new(plan, 48_000).unwrap();
    render(
        ready,
        Start::at(Ticks(0)),
        (long * 48_000.0) as usize,
        |piece| sound.extend_from_slice(piece),
    )
    .unwrap();
    let count = sound.len();
    for (i, x) in sound.iter_mut().enumerate() {
        *x = x.map(|x| x * ((count - i) as f32 / 24_000.0).min(1.0));
    }
    let name = std::env::args().nth(1).expect("say what to call the file");
    write(&name, &sound).unwrap();

    // Loudest and average, each side by itself, over all and in each bar.
    let db = |x: f32| 20.0 * x.max(1e-9).log10();
    let said = |sound: &[[f32; 2]]| {
        let side = |s: usize| {
            let most = sound.iter().fold(0f32, |most, x| most.max(x[s].abs()));
            let average =
                (sound.iter().map(|x| x[s] * x[s]).sum::<f32>() / sound.len() as f32).sqrt();
            format!("peak {:.1}, average {:.1} dB", db(most), db(average))
        };
        format!("left {}; right {}", side(0), side(1))
    };
    println!("{:.1} s: {}", long, said(&sound));
    for (bar, sound) in sound.chunks((240.0 / BPM * 48_000.0) as usize).enumerate() {
        println!("bar {}: {}", bar + 1, said(sound));
    }
}

/// A plain 24-bit sound file.
fn write(name: &str, sound: &[[f32; 2]]) -> std::io::Result<()> {
    let mut file = std::io::BufWriter::new(std::fs::File::create(name)?);
    let bytes = sound.len() as u32 * 6;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    file.write_all(&48_000u32.to_le_bytes())?;
    file.write_all(&(48_000u32 * 6).to_le_bytes())?;
    file.write_all(b"\x06\0\x18\0data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for x in sound.iter().flatten() {
        file.write_all(&((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3])?;
    }
    Ok(())
}
