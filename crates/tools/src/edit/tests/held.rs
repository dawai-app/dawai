//! A hand's hold on a node that a swap replaces isn't on the number that's set on the one that comes.
use super::*;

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
