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
        "Kept 2 bars of what was heard, as bars 5-6 of Bass.",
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
        "Kept 6 bars of what was heard, as bars 33-38 of Bass.",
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
        says.contains("Kept 1 bar of what was heard, as bar 41 of Bass."),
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
    assert!(no.starts_with("`keep` always lands at once"), "{no}");
    // After a jump they have no place of their own.
    let jump = json!({"do": [{"play": "3|1"}], "when": "bar"});
    desk.call("Juniper", cue, jump).unwrap();
    desk.goes_on(3);
    let no = desk.refuses(json!([{"keep": "last 3 bars"}]));
    assert!(no.contains("\"at\": \"33|1\""), "{no}");
}

/// Bass with one clip on the timeline and one with the same notes in the grid, which has a filter sweep as well.
fn a_jam_with_a_sweep() -> Desk {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"set": {"bass/line.for": "16 bars"}},
        {"add": "row", "name": "Loops"},
        {"add": "clip", "to": "bass", "name": "Sweep", "row": "Loops", "loop": "2 bars",
         "notes": "1|1 C2 1.5 v100\n1|3 C2 .5 v80\n1|4 Eb2 1 v96\n2|1 G1 2 v100\n2|3.5 Bb1 1 v88"},
        {"curve": "bass/filter.cutoff", "in": "bass/Sweep", "are": "1|1 300 Hz\n2|1 900 Hz"}
    ]));
    desk.cues(json!([{"play": true}]));
    desk.goes_on(1);
    desk.cues(json!([{"launch": "bass/Sweep"}]));
    desk.goes_on(4);
    desk
}

/// The notes are those of the song, and still something else was heard.
#[test]
fn a_sweep_in_a_clip_is_kept_with_the_same_notes() {
    let mut desk = a_jam_with_a_sweep();
    let curves = |desk: &Desk| desk.records().of(Kind::Curve).count();
    assert_eq!(curves(&desk), 1);
    let says = desk.does(json!([{"keep": "last 2 bars"}]));
    assert!(
        says.contains("Kept 2 bars of what was heard, as bars 4-5 of Bass."),
        "{says}"
    );
    assert!(!says.contains("isn't kept, for"), "{says}");
    assert_eq!(curves(&desk), 2);
    let no = desk.refuses(json!([{"keep": "last 2 bars"}]));
    assert!(
        no.starts_with("Those bars played just what's in the song already"),
        "{no}"
    );
    // A clip that has nothing but a curve is one too, also where there's nothing yet.
    let clear = desk.id(Kind::Clip, "Sweep");
    let notes = desk.records().naming_of(clear, Kind::Note);
    let away: Vec<Step> = notes.map(Step::Remove).collect();
    let me = By::new(&Who::new("p1"), 0, 1);
    desk.song.edit(away, Ask::person(me)).unwrap();
    desk.goes_on(3);
    desk.does(json!([{"keep": "last 1 bar", "at": "33|1"}]));
    assert_eq!(curves(&desk), 3);
    let no = desk.refuses(json!([{"keep": "last 1 bar", "at": "33|1"}]));
    assert!(no.starts_with("Those bars played just"), "{no}");
}

/// Whatever can't be kept is named, and the same bars again are still nothing new.
#[test]
fn it_names_automation_that_cant_be_kept() {
    let mut desk = a_jam_with_a_sweep();
    // Its first note changes while it plays, so it's written out.
    let clip = desk.id(Kind::Clip, "Sweep");
    let note = desk.records().naming_of(clip, Kind::Note).next().unwrap();
    let me = || Ask::person(By::new(&Who::new("p1"), 0, 1)).at(stage::When::Now);
    let up = vec![Step::set(note, "pitch", 60)];
    desk.song.edit(up, me()).unwrap();
    desk.goes_on(2);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    let lost = "The automation those clips had isn't kept, for Bass/filter.cutoff.";
    let has = |says: &str| says.to_lowercase().contains(&lost.to_lowercase());
    assert!(has(&says), "{says}");
    let no = desk.refuses(json!([{"keep": "last 4 bars"}]));
    assert!(
        no.starts_with("The notes of those bars are in the song already"),
        "{no}"
    );

    // Its node is gone since.
    let mut desk = a_jam_with_a_sweep();
    desk.does(json!([{"remove": "bass/filter"}]));
    let says = desk.does(json!([{"keep": "last 2 bars", "at": "33|1"}]));
    let lost = "isn't kept, for cutoff of a node that's gone from Bass.";
    assert!(says.contains(lost), "{says}");
}

#[test]
fn it_counts_bars_from_before_a_jump() {
    let mut desk = a_jam();
    desk.cues(json!([{"play": "20|1"}]));
    desk.goes_on(1);
    let says = desk.does(json!([{"keep": "bars 1-2", "at": "33|1"}]));
    assert!(
        says.contains("Kept 2 bars of what was heard, as bars 33-34 of Bass."),
        "{says}"
    );
}

/// Any other cut in a clip that a change waits on waits with it (#801). A keep doesn't: what it writes is there at once, and the
/// part that plays stays the clip, with its change still to come.
#[test]
fn it_lands_at_once_in_a_clip_that_a_change_waits_on() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"set": {"bass/line.for": "8 bars"}}]));
    desk.cues(json!([{"play": true}]));
    desk.goes_on(3);
    let new = json!([{"notes": "bass/line", "are": "1|1 D2 8 v100"}]);
    let change = json!({"steps": new, "when": "4 bars"});
    desk.call("Juniper", edit, change).unwrap();
    let of = desk.newest();
    let waiting = |desk: &Desk| -> Vec<u64> {
        let all = desk.song.stage().waiting();
        all.iter().map(|waiting| waiting.number).collect()
    };
    assert_eq!(waiting(&desk), [of]);
    // Bars 6 and 7 are later in the clip that plays.
    let says = desk.does(json!([{"keep": "bars 1-2", "at": "6|1"}]));
    assert!(says.contains("as bars 6-7 of Bass"), "{says}");
    assert_eq!(waiting(&desk), [of], "the keep is heard, the change isn't");
    let cut: Vec<_> = desk
        .timeline()
        .iter()
        .map(|clip| (clip.1, clip.2))
        .collect();
    assert_eq!(cut, [(1, 5), (6, 7), (8, 8)]);
    desk.goes_on(2);
    assert!(waiting(&desk).is_empty());
}
