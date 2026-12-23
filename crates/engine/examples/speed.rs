//! How much one core can play. `cargo run --release -p engine --example speed`
use engine::*;
use kit::describe::find;
use nodes as _;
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
        plays: vec![],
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
        let points = points.collect();
        nodes[4].set = vec![("level", Set::Curve(Curve { points }))];
        all.push(Track {
            nodes,
            plays: vec![],
        });
        for i in 0..5 {
            cable(first + i, first + i + 1, Goes::Sound);
        }
        cable(10, first + 2, Goes::Trigger);
        cable(first + 6, first + 2, Goes::Setting("threshold", 6.0));
        cable(first + 5, 1, Goes::Sound);
    }
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = TempoChange {
        at: Ticks(0),
        bpm: 133.7,
        glides: false,
    };
    Plan {
        time: TimeMap::new(&[signature], &[tempo]).expect("it's a good map"),
        tracks: all,
        cables,
        heard: NodeId(2),
    }
}

fn main() -> Result<(), String> {
    let seconds = 20;
    for tracks in [1, 10, 30, 100] {
        let ready = Ready::new(plan(tracks), 48_000)?;
        let mut best = f64::MAX;
        let (mut player, _remote) = Player::new(ready, Start::at(Ticks(0)))?;
        let mut second = vec![[0.0; 2]; 48_000];
        // The best second is the one that other programs disturbed least.
        for _ in 0..seconds {
            let began = Instant::now();
            player.fill(&mut second);
            best = best.min(began.elapsed().as_secs_f64());
        }
        let nodes = (tracks * 7 + 2) as f64;
        println!(
            "{tracks} tracks: {:.2} % of a core, so one core plays {:.0}. {:.0} ns a block for each node",
            best * 100.0,
            tracks as f64 / best,
            best / 1_500.0 / nodes * 1e9,
        );
    }
    Ok(())
}
