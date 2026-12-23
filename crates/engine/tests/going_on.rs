//! Where a player has got to, so that another can go on from there.
mod common;
use common::*;
use engine::*;
use time::*;

/// At 120 a minute and 48,000 samples a second, a tick is 25 samples.
const TICK: usize = 25;

/// Says where in the song each sample is, behind a node that's 144 samples late, or not.
fn says_where(late: bool) -> Plan {
    let mut w = Write::default();
    let first = w.node(if late { "test_late" } else { "in" }, &[]);
    let place = w.node("test_place", &[("cycle", Set::Still(1024.0))]);
    w.chain(&[first, place]);
    w.plan(tempo(120.0), place)
}

#[test]
fn it_says_where_the_next_sound_is_whatever_is_asked_for_at_a_time() {
    let ready = Ready::new(says_where(false), RATE).unwrap();
    let (mut player, remote) = Player::new(ready, Start::at(Ticks(7))).unwrap();
    assert_eq!(remote.place(), Start::at(Ticks(7)));
    let mut played = 0;
    for much in [1, 24, 25, 31, 32, 33, 512, 1_000, 7] {
        player.fill(&mut vec![[0.0; 2]; much]);
        played += much;
        let tick = 7 + played.div_ceil(TICK) as i64;
        assert_eq!(remote.place(), Start::at(Ticks(tick)), "{played}");
    }
}

#[test]
fn what_nodes_delay_is_left_off() {
    let ready = Ready::new(says_where(true), RATE).unwrap();
    let (mut player, remote) = Player::new(ready, Start::at(Ticks(960))).unwrap();
    assert_eq!(player.late(), 144);
    player.fill(&mut [[0.0; 2]; 144]);
    // Nothing of the song has been heard yet.
    assert_eq!(remote.place().at, Ticks(960));
    player.fill(&mut [[0.0; 2]; 10 * TICK]);
    assert_eq!(remote.place().at, Ticks(970));
}

#[test]
fn it_goes_round_with_the_loop() {
    let round = Some((Ticks(100), Ticks(600)));
    let start = Start {
        at: Ticks(50),
        round,
    };
    let ready = Ready::new(says_where(false), RATE).unwrap();
    let (mut player, remote) = Player::new(ready, start).unwrap();
    let mut at = Ticks(50);
    for tick in 0..2_000 {
        assert_eq!(remote.place(), Start { at, round }, "{tick}");
        // In two parts, so it's also asked between two ticks. The next one is then the one to go on from.
        player.fill(&mut [[0.0; 2]; 3]);
        at = if at == Ticks(599) {
            Ticks(100)
        } else {
            Ticks(at.0 + 1)
        };
        assert_eq!(remote.place().at, at);
        player.fill(&mut [[0.0; 2]; TICK - 3]);
    }
}

#[test]
fn another_player_goes_on_from_there_even_at_another_rate() {
    let start = Start {
        at: Ticks(960),
        round: Some((Ticks(0), Ticks(1_920))),
    };
    for (rate, samples) in [(48_000, 30_000), (96_000, 60_000), (44_100, 27_563)] {
        for late in [false, true] {
            let ready = Ready::new(says_where(late), 48_000).unwrap();
            let (mut player, remote) = Player::new(ready, start).unwrap();
            player.fill(&mut vec![[0.0; 2]; 31_111]);

            let ready = Ready::new(says_where(late), rate).unwrap();
            let (mut next, _) = Player::new(ready, remote.place()).unwrap();
            let late = next.late();
            next.fill(&mut vec![[0.0; 2]; late]);
            // Both play for the same time, and are then in the same place, to within a tick or so.
            let mut sound = [vec![[0.0; 2]; 30_000], vec![[0.0; 2]; samples]];
            player.fill(&mut sound[0]);
            next.fill(&mut sound[1]);
            let [a, b] = sound.map(|sound| sound[sound.len() - 1][0]);
            near(a, b, 2.0 / 960.0 / 1_024.0);
        }
    }
}
