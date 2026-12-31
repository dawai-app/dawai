//! Adds a track, a node, a macro, a row of the grid or a section of the song. The song's own draft joins the sound up; here are the words around that.
use super::act::set_all;
use super::step::{Fields, maybe, only, with_article};
use super::{Making, from_draft, lists, rack, values};
use crate::Refusal;
use crate::about::{
    capital, few, info, inside, kind_name, no_such_setting, shown_name, time_in, track_of,
};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::{Rows, plain};
use serde_json::{Map, Value as Json};
use song::saving::Sound as Ready;
use song::{AddNode, AddTrack, Id, Kind, NodeInfo, Part, Place, Records};
use stage::{Found, MACRO};

const NEW_MACRO: &str = "Use {\"add\": \"macro\", \"name\": \"Bite\"}";
const NEW_SECTION: &str = "Use {\"add\": \"section\", \"name\": \"Drop\", \"at\": \"33|1\"}";

pub fn track(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    if is_given(fields, "sound") {
        return with_sound(draft, fields);
    }
    only(fields, "add", &["add", "name"])?;
    let Some(name) = maybe(fields, "name")? else {
        let fix = "Use {\"add\": \"track\", \"name\": \"Bass\"}";
        return Err(Refusal::new("A new track needs a name", fix));
    };
    let track = new_track(draft, name)?;
    let names = draft.reading().names;
    Ok(format!("Added the track {}", names.with_id(track)))
}

fn new_track(draft: &mut Making, name: &str) -> Result<Id, Refusal> {
    draft.reading().names.can_call_a_new(Kind::Track, name)?;
    let add = AddTrack {
        name: name.trim().into(),
        ..AddTrack::default()
    };
    from_draft(draft, |draft| draft.add_track(add))
}

/// A new track with one of the sounds that come with dawai on it.
fn with_sound(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "add", &["add", "name", "sound"])?;
    let asked = maybe(fields, "sound")?.unwrap_or_default();
    let shelf = draft.shelf;
    let sound = ready_sound(&shelf.ready, asked)?;
    let name = match maybe(fields, "name")? {
        Some(name) => name.to_string(),
        None => draft.reading().names.free_alone(&sound.name),
    };
    let track = new_track(draft, &name)?;
    from_draft(draft, |draft| draft.put_sound(sound, track))?;
    let reading = draft.reading();
    let added = format!("Added the track {}", reading.names.with_id(track));
    let rows = Rows::of_track(reading.song, track).said();
    Ok(match rows.is_empty() {
        true => added,
        false => format!("{added}. Its notes have names: {}", few(&rows)),
    })
}

/// The one that's called that.
pub(super) fn ready_sound<'a>(ready: &'a [Ready], asked: &str) -> Result<&'a Ready, Refusal> {
    let found = ready.iter().find(|one| plain(&one.name) == plain(asked));
    found.ok_or_else(|| no_such_sound(ready, asked))
}

/// There are few enough to name, or else `find` does.
fn no_such_sound(ready: &[Ready], asked: &str) -> Refusal {
    let asked: String = asked.chars().take(40).collect();
    let names: Vec<String> = ready.iter().map(|one| one.name.clone()).collect();
    let fix = match names.len() {
        0 => "dawai comes with no ready-made sounds".into(),
        1..=20 => format!("dawai comes with {}", few(&names)),
        _ => "`find` lists the ones dawai comes with".into(),
    };
    Refusal::new(format!("There's no sound called \"{asked}\""), fix)
}

/// A row of the grid, after the last one. Clips go in it by themselves, one for each track.
pub fn row(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "add", &["add", "name"])?;
    let name = {
        let names = draft.reading().names;
        match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_a_new(Kind::Row, name)?;
                name.trim().to_string()
            }
            None => names.free_row(),
        }
    };
    let row = from_draft(draft, |draft| draft.add_row(&name))?;
    let reading = draft.reading();
    Ok(format!("Added the row {}", reading.short(row)))
}

