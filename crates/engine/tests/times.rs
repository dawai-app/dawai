//! How long each track takes, as whoever says which use the most asks for it.
mod common;
use common::*;
use engine::*;
use time::*;

/// One track with a single node, and one with sixty. Each of those is a node that does something.
fn plan() -> (Plan, NodeId, NodeId) {
    let mut w = Write::default();
    let light = w.node("test_sides", &[]);
    w.track();
    let heavy: Vec<_> = (0..60).map(|_| w.node("test_sides", &[])).collect();
    let mut plan = w.plan(tempo(120.0), light);
    plan.tracks[0].loud = Some(light);
    plan.tracks[1].loud = Some(heavy[0]);
    (plan, light, heavy[0])
}

#[test]
fn its_only_measured_while_someone_asks_and_the_heavy_track_took_longer() {
    let (plan, light, heavy) = plan();
    let start = Start {
        at: Ticks(0),
        round: None,
    };
    let ready = Ready::new(plan.clone(), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, start).unwrap();
    let mut sound = vec![[0.0; 2]; 48_000];
    let mut play = || {
        let before = kit::CountMemory::uses();
        player.fill(&mut sound);
        assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
    };
    play();
    assert_eq!(remote.track_times(), [(light, 0), (heavy, 0)]);
    remote.time_tracks(true);
    // The computer may do something else while the light one is measured. It won't five times in a row.
    let mut is_heavier = |remote: &mut Remote| {
        (0..5).any(|_| {
            play();
            let [(_, light), (_, heavy)] = remote.track_times()[..] else {
                panic!("there are two tracks");
            };
            assert!(light > 0);
            light < heavy
        })
    };
    assert!(is_heavier(&mut remote));
    // It goes on in another plan, until nobody asks any more.
    remote.change(plan, When::Now, &[]).unwrap();
    assert!(is_heavier(&mut remote));
    remote.time_tracks(false);
    play();
    assert_eq!(remote.track_times(), [(light, 0), (heavy, 0)]);
}
