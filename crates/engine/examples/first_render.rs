//! The first sound dawai makes. Only made to be heard, so it lives on a branch of its own.
//! `cargo run --release -p engine --example first_render -- first-render.wav`
#![allow(clippy::needless_range_loop)] // as nodes are written
use engine::*;
use kit::describe::find;
use nodes as _;
use std::io::Write;
use time::*;

/// A drum that starts on the exact sample its switch changes.
mod kick {
    use kit::*;
    node! {
        id: "demo_kick", name: "Kick", about: "A kick drum.", takes: [], gives: Sound,
        settings: { hit: Switch = false, "Each change is a hit."; }
    }
    pub struct State<const V: usize> {
        rate: f32,
        age: f32,
        turn: f32,
        was: bool,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                rate: rate.0,
                age: 9.0,
                turn: 0.0,
                was: false,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                if set.hit.at(i) != self.was {
                    (self.was, self.age, self.turn) = (set.hit.at(i), 0.0, 0.0);
                }
                let hz =
                    46.0 + 130.0 * (-self.age * 38.0).exp() + 600.0 * (-self.age * 400.0).exp();
                self.turn = (self.turn + hz / self.rate).fract();
                let loud = (-self.age * 7.5).exp() * (self.age * 2500.0).min(1.0);
                io.sound[i] =
                    Stereo::both(Wide::all(((self.turn * TAU).sin() * 1.5).tanh() * loud));
                self.age += 1.0 / self.rate;
            }
        }
    }
}

mod hat {
    use kit::*;
    node! {
        id: "demo_hat", name: "Hat", about: "A hi-hat, made of noise.", takes: [], gives: Sound,
        settings: { hit: Switch = false, "Each change is a hit."; length: Ms(5.0..500.0) = 45.0, "How long it rings."; }
    }
    pub struct State<const V: usize> {
        rate: f32,
        loud: f32,
        was: bool,
        low: Wide<V>,
        lower: Wide<V>,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                rate: rate.0,
                loud: 0.0,
                was: false,
                low: Wide::ZERO,
                lower: Wide::ZERO,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let fade = (-1000.0 / (set.length.end().0[0] * self.rate)).exp();
            for i in 0..BLOCK {
                if set.hit.at(i) != self.was {
                    (self.was, self.loud) = (set.hit.at(i), 1.0);
                }
                let noise = io.noise();
                self.low += (noise - self.low) * 0.6;
                let high = noise - self.low;
                self.lower += (high - self.lower) * 0.6;
                io.sound[i] = Stereo::both((high - self.lower) * self.loud);
                self.loud *= fade;
            }
        }
    }
}

/// Three saws a little apart, with a fade that starts again at each hit.
mod saw {
    use kit::*;
    node! {
        id: "demo_saw", name: "Saw", about: "Three saws, a little out of tune.", takes: [], gives: Sound,
        settings: {
            pitch: Hz(20.0..8000.0) = 110.0, "How high it is.";
            apart: Semitones(0.0..1.0) = 0.08, "How far apart the three are.";
            hit: Switch = false, "Each change is a new note.";
            attack: Ms(1.0..2000.0) = 3.0, "How long it takes to rise.";
            length: Ms(20.0..9000.0) = 200.0, "How long it takes to fade.";
        }
    }
    pub struct State<const V: usize> {
        rate: f32,
        turns: [f32; 3],
        up: f32,
        down: f32,
        was: bool,
    }
    /// Takes the sharp corner off a saw, which would fold back as harsh tones.
    fn corner(x: f32, by: f32) -> f32 {
        if x < by {
            let x = x / by;
            x + x - x * x - 1.0
        } else if x > 1.0 - by {
            let x = (x - 1.0) / by;
            x * x + x + x + 1.0
        } else {
            0.0
        }
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                rate: rate.0,
                turns: [0.1, 0.45, 0.8],
                up: 0.0,
                down: 0.0,
                was: false,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let (apart, hz) = (set.apart.end().0[0], set.pitch.end().0[0]);
            let fall = (-1000.0 / (set.length.end().0[0] * self.rate)).exp();
            let rise = 1000.0 / (set.attack.end().0[0] * self.rate);
            for i in 0..BLOCK {
                if set.hit.at(i) != self.was {
                    (self.was, self.down) = (set.hit.at(i), 1.0);
                    self.up *= 0.5;
                }
                let mut each = [0.0; 3];
                for (v, turn) in self.turns.iter_mut().enumerate() {
                    let by = hz * 2f32.powf((v as f32 - 1.0) * apart / 12.0) / self.rate;
                    *turn = (*turn + by).fract();
                    each[v] = *turn * 2.0 - 1.0 - corner(*turn, by);
                }
                self.up = (self.up + rise).min(1.0);
                self.down *= fall;
                let loud = self.up * self.down * 0.4;
                io.sound[i] = Stereo {
                    left: Wide::all((each[0] * 1.4 + each[1] + each[2] * 0.6) * loud),
                    right: Wide::all((each[0] * 0.6 + each[1] + each[2] * 1.4) * loud),
                };
            }
        }
    }
}

