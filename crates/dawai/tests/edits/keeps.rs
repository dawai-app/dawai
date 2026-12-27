//! `keep`, as an agent asks for it. That what's kept is what was heard, note by note, is in `tests/keep.rs`.
use super::*;

/// Eight bars of bass on the timeline, and a launch of another clip.
fn a_jam() -> Desk {
    a_jam_with(json!([]))
}

fn a_jam_with(more: Json) -> Desk {
    let mut desk = Desk::new();
    desk.does(bass());
    if more != json!([]) {
        desk.does(more);
    }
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
    assert!(no.starts_with("`keep` can't be given a moment"), "{no}");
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
    assert!(!says.contains("What moved"), "{says}");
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
    assert!(
        no.starts_with("What those bars played is just what's at 33|1 already"),
        "{no}"
    );
}

/// The sweep's first note changes while it plays, so what was heard is written out. With `curve_too` its automation changes as well.
fn a_sweep_that_changed(curve_too: bool) -> Desk {
    let mut desk = a_jam_with_a_sweep();
    let clip = desk.id(Kind::Clip, "Sweep");
    let note = desk.records().naming_of(clip, Kind::Note).next().unwrap();
    let me = || Ask::person(By::new(&Who::new("p1"), 0, 1)).at(stage::When::Now);
    let mut up = vec![Step::set(note, "pitch", 60)];
    if curve_too {
        let point = desk.records().of(Kind::Point).next().unwrap().0;
        up.push(Step::set(point, "value", 500.0));
    }
    desk.song.edit(up, me()).unwrap();
    desk.goes_on(2);
    desk
}

#[test]
fn a_sweep_is_written_out_when_only_a_note_changed() {
    let mut desk = a_sweep_that_changed(false);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    assert!(says.contains("Kept 4 bars"), "{says}");
    assert!(!says.contains("What moved"), "{says}");
    assert_eq!(desk.records().of(Kind::Curve).count(), 2);
    let no = desk.refuses(json!([{"keep": "last 4 bars"}]));
    assert!(no.starts_with("Those bars played just"), "{no}");
}

/// Whatever can't be kept is named, and the same bars again are still nothing new.
#[test]
fn it_names_automation_that_cant_be_kept() {
    let mut desk = a_sweep_that_changed(true);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    let lost = "what moved Bass/filter.cutoff";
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
    let lost = "What moved cutoff of a node that's gone from Bass isn't kept.";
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

/// The line plays eight bars, and a change to it waits for bar 7. With `keep`, bars are kept in another place in bar `now`. Gives
/// all that's heard until bar 9, what the keep said, and what waited right after it.
fn with_a_change_that_waits(now: usize, keep: Option<Json>) -> (Vec<[f32; 2]>, String, Vec<u64>) {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"set": {"bass/line.for": "8 bars"}}]));
    desk.cues(json!([{"play": true}]));
    let mut heard = vec![];
    let mut goes_on = |desk: &mut Desk, samples: usize| {
        let took = |piece: &[[f32; 2]]| heard.extend_from_slice(piece);
        desk.song.go_on(samples, took).unwrap();
    };
    goes_on(&mut desk, (now - 1) * 96_000 + 9_600);
    let new = json!([{"notes": "bass/line", "are": "1|1 D3 8 v100"}]);
    let change = json!({"steps": new, "when": "bar 7"});
    desk.call("Juniper", edit, change).unwrap();
    let mut says = String::new();
    if let Some(step) = keep {
        let reply = desk.call("Juniper", edit, json!({"steps": [step]}));
        says = no_ids(&reply.unwrap());
    }
    let waiting = desk.song.stage().waiting();
    let waiting = waiting.iter().map(|waiting| waiting.number).collect();
    goes_on(&mut desk, (9 - now) * 96_000 - 9_600);
    assert!(desk.song.stage().waiting().is_empty());
    (heard, says, waiting)
}

/// The first sample that differs, in bars from the start.
fn differs(a: &[[f32; 2]], b: &[[f32; 2]]) -> Option<f64> {
    let at = a.iter().zip(b).position(|(a, b)| a != b)?;
    Some(1.0 + at as f64 / 96_000.0)
}

/// The part after the kept bar is a new clip that already has the change in it, and the song gets there before the change's own
/// moment. So the keep waits with it, as any other cut does (#934).
#[test]
fn ahead_of_the_song_it_waits_with_a_change_on_the_clip_it_cuts() {
    let (without, _, alone) = with_a_change_that_waits(3, None);
    // It sounds the same there, so nothing but the change can make a difference.
    let step = json!({"keep": "bar 2", "at": "4|1"});
    let (with, says, waiting) = with_a_change_that_waits(3, Some(step));
    assert_eq!(differs(&with, &without), None, "{says}");
    let [change, keep] = waiting[..] else {
        panic!("{waiting:?}");
    };
    assert_eq!(alone, [change]);
    let first =
        format!("#{keep} waits for #{change}.\nThe kept bars aren't heard in that place yet.");
    assert!(says.starts_with(&first), "{says}");
    assert!(
        says.contains("Kept 1 bar of what was heard, as bar 4 of Bass."),
        "{says}"
    );
}

