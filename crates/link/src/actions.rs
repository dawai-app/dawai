//! The larger actions a step of an edit can ask for, such as `{"do": "move_clips", …}`. What each comes to is worked out by the
//! song: here is only which fields it has. They have the names of the functions of [`SongDraft`], and messages.ts lists them.
use crate::files::Brought;
use crate::sounds::{self, NotAdded, Of};
use crate::steps::{MadeUp, Wrong, find, value, wrong};
use serde_json::{Map, Value as Json};
use song::{
    AddSend, AddTrack, Along, ClipAt, CopyBars, CopyNode, CopyTrack, CurveOf, Ends, Hold,
    HoldSwitch, Id, Kind, LONGEST, MoveNote, MovePoint, MoveRow, NewClip, NewCurve, NewNote, Order,
    Place, PutPoints, Records, Refusal, ReplaceStretch, RowAt, SongDraft, Switched, Timed, Value,
    Why,
};
use stage::levels::{Fits, ToFit};
use stage::{MOST_SHAPED, NotShaped, NoteTool, ToolRefusal, Which};
use time::Ticks;

/// Why an action wasn't done: it couldn't be read, or the song refused it.
pub enum No {
    Wrong(Wrong),
    Song(Refusal),
    /// The song would take it, but it isn't to be done.
    Here(sounds::Not),
}

impl From<Wrong> for No {
    fn from(wrong: Wrong) -> No {
        No::Wrong(wrong)
    }
}

impl From<Refusal> for No {
    fn from(refusal: Refusal) -> No {
        No::Song(refusal)
    }
}

/// An edit that's being put together.
pub struct Doing<'a> {
    pub draft: SongDraft<'a>,
    /// Each node and setting with a curve that has no place on the track of a clip that was given in full.
    pub no_place: Vec<(Id, String)>,
    /// Each node and setting that was recorded, where what was there before came back after it.
    pub came_back: Vec<(Id, String)>,
    /// Each Notes box or rack that was turned down as it came to another track, and by how many dB.
    pub turned_down: Vec<(Id, f64)>,
    /// The first change of the group that this edit goes in, if there is one already.
    pub group: Option<u64>,
    /// How many notes the note tools have been given so far.
    pub shaped: usize,
    /// What the window has just brought.
    pub brought: Option<Brought>,
    pub uses_file: bool,
    /// How loud a new sound begins in another's place.
    pub fits: HowItFits,
    /// The sounds that have files.
    pub ready: &'a [song::saving::Sound],
}

/// See [`Fits`].
pub enum HowItFits {
    Reckoned,
    /// For a new sound on this track.
    Measured(Id, Fits),
    /// It's to be measured, and nothing will be done yet. The first swap says what, if there's anything to compare.
    Asks(Option<ToFit>),
}

/// What an action made that a window may want to name.
pub enum Made {
    Nothing,
    One(Id),
    /// In the order they were asked for.
    Several(Vec<Id>),
}

type Does = fn(&mut Fields, &mut Doing) -> Result<Made, No>;

const ACTIONS: [(&str, Does); 43] = [
    ("put_mark", put_mark),
    ("move_marks", move_marks),
    ("put_clip", put_clip),
    ("move_clips", move_clips),
    ("copy_clips", copy_clips),
    ("trim_clip", trim_clip),
    ("split_clip", split_clip),
    ("double_loop", double_loop),
    ("clear", clear),
    ("copy_bars", copy_bars),
    ("insert_bars", insert_bars),
    ("remove_bars", remove_bars),
    ("add_track", add_track),
    ("send", send),
    ("add_sample", add_sample),
    ("add_sound", add_sound),
    ("add_node", add_node),
    ("swap_node", swap_node),
    ("copy_track", copy_track),
    ("take_out", take_out),
    ("copy_node", copy_node),
    ("move_node", move_node),
    ("reorder", reorder),
    ("put_notes", put_notes),
    ("move_notes", move_notes),
    ("move_row", move_row),
    ("shape", shape),
    ("put_points", put_points),
    ("move_points", move_points),
    ("remove_points", remove_points),
    ("replace_stretch", replace_stretch),
    ("hold_switch", hold_switch),
    ("let_go", let_go),
    ("move_held", move_held),
    ("resize_held", resize_held),
    ("cut_held", cut_held),
    ("group", group),
    ("ungroup", ungroup),
    ("switch_rack", switch_rack),
    ("add_macro", add_macro),
    ("take_out_rack", take_out_rack),
    ("move_rack", move_rack),
    ("copy_rack", copy_rack),
];

/// Does one step that has `do`, and keeps what its new things are called.
pub fn act(step: Map<String, Json>, new: &mut MadeUp, doing: &mut Doing) -> Result<(), No> {
    let mut fields = Fields { said: step, new };
    let name = fields.text("do")?;
    let Some((_, does)) = ACTIONS.iter().find(|(known, _)| *known == name) else {
        let what = format!("there's nothing to do that's called \"{name}\"");
        return Err(wrong_field(what).into());
    };
    let called = fields.said.remove("as");
    let made = does(&mut fields, doing)?;
    fields.end()?;
    Ok(call(called, made, new)?)
}

