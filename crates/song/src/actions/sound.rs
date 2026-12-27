//! Putting a sound that comes with dawai on a track. What's put there is a copy like anything a person makes, with no link
//! back.
use super::joining::Flow;
use super::{SongDraft, refuse};
use crate::saving::Sound;
use crate::{Id, Kind, Record, Refusal, Step, Value, Why};
use std::collections::BTreeMap;

/// Which of the sound's records became which of the song's.
type Copies = BTreeMap<Id, Id>;

/// Each after everything it names. Refused if something is there twice, or names what isn't there.
fn in_order(records: &[(Id, Record)]) -> Result<Vec<&(Id, Record)>, Refusal> {
    let no = |wrong: String, fix: &str, id| refuse(wrong, fix, Why::NotAllowed, id);
    let mut all = BTreeMap::new();
    for (id, record) in records {
        if all.insert(*id, record).is_some() {
            return no("it's there twice".into(), "Take one out", *id);
        }
    }
    for (id, record) in records {
        for (field, named) in record.fields().filter_map(|(f, to)| Some((f, to.id()?))) {
            // All that can be said of the track is that a node is on it, and that the sound comes out there.
            let can_be_the_track = match id.kind() {
                Kind::Node => field.is("in"),
                Kind::Cable => field.is("to"),
                _ => false,
            };
            if named == Sound::TRACK && can_be_the_track || all.contains_key(&named) {
                continue;
            }
            let wrong = format!("its {field} names {named}, which isn't in the sound");
            return no(wrong, "Name something that is", *id);
        }
        let goes_out = record.get("to") == Some(&Sound::TRACK.into());
        if goes_out && record.fields().count() > 2 {
            let wrong = "the way out of a sound only has \"from\" and \"to\"";
            return no(wrong.into(), "Leave out the rest", *id);
        }
    }
    let mut done = vec![];
    let mut there = vec![Sound::TRACK];
    let mut rest: Vec<&(Id, Record)> = records.iter().collect();
    while !rest.is_empty() {
        let is_ready = |(_, record): &&(Id, Record)| {
            let mut named = record.fields().filter_map(|(_, to)| to.id());
            named.all(|named| there.contains(&named))
        };
        let (ready, later): (Vec<_>, Vec<_>) = rest.iter().copied().partition(is_ready);
        if ready.is_empty() {
            return no("it's inside itself".into(), "Put it on t1", rest[0].0);
        }
        there.extend(ready.iter().map(|(id, _)| *id));
        done.extend(ready);
        rest = later;
    }
    Ok(done)
}

impl SongDraft<'_> {
    /// Puts a sound that comes with dawai on a track, beside whatever is there. It goes where [`add_node`](Self::add_node) would
    /// send a new source: through the effects that everything goes through.
    pub fn put_sound(&mut self, sound: &Sound, track: Id) -> Result<(), Refusal> {
        self.put_records(sound.records(), track, &mut BTreeMap::new())
    }

    /// `ids` starts empty, and says what became what, also of what was made before a refusal. A refusal is on one of `records`
    /// while it's empty, and later on something in the song.
    pub(crate) fn put_records(
        &mut self,
        records: &[(Id, Record)],
        track: Id,
        ids: &mut Copies,
    ) -> Result<(), Refusal> {
        self.whole(|draft| {
            if track.kind() != Kind::Track || draft.records().get(track).is_none() {
                let wrong = format!("there's no track {track}");
                return refuse(wrong, "Name a track that's there", Why::NotThere, track);
            }
            // Every sound has something in it that makes one.
            draft.takes_sources(track)?;
            let records = in_order(records)?;
            // Before anything is there, or the sound would be led by its own nodes.
            let way_out = Flow::new(draft.records(), track).for_a_source();
            for (id, record) in records {
                let new = draft.new_id(id.kind());
                ids.insert(*id, new);
                let from = record.get("from").and_then(Value::id);
                if let Some(from) = from
                    && record.get("to") == Some(&Sound::TRACK.into())
                {
                    draft.cable_as(new, ids[&from], way_out, track)?;
                    continue;
                }
                let copied = record.fields().map(|(field, to)| {
                    let to = match to {
                        Value::Id(Sound::TRACK) => track.into(),
                        Value::Id(named) => ids[named].into(),
                        Value::Text(name) if id.kind() == Kind::Node && field.is("name") => {
                            draft.records().free_name(track, name).into()
                        }
                        to => to.clone(),
                    };
                    (field.to_string(), to)
                });
                let copied: Vec<(String, Value)> = copied.collect();
                draft.step(Step::make(new, copied))?;
            }
            Ok(())
        })
    }
}
