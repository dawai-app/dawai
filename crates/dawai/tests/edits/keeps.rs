//! `keep`, as an agent asks for it. That what's kept is what was heard, note by note, is in `tests/keep.rs`.
use super::*;

/// Eight bars of bass on the timeline, and a launch of another clip.
fn a_jam() -> Desk {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"set": {"bass/line.for": "8 bars"}},
        {"add": "row", "name": "Loops"},
        {"add": "clip", "to": "bass", "name": "Idea", "row": "Loops", "loop": "1 bar", "notes": "1|1 C3 1\n1|3 G2 1"}
    ]));
    desk.cues(json!([{"play": true}]));
    desk.goes_on(2);
    desk.cues(json!([{"launch": "bass/Idea"}]));
    desk.goes_on(4);
    desk
}

impl Desk {
    fn cues(&mut self, acts: Json) {
        let fields = json!({"do": acts, "when": "now"});
        self.call("Juniper", cue, fields).unwrap();
    }

    /// The timeline of the bass: each clip's name, and its first and last bar. What lands "now" is a few ms after the bar line.
    fn timeline(&self) -> Vec<(String, i64, i64)> {
        let records = self.records();
        let bass = self.id(Kind::Track, "Bass");
        let time = |clip, field| Some(records.value(clip, field)?.time()?.0);
        let bar = |ticks: i64| (ticks + 1_920) / 3_840;
        let clips = records.naming_of(bass, Kind::Clip).filter_map(|clip| {
            let at = time(clip, "at")?;
            let name = records.name(clip).unwrap().to_string();
            Some((name, bar(at) + 1, bar(at + time(clip, "for")?)))
        });
        let mut clips: Vec<_> = clips.collect();
        clips.sort_by_key(|(_, at, _)| *at);
        clips
    }
}

fn line(name: &str, from: i64, until: i64) -> (String, i64, i64) {
    (name.into(), from, until)
}

#[test]
fn an_agent_keeps_what_was_heard_and_can_undo_it() {
    let mut desk = a_jam();
    let before = desk.records().clone();
    let says = desk.does(json!([{"keep": "last 2 bars"}]));
    for part in [
        "What was heard in 2 bars is in the song now: bars 5-6 of Bass.",
        "It cut a part out of Bass/Line.",
        "Bass plays Idea from the grid now, so this isn't heard until it's given back",
    ] {
        assert!(says.contains(part), "no \"{part}\" in:\n{says}");
    }
    let all = [line("Line", 1, 4), line("Idea", 5, 6), line("Line", 7, 8)];
    assert_eq!(desk.timeline(), all);
    // It's all in the song, so there's no more to keep until something else is heard.
    let no = desk.refuses(json!([{"keep": "last 2 bars"}]));
    assert!(
        no.starts_with("Those bars played just what's in the song already"),
        "{no}"
    );
    desk.undoes(None);
    assert!(before == *desk.records());
}

#[test]
fn it_goes_to_another_place_and_says_if_there_were_fewer_bars() {
    let mut desk = a_jam();
    let says = desk.does(json!([{"keep": "last 8 bars", "at": "33|1"}]));
    for part in [
        "What was heard in 6 bars is in the song now: bars 33-38 of Bass.",
        "You asked for 8, but only 6 bars had been heard to the end.",
    ] {
        assert!(says.contains(part), "no \"{part}\" in:\n{says}");
    }
    let all = [
        line("Line", 1, 8),
        line("Line", 33, 34),
        line("Idea", 35, 38),
    ];
    assert_eq!(desk.timeline(), all);
    let says = desk.does(json!([{"keep": "Bar 3", "at": "41|1"}]));
    assert!(
        says.contains("What was heard in 1 bar is in the song now: bar 41 of Bass."),
        "{says}"
    );
}

/// Somebody else's change to what it would take away has to be seen first, as with any edit.
#[test]
fn it_doesnt_take_away_what_someone_else_just_changed() {
    let mut desk = a_jam();
    desk.call("Robin", look, json!({})).unwrap();
    let rename = json!({"steps": [{"set": {"bass/line.for": "7 bars"}}]});
    desk.call("Robin", edit, rename).unwrap();
    let no = desk.refuses(json!([{"keep": "last 6 bars"}]));
    assert!(no.contains("7 bars"), "{no}");
    desk.does(json!([{"keep": "last 6 bars"}]));
}

#[test]
fn a_refusal_says_how_it_would_work() {
    let mut desk = a_jam();
    for (steps, says) in [
        (
            json!([{"keep": "last 2 bars"}, {"remove": "bass/line"}]),
            "`keep` has to be the only step",
        ),
        (
            json!([{"keep": "last 2"}]),
            "\"last 2\" doesn't say which bars",
        ),
        (
            json!([{"keep": "last 0 bars"}]),
            "\"last 0 bars\" doesn't say which bars",
        ),
        (
            json!([{"keep": "bars 20-24"}]),
            "\"bars 20-24\" wasn't all heard in one go",
        ),
        (
            json!([{"keep": "last 2 bars", "at": "33|2"}]),
            "They'd begin or end in the middle of a bar there",
        ),
        (
            json!([{"keep": "last 2 bars", "to": "bass"}]),
            "A \"keep\" step has no \"to\"",
        ),
    ] {
        let no = desk.refuses(steps);
        assert!(no.starts_with(says), "{no}");
    }
    let later = json!({"steps": [{"keep": "last 2 bars"}], "when": "bar"});
    let no = desk.call("Juniper", edit, later).unwrap_err();
    assert!(no.starts_with("`keep` lands at once"), "{no}");
    // After a jump they have no place of their own.
    let jump = json!({"do": [{"play": "3|1"}], "when": "bar"});
    desk.call("Juniper", cue, jump).unwrap();
    desk.goes_on(3);
    let no = desk.refuses(json!([{"keep": "last 3 bars"}]));
    assert!(no.contains("\"at\": \"33|1\""), "{no}");
}
