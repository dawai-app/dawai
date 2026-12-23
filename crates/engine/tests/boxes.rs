//! What comes into a Notes box from outside, more than one box, what may go in one, and stopping.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Where the note of most tests begins: tick 41 is sample 1,025, one into a block.
const AT: i64 = 41;
const ON: usize = 1_025;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// One note that's held all through a test.
fn held() -> Vec<Pattern> {
    once([note(AT, 900, 60, 127)])
}

#[test]
fn sound_from_outside_reaches_a_voice_on_both_sides() {
    // `late`: it comes late. `shut`: it comes from another track, and its cable is shut before the song starts.
    let sound = |late: bool, other_track: bool, shut: bool| {
        let mut w = Write::default();
        let mut from = w.node("test_sides", &[]);
        if late {
            let sides = from;
            from = w.node("test_late", &[]);
            w.chain(&[sides, from]);
        }
        if other_track {
            w.track();
        }
        let notes = w.notes_box(&[]);
        let through = w.inside(notes, "test_breaks", &[]);
        let into = w.chain(&[from, through]);
        w.chain(&[through, notes]);
        w.plays(held());
        let ready = Ready::new(w.plan(tempo(120.0), notes), RATE).unwrap();
        let (mut player, mut remote) = Player::new(ready, START).unwrap();
        if shut {
            remote.shut(into, true).unwrap();
        }
        assert_eq!(player.late(), if late { 144 } else { 0 });
        let mut sound = vec![[0.0; 2]; player.late() + 9_000];
        player.fill(&mut sound);
        sound.split_off(player.late())
    };
    for late in [false, true] {
        // The voice's blocks begin partway into the engine's, so it hears what's outside this much later.
        let behind = if late { (ON + 144) % 32 } else { 1 };
        for other_track in [false, true] {
            let heard = sound(late, other_track, false);
            for i in ON + 5..8_000 {
                let n = (i - behind + 1) as f32;
                assert_eq!(heard[i], [n, -3.0 * n], "{late}, {other_track}, at {i}");
            }
        }
        let shut = sound(late, true, true);
        assert!(shut[ON + 5..].iter().all(|x| *x == [0.0; 2]));
    }
}

#[test]
fn a_trigger_reaches_a_node_in_a_box() {
    for outside in [true, false] {
        let mut w = Write::default();
        let sides = w.node("test_sides", &[]);
        let notes = w.notes_box(&[]);
        let list = w.inside(notes, "test_list", &[]);
        let count = w.inside(notes, "test_count_up", &[]);
        w.cable(if outside { sides } else { count }, list, Goes::Trigger);
        w.chain(&[list, notes]);
        w.plays(held());
        let heard = w.hear(tempo(120.0), notes, START, 8_000);
        for i in ON + 5..7_000 {
            let wants = if outside { i } else { i - ON + 1 };
            assert_eq!(heard[i][1], wants as f32, "outside {outside}, at {i}");
        }
    }
}

#[test]
fn each_track_plays_its_own_notes() {
    let mut w = Write::default();
    let mut boxes = vec![];
    for track in 0..3 {
        w.track();
        let notes = w.notes_box(&[]);
        let ping = w.inside(notes, "test_ping", &[]);
        w.chain(&[ping, notes]);
        w.plays(once([note(AT + track * 100, 50, 60, 127)]));
        boxes.push(notes);
    }
    w.track();
    let mix = w.node("in", &[]);
    for notes in boxes {
        w.chain(&[notes, mix]);
    }
    let heard = w.hear(tempo(120.0), mix, START, 9_000);
    assert_eq!(clicks(&heard), [ON + 10, ON + 2_510, ON + 5_010]);
}

#[test]
fn a_control_goes_from_one_box_into_another() {
    for fast in [true, false] {
        let mut w = Write::default();
        let first = w.notes_box(&[]);
        let ping = w.inside(first, "test_ping", &[]);
        w.chain(&[ping, first]);
        let control = if fast {
            let set = [("attack", still(50.0)), ("sustain", still(100.0))];
            w.inside(first, "envelope", &set)
        } else {
            let told = w.inside(first, "test_told", &[]);
            let follow = w.inside(first, "test_follow", &[]);
            w.chain(&[told, follow]);
            follow
        };
        let second = w.notes_box(&[]);
        let probe = w.inside(second, "test_semitones", &[]);
        w.cable(control, probe, Goes::Setting("x", 10.0));
        w.chain(&[probe, second]);
        w.plays(held());
        let heard = w.hear(tempo(120.0), second, START, 9_000);
        // The envelope gets to 10 in 2,400 samples, and the note's age in 24,000.
        let long = if fast { 240.0 } else { 2_400.0 };
        for i in 100..5_000 {
            near(heard[ON + i][0], (i as f32 / long).min(10.0), 100.0 / long);
        }
    }
}

