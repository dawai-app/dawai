use super::*;
use crate::test_song::{Made, quarters};

fn song_with(top: i64, bottom: i64) -> Made {
    let mut made = Made::new();
    let signature = made.song().records().of(Kind::Signature).next().unwrap().0;
    made.set(signature, "top", top, "Robin");
    made.set(signature, "bottom", bottom, "Robin");
    made
}

#[test]
fn a_beat_is_the_bottom_number() {
    let four = Bars::counted(4, 4);
    assert_eq!(four.place(Ticks(0)), "1|1");
    assert_eq!(four.place(Ticks(3840 + 2 * 960 + 480)), "2|3.5");
    let seven = Bars::counted(7, 8);
    assert_eq!(seven.place(Ticks(7 * 480)), "2|1");
    assert_eq!(seven.place(Ticks(6 * 480 + 240)), "1|7.5");
    assert_eq!(seven.length(Ticks(480)), "1 beat");
    assert_eq!(seven.length(Ticks(7 * 480)), "1 bar");
    assert_eq!(seven.length(Ticks(8 * 480)), "8 beats");
    assert_eq!(seven.read_length("2 bars"), Ok(Ticks(14 * 480)));
    assert_eq!(four.read_length("2 bars"), Ok(Ticks(8 * 960)));
}

#[test]
fn every_tick_reads_back() {
    // Between them these have beats of every length there is.
    for (top, bottom) in [(4, 4), (7, 8), (3, 2), (1, 1), (5, 16), (9, 32)] {
        let bars = Bars::counted(top, bottom);
        for tick in (0..9_000).chain([999_999, 9_600_000_000 - 1]) {
            let (at, length) = (Ticks(tick), Ticks(tick + 1));
            assert_eq!(bars.read_place(&bars.place(at)), Ok(at), "{top}/{bottom}");
            let words = bars.length(length);
            assert_eq!(
                bars.read_length(&words),
                Ok(length),
                "{words} in {top}/{bottom}"
            );
            assert_eq!(bars.read_length(&bars.beats(length)), Ok(length));
        }
    }
}

#[test]
fn a_place_can_be_written_in_other_ways() {
    let bars = Bars::counted(4, 4);
    for (text, tick) in [
        ("2", 3840),
        (" 2 | 1 ", 3840),
        ("2|1+1/3", 3840 + 320),
        ("1|2.333", 960 + 320),
        ("1|5/2", 1440),
    ] {
        assert_eq!(bars.read_place(text), Ok(Ticks(tick)), "{text}");
    }
    for text in [
        "", "0|1", "1|0", "1|5", "one", "1|", "1|-1", "1|1/0", "-2|1", "1|1e1", "1|nan",
    ] {
        assert!(bars.read_place(text).is_err(), "{text}");
    }
    let no = bars.read_place("3|6").unwrap_err();
    assert!(no.wrong.contains("There is no beat 6 in bar 3"), "{no}");
    for text in ["", "0", "-1 beats", "2 seconds", "bars"] {
        assert!(bars.read_length(text).is_err(), "{text}");
    }
}

#[test]
fn a_stretch_has_both_ends_in_it() {
    let bars = Bars::counted(4, 4);
    assert_eq!(bars.read_stretch("2-3"), Ok((Ticks(3840), Ticks(3 * 3840))));
    assert_eq!(bars.read_stretch("2 – 3"), bars.read_stretch("2-3"));
    assert_eq!(bars.read_stretch("2"), Ok((Ticks(3840), Ticks(2 * 3840))));
    for text in ["3-2", "0-2", "a-b", "", "1-2-3", "9223372036854775807"] {
        assert!(bars.read_stretch(text).is_err(), "{text}");
    }
}

#[test]
fn a_clip_counts_in_the_signature_where_it_starts() {
    let mut made = song_with(7, 8);
    let track = made.track("Bass", 1.0);
    let four = [
        ("at", quarters(14.0)),
        ("top", 4i64.into()),
        ("bottom", 4i64.into()),
    ];
    made.make(Kind::Signature, four);
    let early = made.clip(track, "Early", 0.0, 7.0, 7.0);
    let late = made.clip(track, "Late", 14.0, 8.0, 8.0);
    let row = made.make(Kind::Row, [("name", "One".into()), ("order", 1.0.into())]);
    let grid = made.grid_clip(track, "Grid", row);
    let track = made_row_track(&mut made);
    let own = made.grid_clip(track, "Own", row);
    made.edit(
        vec![
            song::Step::set(own, "top", 3i64),
            song::Step::set(own, "bottom", 4i64),
        ],
        "Robin",
    );
    let records = made.song().records();
    for (clip, signature) in [(early, "7/8"), (late, "4/4"), (grid, "7/8"), (own, "3/4")] {
        assert_eq!(Bars::of_clip(records, clip).signature(), signature);
    }
    // On the timeline a bar is the song's.
    assert_eq!(
        Bars::of_song(records).place(Ticks::from_quarters(18.0)),
        "6|1"
    );
    // Note tools count the same bars.
    for clip in [early, late, grid, own] {
        let next = Bars::of_clip(made.song().records(), clip).start_of(2);
        let next = next.unwrap();
        let note = made.make(
            Kind::Note,
            [
                ("in", clip.into()),
                ("at", Ticks(next.0 - 40).into()),
                ("pitch", 60i64.into()),
                ("len", Ticks(100).into()),
                ("vel", 96i64.into()),
            ],
        );
        let snap = stage::NoteTool::find("snap").unwrap();
        let at = made.stage.make_steps(|song| {
            let mut draft = song.draft();
            let settings = [("grid", "1 bar".into())];
            stage::shape(&mut draft, clip, &stage::Which::All, snap, &settings).unwrap();
            draft.records().value(note, "at").and_then(|at| at.time())
        });
        assert_eq!(at, Some(next));
    }
}

