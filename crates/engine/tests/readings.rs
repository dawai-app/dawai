//! The numbers that nodes show, as whoever draws them asks for them.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Shows the note it plays, and gives a steady sound.
mod shows {
    use kit::*;
    node! {
        id: "test_shows", name: "Shows", about: "Shows its key.", takes: [notes], gives: Sound,
        settings: {}
        shows: { key: Pitch(0.0..127.0), "Which key it plays."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(0.1)); BLOCK];
            io.show(Shows::key, io.note.number);
        }
    }
}

struct Plays {
    player: Player,
    remote: Remote,
    sound: Vec<[f32; 2]>,
}

impl Plays {
    fn new(plan: &Plan) -> Plays {
        let ready = Ready::new(plan.clone(), RATE).unwrap();
        let (player, remote) = Player::new(ready, START).unwrap();
        let sound = vec![];
        Plays {
            player,
            remote,
            sound,
        }
    }

    fn on(&mut self, samples: usize) {
        self.sound.resize(samples, [0.0; 2]);
        let before = kit::CountMemory::uses();
        self.player.fill(&mut self.sound);
        assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
    }

    /// The least and the most of a node that shows one number. Nothing else was shown.
    fn shown(&mut self, node: NodeId) -> Option<[f32; 2]> {
        let all = self.remote.readings();
        assert!(
            all.len() <= 1 && all.iter().all(|one| one.0 == node),
            "{all:?}"
        );
        all.first().map(|one| one.2)
    }
}

#[test]
fn a_compressor_shows_more_on_the_kick_and_nothing_once_it_stops() {
    let mut w = Write::default();
    let kick = w.node("test_kick", &[("hit", changes([960, 2_880, 4_800]))]);
    w.track();
    let tone = w.node("test_tone", &[]);
    let pumps = w.node("compressor", &[]);
    w.chain(&[tone, pumps]);
    w.cable(kick, pumps, Goes::Trigger);
    let mut plays = Plays::new(&w.plan(tempo(120.0), pumps));
    plays.on(12_000);
    assert_eq!(plays.shown(pumps), None, "nobody has asked for it");
    plays.remote.watch(&[pumps]);
    plays.on(12_000);
    // Each kick is on a whole second and a half. In between it lets go.
    for _ in 0..2 {
        plays.shown(pumps);
        plays.on(9_600);
        let [_, on] = plays.shown(pumps).unwrap();
        plays.on(26_400);
        plays.shown(pumps);
        plays.on(12_000);
        let [_, between] = plays.shown(pumps).unwrap();
        assert!(on > 6.0 && between < 0.5, "{on}, {between}");
    }
    // It stops in the middle of the third.
    plays.on(4_800);
    plays.remote.stop().unwrap();
    plays.on(96_000);
    plays.shown(pumps);
    plays.on(4_800);
    let [least, most] = plays.shown(pumps).unwrap();
    assert!(least >= 0.0 && most < 0.05, "{least} to {most}");
    // It's told once: nothing has been played since.
    assert_eq!(plays.shown(pumps), None);
}

#[test]
fn a_gate_that_opens_for_one_short_hit_says_so_once_also_when_another_plan_takes_over() {
    let mut w = Write::default();
    let hit = w.node("test_click", &[("hit", changes([961]))]);
    let gate = w.node("gate", &[]);
    w.chain(&[hit, gate]);
    let plan = w.plan(tempo(120.0), gate);
    // In the other plan another node with such numbers runs before it.
    let mut other = plan.clone();
    let id = NodeId(99);
    let more = plan::Node {
        id,
        ..plan.tracks[0].nodes[1].clone()
    };
    let nodes = vec![more];
    other.tracks.insert(
        0,
        Track {
            nodes,
            ..Track::default()
        },
    );
    // In the last one the player is done with the first plan before anyone asks.
    for (changes_plan, is_tidied) in [(false, false), (true, false), (true, true)] {
        let mut plays = Plays::new(&plan);
        plays.remote.watch(&[gate]);
        plays.on(24_000);
        assert_eq!(plays.shown(gate), Some([100.0; 2]));
        // It opens and shuts again, and then a plan takes over before anyone asks.
        plays.on(12_000);
        if changes_plan {
            plays.remote.change(other.clone(), When::Now, &[]).unwrap();
        }
        plays.on(1_200);
        if is_tidied {
            plays.remote.tidy();
            assert!(!plays.remote.has_some_away());
        }
        let shown = plays.shown(gate);
        assert_eq!(shown, Some([0.0, 100.0]), "{changes_plan}, {is_tidied}");
        plays.on(1_200);
        assert_eq!(plays.shown(gate), Some([100.0; 2]), "it's told once");
    }
}