/// The names have been looked at before: each is a made-up one, and none is there twice.
fn call(names: Option<Json>, made: Made, new: &mut MadeUp) -> Result<(), Wrong> {
    match (names, made) {
        (None, _) => {}
        (Some(Json::String(name)), Made::One(id)) => drop(new.insert(name, id)),
        (Some(Json::Array(names)), Made::Several(ids)) if names.len() == ids.len() => {
            let names = names.iter().filter_map(Json::as_str).map(String::from);
            new.extend(names.zip(ids));
        }
        _ => {
            return wrong(
                "`as` doesn't fit what that makes",
                "Give one name for one new thing, or a list as long as the list of copies",
            );
        }
    }
    Ok(())
}

fn wrong_field(what: impl Into<String>) -> Wrong {
    Wrong {
        wrong: what.into(),
        fix: "app/link/messages.ts says what each action has",
    }
}

/// What's in a step, or in a part of one. Each field is taken out as it's read, so what's left at the end is unknown.
struct Fields<'a> {
    said: Map<String, Json>,
    new: &'a MadeUp,
}

impl Fields<'_> {
    fn need(&mut self, field: &str) -> Result<Json, Wrong> {
        let holds = self.said.remove(field);
        holds.ok_or_else(|| wrong_field(format!("`{field}` is missing")))
    }

    /// `read` gives nothing for what can't be there.
    fn read<T>(&mut self, field: &str, read: impl FnOnce(&Json) -> Option<T>) -> Result<T, Wrong> {
        let holds = self.need(field)?;
        read(&holds).ok_or_else(|| wrong_field(format!("`{field}` can't be {holds}")))
    }

    fn may<T>(
        &mut self,
        field: &str,
        read: impl FnOnce(&mut Self, &str) -> Result<T, Wrong>,
    ) -> Result<Option<T>, Wrong> {
        let is_there = self.said.contains_key(field);
        is_there.then(|| read(self, field)).transpose()
    }

    fn text(&mut self, field: &str) -> Result<String, Wrong> {
        self.read(field, |holds| holds.as_str().map(String::from))
    }

    fn whole(&mut self, field: &str) -> Result<i64, Wrong> {
        self.read(field, Json::as_i64)
    }

    /// In quarter notes. No song is longer than this, so sums of a few of them always fit.
    fn time(&mut self, field: &str) -> Result<Ticks, Wrong> {
        let is_in_reach = |at: &Ticks| (-LONGEST..=LONGEST).contains(&at.0);
        self.read(field, |holds| {
            Some(Ticks::from_quarters(holds.as_f64()?)).filter(is_in_reach)
        })
    }

    fn id(&mut self, field: &str) -> Result<Id, Wrong> {
        let name = self.text(field)?;
        find(&name, self.new)
    }

    fn ids(&mut self, field: &str) -> Result<Vec<Id>, Wrong> {
        let all = self.read(field, |holds| holds.as_array().cloned())?;
        let all = all.iter().map(|name| match name.as_str() {
            Some(name) => find(name, self.new),
            None => Err(wrong_field(format!("`{field}` can't have {name} in it"))),
        });
        all.collect()
    }

    /// Only there if it's on, as `true`.
    fn is_on(&mut self, field: &str) -> Result<bool, Wrong> {
        let on = self.may(field, |fields, field| fields.read(field, Json::as_bool))?;
        Ok(on.unwrap_or_default())
    }

    /// Settings with their values. None if it isn't there.
    fn settings(&mut self, field: &str) -> Result<Map<String, Json>, Wrong> {
        let all = self.may(field, |fields, field| {
            fields.read(field, |holds| holds.as_object().cloned())
        })?;
        Ok(all.unwrap_or_default())
    }

    /// A list of things that have fields of their own.
    fn each<T>(
        &mut self,
        field: &str,
        read: impl Fn(&mut Fields) -> Result<T, Wrong>,
    ) -> Result<Vec<T>, Wrong> {
        let Json::Array(all) = self.need(field)? else {
            return Err(wrong_field(format!("`{field}` isn't a list")));
        };
        let all = all.into_iter().map(|one| self.inside(field, one, &read));
        all.collect()
    }

    fn inside<T>(
        &self,
        field: &str,
        holds: Json,
        read: impl FnOnce(&mut Fields) -> Result<T, Wrong>,
    ) -> Result<T, Wrong> {
        let said = match holds {
            Json::Object(said) => said,
            holds => return Err(wrong_field(format!("`{field}` can't be {holds}"))),
        };
        let new = self.new;
        let mut fields = Fields { said, new };
        let done = read(&mut fields)?;
        fields.end()?;
        Ok(done)
    }

    fn end(&self) -> Result<(), Wrong> {
        match self.said.keys().next() {
            None => Ok(()),
            Some(unknown) => Err(wrong_field(format!("`{unknown}` has no place there"))),
        }
    }
}