/// A name for the bars from a place to the next section. Where one starts already, that one gets the name.
pub fn section(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "add", &["add", "name", "at"])?;
    let needs = |what| Refusal::new(format!("A section needs {what}"), NEW_SECTION);
    let at = maybe(fields, "at")?.ok_or_else(|| needs("a place"))?;
    let name = maybe(fields, "name")?.ok_or_else(|| needs("a name"))?;
    let (at, place, there) = {
        let reading = draft.reading();
        let names = &reading.names;
        names.can_call_a_new(Kind::Section, name)?;
        let at = names.bars().read_place(at)?;
        let mut all = reading.song.of(Kind::Section).map(|(id, _)| id);
        let there = all.find(|id| time_in(reading.song, *id, "at") == Some(at));
        let there = there.map(|id| (shown_name(reading.song, id), id));
        (at, names.bars().place(at), there)
    };
    let name = name.trim();
    let section = from_draft(draft, |draft| {
        draft.put_mark(Kind::Section, at, vec![("name", name.into())])
    })?;
    Ok(match there {
        None => format!("Added the section {name} ({section}) at {place}"),
        Some((was, id)) if was == name => {
            format!("The section {name} ({id}) starts at {place} already")
        }
        Some((was, id)) => {
            format!("The section at {place} is called {name} now. It was {was} ({id})")
        }
    })
}

/// One knob for the whole song. It's a node, but on no track, and it moves nothing until it's connected.
pub fn a_macro(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    if is_given(fields, "to") {
        let name = maybe(fields, "name")?.map_or("bite".into(), plain);
        let wrong = "A macro is for the whole song, so it has no \"to\"";
        let fix = format!(
            "Connect it in a later step: {{\"connect\": \"{name}\", \"to\": \"bass/filter.cutoff\", \"by\": \"+24 st\"}}"
        );
        return Err(Refusal::new(wrong, fix));
    }
    only(fields, "add", &["add", "name"])?;
    let Some(name) = maybe(fields, "name")? else {
        return Err(Refusal::new("A new macro needs a name", NEW_MACRO));
    };
    let reading = draft.reading();
    reading.names.can_call(None, None, name)?;
    let add = AddNode {
        place: Place::In(Id::SONG),
        is: MACRO.into(),
        name: name.trim().into(),
        box_name: String::new(),
        set: vec![],
    };
    let added = from_draft(draft, |draft| draft.add_node(add))?;
    let names = draft.reading().names;
    Ok(format!("Added the macro {}", names.with_id(added.node)))
}

fn is_given(fields: &Fields, name: &str) -> bool {
    fields.get(name).is_some_and(|value| !value.is_null())
}

/// What sound does with a node.
#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Source,
    Effect,
    Control,
}

pub fn role(info: &NodeInfo) -> Role {
    match (info.gives_sound, info.takes_sound()) {
        (false, _) => Role::Control,
        (true, true) => Role::Effect,
        (true, false) => Role::Source,
    }
}

/// `grains, kick, saw`: everything of one sort that an agent can put on a track.
pub fn all_that_are(records: &Records, wanted: Role) -> String {
    let nodes = records.nodes();
    let own = |info: &NodeInfo| {
        let part = nodes.part(info.id);
        part.is_some_and(|part| part != Part::Level)
    };
    let all = nodes.all().iter();
    let all = all.filter(|info| !own(info) && !info.only_sends_on && info.id != MACRO);
    let mut all: Vec<&NodeInfo> = all.collect();
    all.sort_by_key(|info| info.id);
    let some = all.iter().filter(|info| role(info) == wanted);
    some.map(|info| info.id).collect::<Vec<_>>().join(", ")
}

fn can_add(records: &Records) -> String {
    format!(
        "You can add sources: {}. Effects: {}. Controls: {}",
        all_that_are(records, Role::Source),
        all_that_are(records, Role::Effect),
        all_that_are(records, Role::Control)
    )
}

/// The node that `is` means, if an agent can add it.
pub fn kind_of<'a>(
    records: &'a Records,
    is: Option<&str>,
    on: &str,
) -> Result<&'a NodeInfo, Refusal> {
    let Some(is) = is else {
        return Err(Refusal::new("A new node needs \"is\"", can_add(records)));
    };
    let nodes = records.nodes();
    let word = plain(is).replace(' ', "_");
    // Or by its name, as `find` takes it: a Notes box is `notes`.
    let named = || {
        let mut all = Found::every_node().into_iter();
        let found = all.find(|node| plain(node.name) == plain(is))?;
        nodes.get(found.id)
    };
    let Some(info) = nodes.get(&word).or_else(named) else {
        return Err(Refusal::new(
            format!("There's no node called \"{is}\""),
            can_add(records),
        ));
    };
    if info.id == MACRO {
        let wrong = "A macro is for the whole song, not a track";
        return Err(Refusal::new(wrong, NEW_MACRO));
    }
    if info.only_sends_on {
        let wrong = format!("A {} is made by connecting", info.id);
        let fix = "Use {\"connect\": \"bass\", \"to\": \"reverb\", \"by\": \"-12 dB\"}";
        return Err(Refusal::new(wrong, fix));
    }
    match nodes.part(info.id) {
        None | Some(Part::Level) => Ok(info),
        Some(Part::Mute) => {
            let wrong = "Every track has its own mute already";
            Err(Refusal::new(wrong, format!("Set {}.mute", plain(on))))
        }
        Some(_) => {
            let wrong = format!("Every track has its own {} already", info.id);
            Err(Refusal::new(wrong, "Leave this step out"))
        }
    }
}

