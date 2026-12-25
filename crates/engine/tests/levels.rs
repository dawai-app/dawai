//! How loud each track has been, as whoever draws meters asks for it.
mod common;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};
/// Whole blocks, and less than 128 samples before the click: it comes at tick 961, and a tick at 120 is 25 samples.
const BEFORE: usize = 748 * 32;

/// A track that clicks once, and one that goes on for ever, twice as far on the right as on the left. Only what's named is
/// measured, also when it isn't heard, as the click here.
fn plan() -> (Plan, NodeId, NodeId) {
    let mut w = Write::default();
    let click = w.node("test_click", &[("hit", changes([961]))]);
    w.track();
    let sides = w.node("test_sides", &[]);
    let mut plan = w.plan(tempo(120.0), sides);
    plan.tracks[0].loud = Some(click);
    plan.tracks[1].loud = Some(sides);
    (plan, click, sides)
}

#[test]
fn a_loud_moment_is_told_once_also_when_another_plan_takes_over() {
    // In the last one the player is done with the first plan before anyone asks.
    for (changes_plan, is_tidied) in [(false, false), (true, false), (true, true)] {
        let (plan, click, sides) = plan();
        let ready = Ready::new(plan.clone(), RATE).unwrap();
        let (mut player, mut remote) = Player::new(ready, START).unwrap();
        let mut sound = vec![[0.0; 2]; BEFORE];
        let mut play = |samples: usize| {
            sound.resize(samples, [0.0; 2]);
            let before = kit::CountMemory::uses();
            player.fill(&mut sound);
            assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
        };
        play(BEFORE);
        let far = BEFORE as f32;
        assert_eq!(
            remote.levels(),
            [(click, [0.0; 2]), (sides, [far, 3.0 * far])]
        );
        // The click comes, and then a plan takes over before anyone asks.
        play(128);
        if changes_plan {
            remote.change(plan, When::Now, &[]).unwrap();
        }
        play(64);
        if is_tidied {
            remote.tidy();
            assert!(!remote.has_some_away());
        }
        let told = remote.levels();
        assert_eq!(
            told[0],
            (click, [1.0; 2]),
            "with a new plan: {changes_plan}, tidied: {is_tidied}"
        );
        assert_eq!(told[1], (sides, [far + 192.0, 3.0 * (far + 192.0)]));
        play(64);
        remote.tidy();
        assert_eq!(remote.levels()[0], (click, [0.0; 2]));
    }
}

#[test]
fn a_track_can_only_name_a_node_that_gives_sound() {
    let (mut plan, _, _) = plan();
    plan.tracks[0].loud = Some(NodeId(99));
    let no = Ready::new(plan, RATE).err().unwrap();
    assert!(no.contains("no node 99"), "{no}");
}
