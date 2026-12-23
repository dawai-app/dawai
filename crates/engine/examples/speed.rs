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
        let curve = Curve {
            points: points.collect(),
            patterns: vec![],
        };
        nodes[4].set = vec![("level", Set::Curve(curve))];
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
    Plan {
        time: time(133.7),
        tracks: all,
        cables,
        heard: NodeId(2),
    }
}

/// A Notes box with a saw through a filter that an envelope opens, and this many notes held. `more` begins eight new ones
/// every 5 ms, so that all of the spare voices are always fading.
fn voices(count: usize, more: bool) -> Plan {
    let node = |id, is| plan::Node::new(NodeId(id), find(is).expect("it's in the program"));
    let mut notes = node(1, "notes");
    let still = Set::Still;
    notes.set = vec![("voices", still(count as f32)), ("sustain", still(100.0))];
    notes.holds = vec![node(2, "saw"), node(3, "filter"), node(4, "envelope")];
    let cable = |id, from, to, into| Cable {
        id: CableId(id),
        from: NodeId(from),
        to: NodeId(to),
        into,
    };
    let note = |i: usize, at: i64| Note {
        id: NoteId(i as u64),
        at: Ticks(at),
        long: Ticks(1 << 30),
        key: 36 + (i % 60) as u8,
        velocity: 100,
    };
    let mut all: Vec<_> = (0..count).map(|i| note(i, 0)).collect();
    if more {
        // At 120 beats a minute, 10 ticks are 5.2 ms.
        all.extend((0..60_000).map(|i| note(count + i, (1 + i as i64 / 8) * 10)));
    }
    let plays = Pattern {
        from: Ticks(0),
        to: None,
        round: Ticks(1 << 40),
        into: Ticks(0),
        notes: all.into(),
    };
    Plan {
        time: time(120.0),
        tracks: vec![Track {
            nodes: vec![notes],
            plays: vec![plays],
        }],
        cables: vec![
            cable(1, 2, 3, Goes::Sound),
            cable(2, 3, 1, Goes::Sound),
            cable(3, 4, 3, Goes::Setting("cutoff", 30.0)),
        ],
        heard: NodeId(1),
    }
}

/// How much of a core this takes, in the best of so many seconds: the one that other programs disturbed least.
fn cost(plan: Plan, seconds: usize) -> Result<f64, String> {
    let ready = Ready::new(plan, 48_000)?;
    let mut best = f64::MAX;
    let (mut player, _remote) = Player::new(ready, Start::at(Ticks(0)))?;
    let mut second = vec![[0.0; 2]; 48_000];
    for _ in 0..seconds {
        let began = Instant::now();
        player.fill(&mut second);
        best = best.min(began.elapsed().as_secs_f64());
    }
    Ok(best)
}

fn main() -> Result<(), String> {
    let seconds = 20;
    for tracks in [1, 10, 30, 100] {
        let best = cost(plan(tracks), seconds)?;
        let nodes = (tracks * 7 + 2) as f64;
        println!(
            "{tracks} tracks: {:.2} % of a core, so one core plays {:.0}. {:.0} ns a block for each node",
            best * 100.0,
            tracks as f64 / best,
            best / 1_500.0 / nodes * 1e9,
        );
    }
    for count in [1, 8, 64] {
        let (held, more) = (
            cost(voices(count, false), 5)?,
            cost(voices(count, true), 5)?,
        );
        println!(
            "{count} voices held: {:.2} % of a core. With all eight spare ones fading too: {:.2} %",
            held * 100.0,
            more * 100.0,
        );
    }
    Ok(())
}
