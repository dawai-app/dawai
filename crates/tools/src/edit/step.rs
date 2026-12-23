//! Reads one step, as an agent wrote it. What a step is comes from one word in it.
use super::act::{Act, Change, NewClip};
use super::notes::{self, How};
use super::values;
use crate::Refusal;
use crate::about::{few, time_in, timeline};
use crate::look::values::Reading;
use crate::places::{Bars, Rows};
use serde_json::{Map, Value as Json};
use song::{Id, Kind, Record};
use time::Ticks;

/// What there is, for refusing what there isn't.
const THERE_IS: &str = "An edit can set, write notes, add a clip or remove a clip";
/// The first of these in a step says what it is. An `add` or a `shape` can have a `set`, so that comes after them.
const WORDS: [&str; 13] = [
    "add",
    "notes",
    "shape",
    "set",
    "remove",
    "curve",
    "connect",
    "disconnect",
    "clear",
    "copy",
    "move",
    "swap",
    "keep",
];
const NOTES: &str = "Use {\"notes\": \"bass/Answer\", \"are\": \"1|1 C2 .5 v96\"}";
const CLIP: &str = "Use {\"add\": \"clip\", \"to\": \"bass\", \"name\": \"Answer\", \"at\": \"17|1\", \
                    \"loop\": \"4 bars\", \"for\": \"16 bars\", \"notes\": \"1|1 C2 .5 v96\"}";

type Fields = Map<String, Json>;

pub fn step(reading: &Reading, step: &Json) -> Result<Act, Refusal> {
    let none = Map::new();
    let fields = step.as_object().unwrap_or(&none);
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    match word {
        Some("set") => set(reading, fields),
        Some("notes") => notes(reading, fields),
        Some("add") => match needed(fields, "add", CLIP)? {
            "clip" => add_clip(reading, fields),
            other => Err(not_yet(&format!("add {}", with_article(other)))),
        },
        Some("remove") => remove(reading, fields),
        Some(word) => Err(not_yet(word)),
        None => {
            let has: Vec<String> = fields.keys().map(|name| format!("\"{name}\"")).collect();
            let wrong = match has.is_empty() {
                true => "This step is empty".into(),
                false => format!(
                    "This step only has {}: that doesn't say what to do",
                    few(&has)
                ),
            };
            Err(Refusal::new(wrong, THERE_IS))
        }
    }
}

fn not_yet(what: &str) -> Refusal {
    let what: String = what.chars().take(40).collect();
    Refusal::new(format!("dawai can't {what} yet"), THERE_IS)
}

fn with_article(what: &str) -> String {
    let vowel = what.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {what}", if vowel { "an" } else { "a" })
}

/// Refuses any field that this step doesn't have.
fn only(fields: &Fields, word: &str, all: &[&str]) -> Result<(), Refusal> {
    let mut given = fields.iter().filter(|(_, value)| !value.is_null());
    let Some((odd, _)) = given.find(|(name, _)| !all.contains(&name.as_str())) else {
        return Ok(());
    };
    let odd: String = odd.chars().take(40).collect();
    let article = if word == "add" { "An" } else { "A" };
    let wrong = format!("{article} \"{word}\" step has no \"{odd}\"");
    let all: Vec<String> = all.iter().map(|name| name.to_string()).collect();
    Err(Refusal::new(wrong, format!("It has {}", few(&all))))
}

fn maybe<'a>(fields: &'a Fields, name: &str) -> Result<Option<&'a str>, Refusal> {
    match fields.get(name) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(text)) => Ok(Some(text)),
        Some(_) => {
            let wrong = format!("\"{name}\" isn't text");
            Err(Refusal::new(wrong, "Put it in quotes"))
        }
    }
}

fn needed<'a>(fields: &'a Fields, name: &str, example: &str) -> Result<&'a str, Refusal> {
    let text = maybe(fields, name)?;
    text.ok_or_else(|| Refusal::new(format!("This step needs \"{name}\""), example))
}

fn set(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "set", &["set"])?;
    let Some(all) = fields["set"].as_object().filter(|all| !all.is_empty()) else {
        let fix = "Use {\"set\": {\"bass.level\": \"-6 dB\"}}";
        return Err(Refusal::new("\"set\" takes names and values", fix));
    };
    let mut changes: Vec<Change> = vec![];
    for (name, to) in all {
        let thing = reading.names.find(name)?;
        let fields = values::read(reading, thing, to)?;
        // The macro's name and the name of its knob are one setting.
        let twice = changes.iter().any(|change| {
            change.thing.id == thing.id && change.fields.iter().any(|one| fields[0].0 == one.0)
        });
        if twice {
            let wrong = format!("This sets {} twice", values::name(reading, thing));
            return Err(Refusal::new(wrong, "Set it once"));
        }
        let is = |field: &str| reading.song.value(thing.id, field);
        let same = fields.iter().all(|(field, to)| is(field) == *to);
        changes.push(Change {
            thing,
            was: values::written(reading, thing),
            fields,
            same,
        });
    }
    Ok(Act::Set(changes))
}

fn clip_called(reading: &Reading, name: &str) -> Result<Id, Refusal> {
    let id = reading.names.find(name)?.id;
    if id.kind() == Kind::Clip {
        return Ok(id);
    }
    let kind = with_article(id.kind().info().name);
    let wrong = format!("{} is {kind}", reading.names.name(id));
    let fix = "Use the name of a clip, such as bass/Answer or bass@17";
    Err(Refusal::new(wrong, fix))
}