fn put_mark(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let kind = fields.text("kind")?;
    let kinds = [Kind::Tempo, Kind::Signature, Kind::Section];
    let Some(kind) = kinds.into_iter().find(|one| one.info().name == kind) else {
        let what = format!("a {kind} has no place along the song");
        return Err(wrong_field(what).into());
    };
    let at = fields.time("at")?;
    let mut all = vec![];
    for (field, holds) in std::mem::take(&mut fields.said) {
        let Some(info) = kind.info().field(&field) else {
            return Err(wrong_field(format!("a {kind} has no `{field}`")).into());
        };
        let holds = value(Id::new(kind, 0), &field, holds, fields.new)?;
        all.push((info.name, holds));
    }
    Ok(Made::One(doing.draft.put_mark(kind, at, all)?))
}

fn move_marks(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let moves = fields.each("moves", |one| Ok((one.id("id")?, one.time("at")?)))?;
    doing.draft.move_marks(&moves)?;
    Ok(Made::Nothing)
}

/// Where a clip goes. A row can be `free`, the first where the track has no clip, or `new`.
fn clip_at(fields: &mut Fields, draft: &SongDraft) -> Result<ClipAt, Wrong> {
    let track = fields.id("in")?;
    let row = fields.may("row", |fields, field| fields.text(field))?;
    let Some(row) = row else {
        return Ok(ClipAt::Song {
            track,
            at: fields.time("at")?,
            long: fields.may("for", |fields, field| fields.time(field))?,
        });
    };
    // Older songs call their scenes `Row 1`, which takes the number too.
    let new = || {
        let free = |name: &str| draft.records().free_name(Id::SONG, name) == name;
        let number = (1..).find(|n| free(&format!("Scene {n}")) && free(&format!("Row {n}")));
        format!("Scene {}", number.expect("the numbers never run out"))
    };
    let row = match row.as_str() {
        "free" => RowAt::Free(new()),
        "new" => RowAt::New(new()),
        row => RowAt::In(find(row, fields.new)?),
    };
    Ok(ClipAt::Grid { track, row })
}

fn to(fields: &mut Fields, draft: &SongDraft) -> Result<ClipAt, Wrong> {
    let to = fields.need("to")?;
    fields.inside("to", to, |to| clip_at(to, draft))
}

fn point(fields: &mut Fields) -> Result<Timed, Wrong> {
    let holds = fields.need("value")?;
    Ok(Timed {
        at: fields.time("at")?,
        value: value(Id::new(Kind::Point, 0), "value", holds, fields.new)?,
        line: fields.read("then", |then| match then.as_str()? {
            "line" => Some(true),
            "hold" => Some(false),
            _ => None,
        })?,
    })
}

fn note(fields: &mut Fields) -> Result<NewNote, Wrong> {
    Ok(NewNote {
        at: fields.time("at")?,
        pitch: fields.whole("pitch")?,
        len: fields.time("len")?,
        vel: fields.whole("vel")?,
    })
}

fn put_clip(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let notes = fields.each("notes", note)?;
    let curves = fields.may("curves", |fields, field| {
        fields.each(field, |curve| {
            Ok(NewCurve {
                node: curve.id("node")?,
                setting: curve.text("setting")?,
                points: curve.each("points", point)?,
            })
        })
    })?;
    let top = fields.may("top", |fields, field| fields.whole(field))?;
    let bottom = fields.may("bottom", |fields, field| fields.whole(field))?;
    if top.is_some() != bottom.is_some() {
        return Err(wrong_field("`top` and `bottom` go together").into());
    }
    let clip = NewClip {
        name: fields.text("name")?,
        repeats: fields.time("loop")?,
        from: fields.time("from")?,
        notes,
        curves: curves.unwrap_or_default(),
        signature: top.zip(bottom),
        to: to(fields, &doing.draft)?,
    };
    let put = doing.draft.put_clip(clip)?;
    doing.no_place.extend(put.left_out);
    Ok(Made::One(put.clip))
}

fn places(fields: &mut Fields, list: &str, draft: &SongDraft) -> Result<Vec<(Id, ClipAt)>, Wrong> {
    fields.each(list, |one| Ok((one.id("id")?, to(one, draft)?)))
}

fn move_clips(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let moves = places(fields, "moves", &doing.draft)?;
    doing.draft.move_clips(&moves)?;
    Ok(Made::Nothing)
}

fn copy_clips(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let copies = places(fields, "copies", &doing.draft)?;
    Ok(Made::Several(doing.draft.copy_clips(&copies)?))
}

fn trim_clip(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (clip, at, until) = (fields.id("id")?, fields.time("at")?, fields.time("until")?);
    doing.draft.trim_clip(clip, at, until)?;
    Ok(Made::Nothing)
}

fn split_clip(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (clip, at) = (fields.id("id")?, fields.time("at")?);
    Ok(Made::One(doing.draft.split_clip(clip, at)?))
}