#[test]
fn whoever_begins_to_ask_gets_nothing_from_before() {
    let mut w = Write::default();
    let hit = w.node("test_click", &[("hit", changes([961]))]);
    let gate = w.node("gate", &[]);
    w.chain(&[hit, gate]);
    let plan = w.plan(tempo(120.0), gate);
    let mut plays = Plays::new(&plan);
    plays.remote.watch(&[gate]);
    // It opens, and nobody looks at that before they stop asking.
    plays.on(36_000);
    plays.remote.watch(&[]);
    assert_eq!(plays.shown(gate), None);
    plays.on(1_200);
    plays.remote.watch(&[gate]);
    assert_eq!(plays.shown(gate), None);
    plays.on(1_200);
    assert_eq!(plays.shown(gate), Some([100.0; 2]));

    // One that only a later plan has counts from then on, and one that's switched off shows nothing.
    let mut more = plan.clone();
    let id = NodeId(99);
    let new = plan::Node {
        id,
        ..plan.tracks[0].nodes[1].clone()
    };
    more.tracks[0].nodes.push(new);
    plays.remote.watch(&[id]);
    plays.on(1_200);
    assert_eq!(plays.shown(id), None);
    plays.remote.change(more.clone(), When::Now, &[]).unwrap();
    plays.on(1_200);
    assert_eq!(plays.shown(id), Some([100.0; 2]));
    more.tracks[0].nodes[2].on = false;
    plays.remote.change(more, When::Now, &[]).unwrap();
    plays.on(1_200);
    plays.shown(id);
    plays.on(1_200);
    assert_eq!(plays.shown(id), None);
}

#[test]
fn a_notes_box_takes_only_the_voices_that_sound() {
    let mut w = Write::default();
    let notes = w.notes_box(&[("release", Set::Still(5.0))]);
    let shows = w.inside(notes, "test_shows", &[]);
    w.chain(&[shows, notes]);
    // They end after 0.49 and 0.96 seconds.
    w.plays(once([note(41, 900, 60, 127), note(41, 1_800, 64, 127)]));
    let plan = w.plan(tempo(120.0), notes);
    let mut other = plan.clone();
    let gate = kit::describe::find("gate").unwrap();
    let nodes = vec![plan::Node::new(NodeId(99), gate)];
    other.tracks.insert(
        0,
        Track {
            nodes,
            ..Track::default()
        },
    );
    let mut plays = Plays::new(&plan);
    plays.remote.watch(&[shows]);
    plays.on(960);
    assert_eq!(plays.shown(shows), None, "no note has begun");
    plays.on(11_040);
    assert_eq!(plays.shown(shows), Some([60.0, 64.0]));
    plays.remote.change(other, When::Now, &[]).unwrap();
    plays.on(9_600);
    plays.shown(shows);
    plays.on(960);
    assert_eq!(plays.shown(shows), Some([60.0, 64.0]), "in the other plan");
    plays.on(7_440);
    plays.shown(shows);
    plays.on(6_000);
    assert_eq!(plays.shown(shows), Some([64.0; 2]));
    plays.on(24_000);
    plays.shown(shows);
    plays.on(4_800);
    assert_eq!(plays.shown(shows), None, "both are over");
}
