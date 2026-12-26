//! How much one core can play. `cargo run --release -p engine --example engine_speed`
use engine::*;
use kit::describe::{Unit, find};
use nodes as _;
use std::sync::Arc;
use std::time::Instant;
use time::*;

/// The least a node can do, so that what's left is the engine's own work.
mod hum {
    use kit::*;
    node! {
        id: "hum", name: "Hum", about: "One steady level.", takes: [], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(0.1)); BLOCK];
        }
    }
}

fn time(bpm: f64) -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = TempoChange {
        at: Ticks(0),
        bpm,
        glides: false,
    };
    TimeMap::new(&[signature], &[tempo]).expect("it's a good map")
}

/// Tracks like a song's: a sound, in, a compressor that the first track triggers, mute, level and out. An LFO moves the
/// compressor and a curve moves the level.
fn plan(tracks: u64) -> Plan {
    let mut cables = vec![];
    let mut cable = |from, to, into| {
        let id = CableId(cables.len() as u64);
        let (from, to) = (NodeId(from), NodeId(to));
        cables.push(Cable { id, from, to, into });
    };
    let node = |id, is| plan::Node::new(NodeId(id), find(is).expect("it's in the program"));
    let mut all = vec![Track {
        nodes: vec![node(1, "in"), node(2, "out")],
        loud: Some(NodeId(2)),
        ..Track::default()
    }];
    cable(1, 2, Goes::Sound);
    for track in 1..=tracks {
        let first = track * 10;
        let names = ["hum", "in", "compressor", "mute", "level", "out", "lfo"];
        let mut nodes: Vec<_> = (first..).zip(names).map(|(id, is)| node(id, is)).collect();
        let points = (0..64).map(|beat| Point {
            at: Ticks(beat * 960),
            value: -(beat as f32 % 7.0),
            then: Then::Line,
        });
        let curve = Curve {
            points: points.collect(),
            patterns: vec![],
        };
        nodes[4].set = vec![("level", Set::Curve(curve))];
        all.push(Track {
            loud: Some(NodeId(first + 5)),
            nodes,
            ..Track::default()
        });
        for i in 0..5 {
            cable(first + i, first + i + 1, Goes::Sound);
        }
        cable(10, first + 2, Goes::Trigger);
        cable(first + 6, first + 2, Goes::Setting("threshold", 6.0));
        cable(first + 5, 1, Goes::Sound);
    }
    Plan {
        time: time(133.7),
        tracks: all,
        cables,
        heard: NodeId(2),
    }
}

/// 200 tracks of seven nodes, and three more in each that do nothing much.
fn large() -> Plan {
    let mut plan = plan(200);
    for (i, track) in plan.tracks.iter_mut().enumerate().skip(1) {
        for more in 7..10 {
            let level = find("level").expect("it's in the program");
            (track.nodes).push(plan::Node::new(NodeId(i as u64 * 10 + more), level));
        }
    }
    plan
}


fn fill(player: &mut Player, blocks: usize, took: &mut Vec<f64>) {
    let mut sound = [[0.0; 2]; 32];
    for _ in 0..blocks {
        let began = Instant::now();
        player.fill(&mut sound);
        took.push(began.elapsed().as_secs_f64() * 1e6);
    }
}

/// Two players of the same song turn about. With "on", the second measures its tracks. Prints for both: the mean block, the middle
/// of the slowest block of each turn, in millionths of a second.
fn main() -> Result<(), String> {
    let is_on = std::env::args().nth(1).as_deref() == Some("on");
    let make = || Player::new(Ready::new(large(), 48_000)?, Start::at(Ticks(0)));
    let (mut one, _a) = make()?;
    let (mut two, _b) = make()?;
    if is_on {
        _b.time_tracks(true); // NEW
    }
    let (mut all, mut slowest) = ([vec![], vec![]], [vec![], vec![]]);
    fill(&mut one, 300, &mut vec![]);
    fill(&mut two, 300, &mut vec![]);
    for turn in 0..60 {
        for i in [turn % 2, 1 - turn % 2] {
            let mut took = vec![];
            fill(if i == 0 { &mut one } else { &mut two }, 170, &mut took);
            slowest[i].push(took.iter().copied().fold(0.0, f64::max));
            all[i].extend(took);
        }
    }
    let mean = |all: &Vec<f64>| all.iter().sum::<f64>() / all.len() as f64;
    let middle = |all: &mut Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    println!("{:.2} {:.2} {:.1} {:.1}", mean(&all[0]), mean(&all[1]), middle(&mut slowest[0]), middle(&mut slowest[1]));
    Ok(())
}
