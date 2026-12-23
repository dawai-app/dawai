//! The bass, chords, drums and bell of `first_instruments`, played by the real Notes box. Only made to be heard, so it
//! lives on a branch of its own. `cargo run --release -p engine --example first_notes -- first-notes.wav`
//!
//! The recordings are still made here in code, and the notes and patches are written here, because nothing turns a song
//! into a plan yet.
use engine::*;
use kit::describe::{Unit, find};
use nodes as _;
use std::io::Write;
use std::sync::Arc;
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

fn pattern(notes: Vec<Played>, long: Option<f64>) -> Vec<Pattern> {
    let ticks = |steps: f64| Ticks((steps * STEP as f64).round() as i64);
    let note = |(i, (step, held, key, hard)): (u64, Played)| Note {
        id: NoteId(i),
        at: Ticks(step * STEP),
        long: ticks(long.unwrap_or(held)),
        key: key as u8,
        velocity: (hard * 127.0).round() as u8,
    };
    let mut notes: Vec<_> = (0..).zip(notes).map(note).collect();
    notes.sort_by_key(|n| n.at);
    vec![Pattern {
        from: Ticks(0),
        to: Some(Ticks(BARS * 16 * STEP)),
        round: Ticks(BARS * 16 * STEP),
        into: Ticks(0),
        notes: notes.into(),
    }]
}

impl Patch {
    /// A node in a box.
    fn inside(&mut self, notes: NodeId, is: &str, set: Vec<(&'static str, Set)>) -> NodeId {
        let id = self.node(is, set);
        let nodes = &mut self.tracks.last_mut().unwrap().nodes;
        let node = nodes.pop().unwrap();
        nodes.iter_mut().find(|n| n.id == notes).unwrap().holds.push(node);
        id
    }

    /// One recording, on a track of its own.
    fn drum(&mut self, which: usize) -> NodeId {
        // Held for as long as its recording, because a box can't play to the end of one yet.
        let steps = recording(which).len() as f64 / 48_000.0 * BPM as f64 / 60.0 * 4.0;
        self.tracks.push(Track {
            nodes: vec![],
            plays: pattern(drum(which), Some(steps)),
        });
        let notes = self.node("notes", vec![("voices", Set::Still(8.0)), ("attack", Set::Still(0.1))]);
        let sampler = self.inside(notes, "sampler", vec![]);
        let audio = Arc::new(kit::Audio {
            rate: 48_000.0,
            root: 60.0,
            beats: None,
            loops: None,
            sound: recording(which).into_iter().map(|x| [x; 2]).collect(),
        });
        let each = find("sampler").unwrap().list.as_ref().unwrap().each;
        let values = each.iter().map(|s| match s.unit {
            Unit::Sample => EntryValue::Sample(Some(audio.clone())),
            _ => EntryValue::Number(s.start),
        });
        let values = values.collect();
        let nodes = &mut self.tracks.last_mut().unwrap().nodes;
        nodes[0].holds[0].list.push(Entry { id: 1, values });
        self.chain(&[sampler, notes]);
        notes
    }

    /// Two saws a little apart, through a filter that an envelope opens. It gives the box and the filter.
    fn synth(&mut self, notes: Vec<Played>, sound: Sound) -> (NodeId, NodeId) {
        let still = Set::Still;
        self.tracks.push(Track {
            nodes: vec![],
            plays: pattern(notes, None),
        });
        let set = vec![
            ("attack", still(sound.attack)),
            ("decay", still(1500.0)),
            ("sustain", still(70.0)),
            ("release", still(sound.release)),
        ];
        let notes = self.node("notes", set);
        let set = vec![("cutoff", sound.cutoff), ("resonance", still(sound.resonance))];
        let filter = self.inside(notes, "filter", set);
        for side in [-1.0, 1.0] {
            let set = vec![("tune", still(sound.apart * side)), ("level", still(-12.0))];
            let saw = self.inside(notes, "saw", set);
            let pan = self.inside(notes, "level", vec![("pan", still(sound.wide * side))]);
            self.chain(&[saw, pan, filter]);
        }
        let set = vec![
            ("attack", still(1.0)),
            ("decay", still(sound.decay)),
            ("sustain", still(sound.stays)),
            ("release", still(sound.release)),
        ];
        let opens = self.inside(notes, "envelope", set);
        self.chain(&[filter, notes]);
        self.cable(opens, filter, Goes::Setting("cutoff", sound.opens));
        (notes, filter)
    }
}

struct Sound {
    cutoff: Set,
    opens: f32,
    resonance: f32,
    apart: f32,
    wide: f32,
    decay: f32,
    stays: f32,
    attack: f32,
    release: f32,
}

fn main() {
    let still = Set::Still;
    let mut p = Patch::default();
    // Which part to leave out of the rest, to check each by itself.
    let only = std::env::args().nth(2);
    let level = |name: &str, level: f32| match &only {
        Some(only) if only != name => still(-60.0),
        _ => still(level),
    };

    p.tracks.push(Track::default()); // the final mix
    let mix = p.node("in", vec![]);
    let out = p.node("level", vec![]);
    let limiter = p.node("limiter", vec![("push", still(1.0))]);
    p.chain(&[mix, limiter, out]);

    let mut drums = vec![];
    for (which, name, loud, pan) in [
        (0, "kick", -3.0, 0.0),
        (1, "snare", -6.0, -8.0),
        (2, "hat", -9.0, 25.0),
        (3, "bell", -12.0, -20.0),
    ] {
        let drum = p.drum(which);
        let level = p.node("level", vec![("level", level(name, loud)), ("pan", still(pan))]);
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

    let sound = Sound {
        cutoff: line(&[(0, 90.0), (4, 120.0), (8, 220.0), (9, 110.0)]),
        opens: 38.0,
        resonance: 45.0,
        apart: 0.04,
        wide: 0.0,
        decay: 260.0,
        stays: 15.0,
        attack: 2.0,
        release: 70.0,
    };
    let (bass, _) = p.synth(bass(), sound);
    let bass_duck = p.node("compressor", duck(-24.0, 3.0, 110.0));
    let bass_level = p.node("level", vec![("level", level("bass", -2.0))]);
    p.chain(&[bass, bass_duck, bass_level, mix]);
    p.cable(drums[0], bass_duck, Goes::Trigger);

    let opening = [(0, 180.0), (2, 420.0), (4, 380.0), (8, 1100.0), (9, 500.0), (10, 250.0)];
    let sound = Sound {
        cutoff: line(&opening),
        opens: 28.0,
        resonance: 30.0,
        apart: 0.08,
        wide: 60.0,
        decay: 420.0,
        stays: 25.0,
        attack: 4.0,
        release: 260.0,
    };
    let (chords, filter) = p.synth(chords(), sound);
    let chords_duck = p.node("compressor", duck(-22.0, 3.0, 160.0));
    let chords_level = p.node("level", vec![("level", level("chords", -5.0))]);
    let sway = p.node("lfo", vec![("cycle", still(3.0))]);
    p.chain(&[chords, chords_duck, chords_level, mix]);
    p.cable(drums[0], chords_duck, Goes::Trigger);
    p.cable(sway, filter, Goes::Setting("cutoff", 4.0));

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
