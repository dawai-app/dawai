//! What a person does to what tracks play, as a window asks for it: launch a clip or a row, stop tracks, give them back to the
//! song, and solo them. It becomes the same acts as an agent's cue.
use serde_json::Value as Json;
use song::{Id, Kind, Records};
use stage::{Act, When};

/// What a request asks for. `when`: only if it says a moment itself, or is a solo, which lands now unless it says another.
pub struct Performs {
    pub title: String,
    pub acts: Vec<Act>,
    pub when: Option<When>,
}

const MOMENTS: [&str; 5] = ["now", "beat", "bar", "4 bars", "loop"];

fn one(named: Option<&Json>, kind: Kind, records: &Records) -> Result<Id, String> {
    let id = named.and_then(Json::as_str);
    let id = id.and_then(|id| id.parse::<Id>().ok());
    let is_there = |id: &Id| id.kind() == kind && records.get(*id).is_some();
    let name = kind.info().name;
    id.filter(is_there)
        .ok_or_else(|| format!("that {name} isn't in the song"))
}

fn row_of(records: &Records, clip: Id) -> Option<Id> {
    records.value(clip, "row")?.id()
}

/// What `launch`, `stop`, `back`, `solo` or `unsolo` is to do, or why it can't be read.
pub fn read<'a>(
    what: &str,
    field: impl Fn(&str) -> Option<&'a Json>,
    records: &Records,
) -> Result<Performs, String> {
    let when = match field("when") {
        None => None,
        Some(Json::String(when)) if MOMENTS.contains(&when.as_str()) => when.parse().ok(),
        Some(_) => return Err("it doesn't say a moment that there is".into()),
    };
    let name = |id: Id| records.name(id).unwrap_or_default().to_string();
    let all = field("all") == Some(&Json::Bool(true));
    let (title, acts) = match what {
        "launch" if field("clip").is_some() => {
            let clip = one(field("clip"), Kind::Clip, records)?;
            if row_of(records, clip).is_none() {
                return Err("only a clip in the grid can be launched".into());
            }
            let track = records.get(clip).and_then(|clip| clip.owner());
            let title = match track {
                Some(track) => format!("Launch “{}” on {}", name(clip), name(track)),
                None => format!("Launch “{}”", name(clip)),
            };
            (title, vec![Act::Launch { clip }])
        }
        "launch" => {
            let row = one(field("row"), Kind::Row, records)?;
            let clips = records.of(Kind::Clip).map(|(clip, _)| clip);
            let clips = clips.filter(|clip| row_of(records, *clip) == Some(row));
            let acts: Vec<Act> = clips.map(|clip| Act::Launch { clip }).collect();
            if acts.is_empty() {
                return Err("that row has no clips".into());
            }
            // One that still has the name it was given, "Row 2", reads as "row 2".
            let title = match name(row).strip_prefix("Row ") {
                Some(number) => format!("Launch row {number}"),
                None => format!("Launch row “{}”", name(row)),
            };
            (title, acts)
        }
        "stop" if all => {
            let tracks = records.of(Kind::Track).map(|(track, _)| track);
            let tracks = tracks.filter(|track| *track != Id::MAIN);
            let acts = tracks.map(|track| Act::Silence { track }).collect();
            ("Stop all".into(), acts)
        }
        "stop" => {
            let track = one(field("track"), Kind::Track, records)?;
            (
                format!("Stop {}", name(track)),
                vec![Act::Silence { track }],
            )
        }
        "back" if all => {
            let title = "Back to the song".into();
            (title, vec![Act::Back { track: None }])
        }
        "back" => {
            let track = one(field("track"), Kind::Track, records)?;
            let title = format!("{} back to the song", name(track));
            (title, vec![Act::Back { track: Some(track) }])
        }
        "solo" => {
            let track = one(field("track"), Kind::Track, records)?;
            (format!("Solo {}", name(track)), vec![Act::Solo { track }])
        }
        "unsolo" if all => {
            let title = "Clear solo".into();
            (title, vec![Act::Unsolo { track: None }])
        }
        "unsolo" => {
            let track = one(field("track"), Kind::Track, records)?;
            let title = format!("Unsolo {}", name(track));
            (title, vec![Act::Unsolo { track: Some(track) }])
        }
        _ => return Err("it doesn't say what to do".into()),
    };
    // It's how a person listens, so like their edits it's heard at once.
    let when = when.or_else(|| matches!(what, "solo" | "unsolo").then_some(When::Now));
    Ok(Performs { title, acts, when })
}
