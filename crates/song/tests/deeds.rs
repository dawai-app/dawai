//! The titles of larger actions: what was done, and not what else it cost.
use common::{all_nodes, by};
use song::*;
use time::Ticks;

mod common;

/// Bars are in 4/4, and counted from 1.
fn bar(n: f64) -> Ticks {
    Ticks::from_quarters((n - 1.0) * 4.0)
}

fn on(track: Id, from: f64, until: f64) -> ClipAt {
    let (at, long) = (bar(from), Some(Ticks(bar(until).0 - bar(from).0)));
    ClipAt::Song { track, at, long }
}

struct Desk {
    song: Song,
    chord: Id,
    bass: Id,
    /// On Chord, in bars 1 to 4.
    struck: Id,
    /// After it, in bars 5 to 12.
    held: Id,
}

fn new(name: &str, to: ClipAt) -> NewClip {
    NewClip {
        name: name.into(),
        repeats: Ticks::from_quarters(4.0),
        from: Ticks(0),
        notes: vec![],
        curves: vec![],
        signature: None,
        to,
    }
}

fn desk() -> Desk {
    let mut song = Song::new(all_nodes());
    let mut draft = song.draft();
    let mut track = |name: &str| {
        let name = name.into();
        let add = AddTrack {
            name,
            ..AddTrack::default()
        };
        draft.add_track(add).unwrap()
    };
    let (chord, bass) = (track("Chord"), track("Bass"));
    let mut clip = |name, to| draft.put_clip(new(name, to)).unwrap().clip;
    let struck = clip("Struck", on(chord, 1.0, 5.0));
    let held = clip("Held", on(chord, 5.0, 13.0));
    let steps = draft.done().0;
    song.edit(steps, by("anna")).unwrap();
    Desk {
        song,
        chord,
        bass,
        struck,
        held,
    }
}

type Act<'a> = &'a dyn Fn(&mut SongDraft, &Desk) -> Result<(), Refusal>;

/// Its title and its lines, on a new desk.
fn told(act: Act) -> (String, Vec<String>) {
    let desk = desk();
    let mut song = desk.song.clone();
    let mut draft = song.draft();
    act(&mut draft, &desk).unwrap();
    let (steps, outcome) = draft.done();
    let number = song.edit_as(outcome.deed.as_ref(), vec![], &[], None, steps, by("anna"));
    let change = song.change(number.unwrap().unwrap()).unwrap();
    let plain = |text: &String| text.replace('\u{a0}', " ");
    (
        plain(&change.title),
        change.lines.iter().map(plain).collect(),
    )
}