mod filter {
    use kit::*;
    node! {
        id: "demo_filter", name: "Filter", about: "Takes away what's above the cutoff.", takes: [sound], gives: Sound,
        settings: {
            cutoff: Hz(20.0..18000.0) fast = 800.0, "Where it starts to cut.";
            peak: Percent(0.0..95.0) = 20.0, "How much it rings there.";
        }
    }
    pub struct State<const V: usize> {
        rate: f32,
        a: [f32; 2],
        b: [f32; 2],
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                rate: rate.0,
                a: [0.0; 2],
                b: [0.0; 2],
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let g = (PI * (set.cutoff.at(i).0[0] / self.rate).min(0.45)).tan();
                let k = 2.0 - set.peak.at(i).0[0] / 50.0;
                let h = 1.0 / (1.0 + g * (g + k));
                io.sound[i] = io.sound[i].each(|side, x| {
                    let v3 = x.0[0] - self.b[side];
                    let v1 = h * self.a[side] + g * h * v3;
                    let v2 = self.b[side] + g * v1;
                    self.a[side] = 2.0 * v1 - self.a[side];
                    self.b[side] = 2.0 * v2 - self.b[side];
                    Wide::all(v2)
                });
            }
        }
    }
}

mod echo {
    use kit::*;
    node! {
        id: "demo_echo", name: "Echo", about: "Repeats the sound from side to side.", takes: [sound], gives: Sound, runs: Once,
        settings: {
            time: Beats(0.0625..2.0) = 0.75, "How long until it repeats.";
            again: Percent(0.0..90.0) = 45.0, "How much of it comes back each time.";
            mix: Percent(0.0..100.0) = 30.0, "How loud the repeats are.";
        }
    }
    pub struct State<const V: usize> {
        line: Vec<[f32; 2]>,
        at: usize,
        dull: [f32; 2],
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                line: vec![[0.0; 2]; rate.0 as usize * 4],
                at: 0,
                dull: [0.0; 2],
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let ago = ((set.time.end().0[0] / io.beats * BLOCK as f32) as usize)
                .clamp(1, self.line.len() - 1);
            for i in 0..BLOCK {
                let old = self.line[(self.at + self.line.len() - ago) % self.line.len()];
                let (l, r) = (io.sound[i].left.0[0], io.sound[i].right.0[0]);
                for side in 0..2 {
                    self.dull[side] += (old[side] - self.dull[side]) * 0.35;
                }
                let again = set.again.at(i).0[0] / 100.0;
                self.line[self.at] = [(l + r) * 0.5 + self.dull[1] * again, self.dull[0] * again];
                self.at = (self.at + 1) % self.line.len();
                let mix = set.mix.at(i).0[0] / 100.0;
                io.sound[i].left += old[0] * mix;
                io.sound[i].right += old[1] * mix;
            }
        }
    }
}