/// The part that plays stays the clip here too. But the part before the kept bar is new, and already has the change in it. If the
/// song can go back there, the keep waits with the change (#939).
#[test]
fn behind_the_song_it_waits_if_the_song_can_go_back_before_the_cut() {
    // The first step of the song's own, when the change is due, whether the keep waits, and the bar line up to which nothing may
    // differ: the change's own moment.
    let round = json!([{"loop": "bars 1-4"}]);
    let jump = json!([{"play": "1|1"}]);
    let ways = [
        (Some((round, "now")), "bar 2", true, 6),
        (Some((jump, "bar 5")), "bar 7", true, 6),
        (None, "bar 7", false, 7),
    ];
    for (goes, due, waits, until) in ways {
        let hears = |changes: bool, keeps: bool| {
            let mut desk = Desk::new();
            desk.does(bass());
            desk.does(json!([{"set": {"bass/line.for": "8 bars"}}]));
            desk.cues(json!([{"play": true}]));
            let mut heard = vec![];
            let mut goes_on = |desk: &mut Desk, samples: usize| {
                let took = |piece: &[[f32; 2]]| heard.extend_from_slice(piece);
                desk.song.go_on(samples, took).unwrap();
            };
            goes_on(&mut desk, 2 * 96_000 + 9_600);
            if let Some((acts, when)) = &goes {
                let fields = json!({"do": acts, "when": when});
                desk.call("Juniper", cue, fields).unwrap();
            }
            let mut says = String::new();
            if changes {
                let new = json!([{"notes": "bass/line", "are": "1|1 D3 8 v100"}]);
                let change = json!({"steps": new, "when": due});
                desk.call("Juniper", edit, change).unwrap();
            }
            if keeps {
                let step = json!([{"keep": "bar 1", "at": "2|1"}]);
                let reply = desk.call("Juniper", edit, json!({"steps": step}));
                says = no_ids(&reply.unwrap());
            }
            goes_on(&mut desk, (until - 3) * 96_000 - 9_600);
            (heard, says)
        };
        let (with, says) = hears(true, true);
        // The bar goes round over the kept one before that, so what's kept is there in both.
        let (without, _) = hears(true, false);
        assert_eq!(differs(&with, &without), None, "due at {due}: {says}");
        let did_wait = says.contains("The kept bars aren't heard in that place yet.");
        assert_eq!(did_wait, waits, "due at {due}: {says}");
    }
}

/// Nothing is cut here, but the clip that it shortens isn't there yet itself (#940). If it takes all of that clip's place,
/// nothing is left to wait for.
#[test]
fn it_waits_with_a_change_that_makes_the_clip_it_shortens() {
    for long in ["2 bars", "1 bar"] {
        let mut desk = Desk::new();
        desk.does(bass());
        desk.does(json!([{"set": {"bass/line.for": "8 bars"}}]));
        desk.cues(json!([{"play": true}]));
        desk.song.go_on(2 * 96_000 + 9_600, |_| {}).unwrap();
        // The clip alone would be in the song at once, because it isn't heard before its moment.
        let new = json!([{"notes": "bass/line", "are": "1|1 D3 8 v100"},
            {"add": "clip", "to": "bass", "name": "New", "at": "20|1", "loop": "1 bar", "for": long,
            "notes": "1|1 C2 1"}]);
        let change = json!({"steps": new, "when": "bar 7"});
        desk.call("Juniper", edit, change).unwrap();
        let step = json!([{"keep": "bar 2", "at": "20|1"}]);
        let says = desk.call("Juniper", edit, json!({"steps": step}));
        let says = no_ids(&says.unwrap());
        let waiting = desk.song.stage().waiting();
        let waiting: Vec<u64> = waiting.iter().map(|one| one.number).collect();
        if long == "1 bar" {
            assert_eq!(waiting.len(), 1, "only the change: {waiting:?}");
            assert!(says.contains(" is in the song now.\nKept 1 bar"), "{says}");
            continue;
        }
        let [change, keep] = waiting[..] else {
            panic!("{waiting:?}\n{says}");
        };
        let first = format!(
            "#{keep} waits for #{change}.\nThe kept bars aren't heard in that place yet. A change to what's there still waits, so \
             they come together with it."
        );
        assert!(says.starts_with(&first), "{says}");
    }
}

