//! Reads one step, as an agent wrote it. What a step is comes from one word in it.
use super::act::{Act, Change, NewClip};
use super::add;
use super::notes::{self, How};
use super::{
    Making, Wanted, bars, connect, copy, curve, double, entries, files, from_draft, keep, lists,
    marks, node, players, rack, record, remove, saved, shape, slices, swap, values,
};
use crate::Refusal;
use crate::about::{few, in_order, inside, shown_name, time_in, timeline, track_of};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::{Bars, Rows, plain};
use crate::volume;
use serde_json::{Map, Value as Json, json};
use song::{ClipAt, Id, Kind, NewNote, Record, RowAt};
use std::collections::HashMap;
use time::Ticks;

/// What there is, for refusing what there isn't.
pub const THERE_IS: &str = "An edit can set, write notes, use a note tool, draw a curve, connect, \
disconnect, swap, add or remove a track, a node, a macro, a clip, a row, a section, a tempo, a signature, a sample or a player, add a saved rack, \
double a clip's loop, group or ungroup devices as a rack, copy a clip, bars, a track, a node or a rack, move a clip, a node or a rack, clear bars, add bars or take them out, and keep what was heard";
/// The first of these in a step says what it is. An `add`, a `shape` or a `swap` can have a `set`, so that comes after them.
pub(crate) const WORDS: [&str; 16] = [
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
    "double",
    "move",
    "group",
    "ungroup",
    "keep",
];
const NOTES: &str = "Use {\"notes\": \"bass/Answer\", \"are\": \"1|1 C2 .5 v96\"}";
const CLIP: &str = "Use {\"add\": \"clip\", \"to\": \"bass\", \"name\": \"Answer\", \"at\": \"17|1\", \
                    \"loop\": \"4 bars\", \"for\": \"16 bars\", \"notes\": \"1|1 C2 .5 v96\"}";

pub type Fields = Map<String, Json>;

/// See [`swap::asks`].
pub fn asks(draft: &Making, step: &Json) -> Option<swap::Asks> {
    let fields = step.as_object()?;
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    swap::asks(draft, fields).filter(|_| word == Some("swap"))
}

