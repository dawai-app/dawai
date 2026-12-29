//! An `edit` that adds a clip in the grid and launches it. `me` is Juniper.
use super::*;

impl Pretend {
    /// What the agent reads of an edit.
    fn edits(&mut self, fields: Value) -> String {
        let fields: Map<String, Value> = fields.as_object().unwrap().clone();
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        match crate::edit(&mut call) {
            Ok(text) => text,
            Err(refusal) => refusal.to_string(),
        }
    }

    /// The number and the moment of everything that waits.
    fn lands(&self) -> Vec<(u64, Option<i64>)> {
        let waiting = self.stage().waiting().into_iter();
        waiting
            .map(|one| (one.number, one.lands.map(|at| at.running.0)))
            .collect()
    }

    fn has_clip(&self, name: &str) -> bool {
        let records = self.stage().song().records();
        let mut clips = records.of(Kind::Clip);
        clips.any(|(id, _)| records.name(id) == Some(name))
    }
}

fn clip(to: &str, name: &str) -> Value {
    json!({"add": "clip", "to": to, "name": name, "row": true, "loop": "1 bar",
        "notes": "1|1 C2 1 v100", "launch": true})
}

#[test]
fn a_clip_is_added_and_launched_at_one_moment() {
    let mut song = playing();
    // The level is heard, so the edit waits for its bar too.
    let level = json!({"set": {"bass.level": "-6 dB"}});
    let said = song.edits(json!({"steps": [clip("bass", "Round"), level], "when": "bar 3"}));
    let [(edit, at), (launch, launched)] = song.lands()[..] else {
        panic!("{said}");
    };
    assert_eq!(at, launched, "{said}");
    assert!(
        said.starts_with(&format!("#{edit} lands at bar 3")),
        "{said}"
    );
    assert!(!said.contains("until it's launched"), "{said}");
    assert!(!said.contains("was still waiting"), "{said}");
    let last = format!("\n#{launch} lands at bar 3, in 3.5 s: launch Bass/Round.");
    assert!(said.ends_with(&last), "{said}");
    song.song.made.stage.play_to(200_000);
    let tracks = song.stage().tracks().into_iter();
    let mut tracks = tracks.filter(|line| line.track == song.song.bass);
    let on = tracks.next().unwrap().plays;
    let OnTrack::Clip { clip, .. } = on else {
        panic!("{on:?}");
    };
    assert_eq!(song.stage().song().records().name(clip), Some("Round"));
}

#[test]
fn two_clips_are_one_launch_and_one_that_is_removed_is_none() {
    let mut song = playing();
    let steps = [
        clip("bass", "Round"),
        clip("pads", "Wash"),
        clip("reverb", "Gone"),
        json!({"remove": "reverb/Gone"}),
    ];
    let said = song.edits(json!({ "steps": steps }));
    // New clips that don't play yet are in the song at once, so only the one launch waits.
    assert!(said.contains(" is in the song now.\n"), "{said}");
    assert_eq!(song.waits(), 1, "{said}");
    assert!(
        said.ends_with(": launch Bass/Round and Pads/Wash."),
        "{said}"
    );
}

#[test]
fn a_launch_that_an_edit_asks_for_starts_nothing() {
    let mut song = paused();
    let said = song.edits(json!({"steps": [clip("bass", "Round")]}));
    assert!(!song.stage().is_playing());
    assert_eq!(song.waits(), 1, "{said}");
    let ends = format!("is waiting: launch Bass/Round. {WAITS_AND_IS_HEARD}");
    assert!(said.ends_with(&ends), "{said}");
    // Neither does `"launch": false`, and it's as if it weren't there.
    let mut not = clip("pads", "Wash");
    not["launch"] = json!(false);
    let said = song.edits(json!({ "steps": [not] }));
    assert_eq!(song.waits(), 1, "{said}");
    assert!(said.contains("until it's launched"), "{said}");
}

#[test]
fn a_clip_on_the_timeline_cant_be_launched() {
    let mut song = playing();
    let step = json!({"add": "clip", "to": "pads", "name": "Long", "at": "5|1", "for": "2 bars",
        "launch": true});
    let said = song.edits(json!({"steps": [clip("bass", "Round"), step]}));
    assert!(
        said.starts_with("Step 2: \"launch\" is only for a clip in the grid. Add \"row\": true"),
        "{said}"
    );
    assert!(!song.has_clip("Round"));
    assert_eq!(song.waits(), 0);
}

#[test]
fn a_launch_thats_refused_leaves_the_edit_and_is_said() {
    let mut song = playing();
    song.cant_cue = Some("Not now");
    let said = song.edits(json!({"steps": [clip("bass", "Round")]}));
    assert!(song.has_clip("Round"));
    assert!(said.contains("\nAdded Bass/Round "), "{said}");
    assert!(
        said.ends_with("\nIt wasn't launched: Not now. Try later."),
        "{said}"
    );
}
