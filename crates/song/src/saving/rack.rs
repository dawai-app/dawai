//! A rack that's kept for every song, in a file of its own. A first line says what it is, and then come the rack, its samples,
//! nodes, entries and cables, written as in a song's own file.
//!
//! ```text
//! {"dawai":"rack","version":1,"name":"Growl","records":4}
//! {"id":"k1","kind":"rack","in":"t1"}
//! {"id":"n1","kind":"node","in":"t1","is":"filter","name":"Filter","on":true,"rack":"k1"}
//! {"id":"w1","kind":"cable","from":"t1","to":"n1"}
//! {"id":"w2","kind":"cable","from":"n1","to":"t1"}
//! ```
//!
//! `t1` is whichever track it goes on, and isn't in the file. [`SavedRack::of`] makes one of a rack in a song, and
//! [`SongDraft::put_rack`](crate::SongDraft::put_rack) puts one in a song. "A saved rack" in plan/song-format.md has the rules.
use super::VERSION;
use super::read::read_start;
use super::sound::{Sound, fits};
use super::text::{Line, NotRead, Reader, as_text, put_record, read_record};
use crate::{Id, Kind, Nodes, Place, Record};
use std::sync::Arc;

/// See the top of this file.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedRack {
    pub name: String,
    /// What the agent was called that saved it. Nothing if a person did.
    pub by: Option<String>,
    records: Vec<(Id, Record)>,
}

impl SavedRack {
    /// The track it goes on, as its records name it.
    pub(crate) const TRACK: Id = Sound::TRACK;

    pub(crate) fn new(name: &str, by: Option<&str>, records: Vec<(Id, Record)>) -> SavedRack {
        SavedRack {
            name: name.into(),
            by: by.map(String::from),
            records,
        }
    }

    /// The rack, its samples with their slices, its nodes with all they hold, and the cables.
    pub fn records(&self) -> &[(Id, Record)] {
        &self.records
    }

    /// The fields that a song can have and a saved rack never does. If a later dawai needs one of them here, it raises the
    /// version, or this one would call its files damaged.
    pub(crate) fn never(kind: Kind) -> &'static [&'static str] {
        match kind {
            // Its name is in the first line, and nobody should find a silent one.
            Kind::Rack => &["name", "on"],
            Kind::Node => &["pinned", "x", "y"],
            _ => &[],
        }
    }

    /// Reads a whole file. It's right if a new song takes it. If not, it says which line is wrong, and whether that's because a
    /// newer dawai saved it.
    pub fn read(text: &str, nodes: &Arc<Nodes>) -> Result<SavedRack, NotRead> {
        let at = |line: usize, not: NotRead| {
            let told = |why| format!("line {}: {why}", line + 1);
            match not {
                NotRead::Newer(why) => NotRead::Newer(told(why)),
                NotRead::Damaged(why) => NotRead::Damaged(told(why)),
            }
        };
        let lines = text.lines().enumerate();
        let mut lines = lines.filter(|(_, line)| !line.trim().is_empty());
        let (first, line) = lines.next().ok_or("there's nothing in it".to_string())?;
        let (mut rack, count) = SavedRack::read_first(line).map_err(|not| at(first, not))?;
        let has_a_rack =
            |rack: &SavedRack| rack.records.iter().any(|(id, _)| id.kind() == Kind::Rack);
        let reader = Reader::new(nodes);
        let mut found = vec![];
        for (n, line) in lines {
            let one = read_record(&reader, line.as_bytes()).map_err(|not| at(n, not))?;
            can_be_here(&one, has_a_rack(&rack)).map_err(|why| at(n, why.into()))?;
            rack.records.push(one);
            found.push(n);
        }
        let wrong = |why: String| Err(at(first, why.into()));
        // Without its end it could still be right, only silent or without its knobs.
        if found.len() as u64 != count {
            let there = found.len();
            return wrong(format!("it should have {count} records, and has {there}"));
        }
        if !has_a_rack(&rack) {
            return wrong("there's no rack in it".into());
        }
        let fits = fits(&rack.name, nodes, |draft, track, ids| {
            let put = draft.put_rack_as(&rack.records, Place::In(track), &rack.name, ids);
            put.map(drop)
        });
        fits.map_err(|(id, why)| {
            // The last of them, for one that's there twice. What isn't about one of them is about the name.
            let line = rack.records.iter().rposition(|(one, _)| Some(*one) == id);
            at(line.map_or(first, |line| found[line]), why.into())
        })?;
        Ok(rack)
    }

    /// The first line, and how many records it says come after it.
    fn read_first(line: &str) -> Result<(SavedRack, u64), NotRead> {
        let mut line: Line = read_start(line.as_bytes(), "rack")?;
        let name = line.text("name")?;
        let by = line.may_have("by").map(as_text).transpose()?;
        let count = line.number("records")?;
        line.is_done()?;
        Ok((SavedRack::new(&name, by.as_deref(), vec![]), count))
    }

    /// The whole file, as [`SavedRack::read`] takes it.
    pub fn written(&self) -> String {
        let text = |text: &str| serde_json::Value::from(text).to_string();
        let by = self.by.as_ref().map(|by| format!(",\"by\":{}", text(by)));
        let first = format!(
            "{{\"dawai\":\"rack\",\"version\":{VERSION},\"name\":{}{},\"records\":{}}}\n",
            text(&self.name),
            by.unwrap_or_default(),
            self.records.len(),
        );
        let mut out = first.into_bytes();
        for (id, record) in &self.records {
            put_record(&mut out, *id, record);
            out.push(b'\n');
        }
        String::from_utf8(out).expect("all of it is text")
    }
}

/// What can be told of one record by itself. The song says the rest.
fn can_be_here((id, record): &(Id, Record), has_a_rack: bool) -> Result<(), String> {
    let kind = id.kind();
    match kind {
        Kind::Rack if has_a_rack => {
            return Err("this is a second rack, and a file has one".into());
        }
        Kind::Rack | Kind::Sample | Kind::Node | Kind::Entry | Kind::Cable => {}
        _ => {
            let kind = kind.with_article();
            return Err(format!("a saved rack can't have {kind} in it"));
        }
    }
    let mut never = SavedRack::never(kind).iter();
    if let Some(field) = never.find(|field| record.get(field).is_some()) {
        return Err(format!("a saved rack never has {field:?} here"));
    }
    let is_on_the_track = record.owner() == Some(SavedRack::TRACK);
    if kind == Kind::Node && is_on_the_track && record.get("rack").is_none() {
        return Err("it's on the track, but not in the rack".into());
    }
    Ok(())
}
