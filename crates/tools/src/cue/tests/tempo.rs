//! `song.tempo` in `cue`, and what the other tools say while it's moved.
use super::*;

impl Pretend {
    fn asks(&mut self, tool: fn(&mut Call) -> Result<String, Refusal>, fields: Value) -> String {
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: self,
        };
        tool(&mut call).unwrap_or_else(|no| no.to_string())
    }

    fn does_now(&mut self, what: Value) -> String {
        self.cues(json!({"do": [what], "when": "now"}))
    }

    /// Two seconds a bar at the song's own tempo.
    fn goes_on(&mut self, samples: i64) {
        let stage = &mut self.song.made.stage;
        stage.play_to(stage.played() + samples);
    }
}

const NOT_SAVED: &str =
    "It isn't saved in the song. To go back to the song's own tempo: {\"back\": \"song.tempo\"}.";

#[test]
fn a_ramp_on_the_tempo_from_the_first_word_to_the_way_back() {
    let mut song = playing();
    let said = song.cues(json!({"do": [{"ramp": "song.tempo", "to": 96, "over": "8 bars"}]}));
    let says = format!(
        "lands at bar 2, in 1.5 s: take the tempo to 96 over 8 bars. It gets there at bar 10. {NOT_SAVED}"
    );
    assert_eq!(after_number(&said), says);
    let said = song.does_now(json!({"stop": "Tempo"}));
    assert!(
        said.starts_with("The ramp on the tempo hasn't begun yet. Take it back: {\"cancel\": "),
        "{said}"
    );

    song.goes_on(4 * 96_000);
    let look = |song: &mut Pretend| song.asks(crate::look::look, json!({}));
    let text = look(&mut song);
    let line = "The tempo is moved: 110.";
    assert!(text.contains(line), "{text}");
    let how =
        " now, a ramp by Juniper (you) is taking it to 96, since bar 2. The song's own is 120.\n";
    assert!(text.contains(how), "{text}");
    let text = song.asks(crate::look::look, json!({"at": ["song.tempo"]}));
    assert!(
        text.contains("120 bpm from 1|1. The tempo is moved: 110."),
        "{text}"
    );

    // Without `over`, and what a number can look like.
    let said = song.does_now(json!({"ramp": "tempo", "to": "90.5 bpm"}));
    assert!(said.contains("is done: take the tempo to 90.5. "), "{said}");
    song.goes_on(4_800);
    let text = look(&mut song);
    let line = "The tempo is moved: left at 90.5 by your ramp. The song's own is 120.";
    assert!(text.contains(line), "{text}");

    // A change to the song's own isn't heard now.
    let step = json!({"steps": [{"set": {"song.tempo": 124}}], "when": "now"});
    let said = song.asks(crate::edit::edit, step.clone());
    let unheard = "The tempo was moved by Juniper (you), so this isn't heard until it's given back: cue {\"back\": \"song.tempo\"}";
    assert!(said.contains(unheard), "{said}");

    let stays = "The tempo stays moved. To give it back: {\"back\": \"song.tempo\"}.";
    for all in [json!({"back": true}), json!({"automation_on": true})] {
        let said = song.does_now(all);
        assert!(said.ends_with(stays), "{said}");
    }
    let said = song.does_now(json!({"back": "song.tempo"}));
    assert!(
        said.ends_with("is done: give the song its own tempo again."),
        "{said}"
    );
    assert!(!look(&mut song).contains("tempo is moved"));
    let said = song.asks(crate::edit::edit, step);
    assert!(!said.contains("isn't heard"), "{said}");
    for (what, says) in [
        (
            "back",
            "The tempo is the song's own already, so nothing was done.",
        ),
        ("stop", "No ramp is moving the tempo, so nothing was done."),
        (
            "automation_on",
            "The tempo has no automation to turn on. To hear the song's own tempo again, use {\"back\": \"song.tempo\"}.",
        ),
    ] {
        assert_eq!(song.does_now(json!({what: "song.tempo"})), says);
    }
}

