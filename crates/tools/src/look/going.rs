//! What's gone from the song and still heard, because its removal waits. `look` says so, and answers when it's asked for by
//! name, with what `cue` can do with it.
use super::values::Reading;
use crate::about::info;
use crate::names::{Names, Of, Thing};
use crate::performed::{MOST_NAMES, together};
use song::{Fact, Id, Kind, Record};
use stage::Waiting;

/// A change that waits, and what it removes that's still heard.
struct Going<'a> {
    change: &'a Waiting,
    /// Without what goes with something else that's here.
    things: Vec<Id>,
}

/// In the order the changes were made.
fn all<'a>(reading: &'a Reading) -> Vec<Going<'a>> {
    let Some(room) = reading.room else {
        return vec![];
    };
    let (song, sound) = (reading.song, reading.sound);
    let is_going = |id: Id| song.get(id).is_none() && sound.get(id).is_some();
    let waiting = reading.waiting.iter();
    let mut all: Vec<Going> = waiting
        .filter(|one| !room.stage.is_settled(one.number))
        .filter_map(|change| {
            let facts = &room.stage.song().change(change.number)?.facts;
            let gone = facts.iter().filter_map(|fact| match fact {
                Fact::Gone(id, _) => Some(*id),
                _ => None,
            });
            let kinds = [Kind::Track, Kind::Player, Kind::Node];
            let things: Vec<Id> = gone
                .filter(|id| kinds.contains(&id.kind()) && is_going(*id))
                .filter(|id| !goes_with_another(reading, *id))
                .collect();
            (!things.is_empty()).then_some(Going { change, things })
        })
        .collect();
    all.sort_by_key(|one| one.change.number);
    all
}

/// Whether a track or a node that it's in, or that a player is on, goes too. Then only that one is named.
fn goes_with_another(reading: &Reading, id: Id) -> bool {
    let (song, sound) = (reading.song, reading.sound);
    let above = |id: Id| {
        let record = sound.get(id)?;
        match id.kind() {
            Kind::Player => record.get("on")?.id(),
            _ => record.owner(),
        }
    };
    let mut all = std::iter::successors(above(id), |id| above(*id));
    all.any(|id| {
        let is_named = matches!(id.kind(), Kind::Track | Kind::Node);
        is_named && song.get(id).is_none() && sound.get(id).is_some()
    })
}

/// `Bass is still heard, until Robin's #12 removes it at 20|1.`
fn sentence(reading: &Reading, names: &[String], change: &Waiting) -> String {
    let (is, it) = match names.len() {
        1 => ("is", "it"),
        _ => ("are", "them"),
    };
    // The bars that are sounding, because that's where it lands.
    let at = change.lands.map_or(String::new(), |place| {
        let bars = crate::places::Bars::of_song(reading.sound);
        format!(" at {}", bars.place(place.song))
    });
    let who = reading.room.map(|room| (room.name_of)(&change.who));
    let who = who.unwrap_or_default();
    let whose = match who.strip_suffix(" (you)") {
        Some(_) => "your".to_string(),
        None => format!("{who}'s"),
    };
    format!(
        "{} {is} still heard, until {whose} #{} removes {it}{at}.",
        together(names),
        change.number
    )
}

/// A line for each of the first few changes.
pub(super) fn lines(reading: &Reading) -> Vec<String> {
    let all = all(reading);
    let Some(room) = reading.room.filter(|_| !all.is_empty()) else {
        return vec![];
    };
    let names = Names::and_heard(room.stage);
    let mut lines: Vec<String> = all
        .iter()
        .take(MOST_NAMES)
        .map(|one| {
            let called: Vec<String> = one.things.iter().map(|id| names.name(*id)).collect();
            sentence(reading, &called, one.change)
        })
        .collect();
    match all.len().saturating_sub(MOST_NAMES) {
        0 => {}
        1 => lines.push("And 1 more change removes something that's still heard.".into()),
        more => lines.push(format!(
            "And {more} more changes remove something that's still heard."
        )),
    }
    lines
}

/// The answer for a name that the song doesn't have, but that what sounds does. Nothing if it isn't one of those.
pub(super) fn still_heard(reading: &Reading, asked: &str) -> Option<String> {
    let room = reading.room?;
    if reading.waiting.is_empty() {
        return None;
    }
    let Thing { id, part } = Names::new(reading.sound).find(asked).ok()?;
    let is_thing = [Kind::Track, Kind::Player, Kind::Node].contains(&id.kind());
    if !is_thing || reading.song.get(id).is_some() {
        return None;
    }
    // It can go with its track, so the change is asked what it removes, and not only what a line of `look` names.
    let removes = |one: &&Waiting| {
        let change = room.stage.song().change(one.number);
        let mut facts = change.into_iter().flat_map(|change| &change.facts);
        facts.any(|fact| matches!(fact, Fact::Gone(gone, _) if *gone == id))
    };
    let waiting = reading.waiting.iter().filter(removes);
    let change = waiting.max_by_key(|one| one.number)?;
    let names = Names::and_heard(room.stage);
    let (name, can) = match part {
        Some(Of::Setting(setting)) => (
            names.setting(id, setting),
            Some(
                "still takes its name for `back` or `automation_on`, and for `stop` to end a ramp"
                    .into(),
            ),
        ),
        _ => (names.name(id), what_cue_takes(reading, &names, id)),
    };
    let mut said = sentence(reading, std::slice::from_ref(&name), change);
    if let Some(can) = can {
        said += &format!(" Until then `cue` {can}.");
    }
    Some(said)
}

fn what_cue_takes(reading: &Reading, names: &Names, id: Id) -> Option<String> {
    let has_failed = reading
        .room
        .is_some_and(|room| room.failed.iter().any(|one| one.node == id));
    let of_its_own = match id.kind() {
        Kind::Track => {
            return Some(
                "still takes its name for `stop`, `solo`, `unsolo`, `back` and `automation_on`"
                    .into(),
            );
        }
        Kind::Player => return Some("still takes its name for `stop`".into()),
        _ => names.records_with(id).get(id).and_then(Record::owner) == Some(Id::SONG),
    };
    let has_settings = info(reading.sound, id).is_some_and(|info| !info.settings.is_empty());
    let mut can = if of_its_own {
        "still takes its name for `back` and `automation_on`, and for `stop` to end a ramp"
            .to_string()
    } else if has_settings {
        "still takes the names of its settings for `back` and `automation_on`, and for `stop` to end a ramp".to_string()
    } else if has_failed {
        return Some("still takes its name for `restart`".into());
    } else {
        return None;
    };
    if has_failed {
        can += match of_its_own {
            true => ", and for `restart`",
            false => ", and its own name for `restart`",
        };
    }
    Some(can)
}