const STEP: i64 = TICKS_PER_QUARTER / 4;
const BARS: i64 = 8;

fn holds(points: impl Iterator<Item = (i64, f32)>) -> Set {
    let points = points
        .map(|(step, value)| Point {
            at: Ticks(step * STEP),
            value,
            then: Then::Hold,
        })
        .collect();
    Set::Curve(Curve {
        points,
        patterns: vec![],
    })
}

/// A switch that changes at each of these steps. One that's never reached keeps it still until the first.
fn hits(steps: impl Iterator<Item = i64>) -> Set {
    let first = std::iter::once((-1000, 0.0));
    holds(
        first.chain(
            steps
                .enumerate()
                .map(|(i, step)| (step, ((i + 1) % 2) as f32)),
        ),
    )
}

fn line(points: &[(i64, f32)]) -> Set {
    let points = points.iter().map(|&(bar, value)| Point {
        at: Ticks(bar * 16 * STEP),
        value,
        then: Then::Line,
    });
    Set::Curve(Curve {
        points: points.collect(),
        patterns: vec![],
    })
}

fn hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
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
    let all = BARS * 16;
    let mut p = Patch::default();

    p.tracks.push(Track::default()); // the final mix
    let mix = p.node("in", vec![]);
    let out = p.node("level", vec![("level", line(&[(0, -1.5)]))]);
    p.chain(&[mix, out]);

    p.tracks.push(Track::default()); // drums
    let kick = p.node(
        "demo_kick",
        vec![(
            "hit",
            hits((0..all - 16).filter(|s| s % 4 == 0 || s % 64 == 62)),
        )],
    );
    let kick_level = p.node("level", vec![("level", still(-3.0))]);
    let hat = p.node(
        "demo_hat",
        vec![(
            "hit",
            hits((32..all - 16).filter(|s| s % 4 == 2 || s % 16 == 15 || s % 32 == 25)),
        )],
    );
    let hat_level = p.node("level", vec![("level", still(-13.0)), ("pan", still(20.0))]);
    p.chain(&[kick, kick_level, mix]);
    p.chain(&[hat, hat_level, mix]);

    p.tracks.push(Track::default()); // bass: F, D flat, A flat, E flat
    let roots = [29.0, 25.0, 32.0, 27.0];
    let on = |s: &i64| [0, 3, 6, 8, 10, 11, 14].contains(&(s % 16)) && *s < all - 16;
    let up = |s: i64| {
        if [6, 14].contains(&(s % 16)) {
            12.0
        } else {
            0.0
        }
    };
    let pitch = holds(
        (0..all)
            .filter(on)
            .map(|s| (s, hz(roots[(s / 16 % 4) as usize] + up(s) + 12.0))),
    );
    let bass = p.node(
        "demo_saw",
        vec![
            ("pitch", pitch),
            ("hit", hits((0..all).filter(on))),
            ("length", still(170.0)),
        ],
    );
    let bass_filter = p.node(
        "demo_filter",
        vec![("cutoff", still(380.0)), ("peak", still(55.0))],
    );
    let duck = p.node(
        "compressor",
        vec![
            ("threshold", still(-30.0)),
            ("ratio", still(8.0)),
            ("attack", still(2.0)),
            ("release", still(130.0)),
        ],
    );
    let bass_level = p.node("level", vec![("level", still(-1.0))]);
    let wobble = p.node("lfo", vec![("cycle", still(8.0)), ("start", still(75.0))]);
    p.chain(&[bass, bass_filter, duck, bass_level, mix]);
    p.cable(kick, duck, Goes::Trigger);
    p.cable(wobble, bass_filter, Goes::Setting("cutoff", 22.0));

    p.tracks.push(Track::default()); // chords, ducked a little too
    let chords = [
        [53.0, 60.0, 63.0, 68.0],
        [53.0, 61.0, 65.0, 68.0],
        [51.0, 60.0, 63.0, 67.0],
        [55.0, 58.0, 63.0, 67.0],
    ];
    let pad_filter = p.node(
        "demo_filter",
        vec![
            (
                "cutoff",
                line(&[(0, 350.0), (4, 1100.0), (6, 2600.0), (8, 400.0)]),
            ),
            ("peak", still(25.0)),
        ],
    );
    for voice in 0..4 {
        let pitch = holds((0..BARS).map(|bar| (bar * 16, hz(chords[(bar % 4) as usize][voice]))));
        let saw = p.node(
            "demo_saw",
            vec![
                ("pitch", pitch),
                ("hit", hits((0..BARS).map(|bar| bar * 16))),
                ("apart", still(0.14)),
                ("attack", still(60.0)),
                ("length", still(1900.0)),
            ],
        );
        p.cable(saw, pad_filter, Goes::Sound);
    }
    let pad_duck = p.node(
        "compressor",
        vec![
            ("threshold", still(-26.0)),
            ("ratio", still(3.0)),
            ("attack", still(3.0)),
            ("release", still(180.0)),
        ],
    );
    let pad_level = p.node("level", vec![("level", still(-13.0))]);
    let sway = p.node("lfo", vec![("cycle", still(3.0)), ("shape", still(1.0))]);
    p.chain(&[pad_filter, pad_duck, pad_level, mix]);
    p.cable(kick, pad_duck, Goes::Trigger);
    p.cable(sway, pad_filter, Goes::Setting("cutoff", 6.0));

    p.tracks.push(Track::default()); // a plucked line with echoes
    let tune = [
        (0, 80.0),
        (3, 75.0),
        (6, 77.0),
        (11, 72.0),
        (16, 77.0),
        (19, 73.0),
        (22, 80.0),
        (30, 82.0),
        (32, 84.0),
        (35, 80.0),
        (38, 79.0),
        (43, 75.0),
        (48, 79.0),
        (51, 75.0),
        (54, 74.0),
        (59, 70.0),
    ];
    let notes: Vec<_> = (2..BARS - 1)
        .flat_map(|bar| {
            tune.iter()
                .filter(move |(s, _)| s / 16 == bar % 4)
                .map(move |(s, n)| (bar * 16 + s % 16, *n))
        })
        .collect();
    let pluck = p.node(
        "demo_saw",
        vec![
            ("pitch", holds(notes.iter().map(|&(s, n)| (s, hz(n))))),
            ("hit", hits(notes.iter().map(|n| n.0))),
            ("length", still(130.0)),
            ("apart", still(0.05)),
        ],
    );
    let pluck_filter = p.node(
        "demo_filter",
        vec![("cutoff", still(1700.0)), ("peak", still(30.0))],
    );
    let echo = p.node("demo_echo", vec![]);
    let pluck_level = p.node(
        "level",
        vec![("level", still(-11.0)), ("pan", still(-15.0))],
    );
    p.chain(&[pluck, pluck_filter, echo, pluck_level, mix]);

    let time = TimeMap::new(
        &[SignatureChange {
            at: Ticks(0),
            top: 4,
            bottom: 4,
        }],
        &[TempoChange {
            at: Ticks(0),
            bpm: 118.0,
            glides: false,
        }],
    )
    .unwrap();
    let long = time.seconds(Ticks(all * STEP)).0 + 1.5;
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

    let peak = sound.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
    let power =
        sound.iter().flatten().map(|x| (x * x) as f64).sum::<f64>() / sound.len() as f64 / 2.0;
    println!(
        "{:.1} s, peak {:.1} dB, average {:.1} dB",
        long,
        20.0 * peak.log10(),
        10.0 * power.log10()
    );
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
