//! Solo, as an agent asks for it. `me` is Juniper, and Fern is another.
use super::*;

impl Pretend {
    fn does(&mut self, what: Value) -> String {
        self.cues(json!({"do": [what], "when": "now"}))
    }

    fn ferns_solo(&mut self, track: Id) {
        let ask = Ask::agent(by("Fern")).at(When::Now);
        self.cue("solo", vec![Act::Solo { track }], ask).unwrap();
    }

    fn looks(&mut self) -> String {
        let fields = Map::new();
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: false,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        crate::look::look(&mut call).unwrap()
    }

    fn soloed(&self) -> Vec<Id> {
        self.stage().heard_alone()
    }
}

const PADS: &str = "Only it is heard, with what it sends to and what's sent to it.";

#[test]
fn a_reply_and_look_say_who_is_soloed_and_whose_solo_ends() {
    let mut song = playing();
    let bass = song.song.bass;
    song.ferns_solo(bass);
    let said = song.does(json!({"solo": "pads"}));
    let ends = " is done: solo Pads. Soloed now: Bass by Fern, and Pads by Juniper (you). Only they are heard, with what they send to and what's sent to them.";
    assert!(said.ends_with(ends), "{said}");
    let looks = song.looks();
    let line = "Soloed: Bass by Fern, and Pads by Juniper (you). Only they are heard, with what they send to and what's sent to them. `hear` measures the song as if nothing were soloed.";
    assert!(looks.contains(line), "{looks}");

    let again = song.does(json!({"solo": "bass"}));
    assert_eq!(
        again,
        "Bass is soloed already, by Fern, so nothing was done."
    );
    let said = song.does(json!({"unsolo": true}));
    let ends = " is done: unsolo every track. Fern's solo of Bass ends with it. Nothing is soloed now, so every track is heard.";
    assert!(said.ends_with(ends), "{said}");
    assert_eq!(song.soloed(), []);
    let looks = song.looks();
    assert!(!looks.contains("Soloed"), "{looks}");
    let again = song.does(json!({"unsolo": "pads"}));
    assert_eq!(again, "Pads isn't soloed, so nothing was done.");
    assert_eq!(song.soloed(), []);
}

#[test]
fn a_solo_waits_for_its_moment_and_a_muted_track_is_said_to_be_muted() {
    let mut song = playing();
    let bass = song.song.bass;
    let mute = song.song.made.own(bass, song::Part::Mute);
    song.song.made.set(mute, "set.mute", true, "Robin");
    let said = song.cues(json!({"do": [{"solo": "bass"}]}));
    let says = format!(
        "lands at bar 2, in 1.5 s: solo Bass. Soloed once it lands: Bass by Juniper (you). {PADS} Bass is muted, so solo doesn't make it heard."
    );
    assert_eq!(after_number(&said), says);
    assert_eq!(song.soloed(), []);
    song.song.made.stage.play_to(96_001);
    assert_eq!(song.soloed(), [bass]);
    let looks = song.looks();
    assert!(
        looks.contains("Bass is muted, so solo doesn't make it heard."),
        "{looks}"
    );
    let said = song.cues(json!({"do": [{"unsolo": "bass"}]}));
    let ends = "unsolo Bass. Nothing will be soloed then.";
    assert!(said.ends_with(ends), "{said}");
}

#[test]
fn what_cant_be_soloed_says_why() {
    let mut song = playing();
    for (what, says) in [
        (
            json!({"solo": "main"}),
            "Master can't be soloed, because every track is heard through it. Solo the tracks you want to hear",
        ),
        (
            json!({"solo": "bass/idea"}),
            "Bass/Idea is a clip, and only tracks can be soloed. Use {\"solo\": \"bass\"}",
        ),
        (json!({"solo": true}), "`solo` takes a track. "),
        (
            json!({"unsolo": "bass/filter"}),
            "`unsolo` takes a track or true. ",
        ),
    ] {
        let said = song.does(what.clone());
        assert!(said.starts_with(says), "{what}: {said}");
    }
    assert_eq!(song.soloed(), []);
}

#[test]
fn what_waits_to_land_first_counts_in_who_will_be_soloed() {
    let mut song = playing();
    let (bass, pads) = (song.song.bass, "pads");
    song.ferns_solo(bass);
    song.cues(json!({"do": [{"unsolo": true}]}));
    let said = song.cues(json!({"do": [{"solo": pads}]}));
    let ends = format!("solo Pads. Soloed once it lands: Pads by Juniper (you). {PADS}");
    assert!(said.ends_with(&ends), "{said}");
}

#[test]
fn many_soloed_and_muted_tracks_are_named_in_part_and_counted() {
    let mut song = playing();
    // Long names, so that `look` would cut what comes last if they were all there.
    for n in 1..=8 {
        let made = &mut song.song.made;
        let track = made.track(
            &format!("Take {n} of the choir in the big room"),
            10.0 + f64::from(n),
        );
        let mute = made.own(track, song::Part::Mute);
        made.set(mute, "set.mute", true, "Robin");
        song.ferns_solo(track);
    }
    let pads = song.does(json!({"solo": "pads"}));
    // The reader's own comes first, though it was soloed last.
    let list = "Soloed now: Pads by Juniper (you), Take 1 of the choir in the big room by Fern, Take 2 of the choir in the big room by Fern and 6 more.";
    let muted = "Take 1 of the choir in the big room, Take 2 of the choir in the big room, Take 3 of the choir in the big room and 5 more are muted, so solo doesn't make them heard.";
    assert!(pads.contains(list), "{pads}");
    assert!(pads.ends_with(muted), "{pads}");
    let looks = song.looks();
    let line = looks
        .lines()
        .find(|line| line.starts_with("Soloed: "))
        .unwrap();
    assert!(line.contains("and 6 more. "), "{line}");
    assert!(line.ends_with(muted), "{line}");

    let said = song.does(json!({"unsolo": true}));
    let ends = " ends with it. 5 more solos of others end with it. Nothing is soloed now, so every track is heard.";
    assert!(said.ends_with(ends), "{said}");
    assert_eq!(said.matches("Fern's solo of").count(), 3, "{said}");
}