#[test]
fn a_larger_action_is_told_as_what_was_done() {
    let all: [(&str, Act); 13] = [
        (
            r#"moved "Struck" on Chord from bar 1 to bar 7"#,
            &|draft, desk| draft.move_clips(&[(desk.struck, on(desk.chord, 7.0, 9.0))]),
        ),
        (
            r#"moved "Held" from bar 5 on Chord to bar 9 on Bass"#,
            &|draft, desk| draft.move_clips(&[(desk.held, on(desk.bass, 9.0, 17.0))]),
        ),
        ("moved 2 clips on Chord to bar 9", &|draft, desk| {
            let to = |from, until| on(desk.chord, from, until);
            draft.move_clips(&[(desk.held, to(13.0, 21.0)), (desk.struck, to(9.0, 13.0))])
        }),
        (
            "moved 2 clips from Chord to bar 1 on Bass",
            &|draft, desk| {
                let to = |from, until| on(desk.bass, from, until);
                draft.move_clips(&[(desk.struck, to(1.0, 5.0)), (desk.held, to(5.0, 13.0))])
            },
        ),
        ("moved 2 clips on 2 tracks to bar 2", &|draft, desk| {
            let (one, two) = (on(desk.chord, 2.0, 6.0), on(desk.bass, 5.0, 13.0));
            draft.move_clips(&[(desk.struck, one), (desk.held, two)])
        }),
        (r#"copied "Struck" on Chord to bar 7"#, &|draft, desk| {
            let to = on(desk.chord, 7.0, 9.0);
            draft.copy_clips(&[(desk.struck, to)]).map(drop)
        }),
        (
            r#"copied "Struck" on Chord to bar 7 on Bass"#,
            &|draft, desk| {
                let to = on(desk.bass, 7.0, 9.0);
                draft.copy_clips(&[(desk.struck, to)]).map(drop)
            },
        ),
        (
            "copied 2 clips on Chord to bar 1 on Bass",
            &|draft, desk| {
                let to = |from, until| on(desk.bass, from, until);
                let copies = [(desk.struck, to(1.0, 5.0)), (desk.held, to(5.0, 13.0))];
                draft.copy_clips(&copies).map(drop)
            },
        ),
        (r#"added the clip "Reply" to Chord"#, &|draft, desk| {
            let put = draft.put_clip(new("Reply", on(desk.chord, 7.0, 9.0)));
            put.map(drop)
        }),
        (
            r#"made "Struck" on Chord longer, from 4 bars to 6 bars"#,
            &|draft, desk| draft.trim_clip(desk.struck, bar(1.0), bar(7.0)),
        ),
        (
            r#"split "Held" on Chord at bar 7, beat 3"#,
            &|draft, desk| draft.split_clip(desk.held, bar(7.5)).map(drop),
        ),
        ("cleared bars 4–6 of Chord", &|draft, desk| {
            draft.clear(&[desk.bass, desk.chord], bar(4.0), bar(7.0))
        }),
        (
            "copied bar 4, beat 3 to bar 6 of Chord to bar 20",
            &|draft, desk| {
                let copy = CopyBars {
                    tracks: vec![desk.bass, desk.chord],
                    from: bar(4.5),
                    until: bar(6.0),
                    to: bar(20.0),
                    along: Along::Nothing,
                    fills: vec![],
                };
                draft.copy_bars(copy).map(drop)
            },
        ),
    ];
    for (title, act) in all {
        let told = told(act);
        assert_eq!(told.0, title, "{:?}", told.1);
    }
    let copied = told(&|draft, desk| {
        let copy = CopyTrack {
            track: desk.chord,
            name: "Chord 2".into(),
            colour: None,
        };
        draft.copy_track(copy).map(drop)
    });
    assert_eq!(copied.0, "copied the track Chord as Chord 2");
}

/// The lines are the only place that says what became of a clip that was in the way.
#[test]
fn what_was_in_the_way_is_in_the_lines() {
    let (_, lines) = told(&|draft, desk| {
        let to = on(desk.chord, 7.0, 9.0);
        draft.move_clips(&[(desk.struck, to)])
    });
    let about = |name: &str| lines.iter().filter(|line| line.contains(name)).count();
    assert!(about("Struck") > 0 && about("Held") > 1, "{lines:?}");
}

/// Dropping one on another deletes that one, which is all that's told apart from the move.
#[test]
fn a_mark_that_takes_anothers_place_is_told_as_moved() {
    let section = |name: &str| vec![("name", name.into())];
    let tempo = |bpm: f64| vec![("bpm", bpm.into()), ("then", "hold".into())];
    let signature = |top: i64| vec![("top", top.into()), ("bottom", 4i64.into())];
    let all = [
        (
            Kind::Section,
            section("Start"),
            section("Hook"),
            "moved the section Hook from bar 9 to bar 5",
            "the section Hook took the place of the section Start at bar 5",
        ),
        (
            Kind::Tempo,
            tempo(90.0),
            tempo(140.0),
            "moved the tempo of 140 bpm from bar 9 to bar 5",
            "the tempo of 140 bpm took the place of the tempo of 90 bpm at bar 5",
        ),
        // Four bars of 4/4 are eight of 2/4, so the second one was at bar 13.
        (
            Kind::Signature,
            signature(2),
            signature(3),
            "moved the signature 3/4 from bar 13 to bar 5",
            "the signature 3/4 took the place of the signature 2/4 at bar 5",
        ),
    ];
    for (kind, first, second, title, line) in all {
        let mut song = desk().song;
        let mut draft = song.draft();
        draft.put_mark(kind, bar(5.0), first).unwrap();
        let mark = draft.put_mark(kind, bar(9.0), second).unwrap();
        let steps = draft.done().0;
        song.edit(steps, by("anna")).unwrap();
        let mut draft = song.draft();
        draft.move_marks(&[(mark, bar(5.0))]).unwrap();
        let (steps, outcome) = draft.done();
        let number = song.edit_as(outcome.deed.as_ref(), vec![], &[], None, steps, by("anna"));
        let change = song.change(number.unwrap().unwrap()).unwrap();
        let plain = |text: &String| text.replace('\u{a0}', " ");
        let lines: Vec<String> = change.lines.iter().map(plain).collect();
        assert_eq!(plain(&change.title), title, "{lines:?}");
        assert!(lines.iter().any(|one| one == line), "{lines:?}");
    }
}