fn double_loop(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    doing.draft.double_loop(fields.id("id")?)?;
    Ok(Made::Nothing)
}

fn clear(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let tracks = fields.ids("tracks")?;
    let (from, until) = (fields.time("from")?, fields.time("until")?);
    doing.draft.clear(&tracks, from, until)?;
    Ok(Made::Nothing)
}

/// Nobody can say before how many clips it makes, so they get no names. The outcome has each one and its copy.
fn copy_bars(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let along = fields.may("along", |fields, field| {
        fields.read(field, |which| match which.as_str()? {
            "none" => Some(Along::Nothing),
            "tracks" => Some(Along::Tracks),
            "song" => Some(Along::Song),
            _ => None,
        })
    })?;
    let copy = CopyBars {
        tracks: fields.ids("tracks")?,
        from: fields.time("from")?,
        until: fields.time("until")?,
        to: fields.time("to")?,
        along: along.unwrap_or_default(),
        fills: fills(fields)?,
    };
    doing.draft.copy_bars(copy)?;
    Ok(Made::Nothing)
}

/// The switches that are only held for a moment, such as a stutter's. The song knows none, so the window says which.
fn fills(fields: &mut Fields) -> Result<Vec<Switched>, Wrong> {
    let all = fields.may("fills", |fields, field| fields.each(field, switch))?;
    Ok(all.unwrap_or_default())
}

fn insert_bars(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (at, long, fills) = (fields.time("at")?, fields.time("long")?, fills(fields)?);
    doing.draft.insert_bars(at, long, &fills)?;
    Ok(Made::Nothing)
}

fn remove_bars(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (from, until) = (fields.time("from")?, fields.time("until")?);
    let fills = fills(fields)?;
    doing.draft.remove_bars(from, until, &fills)?;
    Ok(Made::Nothing)
}

fn add_track(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let name = fields.may("name", |fields, field| fields.text(field))?;
    let name = name.unwrap_or_else(|| "Track 1".into());
    let add = AddTrack {
        name: doing.draft.records().free_name(Id::SONG, &name),
        colour: fields.may("colour", |fields, field| fields.whole(field))?,
        after: fields.may("after", |fields, field| fields.id(field))?,
    };
    Ok(Made::One(doing.draft.add_track(add)?))
}

/// A new way from a track to another, or to Master. A track goes somewhere only once, so where it goes already it's refused,
/// also when the other one is new to the window: someone else was quicker, and their amount stays.
fn send(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (from, to) = (fields.id("from")?, fields.id("to")?);
    let level = fields.may("level", |fields, field| fields.read(field, Json::as_f64))?;
    let tap = fields.may("tap", |fields, field| {
        fields.read(field, |holds| match holds.as_str()? {
            "after" => Some("after"),
            "before" => Some("before"),
            _ => None,
        })
    })?;
    let records = doing.draft.records();
    if let Some(cable) = way(records, from, to) {
        let name = |id| records.name(id).unwrap_or_default();
        return Err(No::Here(sounds::Not {
            why: Why::InTheWay,
            id: Some(cable),
            name: None,
            wrong: format!("{} already goes to {}", name(from), name(to)),
            fix: "Change or remove the one that's there",
        }));
    }
    let name = records.name(to).unwrap_or_default().to_string();
    let name = records.free_name(from, &name);
    let send = AddSend {
        from,
        to,
        level,
        tap,
        name,
    };
    Ok(doing.draft.send(send)?.map_or(Made::Nothing, Made::One))
}

/// The cable by which a track, or something on it, goes to another.
fn way(records: &Records, from: Id, to: Id) -> Option<Id> {
    if from == to {
        return None; // that's a loop, which the song says
    }
    let on_it = records.naming_of(from, Kind::Node);
    let mut ends = std::iter::once(from).chain(on_it);
    ends.find_map(|end| {
        let is = |cable: Id, field, id| {
            let its = records.get(cable).and_then(|cable| cable.get(field));
            its.and_then(Value::id) == Some(id)
        };
        let mut cables = records.naming_of(end, Kind::Cable);
        cables.find(|cable| is(*cable, "from", end) && is(*cable, "to", to))
    })
}

/// The file that this window brought, as a recording of the song's. One that the song has already isn't made again.
fn add_sample(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let file = fields.text("file")?;
    let brought = match &doing.brought {
        Some(Brought::File(one)) if one.of.file == file => Some(one.clone()),
        _ => None,
    };
    let Some(brought) = brought else {
        return Err(No::Here(sounds::Not {
            why: Why::NotThere,
            id: None,
            name: None,
            wrong: "that file isn't here any more".into(),
            fix: "Import it again",
        }));
    };
    doing.uses_file = true;
    Ok(Made::One(
        match with_file(doing.draft.records(), &brought.of.file) {
            Some(same) => same,
            None => doing.draft.add_sample(brought)?,
        },
    ))
}

