//! Takes something away, and says what went with it.
use super::act::Act;
use super::ends::goes_to;
use super::from_draft;
use super::step::{Fields, needed, only, with_article};
use crate::Refusal;
use crate::about::{counted, few, info, listed};
use crate::look::values::Reading;
use song::{Id, Kind, SongDraft, Step};

pub fn remove(draft: &mut SongDraft, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "remove", &["remove"])?;
    let example = "Use {\"remove\": \"bass/filter\"}";
    let (id, says) = {
        let reading = Reading::of(draft.records());
        let names = &reading.names;
        let id = names.find(needed(fields, "remove", example)?)?.id;
        can_go(&reading, id)?;
        let says = match with(&reading, id) {
            with if with.is_empty() => format!("Removed {}", names.with_id(id)),
            with => format!("Removed {}, and with it {}", names.with_id(id), few(&with)),
        };
        let is_control = info(reading.song, id).is_some_and(|info| !info.gives_sound);
        let moved = if is_control {
            goes_to(&reading, id)
        } else {
            vec![]
        };
        let says = match &moved[..] {
            [] => says,
            some => format!("{says}. It moved {}", listed(some)),
        };
        (id, says)
    };
    from_draft(draft, |draft| match id.kind() {
        // The sound on either side of it is joined up.
        Kind::Node => draft.take_out(id),
        _ => draft.step(Step::Remove(id)),
    })?;
    Ok(Act::Said(says))
}

fn can_go(reading: &Reading, id: Id) -> Result<(), Refusal> {
    let name = reading.names.name(id);
    if id == Id::MAIN {
        let wrong = format!("{name} can't be removed, because every track ends there");
        return Err(Refusal::new(wrong, "Remove what's on it instead"));
    }
    match id.kind() {
        Kind::Track | Kind::Clip => Ok(()),
        Kind::Node => {
            let node = reading.song.get(id);
            let owner = node.and_then(|node| node.owner());
            if node.is_none_or(|node| node.get("own").is_none()) {
                return Ok(());
            }
            let track = owner.map_or("bass".into(), |track| {
                crate::places::plain(&reading.names.name(track))
            });
            let fix = format!("Set {track}.level or {track}.mute, or remove the whole track");
            Err(Refusal::new("Every track keeps its level", fix))
        }
        kind => {
            let wrong = format!("dawai can't remove {} yet", with_article(kind.info().name));
            Err(Refusal::new(wrong, super::step::THERE_IS))
        }
    }
}

/// `3 nodes`, `2 clips`: everything that goes along, by what an agent calls it.
fn with(reading: &Reading, id: Id) -> Vec<String> {
    let song = reading.song;
    let taken = song.taken_with(id);
    let is_own = |id: Id| song.get(id).is_some_and(|node| node.get("own").is_some());
    let count = |kind| {
        let all = taken.iter().filter(|one| **one != id && one.kind() == kind);
        all.filter(|one| !is_own(**one)).count()
    };
    let mut with = vec![];
    let sorts: &[_] = match id.kind() {
        Kind::Clip => &[(Kind::Note, "note")],
        _ => &[(Kind::Node, "node"), (Kind::Clip, "clip")],
    };
    for (kind, noun) in sorts {
        with.extend(
            Some(count(*kind))
                .filter(|n| *n > 0)
                .map(|n| counted(n, noun)),
        );
    }
    let curves = count(Kind::Curve);
    if curves > 0 {
        with.push(format!("the automation of {}", counted(curves, "setting")));
    }
    let players = count(Kind::Player);
    if players > 0 {
        with.push(counted(players, "player"));
    }
    with
}
