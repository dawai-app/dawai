//! What the person has chosen in the window, so that an agent knows what "this" is. It's only told: nothing takes it, and it says
//! so each time, because an agent that reads it would otherwise take it for something to change.
use super::Room;
use super::values::Reading;
use crate::about::{counted, shortened, shown_name, time_in};
use crate::places::Bars;
use song::{Id, Kind, Record};
use stage::bars_in_words;
use std::time::Duration;
use time::Ticks;

/// All of one kind: notes, clips, tracks or nodes. Some may be gone by now.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub ids: Vec<Id>,
    /// From where to before where, if it's these bars of the tracks.
    pub bars: Option<(Ticks, Ticks)>,
    /// There were more than anyone keeps.
    pub are_more: bool,
    /// How long ago they were chosen.
    pub ago: Duration,
}

/// The most it names.
const MOST: usize = 3;
/// The most characters of one name. What the line says after the names always has to fit.
const ONE_NAME: usize = 80;
/// Under this it doesn't say since when.
const LATELY: Duration = Duration::from_secs(5 * 60);

/// Nothing if all of it is gone from the song.
pub(super) fn line(room: &Room, reading: &Reading, chosen: &Chosen) -> Option<String> {
    let song = reading.song;
    let ids = chosen.ids.iter().copied();
    let there: Vec<Id> = ids.filter(|id| song.get(*id).is_some()).collect();
    let what = match (there.first()?.kind(), chosen.bars) {
        (Kind::Note, _) => {
            let clip = song.get(there[0]).and_then(Record::owner)?;
            let bars = Bars::of_clip(song, clip);
            let at = there.iter().filter_map(|id| time_in(song, *id, "at"));
            let (first, last) = at.fold((i64::MAX, 0), |(first, last), at| {
                let bar = bars.bar(at);
                (bar.min(first), bar.max(last))
            });
            let which = match first == last {
                true => format!("bar {first}"),
                false => format!("bars {first}-{last}"),
            };
            let many = match chosen.are_more {
                true => format!("{} or more notes", there.len()),
                false => counted(there.len(), "note"),
            };
            let clip = called(reading, clip);
            // `edit` counts a clip's bars from its own start, also of one that's at bar 17.
            format!("{many} chosen in {clip}, in its {which}")
        }
        (Kind::Track, Some(band)) => {
            let bars = bars_in_words(room.stage.time_map(), band);
            let all = song.of(Kind::Track).filter(|(id, _)| *id != Id::MAIN);
            let all = all.count();
            match there.len() == all && all > 1 {
                true => format!("{bars} chosen, on every track"),
                false => format!("{bars} of {} chosen", named(reading, &there, false)),
            }
        }
        (Kind::Track, None) => format!("{} open", named(reading, &there, false)),
        _ => format!("{} chosen", named(reading, &there, chosen.are_more)),
    };
    let since = match chosen.ago > LATELY {
        true => format!(", since {} ago", long(chosen.ago)),
        false => String::new(),
    };
    Some(format!(
        "The person has {what}{since}. If they say \"this\" or \"here\", it's probably that. By itself it doesn't ask you to change anything."
    ))
}

/// `Bass@17`, or `Four to the floor (c362)` if only its id finds it, such as in a grid where two have that name.
fn called(reading: &Reading, id: Id) -> String {
    let name = reading.names.name(id);
    if name != id.to_string() {
        return shortened(&name, ONE_NAME);
    }
    let own = shortened(&shown_name(reading.song, id), ONE_NAME);
    format!("{own} ({id})")
}

/// `Bass@17, Bass@25, Bass@33 and 4 more`.
fn named(reading: &Reading, ids: &[Id], are_more: bool) -> String {
    let names = ids.iter().take(MOST);
    let mut names: Vec<String> = names.map(|id| called(reading, *id)).collect();
    let left = ids.len() - names.len();
    if left > 0 {
        let left = if are_more {
            format!("{left} or more")
        } else {
            format!("{left} more")
        };
        return format!("{} and {left}", names.join(", "));
    }
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}

/// `12 minutes`, or `3 hours` once nobody counts in minutes any more.
fn long(ago: Duration) -> String {
    let minutes = ago.as_secs() / 60;
    match minutes {
        0..120 => counted(minutes as usize, "minute"),
        _ => counted((minutes / 60) as usize, "hour"),
    }
}
