//! A sound that comes with dawai, in a file of its own. A first line says what it is, and then come its nodes, entries and
//! cables, written as in a song's own file.
//!
//! ```text
//! {"dawai":"sound","version":1,"name":"Hum","sort":"instrument","short":"Low and plain","about":"One tone.","words":["bass"]}
//! {"id":"n1","kind":"node","in":"t1","is":"tone","name":"Tone","on":true}
//! {"id":"w1","kind":"cable","from":"n1","to":"t1"}
//! ```
//!
//! `t1` is whichever track it goes on, and isn't in the file. [`SongDraft::put_sound`](crate::SongDraft::put_sound) puts it
//! there. Once it's in a song, nothing says that it came from here.
use super::VERSION;
use super::read::read_start;
use super::text::{Line, NotRead, Reader, as_text, put_record, read_record};
use crate::{AddTrack, By, Id, Kind, Nodes, Record, Refusal, Song, SongDraft, Who};
use std::collections::BTreeMap;
use std::sync::Arc;

/// See the top of this file. A new song has taken it, so it's right for the nodes there are.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// What its file is called.
    pub id: String,
    pub name: String,
    pub sort: SoundSort,
    /// A few words, for a list.
    pub short: String,
    /// One sentence.
    pub about: String,
    /// To find it by, beside what's in all of those.
    pub words: Vec<String>,
    records: Vec<(Id, Record)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundSort {
    Instrument,
    Drum,
}

impl SoundSort {
    /// As it's written.
    pub fn word(self) -> &'static str {
        match self {
            SoundSort::Instrument => "instrument",
            SoundSort::Drum => "drum",
        }
    }
}

impl Sound {
    /// The track it goes on, as its records name it.
    pub(crate) const TRACK: Id = Id::new(Kind::Track, 1);

    /// Reads a whole file. What's wrong with it says which line it's in.
    pub fn read(id: &str, text: &str, nodes: &Arc<Nodes>) -> Result<Sound, String> {
        let at = |line: usize, why: String| format!("line {}: {why}", line + 1);
        let lines = text.lines().enumerate();
        let mut lines = lines.filter(|(_, line)| !line.trim().is_empty());
        let (n, first) = lines.next().ok_or("there's nothing in it")?;
        let mut sound = Sound::read_first(id, first).map_err(|why| at(n, why.into()))?;
        let reader = Reader::new(nodes);
        let mut found = vec![];
        for (n, line) in lines {
            let one = read_record(&reader, line.as_bytes());
            let one = one.map_err(|why| at(n, why.into()))?;
            let kind = one.0.kind();
            if ![Kind::Node, Kind::Entry, Kind::Cable].contains(&kind) {
                let kind = kind.with_article();
                return Err(at(n, format!("a sound can't have {kind} in it")));
            }
            sound.records.push(one);
            found.push(n);
        }
        let fits = fits(&sound.name, nodes, |draft, track, ids| {
            draft.put_records(&sound.records, track, ids)
        });
        fits.map_err(|(id, why)| {
            // The last of them, for one that's there twice.
            let line = sound.records.iter().rposition(|(one, _)| Some(*one) == id);
            line.map_or(why.clone(), |line| at(found[line], why))
        })?;
        Ok(sound)
    }

    fn read_first(id: &str, line: &str) -> Result<Sound, NotRead> {
        let mut line: Line = read_start(line.as_bytes(), "sound")?;
        let sort = line.text("sort")?;
        let mut sorts = [SoundSort::Instrument, SoundSort::Drum].into_iter();
        let sound = Sound {
            id: id.into(),
            name: line.text("name")?,
            sort: sorts
                .find(|one| one.word() == sort)
                .ok_or_else(|| format!("\"sort\" is {sort:?}, and it can be instrument or drum"))?,
            short: line.text("short")?,
            about: line.text("about")?,
            words: line.each("words", as_text)?,
            records: vec![],
        };
        line.is_done()?;
        Ok(sound)
    }

    pub(crate) fn records(&self) -> &[(Id, Record)] {
        &self.records
    }

    /// The whole file, as [`Sound::read`] takes it.
    pub fn written(&self) -> String {
        let text = |text: &str| serde_json::Value::from(text).to_string();
        let words: Vec<String> = self.words.iter().map(|word| text(word)).collect();
        let first = format!(
            "{{\"dawai\":\"sound\",\"version\":{VERSION},\"name\":{},\"sort\":\"{}\",\"short\":{},\"about\":{},\"words\":[{}]}}\n",
            text(&self.name),
            self.sort.word(),
            text(&self.short),
            text(&self.about),
            words.join(","),
        );
        let mut out = first.into_bytes();
        for (id, record) in &self.records {
            put_record(&mut out, *id, record);
            out.push(b'\n');
        }
        String::from_utf8(out).expect("all of it is text")
    }

    /// One for the random edits, which may not be right.
    pub(crate) fn untried(records: Vec<(Id, Record)>) -> Sound {
        Sound {
            id: "random".into(),
            name: "Random".into(),
            sort: SoundSort::Instrument,
            short: String::new(),
            about: String::new(),
            words: vec![],
            records,
        }
    }
}

/// Whether a new song takes this on a track. If not, which of the file's records is wrong, if it's one of them. `put` says what
/// became what.
pub(super) fn fits(
    name: &str,
    nodes: &Arc<Nodes>,
    put: impl FnOnce(&mut SongDraft, Id, &mut BTreeMap<Id, Id>) -> Result<(), Refusal>,
) -> Result<(), (Option<Id>, String)> {
    let mut song = Song::new(nodes.clone());
    let mut draft = song.draft();
    let mut ids = BTreeMap::new();
    let track = draft.add_track(AddTrack {
        name: name.into(),
        ..AddTrack::default()
    });
    let put = track.and_then(|track| put(&mut draft, track, &mut ids));
    let steps = draft.done().0;
    let done = put.and_then(|()| song.edit(steps, By::new(&Who::new("p1"), 0, 1)));
    done.map(drop).map_err(|no| {
        // Once something is made, it's the song's own ids that are named.
        let here = no.id.and_then(|id| match ids.is_empty() {
            true => Some(id),
            false => ids.iter().find(|(_, new)| **new == id).map(|(id, _)| *id),
        });
        let field = no.field.map(|field| format!("{field}: "));
        let field = field.unwrap_or_default();
        (here, format!("{field}{}. {}", no.wrong, no.fix))
    })
}