/// Boxes that are on a track.
fn boxes(reading: &Reading, track: Id) -> Vec<Id> {
    let nodes = inside(reading.song, track, Kind::Node);
    nodes
        .filter(|id| info(reading.song, *id).is_some_and(|info| info.holds_nodes))
        .collect()
}

/// The track or box that `to` means.
pub(super) fn holder(reading: &Reading, to: &str) -> Result<Id, Refusal> {
    let names = &reading.names;
    let Thing { id, part } = names.find_one_of(to, &[Kind::Track])?;
    let is_box = info(reading.song, id).is_some_and(|info| info.holds_nodes);
    if part.is_none() && (is_box || [Kind::Track, Kind::Rack].contains(&id.kind())) {
        return Ok(id);
    }
    let name = names.name(id);
    let track = track_of(reading.song, id).filter(|_| id.kind() == Kind::Node);
    Err(match track {
        Some(track) => {
            let fix = format!(
                "To put one after it, use \"to\": \"{}\", \"after\": \"{}\"",
                plain(&names.name(track)),
                plain(&shown_name(reading.song, id)),
            );
            Refusal::new(format!("{name} can't hold nodes"), fix)
        }
        None => Refusal::new(
            format!("{name} isn't a track or a Notes box"),
            names.the_tracks(),
        ),
    })
}

/// The node on this track that `after` means. The words for a track's own nodes come first.
pub(super) fn node_after(reading: &Reading, holder: Id, after: &str) -> Result<Id, Refusal> {
    let song = reading.song;
    let track = track_of(song, holder).unwrap_or(holder);
    let own = match plain(after).as_str() {
        "in" => Some(Part::In),
        "mute" => Some(Part::Mute),
        "level" => Some(Part::Level),
        "out" => Some(Part::Out),
        _ => None,
    };
    if own == Some(Part::Out) {
        let fix = "Leave \"after\" out to put it last";
        return Err(Refusal::new("Nothing comes after out", fix));
    }
    if let Some(node) = own.and_then(|part| song.own_node(track, part)) {
        return Ok(node);
    }
    // `main` and `song` are words as well as ids, and neither is a node, so here they can only be names.
    let id = plain(after).parse::<Id>().ok();
    let id = id.filter(|id| id.kind() != Kind::Song && *id != Id::MAIN);
    let is_whole = after.contains('/') || id.is_some_and(|id| song.get(id).is_some());
    let found = match is_whole {
        true => {
            reading
                .names
                .find_one_of(after, &[Kind::Node, Kind::Rack])?
                .id
        }
        false => reading
            .names
            .find_one_of(&format!("{track}/{after}"), &[Kind::Node, Kind::Rack])
            .map_or(track, |thing| thing.id),
    };
    if ![Kind::Node, Kind::Rack].contains(&found.kind()) {
        let wrong = format!("There's no \"{after}\" on {}", reading.names.name(track));
        let on = rack::on_the_track(song, holder);
        return Err(Refusal::new(wrong, reading.sound_goes(on)));
    }
    Ok(found)
}

