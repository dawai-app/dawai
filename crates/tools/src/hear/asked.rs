//! What an agent wants to hear: some bars, of the whole mix or of some tracks.
use crate::Refusal;
use crate::about::{time_in, track_of};
use crate::names::Names;
use serde_json::{Map, Value};
use song::{Id, Kind};
use time::Ticks;

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub from: Ticks,
    pub to: Ticks,
    /// The first and the last bar.
    pub bars: (i64, i64),
    /// None of them means the whole mix.
    pub tracks: Vec<Id>,
}

pub fn read(names: &Names, fields: &Map<String, Value>) -> Result<Asked, Refusal> {
    let bars = fields.get("bars").and_then(Value::as_str);
    let (from, to) = names.bars().read_stretch(bars.unwrap_or_default())?;
    let what = fields.get("what").and_then(Value::as_array);
    let mut tracks = vec![];
    for name in what.into_iter().flatten().filter_map(Value::as_str) {
        let track = track(names, name)?;
        if track == Id::MAIN {
            let wrong = format!("{} is the whole mix", names.name(track));
            return Err(Refusal::new(wrong, r#"Leave "what" out to hear it"#));
        }
        if !tracks.contains(&track) {
            tracks.push(track);
        }
    }
    let bars = (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1)));
    Ok(Asked {
        from,
        to,
        bars,
        tracks,
    })
}

/// A whole track. For anything else it says which track to use.
fn track(names: &Names, name: &str) -> Result<Id, Refusal> {
    let thing = names.find(name)?;
    let id = thing.id;
    if id.kind() == Kind::Track && thing.part.is_none() {
        return Ok(id);
    }
    let Some(track) = track_of(names.records, id) else {
        let wrong = format!("\"{}\" isn't a track", name.trim());
        return Err(Refusal::new(
            wrong,
            r#"Use the name of a track, such as "what": ["bass"]"#,
        ));
    };
    let what = format!("\"what\": [\"{}\"]", names.name(track));
    if id.kind() != Kind::Clip {
        let fix = format!("Use its track: {what}");
        return Err(Refusal::new("hear can't take a node yet", fix));
    }
    let time = |field| time_in(names.records, id, field);
    let wrong = "hear can't take a clip yet";
    Err(match time("at").zip(time("for")) {
        Some((at, long)) => {
            let bar = |at| names.bars().bar(at);
            let (first, last) = (bar(at), bar(Ticks(at.0 + long.0 - 1)));
            let bars = written(first, last);
            let fix = format!("Use its track and its bars: {what}, \"bars\": \"{bars}\"");
            Refusal::new(wrong, fix)
        }
        // In the grid it has no bars, and nobody hears it yet.
        None => Refusal::new(wrong, format!("Use its track: {what}")),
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
        let some = |tracks| Asked {
            from: bar(3),
            to: bar(5),
            bars: (3, 4),
            tracks,
        };
        assert_eq!(read(json!({"bars": "3-4"})), Ok(some(vec![])));
        assert_eq!(read(json!({"bars": "3-4", "what": []})), Ok(some(vec![])));
        let twice = json!({"bars": "3-4", "what": ["Bass", "bass"]});
        assert_eq!(read(twice), Ok(some(vec![small.bass])));
    }

    #[test]
    fn each_refusal_says_what_to_use() {
        for (fields, want) in [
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
