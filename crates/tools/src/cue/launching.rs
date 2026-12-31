//! What `cue` does to tracks: `launch`, `stop` and `back`. How they're read, and what a reply says besides when it lands.
use super::{Action, Does};
use crate::about::{in_order, inside, listed, shown_name, time_in};
use crate::names::{Names, Thing};
use crate::performed::{away, is_playing, loading, recording, together};
use crate::places::{Bars, plain};
use crate::undo::whose;
use crate::{Call, Refusal};
use song::{Id, Kind, Records};
use stage::{Act, Asked, OnTrack};
use std::collections::BTreeMap;

/// The row a clip is in, if it's in the grid.
fn row_of(records: &Records, clip: Id) -> Option<Id> {
    records.value(clip, "row")?.id()
}

fn owner(records: &Records, clip: Id) -> Option<Id> {
    records.get(clip)?.owner()
}

/// A clip in the grid, or all of a row.
pub fn launch(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    // What else could have a row's name can't be launched: a section, a track or the final mix.
    let thing = match names.row_called(name) {
        Some(row) => Thing {
            id: row,
            part: None,
        },
        None => names.find_one_of(name, &[Kind::Clip])?,
    };
    let is_whole = thing.part.is_none();
    let id = thing.id;
    let called = match id.kind() {
        Kind::Row => names.row(id),
        _ => names.name(id),
    };
    let mut all: Vec<Id> = records.of(Kind::Clip).map(|(clip, _)| clip).collect();
    all.retain(|clip| row_of(records, *clip).is_some());
    match id.kind() {
        Kind::Clip if is_whole && all.contains(&id) => Ok(Action::Does(Does {
            acts: vec![Act::Launch { clip: id }],
            title: format!("launch {called}"),
            row: None,
        })),
        Kind::Clip if is_whole => {
            let at = time_in(records, id, "at").unwrap_or_default();
            let place = Bars::of_song(records).place(at);
            Err(Refusal::new(
                format!(
                    "{called} is on the song's timeline, and only clips in the grid can be launched"
                ),
                format!("To hear it, go there: {{\"play\": \"{place}\"}}"),
            ))
        }
        Kind::Row if is_whole => {
            all.retain(|clip| row_of(records, *clip) == Some(id));
            if all.is_empty() {
                return Err(nothing_in(id, records, names));
            }
            Ok(Action::Does(Does {
                acts: all.into_iter().map(|clip| Act::Launch { clip }).collect(),
                title: format!("launch {called}"),
                row: Some(id),
            }))
        }
        Kind::Track if is_whole && id != Id::MAIN => {
            all.retain(|clip| owner(records, *clip) == Some(id));
            let all: Vec<String> = all.iter().map(|clip| names.name(*clip)).collect();
            Err(match all.is_empty() {
                true => Refusal::new(
                    format!("{called} has no clips in the grid"),
                    "Its clips on the timeline play with {\"play\": true}",
                ),
                false => Refusal::new(
                    format!("{called} is a track"),
                    format!("Launch one of its clips in the grid: {}", listed(&all)),
                ),
            })
        }
        _ => Err(Refusal::new(
            "`launch` takes the name of a clip or a row",
            "Use {\"launch\": \"bass/Answer\"}",
        )),
    }
}

pub(crate) fn nothing_in(row: Id, records: &Records, names: &Names) -> Refusal {
    let has_some = |row: &Id| {
        let mut clips = records.of(Kind::Clip);
        clips.any(|(clip, _)| row_of(records, clip) == Some(*row))
    };
    let rows = in_order(records, Kind::Row).into_iter().filter(has_some);
    let rows: Vec<String> = rows.map(|row| names.row(row)).collect();
    let called = names.row(row);
    match rows.is_empty() {
        true => Refusal::new(
            format!("{called} has no clips, and no other row has"),
            "Nothing can be launched in this song yet",
        ),
        false => Refusal::new(
            format!("{called} has no clips"),
            format!("These have some: {}", listed(&rows)),
        ),
    }
}

