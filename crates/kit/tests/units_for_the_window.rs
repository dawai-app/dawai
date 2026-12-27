//! The window writes values and turns knobs by itself, with a copy of the table of units in app/link/units.ts.
//! units.json, in this crate's folder, holds examples of every unit, which its tests read too. This makes them, all but
//! the `read` lists: those are typed texts and what each must read as, written by hand. tests/units.rs holds this crate's
//! reader to them.
use kit::describe::{Moves, Setting, Unit};
use serde_json::Value;
use std::fmt::Write;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/units.json");
const NONE: &[&str] = &[];

/// One line for each: its unit, both ends, its choices, and the values between them to try.
type Line = (Unit, f32, f32, &'static [&'static str], &'static [f32]);
const LINES: &[Line] = &[
    (
        Unit::Hz,
        20.0,
        20_000.0,
        NONE,
        &[
            33.3333, 440.0, 999.999, 999.9999, 1000.0, 1234.567, 12_345.67,
        ],
    ),
    (
        Unit::Semitones,
        -48.0,
        48.0,
        NONE,
        &[-7.0, -0.0, 0.0, 0.123_456_7, 12.0],
    ),
    (Unit::Db, -60.0, 0.0, NONE, &[-18.25, -3.333_333, -0.000_1]),
    (Unit::Level, -60.0, 6.0, NONE, &[-59.99, -4.8, 0.0]),
    (
        Unit::Percent,
        -100.0,
        100.0,
        NONE,
        &[-33.333_33, 0.0, 0.1, 35.0],
    ),
    (
        Unit::Ms,
        0.1,
        20_000.0,
        NONE,
        &[1.0, 325.0, 999.9999, 1000.0, 1500.0],
    ),
    (
        Unit::Beats,
        0.0625,
        64.0,
        NONE,
        &[0.25, 0.333_333, 1.0, 4.0],
    ),
    (Unit::Ratio, 1.0, 20.0, NONE, &[1.5, 4.0]),
    (Unit::Count, 1.0, 64.0, NONE, &[2.0, 8.0]),
    (Unit::Pitch, 0.0, 127.0, NONE, &[11.0, 12.0, 60.0, 61.0]),
    (Unit::Choice, 0.0, 2.0, &["Sine", "Saw", "Square"], &[1.0]),
    (Unit::Switch, 0.0, 1.0, &["off", "on"], &[]),
];

/// What a message calls it.
fn called(unit: Unit) -> &'static str {
    match unit {
        Unit::Hz => "hz",
        Unit::Semitones => "semitones",
        Unit::Db => "db",
        Unit::Level => "level",
        Unit::Percent => "percent",
        Unit::Ms => "ms",
        Unit::Beats => "beats",
        Unit::Ratio => "ratio",
        Unit::Count => "count",
        Unit::Pitch => "pitch",
        Unit::Choice => "choice",
        Unit::Switch => "switch",
        Unit::Sample => "sample",
        Unit::Text => "text",
    }
}

/// The file's `read` list for a unit, as it's laid out there.
fn read_list(was: &Value, unit: &str) -> String {
    let lines = was.as_array().into_iter().flatten();
    let list = lines.filter(|line| line["unit"] == unit);
    let rows: Vec<String> = list
        .filter_map(|line| line["read"].as_array())
        .flatten()
        .map(|entry| {
            // Seen as they're written, a space that never breaks and a long minus look like the usual ones.
            let text = entry["text"].to_string();
            let text = text
                .replace('\u{a0}', "\\u00a0")
                .replace('\u{2212}', "\\u2212");
            format!("    {{\"text\": {text}, \"value\": {}}}", entry["value"])
        })
        .collect();
    rows.join(",\n")
}

fn examples(was: &Value) -> String {
    let mut all = String::from("[\n");
    for (i, &(unit, lowest, highest, choices, between)) in LINES.iter().enumerate() {
        let setting = Setting {
            id: "it",
            shown: None,
            unit,
            lowest,
            highest,
            start: lowest,
            choices,
            fast: false,
            help: "Help.",
        };
        let moves = match unit.moves() {
            Moves::BySemitones => "semitones",
            Moves::ByTimes => "times",
            Moves::Evenly => "evenly",
            Moves::Never => "never",
        };
        let unit = called(unit);
        write!(all, "  {{\"unit\": \"{unit}\", \"moves\": \"{moves}\"").unwrap();
        // As in the messages: a choice and a switch say no ends.
        if choices.is_empty() {
            write!(all, ", \"low\": {lowest}, \"high\": {highest}").unwrap();
        } else {
            write!(all, ", \"choices\": {choices:?}").unwrap();
        }
        all += ", \"values\": [\n";
        let values: Vec<f32> = [&[lowest], between, &[highest]].concat();
        for (k, value) in values.iter().enumerate() {
            let (written, place) = (setting.written(*value), setting.place(*value));
            let end = if k + 1 < values.len() { "," } else { "" };
            // The last digits of a logarithm can differ between two computers.
            writeln!(
                all,
                "    {{\"value\": {value}, \"written\": {written:?}, \"place\": {place:.5}}}{end}"
            )
            .unwrap();
        }
        writeln!(all, "  ], \"read\": [\n{}", read_list(was, unit)).unwrap();
        all += if i + 1 < LINES.len() {
            "  ]},\n"
        } else {
            "  ]}\n"
        };
    }
    all + "]\n"
}

#[test]
fn the_window_is_held_to_what_this_crate_says() {
    let was = std::fs::read_to_string(FILE).unwrap_or_default();
    let now = examples(&serde_json::from_str(&was).expect("units.json is JSON"));
    if std::env::var_os("WRITE").is_some() {
        std::fs::write(FILE, &now).unwrap();
        return;
    }
    assert!(
        was == now,
        "units.json is out of date. Run WRITE=1 cargo test -p kit --test units_for_the_window, then the app's tests."
    );
}