/// What this step needs first, if it isn't there yet: the hits of a sample, a recording, a sound file or a
/// saved rack.
pub fn wants(draft: &Making, step: &Json) -> Result<Option<Wanted>, Refusal> {
    let Some(fields) = step.as_object() else {
        return Ok(None);
    };
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    if files::asks_for_one(step).is_some() {
        return Ok(files::wants(draft, fields));
    }
    if let Some(wanted) = saved::wants(draft, fields)? {
        return Ok(Some(wanted));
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
    let (_, lists) = values_of(&reading, fields, &draft.replaced)?;
    let cut = lists
        .into_iter()
        .filter(|(thing, _, to)| thing.id.kind() == Kind::Sample && slices::is_hits(to));
    let cut = cut.map(|(thing, ..)| slices::wanted(&reading, thing.id, draft.step));
    Ok(draft.wants(cut.collect())?.map(Wanted::Hits))
}

/// Does it to the song that's being put together, and gives what the reply says of it.
/// `by` is what the agent is called.
pub fn step(draft: &mut Making, step: &Json, by: &str) -> Result<Vec<Act>, Refusal> {
    let signatures = marks::signatures(draft.draft.records());
    let mut acts = does(draft, step, by)?;
    let off = marks::off_the_lines(draft.draft.records(), &signatures);
    acts.extend(
        Some(off)
            .filter(|off| !off.is_empty())
            .map(Act::OffTheLines),
    );
    Ok(acts)
}

fn does(draft: &mut Making, step: &Json, by: &str) -> Result<Vec<Act>, Refusal> {
    let none = Map::new();
    let fields = step.as_object().unwrap_or(&none);
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word));
    let said = |says: String| vec![Act::Said(says)];
    match word {
        Some("set") => set(draft, fields),
        Some("notes") => {
            let mut acts = notes(&draft.reading(), fields)?;
            let act = acts.remove(0);
            let act = from_draft(draft, |draft| act.put(draft))?;
            acts.insert(0, act);
            Ok(acts)
        }
        Some("shape") => shape::shape(draft, fields).map(|act| vec![act]),
        Some("add") => match needed(fields, "add", CLIP)? {
            "clip" => clip(draft, fields),
            "bars" => bars::add(draft, fields),
            "track" => add::track(draft, fields).map(said),
            "node" => add::node(draft, fields).map(said),
            "macro" => match rack::called_by_to(&draft.reading(), fields.get("to")) {
                Some(on) => rack::add_macro(draft, fields, on).map(said),
                None => add::a_macro(draft, fields).map(said),
            },
            "rack" => saved::add(draft, fields).map(said),
            "row" => add::row(draft, fields).map(said),
            "player" => players::add(draft, fields, by).map(said),
            "section" => add::section(draft, fields).map(said),
            "tempo" => marks::add(draft, Kind::Tempo, fields).map(|done| vec![Act::Mark(done)]),
            "signature" => {
                marks::add(draft, Kind::Signature, fields).map(|done| vec![Act::Mark(done)])
            }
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
        Some("remove") if takes_bars(draft, fields)? => bars::remove(draft, fields),
        Some("remove") => remove::remove(draft, fields).map(|act| vec![act]),
        Some("swap") => swap::swap(draft, fields).map(said),
        Some("copy") => copy::copy(draft, fields),
        Some("double") => {
            let act = Act::Doubled(double::read(&draft.reading(), fields)?);
            from_draft(draft, |draft| act.put(draft)).map(|act| vec![act])
        }
        Some("clear") => copy::clear(draft, fields),
        Some("move") => moves(draft, fields),
        Some("group") => rack::group(draft, fields).map(said),
        Some("ungroup") => rack::ungroup(draft, fields).map(said),
        Some("keep") => Err(keep::by_itself()),
        Some(word) => Err(not_yet(word)),
        None if fields.keys().any(|name| volume::is_meant(name)) => Err(volume::cant()),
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

/// `{"remove": "bars", "bars": "17-20"}` takes bars out. Without `bars` it's a thing called Bars.
fn takes_bars(draft: &Making, fields: &Fields) -> Result<bool, Refusal> {
    let is_bars =
        maybe(fields, "remove").is_ok_and(|name| name.is_some_and(|name| plain(name) == "bars"));
    let says_which = fields.get("bars").is_some_and(|bars| !bars.is_null());
    if is_bars && !says_which && draft.reading().names.find("bars").is_err() {
        let wrong = "To take bars out, say which";
        return Err(Refusal::new(wrong, bars::REMOVE));
    }
    Ok(is_bars && says_which)
}

/// A `move`. A name that isn't found, or means more than one thing, is said to be so.
fn moves(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    let id = match maybe(fields, "move")? {
        Some(name) => Some(draft.reading().names.find(name)?.id),
        None => None,
    };
    match id.map(|id| (id.kind(), id)) {
        Some((Kind::Node, id)) => {
            node::move_it(draft, fields, id).map(|says| vec![Act::Said(says)])
        }
        Some((Kind::Clip, id)) => copy::move_clip(draft, fields, id),
        Some((Kind::Rack, id)) => {
            rack::move_it(draft, fields, id).map(|says| vec![Act::Said(says)])
        }
        _ => Err(Refusal::new(
            "dawai can only move a clip, a node or a rack",
            THERE_IS,
        )),
    }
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
    let (mut changes, lists) = values_of(&draft.reading(), fields, &draft.replaced)?;
    let of_entries = changes.iter().map(|change| change.thing.id);
    draft
        .entries_set
        .extend(of_entries.filter(|id| id.kind() == Kind::Entry));
    moved_onto(&draft.reading(), &mut changes)?;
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
        // One that another section took the place of has no name to check.
        for id in named
            .into_iter()
            .filter(|id| reading.song.get(*id).is_some())
        {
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

/// Two sections never start together, and neither do two tempos or two signatures: one that's moved to where another starts
/// takes its place, and the reply names it. The tempo and the signature at the start stay where they are.
fn moved_onto(reading: &Reading, changes: &mut [Change]) -> Result<(), Refusal> {
    let moves: Vec<(usize, Ticks)> = changes
        .iter()
        .enumerate()
        .filter_map(|(n, change)| Some((n, change.moves_a_mark()?)))
        .collect();
    let moving: Vec<Id> = moves.iter().map(|(n, _)| changes[*n].thing.id).collect();
    for (n, (change, to)) in moves.iter().enumerate() {
        let id = changes[*change].thing.id;
        let (kind, word) = (id.kind(), id.kind().info().name);
        if kind != Kind::Section && time_in(reading.song, id, "at") == Some(Ticks(0)) {
            let wrong = format!("The {word} at the start can't be moved");
            return Err(Refusal::new(
                wrong,
                "Add another one where you want the change",
            ));
        }
        let is_twice = moves[..n]
            .iter()
            .any(|(other, at)| changes[*other].thing.id.kind() == kind && at == to);
        if is_twice {
            let place = reading.names.bars().place(*to);
            let wrong = format!("Two {word}s would start at {place}");
            return Err(Refusal::new(wrong, "Move one of them somewhere else"));
        }
        let there = reading.song.of(kind).map(|(id, _)| id);
        let there = there.filter(|id| time_in(reading.song, *id, "at") == Some(*to));
        let gone: Vec<Id> = there.filter(|id| !moving.contains(id)).collect();
        if kind != Kind::Section && *to == Ticks(0) && !gone.is_empty() {
            let part = match kind {
                Kind::Tempo => Of::Field("bpm"),
                _ => Of::Signature,
            };
            let part = Some(part);
            let is = values::written(reading, Thing { id, part });
            // A tempo is a plain number in `set`, and a signature is text.
            let is = is.trim_end_matches(" bpm").parse::<Json>();
            let is = is.ok().filter(|_| kind == Kind::Tempo);
            let is = is.unwrap_or_else(|| values::written(reading, Thing { id, part }).into());
            return Err(marks::at_the_start(kind, &is));
        }
        let gone = gone.into_iter().map(|id| match kind {
            Kind::Section => format!("the section {} ({id})", shown_name(reading.song, id)),
            _ => marks::called(reading.song, id),
        });
        let gone: Vec<String> = gone.collect();
        if !gone.is_empty() {
            changes[*change].took = Some(few(&gone));
        }
    }
    Ok(())
}

type Lists<'a> = Vec<(Thing, &'static str, &'a Json)>;

/// What a step is, and its fields.
pub fn words_of(step: &Json) -> Option<(&'static str, &Fields)> {
    let fields = step.as_object()?;
    let word = WORDS.into_iter().find(|word| fields.contains_key(*word))?;
    Some((word, fields))
}

fn values_of<'a>(
    reading: &Reading,
    fields: &'a Fields,
    replaced: &HashMap<Id, String>,
) -> Result<(Vec<Change>, Lists<'a>), Refusal> {
    only(fields, "set", &["set"])?;
    let Some(all) = fields["set"].as_object().filter(|all| !all.is_empty()) else {
        let fix = "Use {\"set\": {\"bass.level\": \"-6 dB\"}}";
        return Err(Refusal::new("\"set\" takes names and values", fix));
    };
    let things = all.iter().map(|(name, to)| {
        let thing = match entries::named(name) {
            Some(named) => entries::find(reading, name, &named, replaced)?,
            None => reading.names.find(name)?,
        };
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
            was_there: fields.iter().any(|(field, _)| is(field).is_some()),
            fields,
            same,
            took: None,
        });
    }
    Ok((changes, lists))
}

fn twice(reading: &Reading, thing: Thing) -> Refusal {
    let wrong = format!("This sets {} twice", values::name(reading, thing));
    Refusal::new(wrong, "Set it once")
}

pub fn clip_called(reading: &Reading, name: &str) -> Result<Id, Refusal> {
    let id = reading.names.find_one_of(name, &[Kind::Clip])?.id;
    if id.kind() == Kind::Clip {
        return Ok(id);
    }
    let kind = with_article(id.kind().info().name);
    let wrong = format!("{} is {kind}", reading.names.name(id));
    let fix = "Use the name of a clip, such as bass/Answer or bass@17";
    Err(Refusal::new(wrong, fix))
}

fn notes(reading: &Reading, fields: &Fields) -> Result<Vec<Act>, Refusal> {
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
    let mut acts = vec![Act::Notes { clip, diff }];
    let first = stretch.map_or(1, |(from, _)| count.bar(from));
    acts.extend(notes::uneven(text, &count, first).map(Act::Said));
    Ok(acts)
}

/// A new clip, and what it cut if it went `over` some.
fn clip(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    let over = copy::over(fields)?;
    let (act, before) = {
        let reading = draft.reading();
        let (act, track) = add_clip(&reading, fields, over)?;
        (act, copy::clips_on(&reading, &[track]))
    };
    let act = from_draft(draft, |draft| act.put(draft))?;
    let new = match &act {
        Act::Add(new) => new.id.into_iter().collect(),
        _ => vec![],
    };
    let cut = copy::what_was_cut(&draft.reading(), &before, &new);
    let uneven = new.first().and_then(|clip| {
        let reading = draft.reading();
        let count = Bars::of_clip(reading.song, *clip);
        notes::uneven(maybe(fields, "notes").ok()??, &count, 1)
    });
    let mut acts = vec![act];
    acts.extend(uneven.map(Act::Said));
    acts.extend(cut.map(Act::Said));
    Ok(acts)
}

fn add_clip(reading: &Reading, fields: &Fields, over: bool) -> Result<(Act, Id), Refusal> {
    let is_given = |name: &str| fields.get(name).is_some_and(|value| !value.is_null());
    only(
        fields,
        "add",
        &[
            "add",
            "to",
            "name",
            "at",
            "loop",
            "for",
            "row",
            "signature",
            "notes",
            "over",
            "launch",
        ],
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
            names.can_call_on(Kind::Clip, Some(track), name)?;
            name.trim().to_string()
        }
        None => names.free(track, "Clip"),
    };
    if over && is_given("row") {
        return Err(copy::not_in_the_grid());
    }
    let launch = match fields.get("launch") {
        None | Some(Json::Null) => false,
        Some(Json::Bool(launch)) => *launch,
        Some(_) => {
            let wrong = "\"launch\" takes true or false";
            let fix = "Use \"launch\": true to play the clip too";
            return Err(Refusal::new(wrong, fix));
        }
    };
    if launch && !is_given("row") {
        let wrong = "\"launch\" is only for a clip in the grid";
        let fix = "Add \"row\": true, or leave \"launch\" out: on the timeline a clip plays when the song gets there";
        return Err(Refusal::new(wrong, fix));
    }
    let place = match (is_given("at"), is_given("row"), is_given("for")) {
        (false, true, false) => in_the_grid(reading, fields, track)?,
        (true, false, _) => on_the_timeline(reading, fields, track)?,
        (_, true, _) => {
            let wrong = "A clip is either on the timeline or in the grid";
            let fix = "Use \"at\" and \"for\", or only \"row\"";
            return Err(Refusal::new(wrong, fix));
        }
        (false, false, _) => {
            let fix = "Use \"at\": \"17|1\" for the timeline, or \"row\": \"Scene 1\" for the grid";
            return Err(Refusal::new("A new clip needs a place", fix));
        }
    };
    let rows = Rows::of_track(reading.song, track);
    let notes = maybe(fields, "notes")?.unwrap_or_default();
    let notes = notes::of_new(notes, &place.bars, &rows)?.into_iter();
    let notes = notes.map(|note| NewNote {
        at: note.at,
        pitch: note.pitch,
        len: note.length,
        vel: note.velocity,
    });
    if let ClipAt::Song { at, long, .. } = &place.to
        && !over
    {
        in_the_way(reading, track, *at, long.unwrap_or(place.round))?;
    }
    let add = Act::Add(NewClip {
        is: song::NewClip {
            name,
            repeats: place.round,
            from: Ticks(0),
            notes: notes.collect(),
            curves: vec![],
            signature: place.signature,
            to: place.to,
        },
        id: None,
        in_a_new_row: false,
        like: None,
        launch,
    });
    Ok((add, track))
}

/// Where a new clip goes, and what counts there.
struct NewPlace {
    to: ClipAt,
    round: Ticks,
    signature: Option<(i64, i64)>,
    bars: Bars,
}

fn on_the_timeline(reading: &Reading, fields: &Fields, track: Id) -> Result<NewPlace, Refusal> {
    if maybe(fields, "signature")?.is_some() {
        let wrong = "A clip on the timeline counts in the song's signature";
        return Err(Refusal::new(wrong, "Leave \"signature\" out"));
    }
    let at = needed(fields, "at", CLIP)?;
    let at = reading.names.bars().read_place(at)?;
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
    let long = Some(long);
    Ok(NewPlace {
        to: ClipAt::Song { track, at, long },
        round,
        signature: None,
        bars,
    })
}

/// Its bars are counted in its own signature, or in the one the song starts with.
fn in_the_grid(reading: &Reading, fields: &Fields, track: Id) -> Result<NewPlace, Refusal> {
    let row = row_of(reading, fields, track, None)?;
    let signature = maybe(fields, "signature")?;
    let signature = signature.map(values::of_a_clip).transpose()?;
    let bars = match signature {
        Some((top, bottom)) => Bars::counted(top, bottom),
        None => Bars::of_clip_at(reading.song, Ticks(0)),
    };
    let Some(round) = maybe(fields, "loop")? else {
        let wrong = "A clip in the grid needs \"loop\", such as \"4 bars\"";
        let fix = "It goes round until something else is launched";
        return Err(Refusal::new(wrong, fix));
    };
    Ok(NewPlace {
        to: ClipAt::Grid { track, row },
        round: bars.read_length(round)?,
        signature,
        bars,
    })
}

/// The row that `"row"` says.
pub fn row_of(
    reading: &Reading,
    fields: &Fields,
    track: Id,
    moved: Option<Id>,
) -> Result<RowAt, Refusal> {
    match &fields["row"] {
        Json::Bool(true) => Ok(RowAt::Free(reading.names.free_row())),
        Json::String(name) => Ok(RowAt::In(row_called(reading, track, name, moved)?)),
        _ => {
            let wrong = "\"row\" takes the name of a row, or true";
            let fix = "Use \"row\": \"Scene 1\", or \"row\": true for the first one that's free";
            Err(Refusal::new(wrong, fix))
        }
    }
}

/// The row of this name, if the track has no clip there. One that isn't there isn't made, or a slip would make another.
fn row_called(reading: &Reading, track: Id, name: &str, moved: Option<Id>) -> Result<Id, Refusal> {
    let names = &reading.names;
    let found = match names.row_called(name) {
        Some(row) => Ok(Thing {
            id: row,
            part: None,
        }),
        None => names.find(name),
    };
    let row = match found {
        Ok(thing) if thing.part.is_none() && thing.id.kind() == Kind::Row => thing.id,
        // A section's name is free for a row, so that's a row that isn't there.
        Ok(thing) if thing.id.kind() != Kind::Section => {
            let kind = match thing.id.kind() {
                Kind::Node if track_of(reading.song, thing.id).is_none() => "macro",
                kind => kind.info().name,
            };
            let kind = with_article(kind);
            let wrong = format!(
                "{} is {kind}, and \"row\" takes a row of the grid",
                names.name(thing.id)
            );
            let fix = "Use {\"add\": \"row\", \"name\": \"Scene 1\"} to make one";
            return Err(Refusal::new(wrong, fix));
        }
        // It could be two things.
        Err(no) if names.is_called(name) => return Err(no),
        _ => {
            let name: String = name.trim().chars().take(40).collect();
            let add = json!({"add": "row", "name": name});
            let rows = in_order(reading.song, Kind::Row).into_iter();
            let rows: Vec<String> = rows.map(|row| names.row(row)).collect();
            let or = match rows.is_empty() {
                true => String::new(),
                false => format!(". Or use one there is: {}", few(&rows)),
            };
            return Err(Refusal::new(
                format!("There's no row \"{name}\""),
                format!("Add it first, in the same edit: {add}{or}"),
            ));
        }
    };
    row_is_free(reading, track, row, moved)?;
    Ok(row)
}

/// Refused if the track has a clip there, other than one that's being moved.
pub fn row_is_free(
    reading: &Reading,
    track: Id,
    row: Id,
    moved: Option<Id>,
) -> Result<(), Refusal> {
    let names = &reading.names;
    let clips = inside(reading.song, track, Kind::Clip);
    let is_there =
        |clip: &Id| reading.song.value(*clip, "row").and_then(|row| row.id()) == Some(row);
    let there = clips.into_iter().find(is_there);
    match there.filter(|clip| Some(*clip) != moved) {
        None => Ok(()),
        Some(clip) => Err(Refusal::new(
            format!(
                "{} already has a clip in {}: {}",
                names.name(track),
                names.row(row),
                names.with_id(clip)
            ),
            "Use another scene, or \"row\": true for the first one that's free",
        )),
    }
}

/// A new clip needs this check: `put_clip` makes room for it, and would cut or remove what's there. For any other the song
/// has the rule too, but it only looks once all steps are done. This says which clip, and where it is.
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
    let name = reading.names.with_id(clip);
    Err(copy::in_the_way(reading, &name, from, to))
}