/// The track that `stop` or `back` is for.
pub fn track_for(word: &str, name: &str, records: &Records, names: &Names) -> Result<Id, Refusal> {
    // Only a track can be stopped or given back, so nothing else with its name makes it unclear.
    let thing = names.find_one_of(name, &[Kind::Track])?;
    let (id, called) = (thing.id, names.name(thing.id));
    let is_whole = thing.part.is_none();
    let such = |track: Option<Id>| {
        let track = track.map_or("bass".into(), |track| plain(&shown_name(records, track)));
        format!("{{\"{word}\": {}}}", serde_json::json!(track))
    };
    let can = if word == "stop" {
        "stopped"
    } else {
        "given back"
    };
    let what = match id.kind() {
        Kind::Track if is_whole && id == Id::MAIN => {
            let whole = match word {
                "stop" => "{\"stop\": true} for the whole song",
                _ => "{\"back\": true} for every track",
            };
            let wrong = format!("{called} is all tracks together");
            return Err(Refusal::new(wrong, format!("Use {whole}")));
        }
        Kind::Track if is_whole => return Ok(id),
        Kind::Clip if is_whole => "a clip",
        Kind::Row if is_whole => "a row",
        _ => {
            let takes = if word == "back" {
                "a track, a setting"
            } else {
                "a track"
            };
            let wrong = format!("`{word}` takes {takes} or true");
            return Err(Refusal::new(wrong, format!("Use {}", such(None))));
        }
    };
    let track = owner(records, id).filter(|_| id.kind() == Kind::Clip);
    let (only, fix) = match (word, what) {
        ("stop", "a clip") => ("only a whole track", format!("Use {}", such(track))),
        ("stop", _) => (
            "only tracks",
            format!("Name them, one action each: {}", such(None)),
        ),
        _ => ("only tracks", format!("Use {}", such(track))),
    };
    let wrong = format!("{called} is {what}, and {only} can be {can}");
    Err(Refusal::new(wrong, fix))
}

/// How things were before a cue, for saying what it changes and what it doesn't.
pub struct Before {
    /// The tracks that a `stop`, a `back`, a `solo` or an `unsolo` leaves as they are, in the order of the call. Nothing for
    /// `back` of all of them.
    same: Vec<(Option<Id>, Same)>,
    /// How many of its acts are such.
    unchanged: usize,
    /// The clips it launches that were playing already.
    again: Vec<Id>,
    /// What the changes that make its clips wait for.
    files: Vec<(Id, String)>,
    /// The waiting changes that make its clips, and when each lands by itself.
    makers: BTreeMap<u64, Option<i64>>,
    rows: Vec<Id>,
}

/// How a track is already.
#[derive(Clone, PartialEq)]
enum Same {
    Stopped,
    OnSong,
    /// With who did it, if that was someone else.
    Soloed(Option<String>),
    NotSoloed,
}

/// The last thing a cue does to each track. A row has one launch for each of its tracks.
fn last(records: &Records, acts: &[Act]) -> BTreeMap<Id, Act> {
    let launched = |act: &Act| match act {
        Act::Launch { clip } => owner(records, *clip),
        _ => None,
    };
    let each = acts.iter();
    each.filter_map(|act| Some((launched(act)?, act.clone())))
        .collect()
}

