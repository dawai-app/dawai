//! The nodes every track has: where sound arrives, its mute, its level, and where it leaves. They're
//! made with the track and only go with it. A track can have other levels and mutes too, so its own say
//! that they are.
use super::apart::name;
use crate::lookup::track_part;
use crate::{Fact, Id, Kind, Record, Records, Refusal, Value};

/// A record on its own: only the right nodes can be a track's own, and those are always on.
pub(super) fn check_node(records: &Records, id: Id, record: &Record) -> Result<(), Refusal> {
    let part = track_part(records, record);
    let is = || record.get("is").map_or(String::new(), |is| is.to_string());
    if record.get("own").is_none() {
        if part.is_some_and(|part| part.only_a_tracks_own()) {
            let wrong = format!(
                "{} is only for a track's own devices, which are made with it",
                is()
            );
            return Err(Refusal::new(wrong, "Use the one the track has").at(id, "is"));
        }
        return Ok(());
    }
    let on_a_track = record.owner().is_some_and(|of| of.kind() == Kind::Track);
    if part.is_none() || !on_a_track {
        let wrong = format!("{} can't be a track's own device here", is());
        let fix = "Leave 'own' out: only the devices made with a track have it";
        return Err(Refusal::new(wrong, fix).at(id, "own"));
    }
    if record.get("on") == Some(&false.into()) {
        let fix = "Turn down its level, or mute it";
        return Err(Refusal::new("a track's own devices are always on", fix).at(id, "on"));
    }
    Ok(())
}

/// What this did leaves every track with its own nodes, and exactly those.
pub(super) fn check(records: &Records, fact: &Fact) -> Result<(), Refusal> {
    let stays = |id, track| {
        let wrong = format!(
            "it's one of the devices {} always has",
            name(records, track)
        );
        let fix = "Change its settings instead. It only goes when its track does";
        Refusal::new(wrong, fix).on(id)
    };
    match fact {
        Fact::Set { id, field, was, .. } if id.kind() == Kind::Node => {
            let Some(record) = records.get(*id).filter(|_| !field.setting) else {
                return Ok(());
            };
            let own = record.get("own").is_some();
            let refused = field.is("own") || own && (field.is("in") || field.is("is"));
            // The track it's a part of is the one it was on.
            let was_on = was.as_ref().and_then(Value::id).filter(|_| field.is("in"));
            match was_on.or(record.owner()).filter(|_| refused) {
                Some(track) if own => Err(stays(*id, track).at(*id, field)),
                Some(_) => {
                    let wrong = "'own' never changes";
                    let fix =
                        "Only the devices made with a track have it, for as long as it's there";
                    Err(Refusal::new(wrong, fix).at(*id, field))
                }
                None => Ok(()),
            }
        }
        // Unless the track has that very node again: a group that removed the track and was started again since can be undone in
        // one change.
        Fact::Gone(id, record) if record.get("own").is_some() => {
            let track = record.owner().filter(|track| records.get(*track).is_some());
            let has = |track: &Id| {
                let mut parts = records.nodes().parts();
                parts.any(|(part, _)| records.own_node(*track, part) == Some(*id))
            };
            let track = track.filter(|track| !has(track));
            track.map_or(Ok(()), |track| Err(stays(*id, track)))
        }
        Fact::Made(id, _) => has_all(records, *id),
        _ => Ok(()),
    }
}

/// A track has one of each, and none of them has another beside it.
pub(super) fn has_all(records: &Records, id: Id) -> Result<(), Refusal> {
    if id.kind() == Kind::Track && records.get(id).is_some() {
        for (part, info) in records.nodes().parts() {
            if records.own_node(id, part).is_none() {
                let wrong = format!("a track needs its own {:?}", info.id);
                let fix = "Make a track's own devices in the same edit, with 'own' on";
                return Err(Refusal::new(wrong, fix).on(id));
            }
        }
    }
    let own = records.get(id).filter(|r| r.get("own").is_some());
    let found = own.and_then(|r| Some((r.owner()?, track_part(records, r)?)));
    let Some((track, part)) = found else {
        return Ok(());
    };
    match records.places.own(track, part).find(|other| *other != id) {
        Some(other) => {
            let (track, part) = (name(records, track), part.name());
            let wrong = format!("{track} already has its own {part}: {other}");
            let refusal = Refusal::new(wrong, "Leave 'own' out to add another").at(id, "own");
            Err(refusal.about(records, vec![(other, vec![])]))
        }
        None => Ok(()),
    }
}