/// Whether a node of this sort can go there, and what comes before it.
pub(super) fn place(
    reading: &Reading,
    info_of_new: &NodeInfo,
    name: &str,
    holder: Id,
    after: Option<&str>,
) -> Result<Place, Refusal> {
    let (song, names) = (reading.song, &reading.names);
    let is_control = role(info_of_new) == Role::Control;
    let mut holder = holder;
    let mut place = Place::In(holder);
    if let Some(after) = after {
        if is_control {
            let wrong = format!(
                "{name} is a control, so no sound goes through it and \"after\" means nothing"
            );
            let fix = "Leave \"after\" out, and connect it to a setting in the next step";
            return Err(Refusal::new(wrong, fix));
        }
        let node = node_after(reading, holder, after)?;
        if info(song, node).is_some_and(|info| role(info) == Role::Control) {
            let wrong = format!(
                "Nothing can go after {}, because no sound comes out of it",
                shown_name(song, node)
            );
            return Err(Refusal::new(wrong, reading.sound_goes(holder)));
        }
        if info(song, node).is_some_and(|info| info.only_sends_on) {
            let wrong = format!(
                "Nothing can go after {}, because it only sends sound to another track",
                shown_name(song, node)
            );
            return Err(Refusal::new(wrong, reading.sound_goes(holder)));
        }
        let is_in = song.get(node).and_then(song::Record::owner);
        let is_in = is_in.unwrap_or(holder);
        if holder.kind() == Kind::Rack {
            if rack::rack_of(song, node) != Some(holder) {
                let wrong = format!("{} isn't in {}", shown_name(song, node), names.name(holder));
                return Err(Refusal::new(wrong, "Leave \"to\" or \"after\" out"));
            }
            holder = is_in;
        }
        // The track is enough: a node in a box is on it too.
        if is_in != holder && track_of(song, is_in) != Some(holder) {
            let wrong = format!(
                "{} is {} {}, and \"to\" says {}",
                shown_name(song, node),
                if is_in.kind() == Kind::Track {
                    "on"
                } else {
                    "in"
                },
                names.name(is_in),
                names.name(holder)
            );
            let fix = format!("Use \"to\": \"{}\"", plain(&names.name(is_in)));
            return Err(Refusal::new(wrong, fix));
        }
        holder = is_in;
        place = Place::After(node);
    }
    let track = track_of(song, holder).unwrap_or(holder);
    let on = plain(&names.name(track));
    if holder.kind() == Kind::Node {
        if info_of_new.holds_nodes {
            let fix = format!("Use \"to\": \"{on}\", and it's a layer beside the first");
            return Err(Refusal::new("A Notes box can't go in another one", fix));
        }
        if info_of_new.runs_once {
            let wrong = format!("{name} works on the whole sound, so it can't go in a Notes box");
            return Err(Refusal::new(wrong, format!("Use \"to\": \"{on}\"")));
        }
    } else if is_control && info_of_new.plays_notes {
        let word = plain(&kind_name(info_of_new));
        let kind = capital(&with_article(&word));
        return Err(match boxes(reading, track).first() {
            Some(first) => Refusal::new(
                format!("{kind} follows the notes of a Notes box, so it goes in one"),
                format!("Use \"to\": \"{}\"", plain(&names.name(*first))),
            ),
            None if track == Id::MAIN => Refusal::new(
                format!(
                    "{kind} follows the notes of a Notes box, and {} can't have one",
                    names.name(track)
                ),
                "Add it to a Notes box on another track",
            ),
            None => Refusal::new(
                format!(
                    "{kind} follows the notes of a Notes box, and {} has none yet",
                    names.name(track)
                ),
                format!("Add one, with the {word} in its \"inside\""),
            ),
        });
    }
    Ok(place)
}

/// One node, and the box that was put round it if it needed one.
struct New {
    node: Id,
    around: Option<Id>,
}

fn one(draft: &mut Making, fields: &Fields, into: Id, after: Option<&str>) -> Result<New, Refusal> {
    let add = {
        let reading = draft.reading();
        let names = &reading.names;
        let track = track_of(reading.song, into).unwrap_or(into);
        let kind = kind_of(reading.song, maybe(fields, "is")?, &names.name(track))?;
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_on(Kind::Node, Some(track), name)?;
                name.trim().to_string()
            }
            None => names.free(track, &kind_name(kind)),
        };
        let place = place(&reading, kind, &name, into, after)?;
        AddNode {
            place,
            is: kind.id.into(),
            box_name: names.free(track, "Notes box"),
            name,
            set: vec![],
        }
    };
    let added = from_draft(draft, |draft| draft.add_node(add))?;
    if let Some(set) = fields.get("set").filter(|set| !set.is_null()) {
        settings(draft, added.node, set)?;
    }
    Ok(New {
        node: added.node,
        around: added.around,
    })
}