fn made_row_track(made: &mut Made) -> Id {
    made.track("Other", 2.0)
}

#[test]
fn a_note_is_one_line() {
    let (four, none) = (Bars::counted(4, 4), Rows::default());
    let read = |line: &str| Note::read(line, &four, &none);
    let note = Note {
        at: Ticks(3840 + 2 * 960 + 480),
        pitch: 32,
        length: Ticks(480),
        velocity: 96,
    };
    assert_eq!(note.written(&four, &none), "2|3.5 G#1 .5 v96");
    for line in [
        "2|3.5 G#1 .5 v96",
        "2|3.5 Ab1 .5",
        "  2|3.5\u{a0}ab1   1/2 V96 ",
        "2|3+1/2 G#1 0.5",
    ] {
        assert_eq!(read(line), Ok(note), "{line}");
    }
    let third = read("2|1+1/3 C4 1/3").unwrap();
    assert_eq!((third.at, third.length), (Ticks(4160), Ticks(320)));
    // The same line is another length in 7/8.
    let eighth = Note::read("2|3.5 G#1 .5", &Bars::counted(7, 8), &none).unwrap();
    assert_eq!((eighth.at, eighth.length), (Ticks(4560), Ticks(240)));
    for (line, says) in [
        ("", "this isn't a whole note"),
        ("1|1 C4", "this isn't a whole note"),
        ("1|1 1", "this isn't a whole note"),
        ("1|1 C4 1 v0", "from 1 to 127"),
        ("1|1 C4 1 v128", "from 1 to 127"),
        ("1|1 H4 1", "isn't a pitch"),
        ("1|1 G#9 1", "isn't a pitch"),
        ("1|1 C4 0", "isn't a length"),
        ("1|9 C4 1", "There is no beat 9"),
    ] {
        let no = read(line).unwrap_err();
        assert!(no.wrong.contains(says), "{line}: {no}");
    }
}

#[test]
fn random_notes_read_back() {
    notes_read_back(500);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn random_notes_read_back_in_full() {
    notes_read_back(50000);
}

fn notes_read_back(times: usize) {
    let mut dice = song::random::Dice::new(7);
    let rows = Rows {
        all: vec![
            ("kick".into(), 36),
            ("open hat".into(), 46),
            ("v2".into(), 47),
        ],
        ..Rows::default()
    };
    for (top, bottom) in [(4, 4), (7, 8)] {
        let bars = Bars::counted(top, bottom);
        for _ in 0..times {
            let note = Note {
                at: Ticks(dice.whole(0, 200_000)),
                pitch: dice.whole(0, 127),
                length: Ticks(dice.whole(1, 20_000)),
                velocity: dice.whole(1, 127),
            };
            for rows in [&rows, &Rows::default()] {
                let line = note.written(&bars, rows);
                assert_eq!(Note::read(&line, &bars, rows), Ok(note), "{line}");
            }
        }
    }
}

#[test]
fn a_track_with_rows_names_its_notes() {
    let mut made = Made::new();
    let kit = made.track("Kit", 1.0);
    let [voice, ..] = made.bass(kit);
    let all = [
        ("snare", 38),
        ("Kick", 36),
        ("hat", 42),
        ("HAT", 46),
        ("C2", 40),
        ("", 41),
    ];
    for (order, (name, note)) in all.into_iter().enumerate() {
        made.make(
            Kind::Entry,
            [
                ("in", voice.into()),
                ("list", "rows".into()),
                ("order", (order as f64).into()),
                ("set.name", name.into()),
                ("set.note", i64::from(note).into()),
            ],
        );
    }
    let rows = Rows::of_track(made.song().records(), kit);
    // Two are called hat, C2 is a pitch already, and one has no name.
    assert_eq!(rows.written(), ["snare D2", "Kick C2"]);
    let bars = Bars::counted(4, 4);
    let kick = Note::read("1|1 KICK 1", &bars, &rows).unwrap();
    assert_eq!(kick.pitch, 36);
    assert_eq!(kick.written(&bars, &rows), "1|1 Kick 1 v96");
    let no = Note::read("1|1 hat 1", &bars, &rows).unwrap_err();
    assert!(no.wrong.contains("or a row: snare, Kick"), "{no}");
}