/// The sample that has this file.
pub fn with_file(song: &Records, file: &str) -> Option<Id> {
    let mut samples = song.of(Kind::Sample);
    let its = samples.find(|(_, sample)| {
        let its = sample.get("file").and_then(|file| file.text());
        its == Some(file)
    });
    its.map(|(id, _)| id)
}

/// A sound of the list, or a recording, on a track that has none, or with `instead` in place of the one it has. Without `to`
/// the track is new.
fn add_sound(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let sound = fields.may("sound", |fields, field| fields.text(field))?;
    let sample = fields.may("sample", |fields, field| fields.id(field))?;
    let to = fields.may("to", |fields, field| fields.id(field))?;
    let saved = fields.may("saved", |fields, field| fields.read(field, Json::as_u64))?;
    if to.is_some_and(|to| to.kind() != Kind::Track) {
        return Err(wrong_field("`to` is a track").into());
    }
    let instead = fields.is_on("instead")?;
    let of = match (&sound, sample, saved) {
        (Some(sound), None, None) => Of::Sound(sound),
        (None, Some(sample), None) => Of::Recording(sample),
        (None, None, Some(saved)) => return add_saved(doing, saved, to, instead),
        _ => return Err(wrong_field("it takes `sound`, `sample` or `saved`, one of them").into()),
    };
    let (draft, ready) = (&mut doing.draft, doing.ready);
    let track = match (to, instead) {
        (Some(to), true) => match &mut doing.fits {
            HowItFits::Measured(track, fits) if *track == to => {
                sounds::use_sound(draft, ready, of, to, *fits)
            }
            HowItFits::Measured(..) | HowItFits::Reckoned => {
                sounds::use_sound(draft, ready, of, to, Fits::Reckoned)
            }
            HowItFits::Asks(asked) => {
                let (old, before) = (draft.records().clone(), draft.steps().len());
                let begins = Fits::begins(&old, to);
                let fits = begins.unwrap_or(Fits::Reckoned);
                let used = sounds::use_sound(draft, ready, of, to, fits);
                if let Some(begins) = begins.filter(|_| asked.is_none()) {
                    *asked = Some(ToFit {
                        track: to,
                        old,
                        steps: draft.steps()[before..].to_vec(),
                        begins,
                    });
                }
                used
            }
        },
        (None, true) => return Err(wrong_field("`instead` is for a track, in `to`").into()),
        (to, false) => sounds::add_sound(draft, ready, of, to),
    };
    let track = track.map_err(not_added)?;
    Ok(Made::One(track))
}

/// The saved rack that this window brought. Gives the new rack.
fn add_saved(doing: &mut Doing, saved: u64, to: Option<Id>, instead: bool) -> Result<Made, No> {
    let no = |why, wrong: &str, fix| {
        Err(No::Here(sounds::Not {
            why,
            id: None,
            name: None,
            wrong: wrong.into(),
            fix,
        }))
    };
    if instead && to.is_none() {
        return Err(wrong_field("`instead` is for a track, in `to`").into());
    }
    // What it was measured against is the sound of one track.
    let its = to.filter(|_| instead);
    let brought = match &doing.brought {
        Some(Brought::Rack(one))
            if one.number == saved && one.instead.map(|its| its.track) == its =>
        {
            one.clone()
        }
        _ => {
            return no(
                Why::NotThere,
                "that rack isn't here any more",
                "Add it again",
            );
        }
    };
    doing.uses_file = true;
    let (rack, lower) = sounds::add_saved(&mut doing.draft, &brought, to).map_err(not_added)?;
    turned_down(doing, rack, lower);
    Ok(Made::One(rack))
}

fn not_added(no: NotAdded) -> No {
    match no {
        NotAdded::Song(refusal) => No::Song(refusal),
        NotAdded::Here(not) => No::Here(not),
    }
}

/// One node, in a track or a box, or right after a node.
fn add_node(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let is = fields.text("is")?;
    let place = place(fields)?;
    let node = sounds::add_node(&mut doing.draft, &is, place).map_err(not_added)?;
    Ok(Made::One(node))
}

/// Where a node or a rack goes: `in` a track, a box or a rack, or `after` a node or a rack.
fn place(fields: &mut Fields) -> Result<Place, Wrong> {
    let into = fields.may("in", |fields, field| fields.id(field))?;
    let after = fields.may("after", |fields, field| fields.id(field))?;
    match (into, after) {
        (Some(into), None) if matches!(into.kind(), Kind::Track | Kind::Node | Kind::Rack) => {
            Ok(Place::In(into))
        }
        (None, Some(after)) => Ok(Place::After(after)),
        _ => Err(wrong_field(
            "it takes `in`, a track, a Notes box or a rack, or `after`, a device or a rack",
        )),
    }
}

fn swap_node(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (node, is) = (fields.id("id")?, fields.text("is")?);
    sounds::swap_node(&mut doing.draft, node, &is).map_err(not_added)?;
    Ok(Made::Nothing)
}

