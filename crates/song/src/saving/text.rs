//! One record or one change as a line of text, and back again as exactly the same. A line is JSON.
//!
//! Nothing else has to be known to read a line: what a setting holds depends on its node, and that may have become
//! another since, or be gone. So each value says itself which sort it is. `800.0` is a number and `800` is a count. A
//! field of a record's own mostly holds one sort, which the table of kinds knows: there `2.5` can be a time and `"t3"` a
//! record. Anything else is written with its sort, such as `{"id":"a3"}` for the recording in a setting. That's also what
//! an edit needs that sets a field to something that isn't allowed, and then to something that is: the change has both.
//!
//! The window's connection writes with the same [`put_record`] and [`put_change`], and reads with [`read_field`].
use super::VERSION;
use super::{Because, CantOpen};
use crate::value::Field;
use crate::{
    By, Change, Fact, Group, Hold, Id, Kind, MovedBars, Nodes, People, Person, Record,
    SAMPLE_LISTS, Value, Who,
};
use serde_json::{Map, Value as Json};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use time::Ticks;

/// Why something couldn't be read.
#[derive(Debug)]
pub enum NotRead {
    /// It says something that this dawai doesn't know, and a newer one may.
    Newer(String),
    Damaged(String),
}

impl NotRead {
    fn at(self, id: Id, field: Field) -> NotRead {
        match self {
            NotRead::Newer(why) => NotRead::Newer(why),
            NotRead::Damaged(why) => NotRead::Damaged(format!("{id}.{field}: {why}")),
        }
    }
}

impl From<String> for NotRead {
    fn from(why: String) -> NotRead {
        NotRead::Damaged(why)
    }
}

impl From<NotRead> for CantOpen {
    fn from(not: NotRead) -> CantOpen {
        match not {
            NotRead::Newer(why) => CantOpen::new(Because::Newer, why),
            NotRead::Damaged(why) => CantOpen::damaged(why),
        }
    }
}

impl From<NotRead> for String {
    fn from(not: NotRead) -> String {
        let (NotRead::Newer(why) | NotRead::Damaged(why)) = not;
        why
    }
}

/// What a field holds nearly always, so it doesn't have to be said.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Usual {
    Time,
    Id,
    Number,
    /// Not a time or a record. A number and a count are told apart by the point.
    Plain,
}

fn usual(kind: Kind, field: Field) -> Usual {
    let own = kind.info().field(field.name).map(|info| info.holds);
    match own.filter(|_| !field.setting) {
        Some(Hold::Time { .. }) => Usual::Time,
        Some(Hold::Names(_) | Hold::NamesHolder(_)) => Usual::Id,
        Some(Hold::Number { .. } | Hold::Order) => Usual::Number,
        _ => Usual::Plain,
    }
}

const IN_MEMORY: &str = "memory takes everything";

fn put_text(out: &mut Vec<u8>, text: &str) {
    serde_json::to_writer(out, text).expect(IN_MEMORY);
}

macro_rules! put {
    ($out:expr, $($what:tt)*) => { write!($out, $($what)*).expect(IN_MEMORY) };
}

fn put_number(out: &mut Vec<u8>, x: f64) {
    serde_json::to_writer(out, &x).expect(IN_MEMORY);
}

fn put_value(out: &mut Vec<u8>, usual: Usual, value: &Value) {
    match (usual, value) {
        (Usual::Time, Value::Time(ticks)) if from_quarters(in_quarters(*ticks)) == *ticks => {
            put!(out, "{}", in_quarters(*ticks));
        }
        (Usual::Id, Value::Id(id)) => put!(out, "\"{id}\""),
        (Usual::Number | Usual::Plain, Value::Number(x)) if x.is_finite() => put_number(out, *x),
        (Usual::Plain, Value::Whole(n)) => put!(out, "{n}"),
        (Usual::Plain, Value::Text(text)) => put_text(out, text),
        (Usual::Plain, Value::Switch(on)) => put!(out, "{on}"),
        (_, Value::Time(ticks)) => put!(out, "{{\"ticks\":{}}}", ticks.0),
        (_, Value::Id(id)) => put!(out, "{{\"id\":\"{id}\"}}"),
        (_, Value::Whole(n)) => put!(out, "{{\"whole\":{n}}}"),
        (_, Value::Switch(on)) => put!(out, "{{\"switch\":{on}}}"),
        (_, Value::Text(text)) => {
            out.extend(b"{\"text\":");
            put_text(out, text);
            out.push(b'}');
        }
        (_, Value::Number(x)) => {
            out.extend(b"{\"number\":");
            match x.is_finite() {
                true => put_number(out, *x),
                false => put!(out, "\"{x}\""), // JSON has no such number
            }
            out.push(b'}');
        }
    }
}