impl Before {
    pub fn new(call: &Call, acts: &[Act], rows: &[Id]) -> Before {
        let stage = call.dawai.stage();
        let records = stage.song().records();
        let away = away(stage);
        let waiting = stage.waiting();
        // Something that waits can still change them, and then it isn't sure.
        let is_sure = !waiting.iter().any(|line| line.is_cue);
        let plays = |track: Id| away.iter().find(|line| line.track == track);
        let mut touched = vec![];
        let (mut same, mut unchanged) = (vec![], 0);
        let soloed = stage.soloed();
        // Tracks that an earlier part of the call has soloed or unsoloed.
        let mut turned = vec![];
        let is_soloed = |track: Id| soloed.iter().find(|(one, _)| *one == track);
        for act in acts {
            let is_same = match act {
                Act::Silence { track } if !touched.contains(track) => {
                    let is = plays(*track)
                        .is_some_and(|line| matches!(line.plays, OnTrack::Nothing { .. }));
                    is.then_some((Some(*track), Same::Stopped))
                }
                Act::Back { track: Some(track) } if !touched.contains(track) => plays(*track)
                    .is_none()
                    .then_some((Some(*track), Same::OnSong)),
                Act::Back { track: None } => {
                    (away.is_empty() && touched.is_empty()).then_some((None, Same::OnSong))
                }
                Act::Solo { track }
                    if !turned.contains(&Some(*track)) && !turned.contains(&None) =>
                {
                    is_soloed(*track).map(|(_, who)| {
                        let other = (who != call.by).then(|| call.name_of(who));
                        (Some(*track), Same::Soloed(other))
                    })
                }
                // One whose track isn't there yet can be soloed without the stage saying so.
                Act::Unsolo { track: Some(track) }
                    if !turned.contains(&Some(*track)) && !turned.contains(&None) =>
                {
                    let is_there = stage.sound().get(*track).is_some();
                    let is_not = is_there && is_soloed(*track).is_none();
                    is_not.then_some((Some(*track), Same::NotSoloed))
                }
                _ => None,
            };
            match act {
                Act::Silence { track } | Act::Back { track: Some(track) } => touched.push(*track),
                Act::Launch { clip } => touched.extend(owner(records, *clip)),
                Act::Solo { track } => turned.push(Some(*track)),
                Act::Unsolo { track } => turned.push(*track),
                _ => {}
            }
            if let Some(one) = is_same.filter(|_| is_sure) {
                unchanged += 1;
                if !same.contains(&one) {
                    same.push(one);
                }
            }
        }
        let launched = last(records, acts)
            .into_values()
            .filter_map(|act| match act {
                Act::Launch { clip } => Some(clip),
                _ => None,
            });
        let launched: Vec<Id> = launched.collect();
        let maker = |clip: &Id| {
            let maker = stage.maker(*clip)?;
            let line = waiting.iter().find(|line| line.number == maker)?;
            Some((maker, line.lands.map(|at| at.running.0)))
        };
        let files = launched.iter().flat_map(|clip| {
            let files = loading(stage, *clip).into_iter();
            files.map(|file| (*clip, recording(records, &file)))
        });
        let again = launched
            .iter()
            .filter(|clip| is_playing(stage, **clip).is_some());
        Before {
            again: again.copied().collect(),
            files: files.collect(),
            makers: launched.iter().filter_map(maker).collect(),
            same,
            unchanged,
            rows: rows.to_vec(),
        }
    }

    /// Whether so many of its acts change nothing, which are all it has about tracks.
    pub fn leaves(&self, acts: usize) -> bool {
        self.unchanged == acts
    }

    /// `Bass is stopped already`, for each of them. `is` and `plays` are for how things are now, and `was` and `played` for how
    /// they were before the rest of the call.
    pub fn like_that(&self, names: &Names, is: &str, plays: &str) -> String {
        let each = self.same.iter().map(|(track, how)| {
            let name = track.map_or("Every track".into(), |track| {
                shown_name(names.records_with(track), track)
            });
            match how {
                Same::Stopped => format!("{name} {is} stopped already"),
                Same::OnSong => format!("{name} {plays} the song already"),
                Same::Soloed(None) => format!("{name} {is} soloed already"),
                Same::Soloed(Some(by)) => format!("{name} {is} soloed already, by {by}"),
                Same::NotSoloed => format!("{name} {is}n't soloed"),
            }
        });
        each.collect::<Vec<_>>().join(", and ")
    }

    /// A change that was asked for in the same call, so that it lands with this is no news.
    pub fn asked_together_with(&mut self, number: u64) {
        self.makers.remove(&number);
    }

