//! Takes something away, and says what went with it.
use super::act::Act;
use super::ends::goes_to;
use super::step::{Fields, needed, only, with_article};
use super::{Making, from_draft, marks, rack};
use crate::Refusal;
use crate::about::{counted, few, info, listed, shown_name, time_in};
use crate::look::values::Reading;
use song::{Id, Kind, Step};
use time::Ticks;

pub fn remove(draft: &mut Making, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "remove", &["remove"])?;
    let example = "Use {\"remove\": \"bass/filter\"}";
    let id = {
        let names = draft.reading().names;
        let asked = needed(fields, "remove", example)?;
        // Taking the wrong one away would do harm.
        if let Some((track, sections)) = names.track_and_sections(asked) {
            return Err(names.several(asked.trim(), &[&[track], &sections[..]].concat()));
        }
        names.find(asked)?.id
    };
    if id.kind() == Kind::Rack {
        return rack::remove(draft, id).map(Act::Said);
    }
    let (id, says) = {
        let reading = draft.reading();
        let names = &reading.names;
        can_go(&reading, id)?;
        if [Kind::Tempo, Kind::Signature].contains(&id.kind()) {
            (id, Act::Mark(marks::removed(&reading, id)))
        } else if id.kind() == Kind::Section {
            let name = shown_name(reading.song, id);
            let says = format!("Removed the section {name} ({id}). No clip was changed");
            (id, Act::Said(says))
        } else {
            // A rack goes with the last thing in it.
            let last_of = rack::rack_of(reading.song, id)
                .filter(|on| rack::members(reading.song, *on) == [id]);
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
            let says = match last_of {
                Some(rack) => format!(
                    "{says}. The rack {} had nothing else, so it's gone too",
                    names.name(rack)
                ),
                None => says,
            };
            (id, Act::Said(says))
        }
    };
    from_draft(draft, |draft| match id.kind() {
        // The sound on either side of it is joined up.
        Kind::Node => draft.take_out(id),
        _ => draft.step(Step::Remove(id)),
    })?;
    Ok(says)
}

fn can_go(reading: &Reading, id: Id) -> Result<(), Refusal> {
    let name = reading.names.name(id);
    if id == Id::MAIN {
        let wrong = format!("{name} can't be removed, because every track ends there");
        return Err(Refusal::new(wrong, "Remove what's on it instead"));
    }
    match id.kind() {
        // The song refuses a recording that's still played, and says by what.
        Kind::Track | Kind::Clip | Kind::Row | Kind::Section | Kind::Player | Kind::Sample => {
            Ok(())
        }
        kind @ (Kind::Tempo | Kind::Signature) => {
            if time_in(reading.song, id, "at") != Some(Ticks(0)) {
                return Ok(());
            }
            let (word, set) = match kind {
                Kind::Tempo => ("tempo", "\"song.tempo\": 120"),
                _ => ("signature", "\"song.signature\": \"4/4\""),
            };
            Err(Refusal::new(
                format!("The song always has a {word} at its start"),
                format!("Set it instead: {{\"set\": {{{set}}}}}"),
            ))
        }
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
pub fn with(reading: &Reading, id: Id) -> Vec<String> {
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
    with.extend(what_moved_it(count(Kind::Curve), count(Kind::Player)));
    with
}

/// `the automation of 2 settings`, `1 player`: what goes with a node because it only moves something there.
pub fn what_moved_it(curves: usize, players: usize) -> Vec<String> {
    let curves = (curves > 0).then(|| format!("the automation of {}", counted(curves, "setting")));
    let players = (players > 0).then(|| counted(players, "player"));
    curves.into_iter().chain(players).collect()
}