fn copy_track(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let track = fields.id("id")?;
    let name = fields.may("name", |fields, field| fields.text(field))?;
    let records = doing.draft.records();
    // Of one that isn't there the copying is refused.
    let name = name.or_else(|| records.name(track).map(String::from));
    let copy = CopyTrack {
        track,
        name: records.free_name(Id::SONG, &name.unwrap_or_default()),
        colour: fields.may("colour", |fields, field| fields.whole(field))?,
    };
    Ok(Made::One(doing.draft.copy_track(copy)?))
}

/// A node, with the sound on either side of it joined up. Removing its record alone would leave what's before it unheard.
fn take_out(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let node = fields.id("id")?;
    if node.kind() != Kind::Node {
        return Err(wrong_field("`id` is a node").into());
    }
    // The song itself would let one of a track's own go, and agents are told the same as here.
    if doing.draft.records().value(node, "own").is_some() {
        return Err(No::Here(sounds::Not {
            why: Why::NotAllowed,
            id: Some(node),
            name: doing.draft.records().name(node).map(String::from),
            wrong: "Every track keeps its level".into(),
            fix: "Set its level or mute it, or remove the whole track",
        }));
    }
    doing.draft.take_out(node)?;
    Ok(Made::Nothing)
}

/// A node again: an effect right after the first one, and anything else beside it. Or last `in` a rack of its own track: on
/// another one a box would come in beside the sound there at full level, which `move_node` looks after.
fn copy_node(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let node = fields.id("id")?;
    let rack = fields.may("in", |fields, field| fields.id(field))?;
    if rack.is_some_and(|rack| rack.kind() != Kind::Rack) {
        return Err(wrong_field("`in` is a rack").into());
    }
    let records = doing.draft.records();
    // Of one that isn't there the copying is refused.
    let elsewhere = rack.filter(|rack| {
        let there = records.get(*rack).is_some() && records.get(node).is_some();
        there && records.track_of(*rack) != records.track_of(node)
    });
    if let Some(rack) = elsewhere {
        return Err(No::Here(sounds::Not {
            why: Why::NotAllowed,
            id: Some(rack),
            name: records.name(rack).map(String::from),
            wrong: "a copy goes in a rack on its own track".into(),
            fix: "Copy it where it is, then move the copy there",
        }));
    }
    let record = records.get(node);
    let holder = record.and_then(|record| record.owner()).unwrap_or(node);
    let is = record.and_then(|record| record.get("is")?.text());
    let is_effect = is
        .and_then(|is| records.nodes().get(is))
        .is_some_and(|info| info.gives_sound && info.takes_sound());
    // Of one that isn't there the copying is refused.
    let name = records.name(node).unwrap_or_default();
    let copy = CopyNode {
        node,
        place: match (rack, is_effect) {
            (Some(rack), _) => Place::In(rack),
            (None, true) => Place::After(node),
            (None, false) => Place::In(holder),
        },
        name: records.free_name(holder, name),
        // Only for one that plays notes and isn't in a box, which a track doesn't have.
        box_name: records.free_name(holder, "Notes"),
    };
    Ok(Made::One(doing.draft.copy_node(copy)?.node))
}

/// Also to another track, where it gets the next free name if its own is taken.
fn move_node(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let node = fields.id("id")?;
    let place = place(fields)?;
    let lower = stage::move_node(&mut doing.draft, node, place, None)?.lower;
    turned_down(doing, node, lower);
    Ok(Made::Nothing)
}

/// Keeps by how much a Notes box or a rack was turned down where it came to, if it was.
fn turned_down(doing: &mut Doing, id: Id, lower: f64) {
    if lower <= 0.0 {
        return;
    }
    let mut all = doing.turned_down.iter_mut();
    match all.find(|(one, _)| *one == id) {
        // It was moved before in this edit. In whole tenths, as each is.
        Some((_, by)) => *by = ((*by + lower) * 10.0).round() / 10.0,
        None => doing.turned_down.push((id, lower)),
    }
}

/// A rack of these devices, which are next to each other on one track.
fn group(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let nodes = fields.ids("nodes")?;
    let name = fields.may("name", |fields, field| fields.text(field))?;
    // Of one that isn't there the grouping is refused.
    let on = nodes.first().copied().unwrap_or(Id::SONG);
    let name = name.unwrap_or_else(|| "Rack".into());
    let name = doing.draft.records().free_name(on, &name);
    Ok(Made::One(doing.draft.group(&nodes, &name)?))
}

fn ungroup(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    doing.draft.ungroup(fields.id("id")?)?;
    Ok(Made::Nothing)
}

fn switch_rack(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (rack, on) = (fields.id("id")?, fields.read("on", Json::as_bool)?);
    doing.draft.switch_rack(rack, on)?;
    Ok(Made::Nothing)
}