    /// What's worth knowing about it, each as a sentence. `asked` is what became of it.
    pub fn says(&self, call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
        let stage = call.dawai.stage();
        let records = stage.song().records();
        let names = Names::new(records);
        let mut says = vec![];
        for row in &self.rows {
            let has = |track: &Id| {
                let mut clips = inside(records, *track, Kind::Clip);
                clips.any(|clip| row_of(records, clip) == Some(*row))
            };
            let mut others = in_order(records, Kind::Track);
            others.retain(|track| *track != Id::MAIN && !has(track));
            let all: Vec<String> = others.iter().map(|track| names.name(*track)).collect();
            let row = names.row(*row);
            says.extend(match all.len() {
                0 => None,
                1 => Some(format!(
                    "{} has no clip in {row}, so it goes on as it was.",
                    all[0]
                )),
                _ => Some(format!(
                    "{} have no clip in {row}, so they go on as they were.",
                    together(&all)
                )),
            });
        }
        let counts = last(records, acts);
        for (track, act) in &counts {
            let on_it = |act: &&Act| matches!(act, Act::Launch { clip } if owner(records, *clip) == Some(*track));
            let mut clips: Vec<&Act> = acts.iter().filter(on_it).collect();
            clips.dedup();
            if let Act::Launch { clip } = act
                && clips.len() > 1
            {
                let of = if clips.len() == 2 { "two" } else { "several" };
                says.push(format!(
                    "{} plays {}: of {of} for one track, the last one counts.",
                    names.name(*track),
                    shown_name(records, *clip)
                ));
            }
        }
        let again: Vec<String> = self.again.iter().map(|clip| names.name(*clip)).collect();
        says.extend(match again.len() {
            0 => None,
            1 => Some(format!(
                "{} was playing already, so it begins again.",
                again[0]
            )),
            _ => Some(format!(
                "{} were playing already, so they begin again.",
                together(&again)
            )),
        });
        // Which tracks each player on the song goes on giving their notes.
        let mut given = BTreeMap::<Id, Vec<String>>::new();
        for (track, act) in &counts {
            let gives = match act {
                Act::Launch { clip } => stage.in_place_of(*clip),
                _ => None,
            };
            if let Some(player) = gives.filter(|id| !acts.contains(&Act::EndPlayer { player: *id }))
            {
                given.entry(player).or_default().push(names.name(*track));
            }
        }
        for (player, tracks) in &given {
            let (get, its) = match tracks.len() {
                1 => ("gets its", "its clip isn't"),
                _ => ("get their", "their clips aren't"),
            };
            says.push(format!(
                "{} {get} notes from {}, a player on the song, so {its} heard as written.",
                together(tracks),
                shown_name(records, *player)
            ));
        }
        let is_alone = counts.len() == 1;
        for (clip, file) in &self.files {
            let file = file.replacen("the", "The", 1);
            let track = owner(records, *clip).map_or(String::new(), |track| names.name(track));
            says.push(match is_alone {
                true => format!("{file} is still loading, so it waits for that."),
                false => format!(
                    "{file} is still loading, so {track} waits for it and comes in later than the rest."
                ),
            });
        }
        let lands = asked.waiting.as_ref().and_then(|waiting| waiting.lands);
        let is_later =
            |at: &Option<i64>| at.is_none_or(|at| lands.is_none_or(|lands| at >= lands.running.0));
        let brings = self
            .makers
            .iter()
            .filter(|(_, at)| self.files.is_empty() && is_later(at));
        let brings: Vec<String> = brings.map(|(number, _)| format!("#{number}")).collect();
        says.extend(match brings.len() {
            0 => None,
            1 => Some(format!(
                "{} was still waiting, and lands with it.",
                brings[0]
            )),
            _ => Some(format!(
                "{} were still waiting, and land with it.",
                together(&brings)
            )),
        });
        says.extend(self.instead_of(call, &counts, asked, &names));
        let same = self.like_that(&Names::and_heard(stage), "was", "played");
        says.extend(Some(same + ".").filter(|_| !self.same.is_empty()));
        says
    }

    /// What someone else has waiting for the same moment on the same tracks, which won't be heard: the last one counts.
    fn instead_of(
        &self,
        call: &Call,
        counts: &BTreeMap<Id, Act>,
        asked: &Asked,
        names: &Names,
    ) -> Vec<String> {
        let Some(at) = asked.waiting.as_ref().and_then(|waiting| waiting.lands) else {
            return vec![];
        };
        let waiting = call.dawai.stage().waiting().into_iter();
        let same = waiting.filter(|one| {
            let is_then = one.lands.is_some_and(|lands| lands.running == at.running);
            is_then && one.number < asked.number && one.who != *call.by
        });
        let each = same.flat_map(|one| {
            let launched = last(names.records, &one.acts).into_iter();
            let mine = launched.filter(|(track, _)| counts.contains_key(track));
            let mine = mine.filter_map(|(_, act)| match act {
                Act::Launch { clip } => Some(names.name(clip)),
                _ => None,
            });
            let mine: Vec<String> = mine.collect();
            (!mine.is_empty()).then(|| {
                format!(
                    "{} launch of {} for the same moment won't happen.",
                    whose(call, &one.who),
                    together(&mine)
                )
            })
        });
        each.collect()
    }
}
