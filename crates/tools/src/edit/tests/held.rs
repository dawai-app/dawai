//! A hand's hold on a node that a swap replaces isn't on the number that's set on the one that comes.
use super::*;
use stage::{Act, Long};

/// A compressor with a hand on its amount, or that had one, and a swap of it that waits for bar 9. The song is playing.
fn swapped_under_a_hand(is: &str, is_on: bool) -> (Pretend, Id) {
    let mut desk = desk();
    let voice = desk.song.voice;
    let squash = desk.song.made.node(voice, "compressor", "Squash");
    desk.seen = Some(Seen::from_now(desk.song.made.song()));
    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(24_000);
    assert!(stage.turns(squash, "amount", 1.0.into(), &who("Robin")));
    let swap = json!({"steps": [{"swap": "bass/squash", "is": is}], "when": "bar 9"});
    desk.call(edit, swap).unwrap();
    if !is_on {
        // The hand is off, and keeps it where it was.
        desk.song.made.stage.holds(squash, "amount");
    }
    assert_eq!(desk.stage().settings().len(), 1);
    (desk, squash)
}

/// A compressor's amount is in %, and a drive's in dB.
#[test]
fn a_number_for_a_swapped_node_is_not_said_to_be_held() {
    for is_on in [true, false] {
        let (mut desk, _) = swapped_under_a_hand("drive", is_on);
        let says = desk.does(json!([{"set": {"bass/squash.amount": "12 dB"}}]));
        assert!(says.contains("12 dB"), "{says}");
        for wrong in ["has a hand on", "was moved by", "isn't heard"] {
            assert!(!says.contains(wrong), "{is_on}: {says}");
        }
    }
}

/// A squeeze's amount is in % too, so the hold goes over to it.
#[test]
fn a_hold_that_goes_over_to_the_new_node_is_still_said() {
    for (is_on, line) in [(true, "has a hand on"), (false, "was moved by")] {
        let (mut desk, _) = swapped_under_a_hand("squeeze", is_on);
        let says = desk.does(json!([{"set": {"bass/squash.amount": "12 %"}}]));
        assert!(says.contains(line), "{is_on}: {says}");
    }
}

/// What the hand left is heard on the compressor, so it's in %. What's in the song is the drive's, in dB.
#[test]
fn a_held_number_is_named_in_the_unit_that_is_heard() {
    for is_on in [true, false] {
        let (mut desk, _) = swapped_under_a_hand("drive", is_on);
        let one = desk.look("bass/squash.amount");
        assert!(one.starts_with("Bass/Squash.amount is 1 % now: "), "{one}");
        assert!(one.contains("; the song has 6 dB. "), "{one}");
        let all = desk.look("bass/squash");
        assert!(all.contains("amount 1 % now ["), "{is_on}: {all}");
    }
}

/// The same for a ramp: one on its way says where it goes in %, too.
#[test]
fn a_ramp_on_the_old_node_is_named_in_its_unit() {
    for (bars, how) in [
        (32, "a ramp by you is taking it to 90 %, since bar 1"),
        (1, "a ramp by you from bar 1 left it there"),
    ] {
        let mut desk = desk();
        let voice = desk.song.voice;
        let squash = desk.song.made.node(voice, "compressor", "Squash");
        desk.seen = Some(Seen::from_now(desk.song.made.song()));
        let stage = &mut desk.song.made.stage;
        stage.play();
        stage.play_to(24_000);
        let ramp = Act::Ramp {
            node: squash,
            setting: "amount".into(),
            to: 90.0,
            over: Long::Bars(bars),
        };
        let ask = Ask::agent(by("me")).at(When::Now);
        stage.cue("ramp", vec![ramp], ask).unwrap();
        stage.play_to(48_000 * 6);
        let swap = json!({"steps": [{"swap": "bass/squash", "is": "drive"}], "when": "bar 9"});
        desk.call(edit, swap).unwrap();
        let one = desk.look("bass/squash.amount");
        assert!(one.contains(how), "{one}");
        assert!(one.contains(" % now: "), "{one}");
        assert!(one.contains("; the song has 6 dB. "), "{one}");
    }
}

/// Nothing holds it, and the compressor's own 50 is heard until the drive comes.
#[test]
fn a_swapped_nodes_stored_number_is_named_in_its_unit() {
    let mut desk = desk();
    let voice = desk.song.voice;
    desk.song.made.node(voice, "compressor", "Squash");
    desk.seen = Some(Seen::from_now(desk.song.made.song()));
    desk.song.made.stage.play();
    desk.song.made.stage.play_to(24_000);
    let swap = json!({"steps": [{"swap": "bass/squash", "is": "drive"}], "when": "bar 9"});
    desk.call(edit, swap).unwrap();
    let one = desk.look("bass/squash.amount");
    assert!(
        one.starts_with("Bass/Squash.amount is 50 % now, 6 dB"),
        "{one}"
    );
}