/// The part that plays stays the clip, and the change waits for it there. So the keep needn't wait.
#[test]
fn behind_the_song_it_lands_at_once_in_a_clip_that_a_change_waits_on() {
    let (without, _, alone) = with_a_change_that_waits(5, None);
    let step = json!({"keep": "last 1 bars", "at": "2|1"});
    let (with, says, waiting) = with_a_change_that_waits(5, Some(step));
    assert_eq!(differs(&with, &without), None, "{says}");
    assert_eq!(waiting, alone);
    assert!(says.contains(" is in the song now.\nKept 1 bar"), "{says}");
}

/// A loop of two bars from bar 3 on, asked for in the middle of its third time round.
fn a_round() -> Desk {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"set": {"bass/line.for": "16 bars"}},
        {"add": "row", "name": "Loops"},
        {"add": "clip", "to": "bass", "name": "Idea", "row": "Loops", "loop": "2 bars", "notes": "1|1 C3 1\n2|3 G2 1"}
    ]));
    desk.cues(json!([{"play": true}]));
    desk.goes_on(1);
    let launch = json!({"do": [{"launch": "bass/Idea"}], "when": "bar 3"});
    desk.call("Juniper", cue, launch).unwrap();
    desk.goes_on(6);
    desk.song.go_on(48_000, |_| ()).unwrap();
    desk
}

#[test]
fn the_last_bars_begin_at_the_top_of_a_round_and_the_reply_says_what_that_leaves_out() {
    let mut desk = a_round();
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    for part in [
        "Kept 4 bars of what was heard, as bars 3-6 of Bass.",
        "They begin where Bass/Idea goes round, so the newest bar isn't in it. For the newest 4 bars instead, undo this and keep \
         \"bars 4-7\".",
    ] {
        assert!(says.contains(part), "no \"{part}\" in:\n{says}");
    }
    // What it says gives those bars.
    desk.undoes(None);
    let says = desk.does(json!([{"keep": "bars 4-7"}]));
    assert!(says.contains("as bars 4-7 of Bass."), "{says}");
    assert!(!says.contains("They begin"), "{says}");
    let says = desk.does(json!([{"keep": "last 4 bars", "at": "33|1"}]));
    let part = "keep \"bars 4-7\" with the same `at`.";
    assert!(says.contains(part), "{says}");
}

/// The newest bar is shorter than the clip's round, which the one before it just fits.
#[test]
fn one_newest_bar_is_called_the_newest_bar() {
    let mut desk = a_round();
    let shorter = json!({"steps": [{"set": {"bass/Idea.loop": "1 bar"}}], "when": "now"});
    desk.call("Juniper", edit, shorter).unwrap();
    let fields = [
        ("at", Value::Time(time::Ticks(9 * 3_840))),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    let id = desk.song.make_steps(|song| song.new_id(Kind::Signature));
    let three = Step::make(id, fields);
    let by = Ask::person(By::new(&Who::new("p1"), 0, 1));
    desk.song.edit(vec![three], by).unwrap();
    desk.goes_on(2);
    desk.song.go_on(48_000, |_| ()).unwrap();
    let says = desk.does(json!([{"keep": "last bar"}]));
    let part =
        "so the newest bar isn't in it. For the newest bar instead, undo this and keep \"bar 10\".";
    assert!(says.contains(part), "{says}");
}

#[test]
fn the_reply_names_the_bars_that_go_round() {
    let mut desk = a_round();
    let looping = json!({"do": [{"loop": "bars 9-12"}], "when": "now"});
    desk.call("Juniper", cue, looping).unwrap();
    // It jumps there at once.
    desk.goes_on(6);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    for part in [
        "Kept 4 bars of what was heard, as bars 9-12 of Bass.",
        "They begin where bars 9-12 go round, so the newest 2 bars aren't in it.",
    ] {
        assert!(says.contains(part), "no \"{part}\" in:\n{says}");
    }
    assert!(!says.contains("instead"), "{says}");
}

/// One that a ramp left, which had no automation. Pressing Keep mustn't make it jump back.
#[test]
fn it_names_the_settings_that_were_moved_and_how_to_hear_them() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"set": {"bass/line.for": "16 bars"}}]));
    desk.cues(json!([{"play": true}]));
    desk.goes_on(1);
    desk.cues(json!([{"ramp": "bass.level", "to": "-20 dB", "over": "1 bar"}]));
    desk.goes_on(4);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    let wrote = "as automation in bars 2-5. The clips there stay as they are.\nIt wrote automation for Bass.level.";
    assert!(says.contains(wrote), "{says}");
    assert!(
        says.contains("cue {\"automation_on\": \"bass.level\"}"),
        "{says}"
    );
    let no = desk.refuses(json!([{"keep": "last 4 bars"}]));
    assert!(no.starts_with("Those bars played just"), "{no}");
}

