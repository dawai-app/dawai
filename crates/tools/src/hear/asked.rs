//! What an agent wants to hear: some bars, or one note through a track.
use crate::Refusal;
use crate::about::{time_in, track_of};
use crate::names::Names;
use crate::places::{self, Rows};
use serde_json::{Map, Value};
use song::{Id, Kind};
use time::Ticks;

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Bars(Bars),
    Note(Note),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    pub from: Ticks,
    pub to: Ticks,
    /// The first and the last bar.
    pub bars: (i64, i64),
    /// None of them means the whole mix.
    pub tracks: Vec<Id>,
    /// The loudness to find the limiter's push for, in LUFS.
    pub aim: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub track: Id,
    /// Its start means nothing.
    pub note: places::Note,
}

pub fn read(names: &Names, fields: &Map<String, Value>) -> Result<Asked, Refusal> {
    let text = |name| fields.get(name).and_then(Value::as_str);
    let what = fields.get("what").and_then(Value::as_array);
    let what = what.into_iter().flatten().filter_map(Value::as_str);
    let what: Vec<&str> = what.collect();
    if let Some(with) = text("aim").and_then(|_| match text("note") {
        Some(_) => Some("note"),
        None => (!what.is_empty()).then_some("what"),
    }) {
        let wrong = format!(r#""aim" is for the whole mix, so it can't go with "{with}""#);
        return Err(Refusal::new(wrong, "Leave one of them out"));
    }
    if let (Some(_), None, Some(bars)) = (text("aim"), text("bars"), whole_song(names)) {
        let wrong =
            r#""aim" needs "bars", because a part of the song needs another push than all of it"#;
        let fix = format!(r#"The whole song is "bars": "{bars}""#);
        return Err(Refusal::new(wrong, fix));
    }
    match (text("bars"), text("note")) {
        (None, None) => Err(Refusal::new(
            "hear needs to know what to play",
            r#"Use "bars": "17-24", or one note through a track: "what": ["bass"], "note": "C2 2 v100""#,
        )),
        (Some(_), Some(_)) => Err(Refusal::new(
            r#""bars" and "note" don't go together"#,
            "Use one of them",
        )),
        (Some(bars), None) => {
            let (from, to) = names.bars().read_stretch(bars)?;
            let mut tracks = vec![];
            for name in what {
                let track = track(names, name)?;
                if track == Id::MAIN {
                    let name = names.name(track);
                    let fix = r#"Leave "what" out to hear it"#;
                    return Err(Refusal::new(format!("{name} is the whole mix"), fix));
                }
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
            let bars = (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1)));
            Ok(Asked::Bars(Bars {
                from,
                to,
                bars,
                tracks,
                aim: text("aim").map(|aim| loudness(names, aim)).transpose()?,
            }))
        }
        (None, Some(note)) => {
            let one = "A note goes through one track";
            let fix = r#"Use "what": ["bass"]"#;
            let [name] = what[..] else {
                return Err(Refusal::new(one, fix));
            };
            let track = track(names, name)?;
            if track == Id::MAIN {
                let wrong = format!("{one}, and {} has no notes", names.name(track));
                return Err(Refusal::new(wrong, fix));
            }
            // As a line of a clip has it, but without a start.
            let rows = Rows::of_track(names.records, track);
            let read = places::Note::read(&format!("1 {note}"), names.bars(), &rows);
            let note = read.map_err(|_| {
                let fix = r#"Use pitch, length in beats and velocity: "C2 2 v100""#;
                Refusal::new(format!("\"{}\" isn't a note", note.trim()), fix)
            })?;
            Ok(Asked::Note(Note { track, note }))
        }
    }
}

/// The bars from the first to the end of the last clip, such as `1-96`. Nothing for an empty timeline.
fn whole_song(names: &Names) -> Option<String> {
    let records = names.records;
    let clips = records.of(Kind::Clip);
    let ends = clips.filter_map(|(id, _)| {
        let time = |field| time_in(records, id, field);
        Some(time("at")?.0 + time("for")?.0)
    });
    let end = ends.max()?;
    Some(written(1, names.bars().bar(Ticks(end - 1))))
}

/// `-9 LUFS`, a plain `-9`, or `song` for the song's aim. It takes what `song.aim` takes.
fn loudness(names: &Names, text: &str) -> Result<f64, Refusal> {
    let words = text.trim().to_lowercase().replace('\u{a0}', " ");
    let song = names.records;
    if words == "song" {
        let aim = song.value(Id::SONG, "aim").and_then(|aim| aim.number());
        return aim.ok_or_else(|| {
            let fix =
                r#"Give one here, such as "-9 LUFS", or set it: {"set": {"song.aim": "-9 LUFS"}}"#;
            Refusal::new("The song has no aim", fix)
        });
    }
    let number = words.strip_suffix("lufs").unwrap_or(&words).trim();
    let number = number.parse::<f64>().ok();
    let Some(number) = number.filter(|x| x.is_finite()) else {
        let wrong = format!(r#""{}" isn't a loudness"#, text.trim());
        let fix = r#"Use "aim": "-9 LUFS", or "song" for the song's aim"#;
        return Err(Refusal::new(wrong, fix));
    };
    if let Some(refusal) = crate::edit::aim_refused(song, text) {
        return Err(refusal);
    }
    Ok(number)
}

/// A whole track. For anything else it says which track to use.
fn track(names: &Names, name: &str) -> Result<Id, Refusal> {
    let cant = |what: &str| format!("hear can't take {what} yet");
    track_for(names, name, "what", None, &cant)
}

/// The same for whatever takes tracks in this field. `bars` is what was asked for beside it, and `cant` says that it can't
/// take `a clip`.
pub fn track_for(
    names: &Names,
    name: &str,
    field: &str,
    bars: Option<&str>,
    cant: &dyn Fn(&str) -> String,
) -> Result<Id, Refusal> {
    let thing = names.find_one_of(name, &[Kind::Track])?;
    let id = thing.id;
    if id.kind() == Kind::Track && thing.part.is_none() {
        return Ok(id);
    }
    let Some(track) = track_of(names.records, id) else {
        if id.kind() == Kind::Row {
            let fix = format!("Use the name of a track, such as \"{field}\": [\"bass\"]");
            return Err(Refusal::new(cant("a row"), fix));
        }
        let wrong = format!("\"{}\" isn't a track", name.trim());
        let fix = format!("Use the name of a track, such as \"{field}\": [\"bass\"]");
        return Err(Refusal::new(wrong, fix));
    };
    let what = format!("\"{field}\": [\"{}\"]", names.name(track));
    let beside = bars.map_or(String::new(), |bars| format!(", \"bars\": \"{bars}\""));
    if id.kind() != Kind::Clip {
        let fix = format!("Use its track: {what}{beside}");
        return Err(Refusal::new(cant("a node"), fix));
    }
    let time = |field| time_in(names.records, id, field);
    Err(match time("at").zip(time("for")) {
        Some((at, long)) => {
            let bar = |at| names.bars().bar(at);
            let (first, last) = (bar(at), bar(Ticks(at.0 + long.0 - 1)));
            let bars = written(first, last);
            let fix = format!("Use its track and its bars: {what}, \"bars\": \"{bars}\"");
            Refusal::new(cant("a clip"), fix)
        }
        // In the grid it has no bars, and nobody hears it yet.
        None => Refusal::new(cant("a clip"), format!("Use its track: {what}{beside}")),
    })
}

/// `17-24`, or `17`.
pub fn written(first: i64, last: i64) -> String {
    match first == last {
        true => first.to_string(),
        false => format!("{first}-{last}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::small;
    use serde_json::json;

    fn says(fields: Value) -> String {
        let small = small();
        let names = Names::new(small.made.song().records());
        match read(&names, fields.as_object().unwrap()) {
            Ok(asked) => format!("{asked:?}"),
            Err(refusal) => refusal.to_string(),
        }
    }

    #[test]
    fn bars_of_the_mix_or_of_some_tracks() {
        let small = small();
        let names = Names::new(small.made.song().records());
        let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        let some = |tracks| {
            Asked::Bars(Bars {
                from: bar(3),
                to: bar(5),
                bars: (3, 4),
                tracks,
                aim: None,
            })
        };
        assert_eq!(read(json!({"bars": "3-4"})), Ok(some(vec![])));
        assert_eq!(read(json!({"bars": "3-4", "what": []})), Ok(some(vec![])));
        let twice = json!({"bars": "3-4", "what": ["Bass", "bass"]});
        assert_eq!(read(twice), Ok(some(vec![small.bass])));
    }

    #[test]
    fn one_note_is_read_as_a_clip_has_it() {
        let small = small();
        let names = Names::new(small.made.song().records());
        let read = |fields: Value| read(&names, fields.as_object().unwrap());
        for (note, velocity) in [("C2 2 v100", 100), ("c2 2", 96)] {
            let Ok(Asked::Note(asked)) = read(json!({"what": ["bass"], "note": note})) else {
                panic!("it's a note");
            };
            assert_eq!(asked.track, small.bass);
            let note = asked.note;
            assert_eq!((note.pitch, note.velocity), (36, velocity));
            assert_eq!(note.length, Ticks::from_quarters(2.0));
        }
    }

    #[test]
    fn each_refusal_says_what_to_use() {
        let one = r#"A note goes through one track. Use "what": ["bass"]."#;
        for (fields, want) in [
            (
                json!({}),
                r#"hear needs to know what to play. Use "bars": "17-24", or one note through a track: "what": ["bass"], "note": "C2 2 v100"."#,
            ),
            (
                json!({"bars": "1", "note": "C2 2"}),
                r#""bars" and "note" don't go together. Use one of them."#,
            ),
            (json!({"note": "C2 2"}), one),
            (json!({"note": "C2 2", "what": ["bass", "pads"]}), one),
            (
                json!({"note": "C2 2", "what": ["main"]}),
                r#"A note goes through one track, and Master has no notes. Use "what": ["bass"]."#,
            ),
            (
                json!({"note": "C2 loud", "what": ["bass"]}),
                r#""C2 loud" isn't a note. Use pitch, length in beats and velocity: "C2 2 v100"."#,
            ),
            (
                json!({"bars": "1", "what": ["Master"]}),
                r#"Master is the whole mix. Leave "what" out to hear it."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/answer"]}),
                r#"hear can't take a clip yet. Use its track and its bars: "what": ["Bass"], "bars": "1-8"."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/idea"]}),
                r#"hear can't take a clip yet. Use its track: "what": ["Bass"]."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/filter"]}),
                r#"hear can't take a node yet. Use its track: "what": ["Bass"]."#,
            ),
            (
                json!({"bars": "1", "what": ["bass/filter.cutoff"]}),
                r#"hear can't take a node yet. Use its track: "what": ["Bass"]."#,
            ),
            (
                json!({"bars": "1", "what": ["Energy"]}),
                r#""Energy" isn't a track. Use the name of a track, such as "what": ["bass"]."#,
            ),
            (
                json!({"bars": "4-3"}),
                "\"4-3\" isn't a stretch of bars. Write the first and the last bar: 17-24.",
            ),
        ] {
            assert_eq!(says(fields), want);
        }
        let gone = says(json!({"bars": "1", "what": ["bas"]}));
        assert!(
            gone.starts_with("There's nothing called \"bas\". "),
            "{gone}"
        );
    }
}
