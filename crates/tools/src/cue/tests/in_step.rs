use super::*;
use song::Value;

/// Bass has `Idea`, one bar, in Row 1. Pads get `Long`, four bars, and `Short`, one bar, and Reverb `Other`, four bars.
fn jam() -> Pretend {
    let mut song = playing();
    let made = &mut song.song.made;
    let [pads, reverb] = ["Pads", "Reverb"].map(|name| {
        let mut tracks = made.stage.song().records().of(Kind::Track);
        let found = tracks.find(|(_, track)| track.get("name") == Some(&Value::from(name)));
        found.unwrap().0
    });
    let row = made.make(Kind::Row, [("name", "Row 2".into()), ("order", 2.0.into())]);
    let long = made.grid_clip(pads, "Long", row);
    made.set(long, "loop", quarters(16.0), "Robin");
    let other = made.grid_clip(reverb, "Other", row);
    made.set(other, "loop", quarters(16.0), "Robin");
    let third = made.make(Kind::Row, [("name", "Row 3".into()), ("order", 3.0.into())]);
    made.grid_clip(pads, "Short", third);
    song
}

impl Pretend {
    /// Two seconds a bar: plays to the middle of the bar before this one.
    fn to_before(&mut self, bar: i64) {
        let sample = (bar - 1) * 96_000 - 48_000;
        self.song.made.stage.play_to(sample);
    }

    fn launches(&mut self, name: &str) -> String {
        self.cues(json!({"do": [{"launch": name}]}))
    }
}

const THIRD: &str = " That's bar 3 of the 4 that go round, so it isn't in step with them. \"when\": \"loop\" brings it in at the top.";

/// The others' four bars come in at bar 2, so bar 4 of the song is the third of their round.
#[test]
fn a_four_bar_clip_on_the_third_bar_is_told_and_a_one_bar_clip_is_not() {
    let mut song = jam();
    song.launches("pads/long");
    song.to_before(4);
    let said = song.launches("reverb/other");
    assert!(said.ends_with(THIRD), "{said}");

    let mut song = jam();
    song.launches("pads/long");
    song.to_before(4);
    let said = song.launches("bass/idea");
    assert!(!said.contains("step"), "{said}");
    // At the top of their round a long one is in step too.
    let said = song.cues(json!({"do": [{"launch": "reverb/other"}], "when": "loop"}));
    assert!(!said.contains("step"), "{said}");
}

#[test]
fn the_others_are_what_still_goes_round_after_the_launch() {
    let mut song = jam();
    song.launches("pads/long");
    song.to_before(4);
    // It takes the four bars' own track over, so nothing is left to be in step with.
    let said = song.launches("pads/long");
    assert!(!said.contains("step"), "{said}");

    // Stopped in the same call, it isn't one of the others.
    let mut song = jam();
    song.launches("pads/long");
    song.to_before(4);
    let said = song.cues(json!({"do": [{"stop": "pads"}, {"launch": "reverb/other"}]}));
    assert!(!said.contains("step"), "{said}");

    // One that still waits for an earlier moment is.
    let mut song = jam();
    song.launches("pads/long");
    let said = song.cues(json!({"do": [{"launch": "reverb/other"}], "when": "bar 4"}));
    assert!(said.contains("That's bar 3 of the 4"), "{said}");

    // Of several in one launch, the one that's shifted is named.
    let mut song = jam();
    song.launches("pads/short");
    song.cues(json!({"do": [{"loop": "bars 1-4"}]}));
    song.to_before(3);
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}, {"launch": "reverb/other"}]}));
    let says = "That's bar 3 of the 4 that go round, so Reverb/Other isn't in step with them.";
    assert!(said.contains(says), "{said}");
}