#[test]
fn what_moves_a_setting_from_outside_is_the_same_beside_a_control_in_the_box() {
    // The one in the box gives 0, so it changes nothing. The one outside goes up by 48 semitones in 6,000 samples.
    let sound = |outside: &str, inside: Option<&str>, at: i64| {
        let mut w = Write::default();
        let place = w.node("test_place", &[("cycle", still(0.25))]);
        let follow = w.node(outside, &[]);
        w.chain(&[place, follow]);
        let notes = w.notes_box(&[]);
        let probe = w.inside(notes, "test_hz_fast", &[("x", still(100.0))]);
        w.cable(follow, probe, Goes::Setting("x", 48.0));
        if let Some(inside) = inside {
            let zero = w.inside(notes, inside, &[]);
            w.cable(zero, probe, Goes::Setting("x", 12.0));
        }
        w.chain(&[probe, notes]);
        w.plays(once([note(at, 400, 60, 127)]));
        w.hear(tempo(120.0), notes, START, 11_000)
    };
    for at in 300..332 {
        let on = at as usize * 25;
        for outside in ["test_follow", "test_follow_fast"] {
            let alone = sound(outside, None, at);
            for i in 5..2_000 {
                // Where it is as the sample plays, or up to a block behind that.
                let ticks = (alone[on + i][0] / 100.0).log2() * 12.0 / 48.0 * 6_000.0;
                let behind = (on + i + 1 - 6_000) as f32 - ticks;
                let most = match outside {
                    "test_follow" => (i + 1).min(31) as f32 + 1.5,
                    _ => 32.5, // a fast one is that late from the start
                };
                assert!(
                    (-0.5..most).contains(&behind),
                    "{outside}, {at}, {i}: {behind}"
                );
            }
            for inside in ["test_follow", "test_follow_fast"] {
                let beside = sound(outside, Some(inside), at);
                for i in on + 5..on + 2_000 {
                    near(beside[i][0] / alone[i][0], 1.0, 1e-3);
                }
            }
        }
    }
}

#[test]
fn a_node_that_is_off_in_a_box_lets_sound_through() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let count = w.inside(notes, "test_count_up", &[]);
    let breaks = w.inside(notes, "test_breaks", &[("how", still(NOT_A_NUMBER))]);
    w.find(breaks).on = false;
    w.chain(&[count, breaks, notes]);
    w.plays(held());
    let ready = Ready::new(w.plan(tempo(120.0), notes), RATE).unwrap();
    let mut sound = vec![];
    let failed = render(ready, START, 5_000, |p| sound.extend_from_slice(p)).unwrap();
    assert!(failed.is_empty());
    for i in ON + 5..5_000 {
        assert_eq!(sound[i][0], (i - ON + 1) as f32);
    }
}

#[test]
fn a_note_that_begins_as_a_node_fails_is_silent() {
    // Nine notes, so two groups of voices. All are let go at the top of a slow wave, and the next nine begin with a node
    // that has gone wrong by then.
    let mut w = Write::default();
    let set = [("voices", still(20.0)), ("release", still(1.0))];
    let notes = w.notes_box(&set);
    let how = [("how", breaks_at(600, NOT_A_NUMBER))];
    let breaks = w.inside(notes, "test_breaks_sound", &how);
    w.chain(&[breaks, notes]);
    let nine = |at, long| (0..9).map(move |i| note(at, long, 50 + i, 127));
    w.plays(once(nine(0, 200).chain(nine(800, 300))));
    let ready = Ready::new(w.plan(tempo(120.0), notes), RATE).unwrap();
    let mut sound = vec![];
    let failed = render(ready, START, 24_000, |p| sound.extend_from_slice(p)).unwrap();
    assert_eq!(failed.len(), 1);
    assert!(sound[..5_000].iter().any(|x| x[0] > 8.9));
    assert!(sound[19_000..].iter().all(|x| *x == [0.0; 2]));
}