/// A macro that moves nothing yet, in a rack.
fn add_macro(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let rack = fields.id("in")?;
    let name = fields.may("name", |fields, field| fields.text(field))?;
    let name = name.unwrap_or_else(|| "Macro".into());
    let name = doing.draft.records().free_name(rack, &name);
    Ok(Made::One(doing.draft.add_macro(rack, &name)?))
}

fn take_out_rack(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    doing.draft.take_out_rack(fields.id("id")?)?;
    Ok(Made::Nothing)
}

/// A rack with all that's in it. `stage` looks after its names and how loud it is where it comes to.
fn move_rack(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let rack = fields.id("id")?;
    let place = place(fields)?;
    let lower = stage::move_rack(&mut doing.draft, rack, place)?.lower;
    turned_down(doing, rack, lower);
    Ok(Made::Nothing)
}

/// A rack again: right after the first one, or `in` a track or `after` a device or a rack.
fn copy_rack(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let rack = fields.id("id")?;
    let says_where = fields.said.contains_key("in") || fields.said.contains_key("after");
    let place = match says_where {
        true => place(fields)?,
        false => Place::After(rack),
    };
    let name = fields.may("name", |fields, field| fields.text(field))?;
    let (Place::In(on) | Place::After(on)) = place;
    let name = name.map(|name| doing.draft.records().free_name(on, &name));
    let (copy, came) = stage::copy_rack(&mut doing.draft, rack, place, name.as_deref())?;
    turned_down(doing, copy, came.lower);
    Ok(Made::One(copy))
}

fn reorder(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let id = fields.id("id")?;
    let place = fields.need("place")?;
    let place = match place.as_str() {
        Some("first") => Order::First,
        Some("last") => Order::Last,
        _ => fields.inside("place", place, |place| Ok(Order::After(place.id("after")?)))?,
    };
    doing.draft.reorder(id, place)?;
    Ok(Made::Nothing)
}

fn put_notes(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (clip, notes) = (fields.id("in")?, fields.each("notes", note)?);
    doing.draft.put_notes(clip, notes)?;
    Ok(Made::Nothing)
}

fn move_notes(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let moves = fields.each("moves", |one| {
        Ok(MoveNote {
            id: one.id("id")?,
            at: one.time("at")?,
            pitch: one.whole("pitch")?,
        })
    })?;
    doing.draft.move_notes(&moves)?;
    Ok(Made::Nothing)
}

fn move_row(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let settings = fields.each("settings", |one| Ok((one.id("id")?, one.text("field")?)))?;
    let to = fields.whole("to")?;
    doing.draft.move_row(MoveRow { settings, to })?;
    Ok(Made::Nothing)
}

/// Which notes: all of the clip's, those that start in a stretch of it, or the ones that are named.
fn which(fields: &mut Fields) -> Result<Which, Wrong> {
    let chosen = fields.may("notes", |fields, field| fields.ids(field))?;
    let from = fields.may("from", |fields, field| fields.time(field))?;
    let until = fields.may("until", |fields, field| fields.time(field))?;
    match (chosen, from, until) {
        (None, None, None) => Ok(Which::All),
        (Some(notes), None, None) => Ok(Which::Chosen(notes)),
        (None, Some(from), Some(until)) => Ok(Which::Stretch(from, until)),
        _ => Err(wrong_field(
            "it takes `notes`, or `from` and `until`, or neither",
        )),
    }
}

/// A tool says itself what it can be set to, so here it's only made into the sort of value that goes there.
fn tool_setting(tool: &'static NoteTool, name: &str, to: &Json) -> Option<(&'static str, Value)> {
    let setting = tool.setting(name)?;
    let value = match setting.holds {
        Hold::Whole { .. } => to.as_i64()?.into(),
        Hold::Number { .. } => to.as_f64()?.into(),
        Hold::Switch => to.as_bool()?.into(),
        _ => to.as_str()?.into(),
    };
    Some((setting.id, value))
}

fn shape(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let clip = fields.id("in")?;
    let tool = fields.text("tool")?;
    let Some(tool) = NoteTool::find(&tool) else {
        return Err(wrong_field(format!("there's no note tool \"{tool}\"")).into());
    };
    let mut settings = vec![];
    for (name, to) in fields.settings("with")? {
        let Some(one) = tool_setting(tool, &name, &to) else {
            let what = format!("`{name}` of {} can't be {to}", tool.name);
            return Err(wrong_field(what).into());
        };
        settings.push(one);
    }
    let which = which(fields)?;
    let shaped = stage::shape(&mut doing.draft, clip, &which, tool, &settings);
    let shaped = shaped.map_err(|no| match no {
        NotShaped::Song(refusal) => No::Song(refusal),
        NotShaped::Tool(no) => {
            let fix = match no {
                ToolRefusal::NoNotes => "Choose some notes, or another part of the clip",
                ToolRefusal::OutOfRange { .. } => "Move them less far, or choose other notes",
                _ => "app/link/messages.ts says what each action has",
            };
            let said = no.to_string();
            let said = said.trim_end_matches(" Nothing was changed.");
            let wrong = said.trim_end_matches('.').to_string();
            Wrong { wrong, fix }.into()
        }
    })?;
    doing.shaped += shaped.given;
    if doing.shaped > MOST_SHAPED {
        let wrong = format!(
            "that's {} notes for note tools in one go, and {MOST_SHAPED} is the most",
            doing.shaped
        );
        let fix = "Choose fewer notes, and do the rest after that";
        return Err(Wrong { wrong, fix }.into());
    }
    Ok(Made::Nothing)
}

