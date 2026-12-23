//! Copies records in from elsewhere, with new ids and no link back. So far it's a whole track: a ready-made sound.
use super::{AddTrack, SongDraft};
use crate::saving::Sound;
use crate::{Id, Kind, Part, Record, Refusal, Step, Value, Why};
use std::collections::BTreeMap;

/// Which of the records that are copied became which of the song's.
pub(crate) type Copies = BTreeMap<Id, Id>;

/// The record with what it names in the song. `None` while something it names isn't there yet.
pub(crate) fn moved(record: &Record, ids: &Copies) -> Option<Record> {
    let mut copy = record.clone();
    for (field, value) in record.fields() {
        if let Value::Id(named) = value {
            copy.put(field, Some((*ids.get(named)?).into()));
        }
    }
    Some(copy)
}

fn no(wrong: impl Into<String>, fix: &str, on: Id) -> Refusal {
    Refusal::new(wrong, fix).why(Why::NotAllowed).on(on)
}

/// Whether nothing is there twice, and nothing names what isn't among them.
fn stands_alone(records: &[(Id, Record)]) -> Result<(), Refusal> {
    let mut there = BTreeMap::new();
    for (id, record) in records {
        if there.insert(*id, record).is_some() {
            return Err(no("it's there twice", "Take one out", *id));
        }
    }
    for (id, record) in records {
        let outside = |(field, value): (_, &Value)| {
            let named = value.id().filter(|named| !there.contains_key(named))?;
            Some((field, named))
        };
        if let Some((field, named)) = record.fields().find_map(outside) {
            let wrong = format!("its {field} names {named}, which isn't copied with it");
            return Err(no(wrong, "Copy that too, or leave this out", *id));
        }
    }
    Ok(())
}

impl SongDraft<'_> {
    /// Adds a ready-made sound as a track of its own. Colour, order and name are for whoever adds it.
    pub fn add_sound(&mut self, sound: &Sound, add: AddTrack) -> Result<Id, Refusal> {
        self.copy_track(sound.records(), add, &mut Copies::new())
    }

    /// Copies one whole track in, with its own nodes. `ids` starts empty and says what became what, also of what was made
    /// before a refusal. A refusal is on one of the records that are copied while `ids` is empty, and later on one of the
    /// song's.
    pub(crate) fn copy_track(
        &mut self,
        records: &[(Id, Record)],
        add: AddTrack,
        ids: &mut Copies,
    ) -> Result<Id, Refusal> {
        self.whole(|draft| draft.copy_track_in(records, add, ids))
    }

    fn copy_track_in(
        &mut self,
        records: &[(Id, Record)],
        add: AddTrack,
        ids: &mut Copies,
    ) -> Result<Id, Refusal> {
        stands_alone(records)?;
        let mut tracks = records.iter().filter(|(id, _)| id.kind() == Kind::Track);
        let Some((from, _)) = tracks.next() else {
            return Err(Refusal::new("there's no track in it", "Copy a whole track"));
        };
        if let Some((more, _)) = tracks.next() {
            return Err(no("it's a second track", "Copy one at a time", *more));
        }
        let parts = self.own_parts(records, *from)?;

        let track = self.add_track(add)?;
        ids.insert(*from, track);
        for (part, id) in &parts {
            let own = self.own(track, *part);
            ids.insert(*id, own.expect("a new track has its own nodes"));
        }
        self.match_own_cables(records, ids)?;
        self.make_the_rest(records, ids)?;
        // Last, because what they're set to may only be there now.
        for (id, record) in records {
            let not_its = match id.kind() {
                Kind::Track => ["name", "colour", "order"],
                _ if parts.iter().any(|(_, own)| own == id) => ["in", "is", "own"],
                _ => continue,
            };
            let record = moved(record, ids).expect("all of it is there");
            for (field, value) in record.fields() {
                if !not_its.iter().any(|name| field.is(name)) {
                    self.step(Step::set(ids[id], field.to_string(), value.clone()))?;
                }
            }
        }
        Ok(track)
    }

    /// The nodes every track has, among what's copied: each of them once, and nothing else that says it's one.
    fn own_parts(&self, records: &[(Id, Record)], track: Id) -> Result<Vec<(Part, Id)>, Refusal> {
        let mut found: Vec<(Part, Id)> = vec![];
        for (id, record) in records {
            if record.get("own").is_none() {
                continue;
            }
            let is = record.get("is").and_then(Value::text);
            let part = is.and_then(|is| self.records().nodes().part(is));
            match part.filter(|_| record.owner() == Some(track)) {
                Some(part) if found.iter().all(|(there, _)| *there != part) => {
                    found.push((part, *id));
                }
                _ => {
                    let wrong = "it isn't one of the nodes its track always has";
                    return Err(no(wrong, "Leave \"own\" out", *id));
                }
            }
        }
        for (part, info) in self.records().nodes().parts() {
            if found.iter().all(|(there, _)| *there != part) {
                let wrong = format!("it has no \"{}\" of its own", info.id);
                return Err(no(wrong, "Copy the whole track", track));
            }
        }
        Ok(found)
    }

    /// A new track's own nodes are joined already. The cables that are also in the copy stay, and the others go.
    fn match_own_cables(
        &mut self,
        records: &[(Id, Record)],
        ids: &mut Copies,
    ) -> Result<(), Refusal> {
        let own: Vec<Id> = ids.values().copied().collect();
        let mut there = vec![];
        for id in own.iter().filter(|id| id.kind() == Kind::Node) {
            let cables = self.records().cables_from(*id);
            let inside = cables.filter(|(_, cable)| {
                let to = cable.get("to").and_then(Value::id);
                to.is_some_and(|to| own.contains(&to))
            });
            there.extend(inside.map(|(id, cable)| (id, cable.clone())));
        }
        for (cable, record) in there {
            let same = records.iter().find(|(id, copied)| {
                let is_new = id.kind() == Kind::Cable && !ids.contains_key(id);
                is_new && moved(copied, ids).as_ref() == Some(&record)
            });
            match same {
                Some((id, _)) => drop(ids.insert(*id, cable)),
                None => self.step(Step::Remove(cable))?,
            }
        }
        Ok(())
    }

    /// Makes each once everything it names is there.
    fn make_the_rest(&mut self, records: &[(Id, Record)], ids: &mut Copies) -> Result<(), Refusal> {
        let rest = records.iter().filter(|(id, _)| !ids.contains_key(id));
        let mut rest: Vec<&(Id, Record)> = rest.collect();
        while let Some((first, _)) = rest.first() {
            let before = rest.len();
            let mut later = vec![];
            for one in rest.iter().copied() {
                let (id, record) = one;
                let Some(record) = moved(record, ids) else {
                    later.push(one);
                    continue;
                };
                let new = self.new_id(id.kind());
                ids.insert(*id, new);
                let fields = record.fields();
                let fields = fields.map(|(field, value)| (field.to_string(), value.clone()));
                self.step(Step::make(new, fields))?;
            }
            if later.len() == before {
                // `ids` isn't empty any more, so this names it itself.
                let wrong = format!("{first} is inside itself");
                return Err(Refusal::new(wrong, "Put it on the track"));
            }
            rest = later;
        }
        Ok(())
    }
}