/// Its own notes are the song's, so the macro's turn is all there is to keep.
#[test]
fn a_macro_that_was_turned_is_kept() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"set": {"bass/line.for": "16 bars"}}, {"add": "macro", "name": "Energy"}]));
    let energy = desk.id(Kind::Node, "Energy");
    let setting = "value";
    let was = desk.song.stage().is_at(energy, setting).unwrap();
    desk.cues(json!([{"play": true}]));
    desk.goes_on(2);
    let me = || Ask::person(By::new(&Who::new("p1"), 0, 1));
    let to = Step::set(energy, "set.value", 90.0);
    link::Dawai::turns(&mut desk.song, vec![to.clone()], me()).unwrap();
    desk.song.go_on(4_800, |_| ()).unwrap();
    link::Dawai::lets_go(&mut desk.song, vec![to], me()).unwrap();
    desk.goes_on(2);
    let says = desk.does(json!([{"keep": "last 4 bars"}]));
    assert!(says.contains("It wrote automation for Energy."), "{says}");
    assert!(!says.contains("tempo"), "{says}");
    assert!(!says.contains("What moved"), "{says}");
    assert_eq!(desk.song.stage().is_at(energy, setting), Some(90.0));
    desk.cues(json!([{"automation_on": true}, {"play": "1|1"}]));
    let mut there = vec![];
    for _ in 0..4 {
        desk.goes_on(1);
        there.push(desk.song.stage().is_at(energy, setting).unwrap());
    }
    assert_eq!((there[0], there[3]), (was, 90.0), "{there:?}");
}

/// Only where it was moved in the bars that are kept.
#[test]
fn it_says_that_a_moved_tempo_is_not_kept() {
    let mut desk = a_round();
    let lost = "The tempo was moved then, and that isn't kept.";
    desk.cues(json!([{"play": true}]));
    desk.goes_on(2);
    desk.cues(json!([{"ramp": "song.tempo", "to": 140}]));
    desk.goes_on(2);
    desk.cues(json!([{"back": "song.tempo"}]));
    desk.goes_on(3);
    let says = desk.does(json!([{"keep": "last bar", "at": "33|1"}]));
    assert!(!says.contains(lost), "{says}");
    let says = desk.does(json!([{"keep": "last 5 bars", "at": "33|1"}]));
    assert!(says.contains(lost), "{says}");
}

/// Bars 5 and 6 were heard. An LFO of four bars is at the same point again every four bars, and nowhere in between.
#[test]
fn it_says_if_something_slow_is_elsewhere_in_its_movement() {
    let lfo = |cycle: f64, inside: &str| {
        json!([
            {"add": "node", "is": "lfo", "name": "Slow", "to": inside, "set": {"cycle": cycle}},
            {"connect": "bass/slow", "to": "bass/filter.cutoff", "by": "+12 st"}])
    };
    let chorus = json!([{"add": "node", "is": "chorus", "name": "Slow", "to": "bass", "set": {"cycle": 16}}]);
    let random = json!([
        {"add": "node", "is": "random", "name": "Slow", "to": "bass", "set": {"every": 16}},
        {"connect": "bass/slow", "to": "bass/filter.cutoff", "by": "+12 st"}]);
    let line = |bars: &str| {
        format!(
            "Bass can sound different in bars {bars} from what was heard: Bass/Slow follows the song's time and is at another point there."
        )
    };
    for (what, steps, at_33, at_34) in [
        ("slow", lfo(16.0, "bass"), false, true),
        ("slower", lfo(64.0, "bass"), true, true),
        ("fast", lfo(0.75, "bass"), false, false),
        ("in the box", lfo(16.0, "bass/voice"), false, false),
        ("chorus", chorus, false, true),
        ("random", random, true, true),
    ] {
        for (at, bars, says_so) in [
            (None, "5-6", false),
            (Some("33|1"), "33-34", at_33),
            (Some("34|1"), "34-35", at_34),
        ] {
            let mut desk = a_jam_with(steps.clone());
            let mut keep = json!({"keep": "last 2 bars"});
            if let Some(at) = at {
                keep["at"] = at.into();
            }
            let says = desk.does(json!([keep]));
            assert_eq!(
                says.contains(&line(bars)),
                says_so,
                "{what}, {at:?}:\n{says}"
            );
            assert_eq!(says.contains("can sound different"), says_so, "{says}");
        }
    }
}