/// Three decimals always read back as the same tick, in any song that's allowed.
fn in_quarters(ticks: Ticks) -> f64 {
    (ticks.quarters() * 1000.0).round() / 1000.0
}

fn from_quarters(quarters: f64) -> Ticks {
    Ticks::from_quarters(quarters)
}

fn read_value(usual: Usual, json: Json) -> Result<Value, NotRead> {
    let wrong = |json: &Json| Err(format!("{json} can't be there").into());
    Ok(match (usual, json) {
        (_, Json::Object(said)) => return Ok(read_said(said)?),
        (Usual::Time, Json::Number(n)) => match n.as_f64() {
            Some(quarters) => from_quarters(quarters).into(),
            None => return wrong(&Json::Number(n)),
        },
        (Usual::Id, Json::String(id)) => Value::Id(read_id(&id)?),
        // Some programs leave out the point.
        (Usual::Number, Json::Number(n)) => match n.as_f64() {
            Some(x) => x.into(),
            None => return wrong(&Json::Number(n)),
        },
        (Usual::Plain, Json::Number(n)) => match (n.as_i64(), n.as_f64()) {
            (Some(whole), _) => whole.into(),
            (None, Some(x)) if n.is_f64() => x.into(),
            _ => return wrong(&Json::Number(n)),
        },
        (Usual::Plain, Json::String(text)) => text.into(),
        (Usual::Plain, Json::Bool(on)) => on.into(),
        (_, json) => return wrong(&json),
    })
}

/// What's in a field of something someone wants to make or change. `named` knows the names they made up for things that
/// aren't there yet, which can stand wherever a record is named.
///
/// It doesn't look whether the field exists or may hold that: the song does, in words for whoever asked.
pub fn read_field(
    kind: Kind,
    field: &str,
    json: Json,
    named: impl Fn(&str) -> Option<Id>,
) -> Result<Value, String> {
    let usual = match kind.info().field(field) {
        Some(info) => usual(kind, Field::own(info.name)),
        None => Usual::Plain,
    };
    let made_up = match &json {
        Json::String(name) if usual == Usual::Id => Some(name),
        Json::Object(said) if said.len() == 1 => match said.get("id") {
            Some(Json::String(name)) => Some(name),
            _ => None,
        },
        _ => None,
    };
    if let Some(id) = made_up.and_then(|name| named(name)) {
        return Ok(id.into());
    }
    Ok(read_value(usual, json)?)
}

fn read_said(said: Map<String, Json>) -> Result<Value, String> {
    let mut each = said.iter();
    let (Some((sort, json)), None) = (each.next(), each.next()) else {
        return Err(format!("{} isn't a value", Json::Object(said)));
    };
    let value = match (sort.as_str(), json) {
        ("ticks", json) => json.as_i64().map(|n| Ticks(n).into()),
        ("whole", json) => json.as_i64().map(Value::from),
        ("number", Json::String(odd)) => odd.parse().map(Value::Number).ok(),
        ("number", json) => json.as_f64().map(Value::from),
        ("switch", json) => json.as_bool().map(Value::from),
        ("text", json) => json.as_str().map(Value::from),
        ("id", json) => json
            .as_str()
            .and_then(|id| Some(Value::Id(id.parse().ok()?))),
        _ => None,
    };
    value.ok_or_else(|| format!("{} isn't a value", Json::Object(said)))
}

/// Writes one record, without the end of the line.
pub fn put_record(out: &mut Vec<u8>, id: Id, record: &Record) {
    let kind = id.kind();
    put!(out, "{{\"id\":\"{id}\",\"kind\":\"{kind}\"");
    for info in kind.info().fields {
        let field = Field::own(info.name);
        if let Some(value) = record.at(field) {
            put!(out, ",\"{}\":", info.name);
            put_value(out, usual(kind, field), value);
        }
    }
    let settings = record.fields().filter(|(field, _)| field.setting);
    let mut before = ",\"set\":{";
    for (field, value) in settings {
        put!(out, "{before}");
        put_text(out, field.name);
        out.push(b':');
        put_value(out, Usual::Plain, value);
        before = ",";
    }
    out.extend(if before == "," { &b"}}"[..] } else { b"}" });
}

/// Reads lines. It knows which nodes there are, and what every setting is called, whichever node has it.
pub struct Reader {
    nodes: HashSet<&'static str>,
    settings: HashMap<&'static str, &'static str>,
}

