//! The larger actions a step of an edit can ask for, such as `{"do": "move_clips", …}`. What each comes to is worked out by the
//! song: here is only which fields it has. They have the names of the functions of [`SongDraft`], and messages.ts lists them.
use crate::steps::{MadeUp, Wrong, find, value, wrong};
use serde_json::{Map, Value as Json};
use song::{
    AddTrack, ClipAt, CopyBars, CopyTrack, Id, Kind, LONGEST, NewClip, NewCurve, NewNote, Order,
    Refusal, RowAt, SongDraft, Timed,
};
use time::Ticks;

/// Why an action wasn't done: it couldn't be read, or the song refused it.
pub enum No {
    Wrong(Wrong),
    Song(Refusal),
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
}

/// What an action made that a window may want to name.
pub enum Made {
    Nothing,
    One(Id),
    /// In the order they were asked for.
    Several(Vec<Id>),
}

type Does = fn(&mut Fields, &mut Doing) -> Result<Made, No>;

const ACTIONS: [(&str, Does); 12] = [
    ("put_mark", put_mark),
    ("move_marks", move_marks),
    ("put_clip", put_clip),
    ("move_clips", move_clips),
    ("copy_clips", copy_clips),
    ("trim_clip", trim_clip),
    ("split_clip", split_clip),
    ("clear", clear),
    ("copy_bars", copy_bars),
    ("add_track", add_track),
    ("copy_track", copy_track),
    ("reorder", reorder),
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
    let new = || draft.records().free_name(Id::SONG, "Row 1");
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

fn put_clip(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let notes = fields.each("notes", |note| {
        Ok(NewNote {
            at: note.time("at")?,
            pitch: note.whole("pitch")?,
            len: note.time("len")?,
            vel: note.whole("vel")?,
        })
    })?;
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

fn clear(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let tracks = fields.ids("tracks")?;
    let (from, until) = (fields.time("from")?, fields.time("until")?);
    doing.draft.clear(&tracks, from, until)?;
    Ok(Made::Nothing)
}

/// Nobody can say before how many clips it makes, so they get no names. The outcome has each one and its copy.
fn copy_bars(fields: &mut Fields, doing: &mut Doing) -> Result<Made, No> {
    let copy = CopyBars {
        tracks: fields.ids("tracks")?,
        from: fields.time("from")?,
        until: fields.time("until")?,
        to: fields.time("to")?,
    };
    doing.draft.copy_bars(copy)?;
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