fn notes(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    only(
        fields,
        "notes",
        &["notes", "bars", "are", "also", "without"],
    )?;
    let clip = clip_called(reading, needed(fields, "notes", NOTES)?)?;
    let hows = [
        ("are", How::Are),
        ("also", How::Also),
        ("without", How::Without),
    ];
    let mut asked = vec![];
    for (name, how) in hows {
        asked.extend(maybe(fields, name)?.map(|text| (text, how)));
    }
    let [(text, how)] = asked[..] else {
        let wrong = match asked.len() {
            0 => "This doesn't say which notes",
            _ => "This has more than one of \"are\", \"also\" and \"without\"",
        };
        let fix = "Use \"are\" to replace them all, \"also\" to add some, or \"without\" to take some out";
        return Err(Refusal::new(wrong, fix));
    };
    let bars = maybe(fields, "bars")?;
    let count = Bars::of_clip(reading.song, clip);
    let stretch = bars.map(|bars| count.read_stretch(bars)).transpose()?;
    let track = reading.song.get(clip).and_then(Record::owner);
    let rows = track.map(|track| Rows::of_track(reading.song, track));
    let diff = notes::compare(
        reading.song,
        clip,
        text,
        how,
        stretch.zip(bars),
        &rows.unwrap_or_default(),
        &reading.names.name(clip),
    )?;
    Ok(Act::Notes { clip, diff })
}

fn add_clip(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    let later = [
        (
            "row",
            "put a clip in the grid",
            "Use \"at\" and \"for\", which put it on the timeline",
        ),
        (
            "signature",
            "give a clip a signature of its own",
            "Leave \"signature\" out",
        ),
        (
            "over",
            "replace what's in the way",
            "Choose an empty place, or remove that clip first",
        ),
    ];
    for (name, what, fix) in later {
        if fields.get(name).is_some_and(|value| !value.is_null()) {
            return Err(Refusal::new(format!("dawai can't {what} yet"), fix));
        }
    }
    only(
        fields,
        "add",
        &["add", "to", "name", "at", "loop", "for", "notes"],
    )?;
    let names = &reading.names;
    let track = names.find(needed(fields, "to", CLIP)?)?.id;
    if track.kind() != Kind::Track {
        let wrong = format!(
            "{} isn't a track, so it can't have clips",
            names.name(track)
        );
        return Err(Refusal::new(wrong, "Use the name of a track for \"to\""));
    }
    let name = match maybe(fields, "name")? {
        Some(name) => {
            names.can_call(None, Some(track), name)?;
            name.trim().to_string()
        }
        None => names.free(track, "Clip"),
    };
    let at = names.bars.read_place(needed(fields, "at", CLIP)?)?;
    let bars = Bars::of_clip_at(reading.song, at);
    let length = |name| -> Result<Option<Ticks>, Refusal> {
        let length = maybe(fields, name)?.map(|text| bars.read_length(text));
        length.transpose()
    };
    let (round, long) = (length("loop")?, length("for")?);
    let Some((round, long)) = round.or(long).zip(long.or(round)) else {
        let wrong = "A new clip needs \"loop\", \"for\" or both";
        return Err(Refusal::new(wrong, CLIP));
    };
    let rows = Rows::of_track(reading.song, track);
    let notes = maybe(fields, "notes")?.unwrap_or_default();
    let notes = notes::of_new(notes, &bars, &rows)?;
    in_the_way(reading, track, at, long)?;
    Ok(Act::Add(NewClip {
        id: None,
        track,
        name,
        at,
        round,
        long,
        notes,
    }))
}

/// The song has this rule too, but it only looks once all steps are done. This says which clip, and where it is.
fn in_the_way(reading: &Reading, track: Id, at: Ticks, long: Ticks) -> Result<(), Refusal> {
    let end = Ticks(at.0.saturating_add(long.0));
    let clips = timeline(reading.song, track).into_iter();
    let mut there = clips.filter_map(|clip| {
        let from = time_in(reading.song, clip, "at")?;
        let long = time_in(reading.song, clip, "for")?;
        Some((clip, from, Ticks(from.0 + long.0)))
    });
    let Some((clip, from, to)) = there.find(|(_, from, to)| *from < end && *to > at) else {
        return Ok(());
    };
    let [from, to] = [from, to].map(|at| reading.names.bars.place(at));
    let name = reading.names.with_id(clip);
    let wrong = format!("{name} is in the way: it goes from {from} to {to}");
    let fix = "Choose another place or a shorter \"for\", or remove that clip first";
    Err(Refusal::new(wrong, fix))
}

fn remove(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "remove", &["remove"])?;
    let example = "Use {\"remove\": \"bass/Answer\"}";
    let id = reading.names.find(needed(fields, "remove", example)?)?.id;
    if id.kind() != Kind::Clip {
        let what = with_article(id.kind().info().name);
        return Err(not_yet(&format!("remove {what}")));
    }
    let taken = reading.song.taken_with(id);
    let count = |kind| taken.iter().filter(|id| id.kind() == kind).count();
    Ok(Act::Remove {
        id,
        name: reading.names.with_id(id),
        notes: count(Kind::Note),
        curves: count(Kind::Curve),
        players: count(Kind::Player),
    })
}
