//! Reads one step, as an agent wrote it. What a step is comes from one word in it.
use super::act::{Act, Change, NewClip};
use super::add;
use super::notes::{self, How};
use super::{
    Making, Wanted, connect, curve, files, from_draft, lists, record, remove, shape, slices, swap,
    values,
};
use crate::Refusal;
use crate::about::{few, info, time_in, timeline};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::{Bars, Rows, plain};
use serde_json::{Map, Value as Json};
use song::{Id, Kind, Record};
use time::Ticks;

/// What there is, for refusing what there isn't.
pub const THERE_IS: &str = "An edit can set, write notes, use a note tool, draw a curve, connect, disconnect, swap, add or remove a track, a node, a macro or a clip, and add a sample";
/// The first of these in a step says what it is. An `add`, a `shape` or a `swap` can have a `set`, so that comes after them.
pub(crate) const WORDS: [&str; 13] = [
    "add",
    "notes",
    "shape",
    "swap",
    "set",
    "remove",
    "curve",
    "connect",
    "disconnect",
    "clear",
    "copy",
    "move",
    "keep",
];
const NOTES: &str = "Use {\"notes\": \"bass/Answer\", \"are\": \"1|1 C2 .5 v96\"}";
const CLIP: &str = "Use {\"add\": \"clip\", \"to\": \"bass\", \"name\": \"Answer\", \"at\": \"17|1\", \
                    \"loop\": \"4 bars\", \"for\": \"16 bars\", \"notes\": \"1|1 C2 .5 v96\"}";

pub type Fields = Map<String, Json>;

/// What this step needs first, if it isn't there yet: the hits of a sample, a recording or a sound file.
pub fn wants(draft: &Making, step: &Json) -> Result<Option<Wanted>, Refusal> {
    let Some(fields) = step.as_object() else {
        return Ok(None);
    };
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    if files::asks_for_one(step).is_some() {
        return Ok(files::wants(draft, fields));
    }
    if word == Some("add") && fields["add"] == "sample" {
        return record::wants(draft, fields);
    }
    let set = fields.get("set").and_then(Json::as_object);
    let set = set.filter(|_| word == Some("set"));
    if !set.is_some_and(|set| set.values().any(slices::is_hits)) {
        return Ok(None);
    }
    draft.is_still_there()?;
    let reading = draft.reading();
    let (_, lists) = values_of(&reading, fields)?;
    let cut = lists
        .into_iter()
        .filter(|(thing, _, to)| thing.id.kind() == Kind::Sample && slices::is_hits(to));
    let cut = cut.map(|(thing, ..)| slices::wanted(&reading, thing.id, draft.step));
    Ok(draft.wants(cut.collect())?.map(Wanted::Hits))
}

/// Does it to the song that's being put together, and gives what the reply says of it.
pub fn step(draft: &mut Making, step: &Json) -> Result<Vec<Act>, Refusal> {
    let none = Map::new();
    let fields = step.as_object().unwrap_or(&none);
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    let said = |says: String| vec![Act::Said(says)];
    match word {
        Some("set") => set(draft, fields),
        Some("notes") => {
            let act = notes(&draft.reading(), fields)?;
            from_draft(draft, |draft| act.put(draft)).map(|act| vec![act])
        }
        Some("shape") => shape::shape(draft, fields).map(|act| vec![act]),
        Some("add") => match needed(fields, "add", CLIP)? {
            "clip" => {
                let act = add_clip(&draft.reading(), fields)?;
                from_draft(draft, |draft| act.put(draft)).map(|act| vec![act])
            }
            "track" => add::track(draft, fields).map(said),
            "node" => add::node(draft, fields).map(said),
            "macro" => add::a_macro(draft, fields).map(said),
            "sample" if files::asks_for_one(step).is_some() => {
                files::add(draft, fields).map(|act| vec![act])
            }
            "sample" => record::add(draft, fields).map(|act| vec![act]),
            other => Err(not_yet(&format!("add {}", with_article(other)))),
        },
        Some("curve") => {
            let act = curve::read(&draft.reading(), fields)?;
            from_draft(draft, |draft| act.put(draft)).map(|act| vec![act])
        }
        Some("connect") => connect::connect(draft, fields).map(said),
        Some("disconnect") => connect::disconnect(draft, fields).map(said),
        Some("remove") => remove::remove(draft, fields).map(|act| vec![act]),
        Some("swap") => swap::swap(draft, fields).map(said),
        Some(word @ ("move" | "copy")) => {
            let reading = draft.reading();
            Err(way_round(&reading, fields, word))
        }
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

/// What isn't there yet, but can be had another way.
fn way_round(reading: &Reading, fields: &Fields, word: &str) -> Refusal {
    let wrong = format!("dawai can't {word} yet");
    let thing = maybe(fields, word).ok().flatten();
    let id = thing.and_then(|name| reading.names.find(name).ok());
    let id = id.map(|thing| thing.id);
    let node = id.and_then(|id| Some((id, info(reading.song, id)?)));
    let fix = match (word, node, id) {
        ("copy", ..) => "Add another one like it".into(),
        ("move", Some(_), _) => "Remove it, and add it again where it should go".into(),
        ("move", _, Some(id)) if id.kind() == Kind::Clip => {
            let name = reading.names.name(id);
            let name = name.split_once('/').map_or(name.clone(), |(track, clip)| {
                format!("{}/{clip}", plain(track))
            });
            format!("Set where it starts: {{\"set\": {{\"{name}.at\": \"25|1\"}}}}")
        }
        _ => THERE_IS.into(),
    };
    Refusal::new(wrong, fix)
}

fn not_yet(what: &str) -> Refusal {
    let what: String = what.chars().take(40).collect();
    Refusal::new(format!("dawai can't {what} yet"), THERE_IS)
}

pub fn with_article(what: &str) -> String {
    let vowel = what.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {what}", if vowel { "an" } else { "a" })
}

/// Refuses any field that this step doesn't have.
pub fn only(fields: &Fields, word: &str, all: &[&str]) -> Result<(), Refusal> {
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

pub fn maybe<'a>(fields: &'a Fields, name: &str) -> Result<Option<&'a str>, Refusal> {
    match fields.get(name) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(text)) => Ok(Some(text)),
        Some(_) => {
            let wrong = format!("\"{name}\" isn't text");
            Err(Refusal::new(wrong, "Put it in quotes"))
        }
    }
}

