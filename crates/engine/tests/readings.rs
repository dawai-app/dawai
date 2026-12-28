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

impl Plays {
    /// The settings of all watched nodes that cables move, each with the least and the most.
    fn moved(&mut self) -> Vec<(NodeId, &'static str, [f32; 2])> {
        let all = self.remote.readings().into_iter();
        let moved = all.filter_map(|(node, which, span)| match which {
            Number::Moved(id) => Some((node, id, span)),
            Number::Shown(_) => None,
        });
        moved.collect()
    }
}

#[test]
fn a_level_that_cables_move_is_told_with_what_its_set_to_and_not_after_the_cable_is_gone() {
    let mut w = Write::default();
    let energy = w.node("macro", &[("value", Set::Still(50.0))]);
    let wobble = w.node("lfo", &[("cycle", Set::Still(1.0))]);
    w.track();
    let tone = w.node("test_tone", &[]);
    let level = w.node("level", &[("level", Set::Still(-20.0))]);
    w.chain(&[tone, level]);
    w.cable(energy, level, Goes::Setting("level", 10.0));
    let sways = w.cable(wobble, level, Goes::Setting("pan", 40.0));
    let plan = w.plan(tempo(120.0), level);
    let mut without = plan.clone();
    without.cables.retain(|cable| cable.id != sways);
    let mut plays = Plays::new(&plan);
    plays.on(4_800);
    assert_eq!(plays.moved(), [], "nobody has asked for it");
    plays.remote.watch(&[level]);
    // A whole cycle.
    plays.on(24_000);
    let all = plays.moved();
    let [(_, "level", [low, high]), (_, "pan", [left, right])] = all[..] else {
        panic!("{all:?}");
    };
    near(low, -15.0, 0.01);
    near(high, -15.0, 0.01);
    let wide = right - left;
    assert!(wide > 38.0 && right < 40.1, "{left} to {right}");
    // A hand on the same knobs: what the cables add comes on top.
    plays.remote.turn(level, "level", -40.0).unwrap();
    plays.remote.turn(level, "pan", -50.0).unwrap();
    plays.on(4_800);
    plays.moved();
    plays.on(24_000);
    let all = plays.moved();
    near(all[0].2[1], -35.0, 0.01);
    near(all[1].2[0], left - 50.0, 0.5);
    near(all[1].2[1], right - 50.0, 0.5);
    // At its lowest it's silent, and that has a number too.
    plays.remote.turn(level, "level", -60.0).unwrap();
    plays.remote.turn(energy, "value", 0.0).unwrap();
    plays.on(4_800);
    plays.moved();
    plays.on(1_200);
    assert_eq!(plays.moved()[0].2, [-60.0; 2]);

    plays.remote.change(without, When::Now, &[]).unwrap();
    plays.on(4_800);
    plays.moved();
    plays.on(1_200);
    let left: Vec<_> = plays.moved().iter().map(|one| one.1).collect();
    assert_eq!(left, ["level"]);
}

#[test]
fn a_setting_in_a_notes_box_is_told_over_the_notes_that_sound() {
    let mut w = Write::default();
    let still = Set::Still;
    let notes = w.notes_box(&[("release", still(5.0)), ("sustain", still(100.0))]);
    let tone = w.inside(notes, "test_shows", &[]);
    let filter = w.inside(notes, "filter", &[("cutoff", still(200.0))]);
    let opens = [("attack", still(1.0)), ("decay", still(1_000.0))];
    let opens = w.inside(notes, "envelope", &opens);
    w.cable(opens, filter, Goes::Setting("cutoff", 24.0));
    w.chain(&[tone, filter, notes]);
    // At half a second and at three quarters. Both end after a second and a quarter.
    w.plays(once([note(960, 1_440, 60, 127), note(1_440, 960, 64, 127)]));
    let mut plays = Plays::new(&w.plan(tempo(120.0), notes));
    plays.remote.watch(&[filter]);
    let mut now = |samples: usize| {
        plays.on(samples);
        plays.moved();
        plays.on(320);
        let all = plays.moved();
        let [(node, "cutoff", span)] = all[..] else {
            panic!("{all:?}");
        };
        assert_eq!(node, filter);
        span
    };
    assert_eq!(now(12_000), [200.0; 2], "where a note would begin");
    let [least, most] = now(11_680 + 11_520);
    assert!(
        least > 210.0 && most < 700.0 && most / least < 1.2,
        "{least} to {most}"
    );
    // The second has just begun, and the first is further down.
    let [least, most] = now(640);
    assert!(
        least > 210.0 && least < 600.0 && most > 700.0 && most < 801.0,
        "{least} to {most}"
    );
    now(24_000);
    assert_eq!(now(9_600), [200.0; 2], "both are over");
}