#[test]
fn a_taken_voice_fades_as_late_as_the_box_is() {
    let sound = |late: bool, is: &str, notes: [Note; 2]| {
        let mut w = Write::default();
        let one = w.notes_box(&[("voices", still(1.0))]);
        let node = w.inside(one, is, &[]);
        w.chain(&[node, one]);
        if late {
            // A silent way through something late, beside the sound.
            let silent = w.inside(one, "test_semitones", &[]);
            let late = w.inside(one, "test_late", &[]);
            w.chain(&[silent, late, one]);
        }
        w.plays(once(notes));
        w.hear(tempo(120.0), one, START, 14_000)
    };
    // The first is so short that only its fade is heard, and its click is right at its start.
    let short = [note(100, 4, 60, 127), note(104, 200, 62, 127)];
    let long = [note(0, 2_000, 60, 127), note(404, 2_000, 62, 127)];
    for (is, notes) in [("test_ping", short), ("test_count_up", long)] {
        let (on_time, late) = (sound(false, is, notes), sound(true, is, notes));
        assert!(on_time.iter().any(|x| x[0] >= 1.0));
        for i in 0..14_000 {
            near(late[i][0], on_time[i][0], on_time[i][0].abs() * 0.14 + 1e-4);
        }
    }
}

#[test]
fn only_nodes_that_run_for_each_note_go_in_a_box() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let limiter = w.inside(notes, "limiter", &[]);
    w.chain(&[limiter, notes]);
    let ready = Ready::new(w.plan(tempo(120.0), notes), RATE);
    let why = ready.err().unwrap();
    assert!(why.contains("can't go inside"), "{why}");
}

#[test]
fn there_is_room_for_as_many_voices_as_there_can_ever_be() {
    // Set by a curve that goes down later, or moved there by a cable.
    let sixty = curve(&[(0, 60.0), (400, 2.0)], Then::Hold);
    for (voices, moved) in [(sixty, false), (still(1.0), true)] {
        let mut w = Write::default();
        let sides = w.node("test_sides", &[]);
        let follow = w.node("test_follow", &[]);
        w.chain(&[sides, follow]);
        let notes = w.notes_box(&[("voices", voices)]);
        if moved {
            w.cable(follow, notes, Goes::Setting("voices", 63.0));
        }
        let ping = w.inside(notes, "test_ping", &[]);
        w.chain(&[ping, notes]);
        w.plays(once((0..60).map(|i| note(AT, 100, 30 + i, 127))));
        let heard = w.hear(tempo(120.0), notes, START, 3_000);
        assert_eq!(heard[ON + 10][0], 60.0);
    }
}

#[test]
fn stopping_is_prompt_and_asking_twice_changes_nothing() {
    // Where the song is, with a stop asked for in these blocks.
    let sound = |asks: &[usize], late: bool| {
        let mut w = Write::default();
        let place = w.node("test_place", &[("cycle", still(1_024.0))]);
        if late {
            let sides = w.node("test_sides", &[]);
            let later = w.node("test_later", &[]);
            w.chain(&[sides, later, place]);
        }
        let ready = Ready::new(w.plan(tempo(120.0), place), RATE).unwrap();
        let (mut player, mut remote) = Player::new(ready, START).unwrap();
        let mut sound = vec![[0.0; 2]; 32_000];
        for (i, piece) in sound.chunks_mut(32).enumerate() {
            if asks.contains(&i) {
                remote.stop().unwrap();
            }
            player.fill(piece);
        }
        sound.iter().map(|x| x[0]).collect::<Vec<_>>()
    };
    for late in [false, true] {
        let once = sound(&[300], late);
        assert!(
            once == sound(&[300, 303, 400], late),
            "asking again moved it"
        );
        let stopped = once.iter().position(|x| *x == once[31_999]).unwrap();
        assert!((9_600..10_300).contains(&stopped), "{stopped}");
        let going = &once[400..stopped];
        assert!(going.windows(2).all(|w| w[1] >= w[0]), "it went back");
    }
}

#[test]
fn a_late_node_in_a_box_knows_where_the_song_is() {
    let cycle = [("cycle", still(4.0))];
    let mut w = Write::default();
    let place = w.node("test_place", &cycle);
    let song = w.hear(tempo(120.0), place, START, 9_000);
    // What makes it late is outside the box, or in it.
    for outside in [true, false] {
        let mut w = Write::default();
        let sides = w.node("test_sides", &[]);
        let late = w.node("test_late", &[]);
        w.chain(&[sides, late]);
        let notes = w.notes_box(&[]);
        let place = w.inside(notes, "test_place", &cycle);
        if outside {
            w.chain(&[late, place]);
        } else {
            let ping = w.inside(notes, "test_ping", &[]);
            let late = w.inside(notes, "test_late", &[]);
            w.chain(&[ping, late, place]);
        }
        w.chain(&[place, notes]);
        w.plays(held());
        let heard = w.hear(tempo(120.0), notes, START, 9_000);
        for i in ON + 5..8_000 {
            near(heard[i][0], song[i][0], 3e-6);
        }
    }
}
