//! A sound to add to a song: one whole track, in a file of its own. A first line says what it is, and then come its
//! records, written as in a song's own file.
//!
//! ```text
//! {"dawai":"sound","version":1,"name":"Deep kick","sort":"drum","words":["sub"],"about":"A low kick."}
//! {"id":"t1","kind":"track"}
//! {"id":"n2","kind":"node","in":"t1","is":"in","own":true,"name":"In","on":true}
//! ```
//!
//! What a song gives a track itself isn't kept: its colour, its place among the others, and where its sound goes.
use super::VERSION;
use super::read::read_start;
use super::text::{NotRead, Reader, as_text, put_record, read_record};
use crate::actions::{Copies, moved};
use crate::{AddTrack, By, Id, Kind, Nodes, Record, Records, Song, Who, lookup};
use std::fmt;
use std::sync::Arc;

/// See the top of this file. However it was made, a new song has taken it: it's right for the nodes there are.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub about: AboutSound,
    records: Vec<(Id, Record)>,
}

/// What a sound's first line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutSound {
    pub name: String,
    pub sort: SoundSort,
    /// To find it by, beside what's in its name and in the line about it.
    pub words: Vec<String>,
    /// One sentence.
    pub about: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundSort {
    Instrument,
    Drum,
    /// Several nodes that sound goes through.
    Effect,
}

impl SoundSort {
    pub const ALL: [SoundSort; 3] = [SoundSort::Instrument, SoundSort::Drum, SoundSort::Effect];
}

impl fmt::Display for SoundSort {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            SoundSort::Instrument => "instrument",
            SoundSort::Drum => "drum",
            SoundSort::Effect => "effect",
        })
    }
}

impl AboutSound {
    fn read(line: &str) -> Result<AboutSound, NotRead> {
        let mut line = read_start(line.as_bytes(), "sound")?;
        let name = line.text("name")?;
        let sort = line.text("sort")?;
        let found = SoundSort::ALL.into_iter().find(|s| s.to_string() == sort);
        let sort = found.ok_or_else(|| {
            format!("\"sort\" is {sort:?}, and it can be instrument, drum or effect")
        })?;
        let about = AboutSound {
            name,
            sort,
            words: line.each("words", as_text)?,
            about: line.text("about")?,
        };
        line.is_done()?;
        Ok(about)
    }
}

impl Sound {
    /// Reads a whole file. What's wrong with it says which line it's in.
    pub fn read(text: &str, nodes: &Arc<Nodes>) -> Result<Sound, String> {
        let at = |line: usize, why: String| format!("line {}: {why}", line + 1);
        let lines = text.lines().enumerate();
        let mut lines = lines.filter(|(_, line)| !line.trim().is_empty());
        let (n, first) = lines.next().ok_or("there's nothing in it")?;
        let about = AboutSound::read(first).map_err(|why| at(n, why.into()))?;
        let reader = Reader::new(nodes);
        let (mut records, mut found) = (vec![], vec![]);
        for (n, line) in lines {
            let one = read_record(&reader, line.as_bytes());
            records.push(one.map_err(|why| at(n, why.into()))?);
            found.push(n);
        }
        let sound = Sound { about, records };
        sound.fits(nodes).map_err(|(id, why)| {
            // The last of them, for one that's there twice.
            let line = sound.records.iter().rposition(|(one, _)| Some(*one) == id);
            line.map_or(why.clone(), |line| at(found[line], why))
        })?;
        Ok(sound)
    }

    /// The sound of a track, without what plays it: no clips, no curves, and nothing that comes from outside the track. What
    /// it sends to other tracks isn't part of it either. Its records are numbered from 1.
    pub fn of(records: &Records, track: Id, about: AboutSound) -> Result<Sound, String> {
        let mut all = vec![track];
        let mut next = 0;
        while let Some(&holder) = all.get(next) {
            next += 1;
            for kind in [Kind::Node, Kind::Entry] {
                let named = records.naming_of(holder, kind);
                all.extend(named.filter(|id| {
                    let sends = lookup::node(records, *id).is_some_and(|node| node.only_sends_on);
                    let owner = records.get(*id).and_then(Record::owner);
                    owner == Some(holder) && !sends
                }));
            }
        }
        let cables = all.iter().flat_map(|id| records.cables_from(*id));
        let inside = cables.filter(|(_, cable)| {
            let to = cable.get("to").and_then(|to| to.id());
            to.is_some_and(|to| all.contains(&to))
        });
        let mut cables: Vec<Id> = inside.map(|(id, _)| id).collect();
        cables.sort();
        all.extend(cables);
        let numbers = all.iter().zip(1..);
        let ids: Copies = numbers
            .map(|(id, number)| (*id, Id::new(id.kind(), number)))
            .collect();
        let mut own = vec![];
        for id in all {
            let there = records.get(id).ok_or_else(|| format!("there's no {id}"))?;
            // Only recordings are named from here without being in it.
            let mut record = moved(there, &ids).ok_or_else(|| {
                let name = records.name(id).unwrap_or("something in it");
                format!("{name} plays a recording, and a sound can't have one yet")
            })?;
            if id == track {
                for field in ["name", "colour", "order"] {
                    record.put(crate::Field::own(field), None);
                }
            }
            own.push((ids[&id], record));
        }
        let sound = Sound {
            about,
            records: own,
        };
        sound.fits(records.nodes()).map_err(|(_, why)| why)?;
        Ok(sound)
    }

    pub(crate) fn records(&self) -> &[(Id, Record)] {
        &self.records
    }

    /// Whether a new song takes it. If not, which record is wrong, if it's one of them.
    fn fits(&self, nodes: &Arc<Nodes>) -> Result<(), (Option<Id>, String)> {
        for (id, _) in &self.records {
            let can = [Kind::Track, Kind::Node, Kind::Entry, Kind::Cable];
            if !can.contains(&id.kind()) {
                let why = format!("a sound can't have {} in it", id.kind().with_article());
                return Err((Some(*id), why));
            }
        }
        let mut song = Song::new(nodes.clone());
        let mut draft = song.draft();
        let add = AddTrack {
            name: self.about.name.clone(),
            ..AddTrack::default()
        };
        let mut ids = Copies::new();
        let done = draft.copy_track(&self.records, add, &mut ids);
        let steps = draft.done().0;
        let done = done.and_then(|_| song.edit(steps, By::new(&Who::new("p1"), 0, 1)));
        done.map(drop).map_err(|no| {
            let here = no.id.map(|id| {
                let copied = ids.iter().find(|(_, new)| **new == id);
                copied.map_or(id, |(copied, _)| *copied)
            });
            let field = no.field.map(|field| format!("{field}: "));
            let field = field.unwrap_or_default();
            (here, format!("{field}{}. {}", no.wrong, no.fix))
        })
    }

    /// The whole file, as [`Sound::read`] takes it.
    pub fn written(&self) -> String {
        let text = |text: &str| serde_json::Value::from(text).to_string();
        let words: Vec<String> = self.about.words.iter().map(|word| text(word)).collect();
        let mut out = format!(
            "{{\"dawai\":\"sound\",\"version\":{VERSION},\"name\":{},\"sort\":\"{}\",\"words\":[{}],\"about\":{}}}\n",
            text(&self.about.name),
            self.about.sort,
            words.join(","),
            text(&self.about.about),
        )
        .into_bytes();
        for (id, record) in &self.records {
            put_record(&mut out, *id, record);
            out.push(b'\n');
        }
        String::from_utf8(out).expect("all of it is text")
    }
}
