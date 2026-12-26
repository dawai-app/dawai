//! Notes written as a grid.
use super::*;
use crate::places::Note;

const HOW: &str = "Write one line a row, such as C2 |x...x...x...x...|. Nothing was changed.";

impl Pretend {
    /// Where each note of the clip is and how long it is, in ticks.
    fn ticks(&self, clip: Id) -> Vec<(i64, i64)> {
        let records = self.song.made.song().records();
        let notes = records.naming_of(clip, Kind::Note);
        let notes = notes.filter_map(|id| Note::from(records.get(id)?));
        let mut all: Vec<(i64, i64)> = notes.map(|note| (note.at.0, note.length.0)).collect();
        all.sort_unstable();
        all
    }
}

#[test]
fn a_grid_is_notes_on_sixteenths() {
    let mut desk = desk();
    let are = "C2 |X.......x.......|....o...........|\nG1 |....x...........|\n3|1 C3 1";
    let says = desk.does(json!([{"notes": "bass/answer", "are": are}]));
    assert!(!says.contains("spread"), "{says}");
    assert_eq!(
        desk.notes("bass/answer"),
        [
            "1|1 C2 .25 v120",
            "1|2 G1 .25 v96",
            "1|3 C2 .25 v96",
            "2|2 C2 .25 v60",
            "3|1 C3 1 v96"
        ]
    );
    // A hit is taken out by where it is, and added beside what's there.
    desk.does(json!([{"notes": "bass/answer", "without": "C2 |x...............|"}]));
    desk.does(json!([{"notes": "bass/answer", "also": "G1 |x...............|"}]));
    assert_eq!(
        desk.notes("bass/answer")[..2],
        ["1|1 G1 .25 v96", "1|2 G1 .25 v96"]
    );
    assert_eq!(desk.notes("bass/answer").len(), 5);
}

#[test]
fn a_grid_starts_at_the_first_of_the_bars_and_knows_the_rows() {
    let mut desk = desk();
    desk.does(json!([{"set": {"bass/voice.rows": [{"name": "kick", "note": "C2"}]}}]));
    let says = desk.does(json!([{"notes": "bass/answer", "bars": "3-4", "are": "kick |x...|"}]));
    let line = "kick has 4 steps in bar 3, spread evenly. Sixteenths are 16";
    assert!(says.lines().any(|one| one == line), "{says}");
    let notes = desk.notes("bass/answer");
    let third: Vec<&String> = notes.iter().filter(|note| note.starts_with('3')).collect();
    assert_eq!(third, ["3|1 kick 1 v96"]);
    assert!(notes.iter().all(|note| !note.starts_with('4')), "{notes:?}");
    // By its pitch it's the same row.
    let are = "kick |x...............|\nC2 |....x...........|";
    let no = desk.refuses(json!([{"notes": "bass/answer", "are": are}]));
    let wrong = "\"C2 |....x...........|\": C2 has two lines. Put its bars one after another";
    assert_eq!(no, format!("{wrong}. {HOW}"));
}

#[test]
fn a_new_clip_takes_a_grid_and_other_steps_than_sixteenths_are_said() {
    let mut desk = desk();
    let bar = "x.x.........";
    let notes = format!("C2 |{bar}|{bar}|");
    let says = desk.does(
        json!([{"add": "clip", "to": "bass", "name": "Three", "at": "17|1",
        "loop": "2 bars", "for": "2 bars", "notes": notes}]),
    );
    let line = "C2 has 12 steps in bars 1-2, spread evenly. Sixteenths are 16";
    assert!(says.lines().any(|one| one == line), "{says}");
    let records = desk.song.made.song().records();
    let clips = records.of(Kind::Clip);
    let clip = clips
        .filter(|(id, _)| records.name(*id) == Some("Three"))
        .map(|(id, _)| id)
        .next()
        .unwrap();
    // Twelve steps in a bar of 4/4 are triplets.
    let bar = 3840;
    assert_eq!(
        desk.ticks(clip),
        [(0, 320), (640, 320), (bar, 320), (bar + 640, 320)]
    );

    // Three stretches are named, and the rest are counted.
    let lines = ["C2", "D2", "E2", "F2"].map(|row| format!("{row} |x..............|"));
    let says = desk.does(json!([{"notes": "bass/three", "are": lines.join("\n")}]));
    let line = "C2 has 15 steps in bar 1, D2 has 15 steps in bar 1, E2 has 15 steps in bar 1 and 1 more, \
                spread evenly. Sixteenths are 16";
    assert!(says.lines().any(|one| one == line), "{says}");
}

#[test]
fn what_no_grid_is_says_what_to_write() {
    let mut desk = desk();
    for (text, wrong) in [
        (
            "C2 |x...|x...",
            "\"C2 |x...|x...\": a grid line ends with |",
        ),
        ("|x...|", "\"|x...|\": this doesn't say which row or pitch"),
        ("C2 |x...||", "\"C2 |x...||\": there's a bar with no steps"),
        (
            "snare |x...|",
            "\"snare |x...|\": \"snare\" isn't a pitch. It can be from C-1 to G9",
        ),
    ] {
        let no = desk.refuses(json!([{"notes": "bass/answer", "are": text}]));
        assert_eq!(no, format!("{wrong}. {HOW}"));
    }
    let no = desk.refuses(json!([{"notes": "bass/answer", "are": "C2 |x-..|"}]));
    let says = "\"C2 |x-..|\": \"-\" isn't a step. Those are x, X, o and . ";
    assert_eq!(no, format!("{says}{HOW}"));
}
