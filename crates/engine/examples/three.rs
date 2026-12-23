//! The three sounds of #91: a chord, a legato line, and a hat that cuts itself off. Only made to be heard.
//! `cargo run --release -p engine --example three -- <folder>`
use engine::*;
use kit::describe::{Unit, find};
use nodes as _;
use std::io::Write;
use std::sync::Arc;
use time::*;

const BPM: f64 = 100.0;
const STEP: i64 = TICKS_PER_QUARTER / 4;

/// When it starts and how long it's held, in sixteenths, its key and how hard it's played.
type Played = (f64, f64, u8, u8);

#[derive(Default)]
struct Patch {
    nodes: Vec<plan::Node>,
    cables: Vec<Cable>,
    ids: u64,
}

fn still(set: &[(&'static str, f32)]) -> Vec<(&'static str, Set)> {
    set.iter().map(|&(id, x)| (id, Set::Still(x))).collect()
}

impl Patch {
    fn made(&mut self, is: &str, set: &[(&'static str, f32)]) -> plan::Node {
        self.ids += 1;
        plan::Node { set: still(set), ..plan::Node::new(NodeId(self.ids), find(is).unwrap()) }
    }
    fn node(&mut self, is: &str, set: &[(&'static str, f32)]) -> NodeId {
        let node = self.made(is, set);
        self.nodes.push(node);
        NodeId(self.ids)
    }
    fn inside(&mut self, notes: NodeId, is: &str, set: &[(&'static str, f32)]) -> NodeId {
        let node = self.made(is, set);
        self.nodes.iter_mut().find(|n| n.id == notes).unwrap().holds.push(node);
        NodeId(self.ids)
    }
    fn cable(&mut self, from: NodeId, to: NodeId, into: Goes) {
        let id = CableId(self.cables.len() as u64 + 1);
        self.cables.push(Cable { id, from, to, into });
    }
    fn chain(&mut self, nodes: &[NodeId]) {
        nodes.windows(2).for_each(|n| self.cable(n[0], n[1], Goes::Sound));
    }

    /// Two saws a little apart through a filter that an envelope opens.
    fn synth(&mut self, set: &[(&'static str, f32)], cutoff: f32) -> NodeId {
        let notes = self.node("notes", set);
        let filter = self.inside(notes, "filter", &[("cutoff", cutoff), ("resonance", 25.0)]);
        for tune in [-0.05, 0.05] {
            let saw = self.inside(notes, "saw", &[("tune", tune), ("level", -14.0)]);
            self.chain(&[saw, filter]);
        }
        let opens = self.inside(notes, "envelope", &[("attack", 3.0), ("decay", 500.0), ("sustain", 30.0), ("release", 300.0)]);
        self.cable(opens, filter, Goes::Setting("cutoff", 26.0));
        self.chain(&[filter, notes]);
        notes
    }

    /// A hat in a box of its own, that plays one key and always to its end.
    fn hat(&mut self, key: u8, fades: f32, choke: f32) -> NodeId {
        let k = key as f32;
        let notes = self.node("notes", &[("lowest", k), ("highest", k), ("until", 1.0), ("attack", 0.1), ("release", 1.0)]);
        let sampler = self.inside(notes, "sampler", &[]);
        let count = 48_000 / 4 * if fades < 10.0 { 3 } else { 1 };
        let (mut low, mut lower) = (0f32, 0f32);
        let sound = (0..count).map(|i| {
            let noise = kit::engine::mix(7, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += (noise - low) * 0.5;
            lower += (noise - low - lower) * 0.5;
            let end = ((count - i) as f32 / 480.0).min(1.0);
            [(noise - low - lower) * 0.5 * (-(i as f32) / 48_000.0 * fades).exp() * end; 2]
        });
        let audio = Arc::new(kit::Audio { rate: 48_000.0, root: k, beats: None, loops: None, sound: sound.collect() });
        let each = find("sampler").unwrap().list.as_ref().unwrap().each;
        let values = each.iter().map(|s| match s.unit {
            Unit::Sample => EntryValue::Sample(Some(audio.clone())),
            _ => EntryValue::Number(s.start),
        });
        let values = values.collect();
        let node = self.nodes.last_mut().unwrap();
        node.holds[0].list.push(Entry { id: 1, values });
        let row = vec![EntryValue::Text("Hat".into()), EntryValue::Number(k), EntryValue::Number(choke)];
        node.list.push(Entry { id: 1, values: row });
        self.chain(&[sampler, notes]);
        notes
    }
}

/// Plays it, and writes it down as 24 bits.
fn write(name: &str, mut patch: Patch, heard: &[NodeId], notes: &[Played], seconds: f64) {
    let mix = patch.node("in", &[]);
    heard.iter().for_each(|&from| patch.chain(&[from, mix]));
    let ticks = |steps: f64| Ticks((steps * STEP as f64).round() as i64);
    let notes = notes.iter().map(|&(at, long, key, velocity)| Note { at: ticks(at), long: ticks(long), key, velocity });
    let round = Ticks(1 << 40);
    let plays = vec![Pattern { from: Ticks(0), to: None, round, into: Ticks(0), notes: notes.collect() }];
    let time = TimeMap::new(
        &[SignatureChange { at: Ticks(0), top: 4, bottom: 4 }],
        &[TempoChange { at: Ticks(0), bpm: BPM, glides: false }],
    );
    let tracks = vec![Track { nodes: patch.nodes, plays }];
    let plan = Plan { time: time.unwrap(), tracks, cables: patch.cables, heard: mix };
    let mut sound = vec![];
    let long = (seconds * 48_000.0) as usize;
    render(Ready::new(plan, 48_000).unwrap(), Start::at(Ticks(0)), long, |x| sound.extend_from_slice(x)).unwrap();
    let most = sound.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
    println!("{name}: loudest {:.1} dB", 20.0 * most.log10());
    let folder = std::env::args().nth(1).expect("say which folder");
    let mut file = std::io::BufWriter::new(std::fs::File::create(format!("{folder}/{name}.wav")).unwrap());
    let bytes = (sound.len() * 6) as u32;
    let mut put = |x: &[u8]| file.write_all(x).unwrap();
    put(b"RIFF");
    put(&(36 + bytes).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    for x in [1u16, 2] { put(&x.to_le_bytes()); }
    for x in [48_000u32, 48_000 * 6] { put(&x.to_le_bytes()); }
    for x in [6u16, 24] { put(&x.to_le_bytes()); }
    put(b"data");
    put(&bytes.to_le_bytes());
    for x in sound.iter().flatten() {
        put(&((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3]);
    }
}

fn main() {
    let mut p = Patch::default();
    let notes = p.synth(&[("attack", 5.0), ("sustain", 70.0), ("release", 500.0)], 500.0);
    let chord = [50, 57, 60, 64, 69].map(|key| (0.0, 16.0, key, 100));
    write("chord", p, &[notes], &chord, 4.0);

    // Four that overlap and slide, back to the first as the last is let go, a gap, then two that only touch.
    let line = [
        (0.0, 14.0, 45, 100),
        (4.0, 4.5, 52, 90),
        (8.0, 4.0, 57, 110),
        (16.0, 4.0, 48, 100),
        (20.0, 4.0, 50, 100),
        (24.0, 8.0, 45, 100),
    ];
    for (name, play) in [("legato", 2.0), ("legato-as-poly", 0.0)] {
        let mut p = Patch::default();
        let set = [("play", play), ("glide", if play > 0.0 { 90.0 } else { 0.1 }), ("sustain", 80.0), ("release", 120.0)];
        let notes = p.synth(&set, 300.0);
        write(name, p, &[notes], &line, 5.5);
    }

    // Shut, shut, open and shut over it, twice, and then one left to ring.
    let beat = [(0.0, 42), (2.0, 42), (4.0, 46), (6.0, 42), (8.0, 42), (10.0, 46), (12.0, 42), (14.0, 46)];
    let beat = beat.map(|(at, key)| (at, 0.5, key, 110));
    for (name, group) in [("hat", 1.0), ("hat-not-cut", 0.0)] {
        let mut p = Patch::default();
        let (shut, open) = (p.hat(42, 55.0, group), p.hat(46, 4.0, group));
        write(name, p, &[shut, open], &beat, 3.2);
    }
}