/// One change with one line is shown by its title alone, so that has to say which clip it was.
#[test]
fn a_title_never_says_less_than_its_only_line() {
    let (title, lines) = told(&|draft, desk| draft.clear(&[desk.chord], bar(5.0), bar(13.0)));
    assert_eq!(title, r#"removed the clip "Held" from Chord"#);
    assert_eq!(lines.len(), 1);
}

#[test]
fn a_title_never_says_what_didnt_happen() {
    let mut desk = desk();
    let rename = vec![
        Step::set(desk.struck, "name", "Hit"),
        Step::set(desk.held, "name", "Long"),
    ];
    let mut plain = desk.song.clone();
    let as_ever = plain.edit(rename.clone(), by("anna")).unwrap().unwrap();
    let as_ever = plain.change(as_ever).unwrap().title.clone();
    let cleared = |from, until| Deed::Cleared {
        tracks: vec![desk.chord],
        from: bar(from),
        until: bar(until),
    };
    let copies = vec![desk.held];
    let moved = |bars: i64| MovedBars {
        at: bar(1.0),
        by: Ticks(bars * 3_840),
        bar: 1,
        bars,
    };
    let wrong = [
        Deed::Moved(vec![desk.struck]),
        Deed::MovedMarks(vec![desk.struck]),
        Deed::Copied(vec![(desk.struck, desk.held)]),
        Deed::Put(desk.struck),
        Deed::Trimmed(desk.struck),
        Deed::Split(desk.struck, desk.held),
        Deed::Doubled(desk.struck),
        cleared(1.0, 5.0),
        Deed::CopiedBars {
            from: bar(1.0),
            until: bar(5.0),
            to: bar(5.0),
            copies,
        },
        Deed::CopiedTrack(desk.chord, desk.bass),
        Deed::MovedBars(moved(4)),
        Deed::MovedBars(moved(-4)),
    ];
    for deed in wrong {
        let mut song = desk.song.clone();
        let number = song.edit_as(Some(&deed), vec![], &[], None, rename.clone(), by("anna"));
        let change = song.change(number.unwrap().unwrap()).unwrap();
        assert_eq!(change.title, as_ever, "{deed:?}");
    }
    // Nor is an edit with something beside the action only that action.
    let (struck, to) = (desk.struck, on(desk.chord, 20.0, 24.0));
    let mut draft = desk.song.draft();
    draft.move_clips(&[(struck, to)]).unwrap();
    draft.step(Step::set(struck, "name", "Hit")).unwrap();
    assert_eq!(draft.done().1.deed, None);
}

/// A desk with a wobbler on Bass that's held in bar 8.
fn held() -> (Desk, Switched) {
    let mut desk = desk();
    let mut draft = desk.song.draft();
    let hold = hold(desk.bass, 8.0, 9.0);
    let node = draft.hold_switch(hold).unwrap().node;
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap();
    let of = Switched {
        node,
        switch: "hold".into(),
        with: vec!["count".into()],
    };
    (desk, of)
}

fn hold(track: Id, from: f64, until: f64) -> HoldSwitch {
    HoldSwitch {
        track,
        node: None,
        is: "wobbler".into(),
        name: "Stutter".into(),
        switch: "hold".into(),
        with: vec![("count".into(), 5i64.into())],
        from: bar(from),
        until: bar(until),
    }
}

/// What an edit is called, on this song.
fn title(song: &Song, act: impl FnOnce(&mut SongDraft) -> Result<(), Refusal>) -> String {
    let mut song = song.clone();
    let mut draft = song.draft();
    act(&mut draft).unwrap();
    let (steps, outcome) = draft.done();
    let number = song.edit_as(outcome.deed.as_ref(), vec![], &[], None, steps, by("anna"));
    let change = song.change(number.unwrap().unwrap()).unwrap();
    change.title.replace('\u{a0}', " ")
}

#[test]
fn bars_are_told_as_what_was_done() {
    let song = desk().song;
    let adds = |at, until| title(&song, |d| d.insert_bars(bar(at), bar(until), &[]));
    assert_eq!(adds(5.0, 5.0), "added 4 bars at bar 5");
    // Only a clip is split there.
    assert_eq!(adds(9.0, 2.0), "added 1 bar at bar 9");
    let removes = |from, until| title(&song, |d| d.remove_bars(bar(from), bar(until), &[]));
    assert_eq!(removes(1.0, 5.0), "removed bars 1–4");
    assert_eq!(removes(3.0, 4.0), "removed bar 3");
    // Nothing comes after these.
    assert_eq!(removes(5.0, 13.0), "removed bars 5–12");
    assert_eq!(removes(11.0, 13.0), "removed bars 11–12");
}

#[test]
fn a_held_switch_is_told_as_what_was_done() {
    let (desk, of) = held();
    let (song, bass) = (&desk.song, desk.bass);
    let holds = |from, until| title(song, |d| d.hold_switch(hold(bass, from, until)).map(drop));
    assert_eq!(holds(3.0, 4.0), "held Stutter on Bass in bar 3");
    assert_eq!(holds(3.0, 5.0), "held Stutter on Bass in bars 3–4");
    let part = "held Stutter on Bass from bar 3, beat 3 to bar 4";
    assert_eq!(holds(3.5, 4.0), part);
    // Also when the node had to be added.
    let new = title(song, |d| {
        d.hold_switch(hold(desk.chord, 3.0, 4.0)).map(drop)
    });
    assert_eq!(new, "held Stutter on Chord in bar 3");

    let (from, until) = (bar(8.0), bar(9.0));
    let gone = title(song, |d| d.let_go(&of, from, until));
    assert_eq!(gone, "cleared the held Stutter on Bass in bar 8");
    let moved = title(song, |d| d.move_held(&of, from, until, bar(12.0)));
    assert_eq!(moved, "moved the held Stutter on Bass from bar 8 to bar 12");
    let resized = |to| title(song, |d| d.resize_held(&of, (from, until), to));
    assert_eq!(
        resized((from, bar(10.0))),
        "made the held Stutter on Bass longer, from 1 bar to 2 bars"
    );
    assert_eq!(
        resized((from, bar(8.5))),
        "made the held Stutter on Bass shorter, from 1 bar to 2 beats"
    );
    let split = title(song, |d| d.cut_held(&of, bar(8.5)));
    assert_eq!(split, "split the held Stutter on Bass at bar 8, beat 3");
}

/// A cut lets the switch go for one tick. That's how it's pressed again, and no length to tell a person.
#[test]
fn half_of_a_cut_one_is_as_long_as_it_looks() {
    let (mut desk, of) = held();
    let mut draft = desk.song.draft();
    draft.hold_switch(hold(desk.bass, 8.0, 10.0)).unwrap();
    draft.cut_held(&of, bar(9.0)).unwrap();
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap();
    let song = &desk.song;
    let (from, until) = (bar(8.0), Ticks(bar(9.0).0 - 1));
    let resized = |to| title(song, |d| d.resize_held(&of, (from, until), to));
    assert_eq!(
        resized((from, bar(10.0))),
        "made the held Stutter on Bass longer, from 1 bar to 2 bars"
    );
    // The end it keeps is the early one.
    assert_eq!(
        resized((bar(8.5), until)),
        "made the held Stutter on Bass shorter, from 1 bar to 2 beats"
    );
    let joined = resized((from, bar(9.0)));
    assert!(!joined.contains("1 bar to 1 bar"), "{joined}");
    let gone = title(song, |d| d.let_go(&of, from, until));
    assert_eq!(gone, "cleared the held Stutter on Bass in bar 8");
    // Somewhere else there's no second half beside it, and it's as long as it was.
    let mut draft = desk.song.draft();
    draft.move_held(&of, from, until, bar(12.0)).unwrap();
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap();
    let there = (bar(12.0), Ticks(bar(13.0).0 - 1));
    let longer = title(&desk.song, |d| {
        d.resize_held(&of, there, (bar(12.0), bar(14.0)))
    });
    assert_eq!(
        longer,
        "made the held Stutter on Bass longer, from 1 bar to 2 bars"
    );
}

/// A row and its Notes box are one drum.
#[test]
fn a_drum_is_told_once_however_many_things_have_its_note() {
    let mut desk = desk();
    let mut draft = desk.song.draft();
    let mut row = |name: &str| {
        let add = AddNode {
            place: Place::In(desk.bass),
            is: "crate".into(),
            name: format!("{name} box"),
            box_name: String::new(),
            set: vec![],
        };
        let node = draft.add_node(add).unwrap().node;
        let row = draft.new_id(Kind::Entry);
        let fields = [
            ("in", node.into()),
            ("list", "rows".into()),
            ("order", 1.0.into()),
            ("set.name", name.into()),
            ("set.note", 36i64.into()),
        ];
        draft.step(Step::make(row, fields)).unwrap();
        (node, row)
    };
    let ((kick_box, kick), (_, snare)) = (row("Kick"), row("Snare"));
    draft
        .step(Step::set(kick_box, "set.voices", 36i64))
        .unwrap();
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap();
    let note = || String::from("set.note");
    let moved = |settings: Vec<(Id, String)>| {
        title(&desk.song, |d| d.move_row(MoveRow { settings, to: 38 }))
    };
    // Any whole number will do for a box's note here.
    let both = vec![
        (kick, note()),
        (kick_box, "set.voices".into()),
        (snare, note()),
    ];
    assert_eq!(moved(both), "moved 2 drums on Bass from C2 to D2");
    let mut alone = desk.song.clone();
    let away = vec![Step::set(snare, "set.note", 50i64)];
    alone.edit(away, by("anna")).unwrap();
    let settings = vec![(kick, note()), (kick_box, "set.voices".into())];
    let one = title(&alone, |d| d.move_row(MoveRow { settings, to: 38 }));
    assert_eq!(one, "moved the drum Kick on Bass from C2 to D2");
}

#[test]
fn a_note_tool_is_told_with_how_many_notes_changed() {
    let desk = desk();
    let mut song = desk.song.clone();
    let note = |at, pitch| NewNote {
        at: Ticks(at),
        pitch,
        len: Ticks(10),
        vel: 90,
    };
    let mut draft = song.draft();
    draft
        .put_notes(desk.struck, vec![note(0, 40), note(100, 41)])
        .unwrap();
    let steps = draft.done().0;
    song.edit(steps, by("anna")).unwrap();
    let mut notes = song.records().naming_of(desk.struck, Kind::Note);
    let first = notes.next().unwrap();
    drop(notes);
    let said = title(&song, |d| {
        let steps = vec![Step::set(first, "pitch", 52i64)];
        d.shaped(desk.struck, "Transpose +12 st".into(), steps)
    });
    assert_eq!(
        said,
        r#"used Transpose +12 st on 1 note in "Struck" on Chord"#
    );
}

/// One change by this person or agent, with its title.
fn does<T>(
    song: &mut Song,
    who: &str,
    act: impl FnOnce(&mut SongDraft) -> Result<T, Refusal>,
) -> (T, String) {
    let mut draft = song.draft();
    let given = act(&mut draft).unwrap();
    let steps = draft.done().0;
    let number = song.edit(steps, by(who)).unwrap().unwrap();
    (given, song.change(number).unwrap().title.clone())
}

fn adds(draft: &mut SongDraft, track: Id, is: &str, name: &str) -> Result<Id, Refusal> {
    let added = draft.add_node(AddNode {
        place: Place::In(track),
        is: is.into(),
        name: name.into(),
        box_name: "Notes".into(),
        set: vec![],
    })?;
    Ok(added.node)
}

#[test]
fn one_device_is_told_alone_when_the_rest_only_makes_room() {
    let Desk {
        mut song,
        chord,
        bass,
        ..
    } = desk();
    let song = &mut song;
    let new = |draft: &mut SongDraft, name: &str| {
        draft.add_track(AddTrack {
            name: name.into(),
            ..AddTrack::default()
        })
    };
    does(song, "anna", |draft| adds(draft, chord, "tape", "Tape"));
    for who in ["anna", "a2"] {
        let (echo, title) = does(song, who, |draft| adds(draft, chord, "wobbler", "Echo"));
        assert_eq!(title, "added Echo to Chord");
        let (dark, _) = does(song, who, |draft| adds(draft, chord, "wobbler", "Dark"));
        // From between two others, to a track that's there.
        let (_, title) = does(song, who, |draft| draft.move_node(echo, Place::In(bass)));
        assert_eq!(title, "moved Echo from Chord to Bass");
        // And with a new track for it.
        let (_, title) = does(song, who, |draft| {
            let to = new(draft, "Track 1")?;
            draft.move_node(dark, Place::In(to))
        });
        assert_eq!(title, "moved Dark from Chord to Track 1");
    }
}

#[test]
fn a_device_and_something_else_are_counted_as_ever() {
    let Desk {
        mut song,
        chord,
        bass,
        ..
    } = desk();
    let song = &mut song;
    does(song, "anna", |draft| adds(draft, chord, "tape", "Tape"));
    let (echo, title) = does(song, "anna", |draft| {
        draft.step(Step::set(bass, "colour", 3i64))?;
        adds(draft, chord, "wobbler", "Echo")
    });
    assert_eq!(title, "changed 2 tracks: Bass and Chord");
    let (_, title) = does(song, "anna", |draft| {
        draft.move_node(echo, Place::In(bass))?;
        draft.step(Step::set(echo, "set.speed", 200.0))
    });
    assert!(title.starts_with("changed "), "{title}");
    // It had a trigger there, and lost it. That's no room for it.
    let (kick, _) = does(song, "anna", |draft| adds(draft, bass, "tape", "Kick"));
    does(song, "anna", |draft| {
        let cable = draft.new_id(Kind::Cable);
        let ends = [
            ("from", kick.into()),
            ("to", echo.into()),
            ("into", "trigger".into()),
        ];
        draft.step(Step::make(cable, ends))
    });
    let (_, title) = does(song, "anna", |draft| {
        draft.move_node(echo, Place::In(chord))
    });
    assert!(title.starts_with("changed "), "{title}");
}

#[test]
fn a_send_is_told_as_one() {
    let Desk {
        mut song,
        chord,
        bass,
        ..
    } = desk();
    for who in ["anna", "a2"] {
        let (feed, title) = does(&mut song, who, |draft| {
            draft.send(AddSend {
                from: chord,
                to: bass,
                level: Some(-12.0),
                tap: None,
                name: "Bass".into(),
            })
        });
        assert_eq!(title, "added a send from Chord to Bass");
        let feed = feed.unwrap();
        let (_, title) = does(&mut song, who, |draft| draft.step(Step::Remove(feed)));
        assert_eq!(title, "removed the send from Chord to Bass");
    }
}