pub fn needed<'a>(fields: &'a Fields, name: &str, example: &str) -> Result<&'a str, Refusal> {
    let text = maybe(fields, name)?;
    text.ok_or_else(|| Refusal::new(format!("This step needs \"{name}\""), example))
}

/// Settings and fields all at once, and then each list.
fn set(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    let (changes, lists) = values_of(&draft.reading(), fields)?;
    let mut acts = vec![];
    if !changes.is_empty() {
        let named = changes.iter().filter(|change| {
            let mut fields = change.fields.iter();
            fields.any(|(field, _)| field == "name")
        });
        let named: Vec<Id> = named.map(|change| change.thing.id).collect();
        let act = Act::Set(changes);
        acts.push(from_draft(draft, |draft| act.put(draft))?);
        // Each name was free before, but two of them can be the same.
        let reading = draft.reading();
        for id in named {
            let name = reading.song.name(id).unwrap_or_default();
            values::can_be_called(&reading, id, name)?;
        }
    }
    for (thing, list, to) in lists {
        if thing.id.kind() == Kind::Sample {
            acts.push(Act::Cut(slices::set(draft, thing.id, to)?));
            continue;
        }
        let done = lists::set(draft, thing.id, list, to)?;
        let name = values::name(&draft.reading(), thing);
        acts.push(Act::Said(lists::line(&name, &done)));
    }
    Ok(acts)
}

type Lists<'a> = Vec<(Thing, &'static str, &'a Json)>;

fn values_of<'a>(
    reading: &Reading,
    fields: &'a Fields,
) -> Result<(Vec<Change>, Lists<'a>), Refusal> {
    only(fields, "set", &["set"])?;
    let Some(all) = fields["set"].as_object().filter(|all| !all.is_empty()) else {
        let fix = "Use {\"set\": {\"bass.level\": \"-6 dB\"}}";
        return Err(Refusal::new("\"set\" takes names and values", fix));
    };
    let things = all.iter().map(|(name, to)| {
        let thing = reading.names.find(name)?;
        Ok((thing, to))
    });
    let things: Vec<(Thing, &Json)> = things.collect::<Result<_, Refusal>>()?;
    // The samples this step cuts.
    let mut cut: Vec<Id> = vec![];
    for (thing, _) in &things {
        if thing.id.kind() == Kind::Sample && matches!(thing.part, Some(Of::List(_))) {
            if cut.contains(&thing.id) {
                return Err(twice(reading, *thing));
            }
            cut.push(thing.id);
        }
    }
    let mut changes: Vec<Change> = vec![];
    let mut lists: Lists = vec![];
    for (thing, to) in things {
        slices::not_used_too(reading, &cut, thing, to)?;
        if let Some(Of::List(list)) = thing.part {
            lists.push((thing, list, to));
            continue;
        }
        let fields = values::read(reading, thing, to)?;
        // The macro's name and the name of its knob are one setting.
        let is_twice = changes.iter().any(|change| {
            change.thing.id == thing.id && change.fields.iter().any(|one| fields[0].0 == one.0)
        });
        if is_twice {
            return Err(twice(reading, thing));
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
    Ok((changes, lists))
}

fn twice(reading: &Reading, thing: Thing) -> Refusal {
    let wrong = format!("This sets {} twice", values::name(reading, thing));
    Refusal::new(wrong, "Set it once")
}

pub fn clip_called(reading: &Reading, name: &str) -> Result<Id, Refusal> {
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
    let to = needed(fields, "to", CLIP)?;
    let track = names.find_one_of(to, &[Kind::Track])?.id;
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
    let at = names.bars().read_place(needed(fields, "at", CLIP)?)?;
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
    let [from, to] = [from, to].map(|at| reading.names.bars().place(at));
    let name = reading.names.with_id(clip);
    let wrong = format!("{name} is in the way: it goes from {from} to {to}");
    let fix = "Choose another place or a shorter \"for\", or remove that clip first";
    Err(Refusal::new(wrong, fix))
}