/// The `set` of a new node: its settings and lists, by their names alone.
pub fn settings(draft: &mut Making, node: Id, set: &Json) -> Result<(), Refusal> {
    let Some(all) = set.as_object() else {
        let fix = "Use {\"cutoff\": \"400 Hz\"}";
        return Err(Refusal::new("\"set\" takes names and values", fix));
    };
    for (name, to) in all {
        let wanted = plain(name).replace([' ', '-'], "_");
        let part = {
            let kind = info(draft.records(), node);
            let setting = kind.and_then(|kind| kind.setting(&wanted));
            let list = kind.and_then(|kind| kind.list(&wanted));
            let setting = setting.map(|setting| Of::Setting(setting.id));
            // Fields that every node has. A setting of its own with that name comes first.
            let mut fields = ["name", "on"].into_iter();
            let field = fields.find(|field| *field == wanted).map(Of::Field);
            setting
                .or(list.map(|list| Of::List(list.id)))
                .or(field)
                .ok_or_else(|| {
                    let settings = kind.iter().flat_map(|kind| &kind.settings);
                    let lists = kind.iter().flat_map(|kind| &kind.lists);
                    let has = settings.map(|s| s.id).chain(lists.map(|l| l.id));
                    let has: Vec<String> = has.map(str::to_string).collect();
                    let kind = kind.map_or("node", |kind| kind.id);
                    let what = with_article(&plain(&match kind {
                        "notes" => "notes box".into(),
                        kind => kind.replace('_', " "),
                    }));
                    let fix = no_such_setting(kind, name, format!("It has {}", few(&has)));
                    Refusal::new(format!("{} has no \"{name}\"", capital(&what)), fix)
                })?
        };
        let thing = Thing {
            id: node,
            part: Some(part),
        };
        if let Of::List(list) = part {
            lists::set(draft, node, list, to)?;
            continue;
        }
        let fields = values::read(&draft.reading(), thing, to)?;
        from_draft(draft, |draft| set_all(draft, node, &fields))?;
    }
    Ok(())
}

/// What's to go in a new Notes box. Nothing else can have it.
pub fn within(fields: &Fields, holds: bool) -> Result<Vec<Json>, Refusal> {
    match fields.get("inside") {
        None | Some(Json::Null) => Ok(vec![]),
        Some(_) if !holds => {
            let fix = "Use \"is\": \"notes\"";
            Err(Refusal::new("Only a Notes box can have \"inside\"", fix))
        }
        Some(Json::Array(all)) => Ok(all.clone()),
        Some(_) => {
            let fix = "Use \"inside\": [{\"is\": \"saw\"}, {\"is\": \"filter\"}]";
            Err(Refusal::new("\"inside\" takes a list of nodes", fix))
        }
    }
}

/// Puts these in a box, one after the other.
pub fn fill(draft: &mut Making, holder: Id, within: &[Json]) -> Result<Vec<Id>, Refusal> {
    let mut inside = vec![];
    for each in within {
        let none = Map::new();
        let each = each.as_object().unwrap_or(&none);
        let odd = each.iter().filter(|(_, value)| !value.is_null());
        let mut odd = odd.filter(|(name, _)| !["is", "name", "set"].contains(&name.as_str()));
        if let Some((odd, _)) = odd.next() {
            let odd: String = odd.chars().take(40).collect();
            let wrong = format!("A node in \"inside\" has no \"{odd}\"");
            let fix = match odd.as_str() {
                "after" => {
                    "They work in the order you list them. To put one after a single source, leave it out here and add it \
                     in a later step, with the box as \"to\" and that source as \"after\""
                }
                _ => "It has is, name and set",
            };
            return Err(Refusal::new(wrong, fix));
        }
        inside.push(one(draft, each, holder, None)?.node);
    }
    Ok(inside)
}

pub fn node(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(
        fields,
        "add",
        &["add", "is", "to", "name", "after", "set", "inside"],
    )?;
    let (to, holds) = {
        let reading = draft.reading();
        let to = maybe(fields, "to")?;
        // What it is goes first: some never go on a track, so asking for one would mislead.
        let kind = kind_of(reading.song, maybe(fields, "is")?, to.unwrap_or("bass"))?;
        let Some(to) = to else {
            let wrong = "A new node needs \"to\", a track or a Notes box";
            return Err(Refusal::new(wrong, reading.names.the_tracks()));
        };
        (holder(&reading, to)?, kind.holds_nodes)
    };
    let within = within(fields, holds)?;
    let new = one(draft, fields, to, maybe(fields, "after")?)?;
    let inside = fill(draft, new.node, &within)?;
    let reading = draft.reading();
    let name = reading.names.with_id(new.node);
    Ok(match (new.around, holds, inside.is_empty()) {
        (Some(around), ..) => format!(
            "Added {} ({}) in a new Notes box, {}",
            reading.names.name(new.node),
            new.node,
            reading.names.with_id(around)
        ),
        (None, true, true) => format!("Added {name}, an empty Notes box"),
        (None, true, false) => {
            let inside: Vec<String> = inside.iter().map(|id| reading.short(*id)).collect();
            format!("Added {name}, a Notes box with {} in it", few(&inside))
        }
        (None, false, _) => format!("Added {name}"),
    })
}