/// Which curve: `in` is the clip, and without it it's the song's own.
fn curve(fields: &mut Fields) -> Result<CurveOf, Wrong> {
    Ok(CurveOf {
        node: fields.id("node")?,
        setting: fields.text("setting")?,
        clip: fields.may("in", |fields, field| fields.id(field))?,
    })
}

fn made(curve: Option<Id>) -> Made {
    curve.map_or(Made::Nothing, Made::One)
}

fn put_points(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let put = PutPoints {
        of: curve(fields)?,
        points: fields.each("points", point)?,
        jump: fields.is_on("jump")?,
    };
    Ok(made(doing.draft.put_points(put)?))
}

fn move_points(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let moves = fields.each("moves", |one| {
        let holds = one.need("value")?;
        Ok(MovePoint {
            id: one.id("id")?,
            at: one.time("at")?,
            value: value(Id::new(Kind::Point, 0), "value", holds, one.new)?,
        })
    })?;
    let jump = fields.is_on("jump")?;
    doing.draft.move_points(&moves, jump)?;
    Ok(Made::Nothing)
}

fn remove_points(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let ids = fields.ids("ids")?;
    doing.draft.remove_points(&ids)?;
    Ok(Made::Nothing)
}

fn replace_stretch(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let of = curve(fields)?;
    let goes_on = fields.is_on("goes_on")?;
    let group = doing.group;
    let change = ReplaceStretch {
        of: of.clone(),
        from: fields.time("from")?,
        until: fields.time("until")?,
        points: fields.each("points", point)?,
        within: fields.may("within", |fields, field| {
            fields.read(field, |within| {
                within.as_f64().filter(|x| (0.0..=1.0).contains(x))
            })
        })?,
        ends: match goes_on {
            true => Ends::GoesOn { group },
            false => Ends::AsBefore,
        },
    };
    let done = doing.draft.replace_stretch(change)?;
    if goes_on && !done.goes_on && done.curve.is_some() {
        doing.came_back.push((of.node, of.setting));
    }
    Ok(made(done.curve))
}

/// The node's name is what it gets if one has to be added.
fn hold_switch(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let track = fields.id("in")?;
    let name = fields.text("name")?;
    let mut with = vec![];
    for (setting, holds) in fields.settings("with")? {
        // As a point has it: what each setting takes is only known once there's a node.
        let holds = value(Id::new(Kind::Point, 0), "value", holds, fields.new)?;
        with.push((setting, holds));
    }
    let hold = HoldSwitch {
        track,
        node: fields.may("node", |fields, field| fields.id(field))?,
        is: fields.text("is")?,
        name: doing.draft.records().free_name(track, &name),
        switch: fields.text("switch")?,
        with,
        from: fields.time("from")?,
        until: fields.time("until")?,
    };
    Ok(Made::One(doing.draft.hold_switch(hold)?.node))
}

/// `with` has the names of what else is set while it's held.
fn switch(fields: &mut Fields) -> Result<Switched, Wrong> {
    let with = fields.may("with", |fields, field| {
        fields.read(field, |all| {
            let all = all.as_array()?.iter();
            all.map(|name| name.as_str().map(String::from)).collect()
        })
    })?;
    Ok(Switched {
        node: fields.id("node")?,
        switch: fields.text("switch")?,
        with: with.unwrap_or_default(),
    })
}

fn switched(fields: &mut Fields) -> Result<(Switched, Ticks, Ticks), Wrong> {
    let of = switch(fields)?;
    Ok((of, fields.time("from")?, fields.time("until")?))
}

fn let_go(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (of, from, until) = switched(fields)?;
    doing.draft.let_go(&of, from, until)?;
    Ok(Made::Nothing)
}

fn move_held(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (of, from, until) = switched(fields)?;
    let to = fields.time("to")?;
    doing.draft.move_held(&of, from, until, to)?;
    Ok(Made::Nothing)
}

fn resize_held(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let (of, from, until) = switched(fields)?;
    let to = fields.need("to")?;
    let to = fields.inside("to", to, |to| Ok((to.time("from")?, to.time("until")?)))?;
    doing.draft.resize_held(&of, (from, until), to)?;
    Ok(Made::Nothing)
}

/// Anywhere in what's held, so it says where and not which stretch.
fn cut_held(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let of = Switched {
        node: fields.id("node")?,
        switch: fields.text("switch")?,
        with: vec![],
    };
    let at = fields.time("at")?;
    doing.draft.cut_held(&of, at)?;
    Ok(Made::Nothing)
}