impl Reader {
    pub fn new(nodes: &Nodes) -> Reader {
        let of_nodes = nodes.all().iter().flat_map(|node| {
            let lists = node.lists.iter().flat_map(|list| &list.values);
            node.settings.iter().chain(lists)
        });
        let of_samples = SAMPLE_LISTS.iter().flat_map(|list| &list.values);
        let all = of_nodes.chain(of_samples).map(|s| (s.id, s.id));
        Reader {
            nodes: nodes.all().iter().map(|node| node.id).collect(),
            settings: all.collect(),
        }
    }

    fn field(&self, kind: Kind, name: &str) -> Result<Field, NotRead> {
        let found = match name.strip_prefix("set.") {
            Some(name) => self.setting(name),
            None => kind.info().field(name).map(|info| Field::own(info.name)),
        };
        found.ok_or_else(|| unknown(&format!("a {kind} with {name:?}")))
    }

    fn setting(&self, name: &str) -> Option<Field> {
        self.settings.get(name).map(|name| Field::setting(name))
    }

    pub fn record(&self, json: Json) -> Result<(Id, Record), NotRead> {
        let mut json = Line::new(json)?;
        let kind = json.text("kind")?;
        if !crate::KINDS.iter().any(|info| info.name == kind) {
            return Err(unknown(&format!("a kind of thing called {kind:?}")));
        }
        let id = json.id("id")?;
        if id.kind().info().name != kind {
            return Err(format!("{id} isn't a {kind}").into());
        }
        let mut record = Record::default();
        for (name, value) in json.0 {
            match value {
                Json::Object(settings) if name == "set" => {
                    for (name, value) in settings {
                        let field = self.setting(&name);
                        let field = field.ok_or_else(|| unknown(&format!("a setting {name:?}")))?;
                        let value = read_value(Usual::Plain, value);
                        record.put(field, Some(value.map_err(|e| e.at(id, field))?));
                    }
                }
                value => {
                    let field = self.field(id.kind(), &name)?;
                    let value = read_value(usual(id.kind(), field), value);
                    record.put(field, Some(value.map_err(|e| e.at(id, field))?));
                }
            }
        }
        // Otherwise it's refused for what the song has to have, such as a track's own nodes.
        let is = record.get("is").and_then(Value::text);
        if let Some(is) = is.filter(|is| !self.nodes.contains(is)) {
            return Err(unknown(&format!("a device called {is:?}")));
        }
        Ok((id, record))
    }

    fn fact(&self, json: Json) -> Result<Fact, NotRead> {
        let mut json = Line::new(json)?;
        if let Some(record) = json.0.remove("made") {
            json.is_done()?;
            return self
                .record(record)
                .map(|(id, record)| Fact::Made(id, record));
        }
        if let Some(record) = json.0.remove("gone") {
            json.is_done()?;
            return self
                .record(record)
                .map(|(id, record)| Fact::Gone(id, record));
        }
        let id = json.id("set")?;
        let field = self.field(id.kind(), &json.text("field")?)?;
        let mut value = |name| {
            let value = json.0.remove(name);
            value
                .map(|value| read_value(usual(id.kind(), field), value))
                .transpose()
        };
        let (was, now) = (value("was")?, value("now")?);
        json.is_done()?;
        Ok(Fact::Set {
            id,
            field,
            was,
            now,
        })
    }

    /// The change, and the number of the one before it.
    pub fn change(&self, line: &[u8]) -> Result<(u64, Change), NotRead> {
        let mut json = Line::read(line)?;
        let after = json.number("after")?;
        let player = json.0.contains_key("player");
        let group = match json.0.remove("group") {
            None => None,
            Some(group) => {
                let mut group = Line::new(group)?;
                let read = Group {
                    first: group.number("first")?,
                    name: group.text("name")?.into(),
                    place: group.number("place")?,
                };
                group.is_done()?;
                Some(read)
            }
        };
        let ends = json.0.contains_key("ends");
        let moved_bars = json.0.contains_key("moved_bars");
        let change = Change {
            number: json.number("edit")?,
            by: By {
                who: Who::new(&json.text("who")?),
                player: player.then(|| json.id("player")).transpose()?,
                date: json.whole("date")?,
                bar: json.whole("bar")?,
                title: json.0.remove("called").map(as_text).transpose()?,
            },
            group,
            title: json.text("title")?,
            lines: json.each("lines", as_text)?,
            undoes: json.each("undoes", |n| {
                n.as_u64().ok_or_else(|| format!("{n} isn't a number"))
            })?,
            ends: ends.then(|| json.number("ends")).transpose()?,
            moved_bars: match moved_bars {
                true => json.each("moved_bars", read_moved_bars)?,
                false => vec![],
            },
            facts: json.each("did", |fact| self.fact(fact))?,
        };
        json.is_done()?;
        Ok((after, change))
    }
}