#[test]
fn what_the_tempo_cannot_be_is_refused() {
    for (fields, says) in [
        (
            json!({"to": 401}),
            "The tempo can't be \"401\". It goes from 20 to 400 beats a minute.",
        ),
        (json!({"to": "nan"}), "The tempo can't be \"nan\". "),
        (json!({"to": "fast"}), "The tempo can't be \"fast\". "),
        (
            json!({"over": "8 bars"}),
            "For the tempo, `ramp` takes `to` and `over`. ",
        ),
        (
            json!({"to": 96, "bpm": 96}),
            "For the tempo, `ramp` takes `to` and `over`. ",
        ),
    ] {
        let mut ramp = fields.clone();
        ramp["ramp"] = "song.tempo".into();
        let said = playing().does_now(ramp);
        assert!(said.starts_with(says), "{fields}: {said}");
    }
    let said = paused().cues(json!({"do": [{"ramp": "song.tempo", "to": 96}]}));
    assert!(said.contains(WAITS_AND_IS_HEARD), "{said}");
}

#[test]
fn giving_it_back_names_a_ramp_that_comes_after_that() {
    let mut song = paused();
    song.song.made.stage.turns_the_tempo(90.0, &who("me"));
    song.song.made.stage.lets_go_of_the_tempo(&who("me"));
    song.cues(json!({"do": [{"ramp": "song.tempo", "to": 96, "over": "8 bars"}]}));
    let number = song.stage().waiting()[0].number;
    let back = json!({"do": [{"back": "song.tempo"}]});
    let after = format!(
        "Your ramp on the tempo (#{number}) still comes after that. To take it back: {{\"cancel\": {number}}}."
    );
    let said = song.cues(back.clone());
    assert!(said.ends_with(&after), "{said}");

    // On the same bar the last one asked for counts, so that ramp never comes.
    let mut song = playing();
    song.cues(json!({"do": [{"ramp": "song.tempo", "to": 96, "over": "8 bars"}]}));
    let said = song.cues(back);
    assert!(!said.contains("ramp"), "{said}");
    song.goes_on(2 * 96_000);
    assert_eq!(song.stage().tempo(), 120.0);
}

#[test]
fn a_hand_on_the_tempo_keeps_everyone_else_off_and_tells_them() {
    let mut song = playing();
    song.does_now(json!({"ramp": "song.tempo", "to": 60, "over": "4 bars"}));
    song.cues(json!({"do": [{"back": "song.tempo"}]}));
    song.goes_on(48_000);
    song.song.made.stage.turns_the_tempo(100.0, &who("Fern"));
    let said = song.asks(|call| Ok(news(call)), json!({}));
    assert!(
        said.contains(" won't do anything to the tempo: Fern took hold of it while that waited. "),
        "{said}"
    );
    let ended = |line: &str| {
        line.starts_with("Your ramp on the tempo (#")
            && line.ends_with(
                ", on its way to 60: Fern took hold of it. Leave it to them, unless they ask.",
            )
    };
    assert!(said.lines().any(ended), "{said}");
    let held = "Fern has a hand on the tempo right now. Ask again once they've let go.";
    for what in [
        json!({"ramp": "song.tempo", "to": 60}),
        json!({"stop": "song.tempo"}),
        json!({"back": "song.tempo"}),
    ] {
        assert_eq!(song.does_now(what), held);
    }
    let text = song.asks(crate::look::look, json!({}));
    assert!(text.contains(" now, Fern has a hand on it. "), "{text}");

    song.song.made.stage.lets_go_of_the_tempo(&who("Fern"));
    let text = song.asks(crate::look::look, json!({}));
    assert!(text.contains("left at 100 by Fern, by hand. "), "{text}");
    let said = song.does_now(json!({"ramp": "song.tempo", "to": 60}));
    assert!(
        said.contains("Fern had moved the tempo by hand before that."),
        "{said}"
    );
}
