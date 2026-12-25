//! While the song stands still, what rings goes by the tempo it's told.
mod common;
use common::notes::{note, once};
use common::*;
use engine::*;
use time::*;

/// The song goes at this tempo, and what's heard is the tempo that nodes are told, also those that are late.
const SONG: f64 = 120.0;
/// 40 ms, in blocks.
const GLIDE: usize = 60;
const BLOCK: usize = kit::BLOCK;

fn plan(bpm: f64, late: bool) -> Plan {
    let mut w = Write::default();
    let before = w.node(if late { "test_latest" } else { "in" }, &[]);
    let pace = w.node("test_pace", &[]);
    let out = w.node("out", &[]);
    w.chain(&[before, pace, out]);
    w.plan(tempo(bpm), out)
}

fn player(late: bool) -> (Player, Remote) {
    Player::new(
        Ready::new(plan(SONG, late), RATE).unwrap(),
        Start::at(Ticks(0)),
    )
    .unwrap()
}

/// One number for each block.
fn plays(player: &mut Player, blocks: usize) -> Vec<f32> {
    let mut sound = vec![[0.0; 2]; blocks * BLOCK];
    player.fill(&mut sound);
    sound.chunks(BLOCK).map(|block| block[0][0]).collect()
}

/// On the first sample after so many blocks the song begins again, at this tempo.
fn begins(remote: &mut Remote, blocks: usize, bpm: f64) {
    let (at, map) = ((blocks * BLOCK) as i64, tempo(bpm));
    let course = Course::begin(Ticks(0), None, (at, Ticks(1_000)), &map, RATE as f64);
    remote.begin_again(plan(bpm, false), course, &[]).unwrap();
}

fn all_are(blocks: &[f32], bpm: f64) {
    blocks.iter().for_each(|is| near(*is, bpm as f32, 0.01));
}

#[test]
fn it_glides_there_in_40_ms_and_a_new_one_goes_on_from_where_it_is() {
    let (mut player, mut remote) = player(false);
    all_are(&plays(&mut player, 100), SONG);
    remote.stop().unwrap();
    let stopped = plays(&mut player, 100);
    all_are(&stopped, SONG);
    let at = remote.next();

    remote.rings_at(60.0).unwrap();
    let down = plays(&mut player, GLIDE + 20);
    for (i, is) in down.iter().take(GLIDE).enumerate() {
        near(*is, 120.0 - (i + 1) as f32, 0.01);
    }
    all_are(&down[GLIDE..], 60.0);
    // Half on its way up it's told to go down again.
    remote.rings_at(180.0).unwrap();
    near(plays(&mut player, GLIDE / 2)[GLIDE / 2 - 1], 120.0, 0.01);
    remote.rings_at(90.0).unwrap();
    let down = plays(&mut player, GLIDE + 20);
    near(down[0], 119.5, 0.01);
    all_are(&down[GLIDE - 1..], 90.0);
    assert_eq!(remote.next(), at, "the song stands where it stood");
    assert!([0.0, -1.0, f64::NAN, f64::INFINITY].map(|x| remote.rings_at(x).is_err()) == [true; 4]);
}

/// The player plays on for a moment after the song was told to stop, and with a cue's stop for longer.
#[test]
fn told_before_the_stop_has_come_it_waits_for_that() {
    for late in [false, true] {
        let (mut player, mut remote) = player(late);
        plays(&mut player, 100);
        remote.stop_at(150 * BLOCK as i64).unwrap();
        remote.rings_at(60.0).unwrap();
        let all = plays(&mut player, 300);
        // That node is 80 ms late, and the song stops that much later for it.
        let stops = 50 + if late { 3_840 / BLOCK } else { 0 };
        all_are(&all[..stops], SONG);
        all_are(&all[stops + GLIDE + 1..], 60.0);
        let steps = all.windows(2).map(|w| (w[1] - w[0]).abs());
        assert!(steps.fold(0.0, f32::max) < 1.01, "it doesn't glide");
    }
}

#[test]
fn a_song_that_begins_again_has_its_own_tempo_from_its_first_block() {
    let (mut player, mut remote) = player(false);
    plays(&mut player, 100);
    remote.stop().unwrap();
    plays(&mut player, 50);
    // In the middle of a glide.
    remote.rings_at(60.0).unwrap();
    begins(&mut remote, 170, 200.0);
    let all = plays(&mut player, 100);
    assert!(all[19] > 60.0 && all[19] < SONG as f32, "{}", all[19]);
    all_are(&all[20..], 200.0);
    // What was told before that is over with it, also what never began.
    remote.stop().unwrap();
    remote.rings_at(60.0).unwrap();
    begins(&mut remote, 251, 150.0);
    plays(&mut player, 60);
    remote.stop().unwrap();
    all_are(&plays(&mut player, 200)[..], 150.0);
}

/// Play and Pause, one right after the other, take nothing away: the song never began.
#[test]
fn a_song_that_never_began_again_takes_nothing_away() {
    let (mut player, mut remote) = player(false);
    plays(&mut player, 100);
    remote.stop().unwrap();
    remote.rings_at(60.0).unwrap();
    begins(&mut remote, 200, 150.0);
    remote.stop().unwrap();
    all_are(&plays(&mut player, 300)[100..], 60.0);
}

/// A note in a Notes box is let go when the song stops, and still sounds for a while.
#[test]
fn notes_that_still_ring_go_by_it_too() {
    let hears = |told: bool| {
        let mut w = Write::default();
        let notes = w.notes_box(&[("release", Set::Still(2_000.0))]);
        let pace = w.inside(notes, "test_pace", &[]);
        w.chain(&[pace, notes]);
        w.plays(once([note(0, 100_000, 60, 100)]));
        let ready = Ready::new(w.plan(tempo(SONG), notes), RATE).unwrap();
        let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
        plays(&mut player, 100);
        remote.stop().unwrap();
        plays(&mut player, 20);
        if told {
            remote.rings_at(60.0).unwrap();
        }
        plays(&mut player, 200)
    };
    let (is, was) = (hears(true), hears(false));
    assert!(was[199] > 1.0, "it's silent already");
    for (i, (is, was)) in is.iter().zip(&was).enumerate() {
        let gone = (i + 1).min(GLIDE) as f32;
        near(is / was, 1.0 - gone / 120.0, 0.001);
    }
}