/// The number of the change before this line's, and its own. That's all that's read, so a line that has something newer in
/// it says them too. Only for those: what a damaged line says can't be trusted.
pub(super) fn read_place(line: &[u8]) -> Option<(u64, u64)> {
    let mut json = Line::read(line).ok()?;
    Some((json.number("after").ok()?, json.number("edit").ok()?))
}

/// What this dawai has never heard of is most likely from one that came later.
fn unknown(what: &str) -> NotRead {
    NotRead::Newer(format!(
        "it has {what}, which this dawai doesn't know. It may be from a newer one"
    ))
}

fn read_id(text: &str) -> Result<Id, NotRead> {
    text.parse().map_err(|why: String| {
        let letter = text.starts_with(|c: char| c.is_ascii_lowercase());
        // One that's made just as ours are, with a letter for a kind there isn't.
        let theirs = letter && text[1..].parse().is_ok_and(|n: u32| n > 0);
        match theirs
            && !crate::KINDS
                .iter()
                .any(|kind| text.starts_with(kind.letter))
        {
            true => unknown(&format!("a kind of thing with the id {text}")),
            false => why.into(),
        }
    })
}

pub(super) fn as_text(json: Json) -> Result<String, String> {
    match json {
        Json::String(text) => Ok(text),
        json => Err(format!("{json} isn't text")),
    }
}

/// One change, with the number of the one before it, so a missing piece is noticed.
pub fn put_change(out: &mut Vec<u8>, after: u64, change: &Change) {
    let by = &change.by;
    put!(
        out,
        "{{\"edit\":{},\"after\":{after},\"who\":",
        change.number
    );
    put_text(out, by.who.id());
    if let Some(player) = by.player {
        put!(out, ",\"player\":\"{player}\"");
    }
    put!(out, ",\"date\":{},\"bar\":{}", by.date, by.bar);
    if let Some(title) = &by.title {
        out.extend(b",\"called\":");
        put_text(out, title);
    }
    out.extend(b",\"title\":");
    put_text(out, &change.title);
    out.extend(b",\"lines\":");
    put_each(out, &change.lines, |out, line| put_text(out, line));
    if let Some(group) = &change.group {
        put!(out, ",\"group\":{{\"first\":{},\"name\":", group.first);
        put_text(out, &group.name);
        put!(out, ",\"place\":{}}}", group.place);
    }
    out.extend(b",\"undoes\":");
    put_each(out, &change.undoes, |out, n| put!(out, "{n}"));
    if let Some(first) = change.ends {
        put!(out, ",\"ends\":{first}");
    }
    if !change.moved_bars.is_empty() {
        out.extend(b",\"moved_bars\":");
        put_each(out, &change.moved_bars, put_moved_bars);
    }
    out.extend(b",\"did\":");
    put_each(out, &change.facts, put_fact);
    out.push(b'}');
}

fn put_each<T>(out: &mut Vec<u8>, all: &[T], put: impl Fn(&mut Vec<u8>, &T)) {
    out.push(b'[');
    for (n, one) in all.iter().enumerate() {
        if n > 0 {
            out.push(b',');
        }
        put(out, one);
    }
    out.push(b']');
}

/// The place and how far are times, as in a record.
fn put_moved_bars(out: &mut Vec<u8>, moved: &MovedBars) {
    out.extend(b"{\"at\":");
    put_value(out, Usual::Time, &moved.at.into());
    out.extend(b",\"by\":");
    put_value(out, Usual::Time, &moved.by.into());
    put!(out, ",\"bar\":{},\"bars\":{}}}", moved.bar, moved.bars);
}

fn read_moved_bars(json: Json) -> Result<MovedBars, NotRead> {
    let mut json = Line::new(json)?;
    let mut time = |name| {
        let holds = json.take(name)?;
        let time = read_value(Usual::Time, holds)?.time();
        time.ok_or_else(|| NotRead::Damaged(format!("{name:?} isn't a time")))
    };
    let (at, by) = (time("at")?, time("by")?);
    let (bar, bars) = (json.whole("bar")?, json.whole("bars")?);
    json.is_done()?;
    Ok(MovedBars { at, by, bar, bars })
}

fn put_fact(out: &mut Vec<u8>, fact: &Fact) {
    let (did, id, record) = match fact {
        Fact::Made(id, record) => ("made", id, record),
        Fact::Gone(id, record) => ("gone", id, record),
        Fact::Set {
            id,
            field,
            was,
            now,
        } => {
            put!(out, "{{\"set\":\"{id}\",\"field\":\"{field}\"");
            for (name, value) in [("was", was), ("now", now)] {
                if let Some(value) = value {
                    put!(out, ",\"{name}\":");
                    put_value(out, usual(id.kind(), *field), value);
                }
            }
            return out.push(b'}');
        }
    };
    put!(out, "{{\"{did}\":");
    put_record(out, *id, record);
    out.push(b'}');
}

/// Everyone, one a line.
pub(super) fn put_people(out: &mut Vec<u8>, people: &People) {
    put!(
        out,
        "{{\"dawai\":\"people\",\"version\":{VERSION},\"people\":"
    );
    put_each(out, people.all(), |out, person| {
        out.extend(b"\n{\"id\":");
        put_text(out, person.who.id());
        out.extend(b",\"name\":");
        put_text(out, &person.name);
        out.extend(b",\"before\":");
        put_each(out, &person.before, |out, name| put_text(out, name));
        match person.who.is_person() {
            true => out.extend(b",\"is\":\"person\"}"),
            false => put!(
                out,
                ",\"is\":\"agent\",\"not_seen\":{},\"unknown_up_to\":{}}}",
                person.not_seen,
                person.unknown_up_to
            ),
        }
    });
    out.extend(b"}\n");
}

pub(super) fn read_person(json: Json) -> Result<Person, NotRead> {
    let mut json = Line::new(json)?;
    let who = Who::new(&json.text("id")?);
    let is = json.text("is")?;
    let (not_seen, unknown_up_to) = match (&*is, who.is_person()) {
        ("person", true) => (0, 0),
        ("agent", false) => (json.number("not_seen")?, json.number("unknown_up_to")?),
        ("person" | "agent", _) => return Err(format!("{who} isn't a {is}'s id").into()),
        _ => return Err(unknown(&format!("someone who is a {is:?}"))),
    };
    let person = Person {
        name: json.text("name")?,
        before: json.each("before", as_text)?,
        not_seen,
        unknown_up_to,
        who,
    };
    json.is_done()?;
    Ok(person)
}

/// What's left to read of one line. Everything in it has to be read: what isn't known isn't passed over.
pub(super) struct Line(Map<String, Json>);

impl Line {
    pub fn read(line: &[u8]) -> Result<Line, String> {
        Line::new(serde_json::from_slice(line).map_err(|e| e.to_string())?)
    }

    fn new(json: Json) -> Result<Line, String> {
        match json {
            Json::Object(all) => Ok(Line(all)),
            json => Err(format!("{json} isn't between {{ and }}")),
        }
    }

    fn take(&mut self, name: &str) -> Result<Json, String> {
        let there = self.0.remove(name);
        there.ok_or_else(|| format!("there's no {name:?}"))
    }

    /// What's there only when it's needed.
    pub fn may_have(&mut self, name: &str) -> Option<Json> {
        self.0.remove(name)
    }

    pub fn number(&mut self, name: &str) -> Result<u64, String> {
        let n = self.take(name)?;
        let fits = n.as_u64().filter(|n| *n <= Id::LAST_NUMBER);
        fits.ok_or_else(|| format!("{name:?} can't be {n}"))
    }

    pub fn whole(&mut self, name: &str) -> Result<i64, String> {
        let n = self.take(name)?;
        n.as_i64().ok_or_else(|| format!("{name:?} can't be {n}"))
    }

    pub fn text(&mut self, name: &str) -> Result<String, String> {
        as_text(self.take(name)?)
    }

    fn id(&mut self, name: &str) -> Result<Id, NotRead> {
        read_id(&self.text(name)?)
    }

    pub fn each<T, E: From<String>>(
        &mut self,
        name: &str,
        read: impl FnMut(Json) -> Result<T, E>,
    ) -> Result<Vec<T>, E> {
        match self.take(name)? {
            Json::Array(all) => all.into_iter().map(read).collect(),
            json => Err(format!("{name:?} can't be {json}").into()),
        }
    }

    pub fn is_done(&self) -> Result<(), NotRead> {
        match self.0.keys().next() {
            Some(name) => Err(unknown(&format!("{name:?}"))),
            None => Ok(()),
        }
    }
}

/// Reads one record from a line of a song.
pub(super) fn read_record(reader: &Reader, line: &[u8]) -> Result<(Id, Record), NotRead> {
    reader.record(serde_json::from_slice(line).map_err(|e| e.to_string())?)
}
