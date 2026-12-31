//! `copy` and `clear`: a clip, some bars or a whole track again, and bars with their clips taken out. The song has its
//! own action for each. What's here is what an agent can write, what it's told, and what was in the way: the clips that
//! were there before a step are compared with how they are after it.
use super::act::{Act, added_from};
use super::step::{Fields, THERE_IS, maybe, needed, only, row_is_free, row_of, with_article};
use super::{Making, from_draft};
use super::{bars::fills, unseen::Read};
use super::{node, rack, remove};
use crate::Refusal;
use crate::about::{few, in_order, time_in, timeline, track_of};
use crate::look::values::Reading;
use crate::places::plain;
use serde_json::Value as Json;
use song::{
    Along, ClipAt, CopyBars, CopyTrack, Id, Kind, Outcome, Record, Records, RowAt, Step, Value,
};
use std::collections::HashSet;
use time::Ticks;

const COPY: &str = "Use {\"copy\": \"bass/Answer\", \"at\": \"17|1\"}";
const MOVE: &str = "Use {\"move\": \"bass/Answer\", \"at\": \"25|1\"}";
const SOME_BARS: &str =
    "Use {\"copy\": [\"drums\", \"bass\"], \"bars\": \"1-8\", \"at\": \"17|1\"}";
const CLEAR: &str = "Use {\"clear\": [\"bass\"], \"bars\": \"17-24\"}";
/// The most clips a reply says one by one.
const MOST_CUT: usize = 8;

/// What a `copy` or a `clear` did.
pub enum Done {
    Clip {
        /// What the first was called before.
        from: String,
        source: Id,
        copy: Id,
        in_a_new_row: bool,
    },
    Bars {
        says: String,
        /// The clips that there were something of to copy.
        sources: Vec<Id>,
        copies: Vec<Id>,
        /// What's said after the clips.
        more: Vec<String>,
    },
    Track {
        from: String,
        source: Id,
        copy: Id,
    },
    Moved {
        /// What the clip was called before.
        from: String,
        clip: Id,
        in_a_new_row: bool,
        /// Onto another track, or with a new name of its own: the reply says what it's called now too.
        is_renamed: bool,
        /// The automation that had no place on the other track: what it moved, and the setting.
        gone: Vec<(Id, String)>,
    },
}

/// A clip on a timeline, as it was before a step.
pub struct Was {
    clip: Id,
    track: Id,
    called: String,
    at: Ticks,
    end: Ticks,
}

fn span(records: &Records, clip: Id) -> Option<(Ticks, Ticks)> {
    let at = time_in(records, clip, "at")?;
    let long = time_in(records, clip, "for")?;
    Some((at, Ticks(at.0.saturating_add(long.0))))
}

pub fn clips_on(reading: &Reading, tracks: &[Id]) -> Vec<Was> {
    let mut all = vec![];
    for &track in tracks {
        for clip in timeline(reading.song, track) {
            if let Some((at, end)) = span(reading.song, clip) {
                let called = reading.names.with_id(clip);
                all.push(Was {
                    clip,
                    track,
                    called,
                    at,
                    end,
                });
            }
        }
    }
    all
}

/// The clips on the timeline that bars going in or out cut, and all the others, which only move. `is_cut` is asked where
/// each starts and ends. `longer` is added to the end of each that's cut, so that its second part is found after the gap.
pub(super) fn in_the_cut(
    reading: &Reading,
    is_cut: impl Fn(Ticks, Ticks) -> bool,
    longer: Ticks,
) -> (Vec<Was>, Vec<Id>) {
    let all = clips_on(reading, &in_order(reading.song, Kind::Track));
    let (cut, others): (Vec<Was>, Vec<Was>) =
        all.into_iter().partition(|was| is_cut(was.at, was.end));
    let cut = cut.into_iter().map(|was| Was {
        end: Ticks(was.end.0 + longer.0),
        ..was
    });
    (
        cut.collect(),
        others.into_iter().map(|was| was.clip).collect(),
    )
}

pub(super) fn clips_of(all: &[Was]) -> Vec<Id> {
    all.iter().map(|was| was.clip).collect()
}

/// Those that are gone, or start or end somewhere else. Each of them was in the way.
fn cut<'a>(records: &'a Records, before: &'a [Was]) -> impl Iterator<Item = &'a Was> {
    before
        .iter()
        .filter(move |was| span(records, was.clip) != Some((was.at, was.end)))
}

pub fn in_the_way(reading: &Reading, name: &str, at: Ticks, end: Ticks) -> Refusal {
    refused_by(reading, name, at, end, "a shorter \"for\"")
}

/// `smaller` is what else the agent can choose less of, besides another place.
fn refused_by(reading: &Reading, name: &str, at: Ticks, end: Ticks, smaller: &str) -> Refusal {
    let [from, to] = [at, end].map(|at| reading.names.bars().place(at));
    let wrong = format!("{name} is in the way: it goes from {from} to {to}");
    let fix = format!(
        "Choose another place or {smaller}, or remove that clip first, or say \"over\": true to put it there and cut \
         what's in the way"
    );
    Refusal::new(wrong, fix)
}

/// Without `over` a step that cut, shortened or removed a clip is refused, and so the edit.
fn nothing_was_cut(draft: &Making, before: &[Was], smaller: &str) -> Result<(), Refusal> {
    let records = draft.records();
    match cut(records, before).min_by_key(|was| was.at) {
        Some(was) => Err(refused_by(
            &draft.reading(),
            &was.called,
            was.at,
            was.end,
            smaller,
        )),
        None => Ok(()),
    }
}

/// `Bass/Fill (c12) is gone, and Bass/Answer (c31) goes from 9|1 to 17|1 now`. `copies` are new, and no part of an old one.
pub fn what_was_cut(reading: &Reading, before: &[Was], copies: &[Id]) -> Option<String> {
    let old: HashSet<Id> = before.iter().map(|was| was.clip).collect();
    let place = |at| reading.names.bars().place(at);
    let mut all: Vec<&Was> = cut(reading.song, before).collect();
    all.sort_by_key(|was| was.at);
    let mut says: Vec<String> = all
        .iter()
        .take(MOST_CUT)
        .map(|was| {
            // What's new inside where it was is what's left of it, besides itself.
            let mut parts: Vec<(Id, Ticks, Ticks)> = timeline(reading.song, was.track)
                .into_iter()
                .filter(|clip| !old.contains(clip) && !copies.contains(clip))
                .filter_map(|clip| {
                    let (at, end) = span(reading.song, clip)?;
                    (was.at < at && at < was.end).then_some((clip, at, end))
                })
                .collect();
            parts.sort_by_key(|(_, at, _)| *at);
            let goes = |(clip, at, end): &(Id, Ticks, Ticks)| {
                format!("{clip} goes from {} to {}", place(*at), place(*end))
            };
            let mut others: Vec<String> = parts.iter().map(goes).collect();
            if let Some(last) = others.len().checked_sub(1).filter(|last| *last > 0) {
                others[last] = format!("and {}", others[last]);
            }
            let others = others.join(", ");
            let called = &was.called;
            match (span(reading.song, was.clip), &parts[..]) {
                (None, []) => format!("{called} is gone"),
                (None, _) => format!("{called} is gone, but {others} still"),
                (Some((at, end)), []) => {
                    format!("{called} goes from {} to {} now", place(at), place(end))
                }
                (Some((at, end)), [(clip, on, _)]) if at == was.at => format!(
                    "{called} is two now: it goes to {}, and {clip} goes on at {}",
                    place(end),
                    place(*on)
                ),
                (Some((at, end)), _) => format!(
                    "{called} is {} parts now: it goes from {} to {}, {others}",
                    parts.len() + 1,
                    place(at),
                    place(end)
                ),
            }
        })
        .collect();
    if all.len() > MOST_CUT {
        says.push(format!("{} more were cut too", all.len() - MOST_CUT));
    }
    // A sentence each: a clip's own sentence has commas and an "and" in it.
    (!says.is_empty()).then(|| says.join(". "))
}

pub fn over(fields: &Fields) -> Result<bool, Refusal> {
    match fields.get("over") {
        None | Some(Json::Null) => Ok(false),
        Some(Json::Bool(over)) => Ok(*over),
        Some(_) => Err(Refusal::new(
            "\"over\" is true or false",
            "Use \"over\": true",
        )),
    }
}

fn with_automation(fields: &Fields) -> Result<bool, Refusal> {
    match fields.get("automation") {
        None | Some(Json::Null) => Ok(false),
        Some(Json::Bool(with)) => Ok(*with),
        Some(_) => Err(Refusal::new(
            "\"automation\" is true or false",
            "Use \"automation\": true",
        )),
    }
}

pub fn not_in_the_grid() -> Refusal {
    Refusal::new(
        "\"over\" is for the timeline",
        "A row holds one clip of a track: remove that one first, or use \"row\": true",
    )
}

pub fn copy(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    let what = &fields["copy"];
    let has_bars = fields.get("bars").is_some_and(|bars| !bars.is_null());
    if has_bars || what.is_array() || what.is_boolean() {
        return bars(draft, fields);
    }
    if with_automation(fields)? {
        return Err(Refusal::new(
            "\"automation\" is for copying bars",
            "Leave it out: a clip and a track take their own automation along",
        ));
    }
    // Said to be false, it's as if it weren't there.
    let mut fields = fields.clone();
    fields.remove("automation");
    let fields = &fields;
    let name = needed(fields, "copy", COPY)?;
    // What can be copied, so that a section with a track's name doesn't make it unclear.
    let names = draft.reading().names;
    // On a track a node can be copied too, so there a name that a clip and a node share is asked about.
    let id = match name.contains('/') {
        true => names.find(name)?.id,
        false => names.find_one_of(name, &[Kind::Track, Kind::Clip])?.id,
    };
    match id.kind() {
        Kind::Clip => clip(draft, fields, id),
        Kind::Track => track(draft, fields, id),
        Kind::Node => node::copy(draft, fields, id).map(|says| vec![Act::Said(says)]),
        Kind::Rack => rack::copy(draft, fields, id).map(|says| vec![Act::Said(says)]),
        kind => {
            let what = with_article(kind.info().name);
            Err(Refusal::new(
                format!("dawai can't copy {what} yet"),
                THERE_IS,
            ))
        }
    }
}

fn clip(draft: &mut Making, fields: &Fields, source: Id) -> Result<Vec<Act>, Refusal> {
    only(
        fields,
        "copy",
        &["copy", "to", "at", "row", "for", "name", "over"],
    )?;
    let over = over(fields)?;
    let is_given = |name: &str| fields.get(name).is_some_and(|value| !value.is_null());
    let (to, name, from, before) = {
        let reading = draft.reading();
        let names = &reading.names;
        let own = reading.song.get(source).and_then(Record::owner);
        let track = match maybe(fields, "to")? {
            Some(to) => names.find_one_of(to, &[Kind::Track])?.id,
            None => own.unwrap_or(source),
        };
        if track.kind() != Kind::Track {
            let wrong = format!(
                "{} isn't a track, so it can't have clips",
                names.name(track)
            );
            return Err(Refusal::new(wrong, "Use the name of a track for \"to\""));
        }
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_on(Kind::Clip, Some(track), name)?;
                Some(name.trim().to_string())
            }
            None => None,
        };
        let to = match (is_given("at"), is_given("row")) {
            (true, false) => {
                let at = names.bars().read_place(needed(fields, "at", COPY)?)?;
                let bars = crate::places::Bars::of_clip_at(reading.song, at);
                let long = maybe(fields, "for")?.map(|long| bars.read_length(long));
                ClipAt::Song {
                    track,
                    at,
                    long: long.transpose()?,
                }
            }
            (false, true) if !is_given("for") => {
                if over {
                    return Err(not_in_the_grid());
                }
                let row = row_of(&reading, fields, track, None)?;
                ClipAt::Grid { track, row }
            }
            (false, false) => {
                let fix =
                    "Use \"at\": \"17|1\" for the timeline, or \"row\": \"Scene 1\" for the grid";
                return Err(Refusal::new("A copy needs a place", fix));
            }
            _ => return Err(one_of_the_two()),
        };
        let before = clips_on(&reading, &[track]);
        (to, name, names.with_id(source), before)
    };
    let rows = draft.records().of(Kind::Row).count();
    let copy = from_draft(draft, |draft| {
        let copy = draft.copy_clips(&[(source, to)])?[0];
        if let Some(name) = name {
            draft.step(Step::set(copy, "name", name.as_str()))?;
        }
        Ok(copy)
    })?;
    if !over {
        nothing_was_cut(draft, &before, "a shorter \"for\"")?;
    }
    let cut = what_was_cut(&draft.reading(), &before, &[copy]);
    let done = Done::Clip {
        from,
        source,
        copy,
        in_a_new_row: draft.records().of(Kind::Row).count() > rows,
    };
    let mut acts = vec![Act::Copied(done)];
    acts.extend(cut.map(Act::Said));
    Ok(acts)
}

/// A `move` of a clip: the same words as a `copy` of one, but it's the clip itself that goes there.
pub(super) fn move_clip(
    draft: &mut Making,
    fields: &Fields,
    clip: Id,
) -> Result<Vec<Act>, Refusal> {
    only(
        fields,
        "move",
        &["move", "to", "at", "row", "for", "name", "over"],
    )?;
    let over = over(fields)?;
    let is_given = |name: &str| fields.get(name).is_some_and(|value| !value.is_null());
    let (to, name, from, before, curves, is_renamed) = {
        let reading = draft.reading();
        let names = &reading.names;
        let record = reading.song.get(clip);
        let own = record.and_then(Record::owner);
        let track = match maybe(fields, "to")? {
            Some(to) => names.find_one_of(to, &[Kind::Track])?.id,
            None => own.unwrap_or(clip),
        };
        if track.kind() != Kind::Track {
            let wrong = format!(
                "{} isn't a track, so it can't have clips",
                names.name(track)
            );
            return Err(Refusal::new(wrong, "Use the name of a track for \"to\""));
        }
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call(Some(clip), Some(track), name)?;
                Some(name.trim().to_string())
            }
            None => None,
        };
        // Where it is now: a place on the timeline, or a row.
        let is_at = time_in(reading.song, clip, "at");
        let is_in = reading.song.value(clip, "row").and_then(|row| row.id());
        let long = |at: Ticks| {
            let bars = crate::places::Bars::of_clip_at(reading.song, at);
            let long = maybe(fields, "for")?.map(|long| bars.read_length(long));
            long.transpose()
        };
        let to = match (is_given("at"), is_given("row")) {
            (true, false) => {
                let at = names.bars().read_place(needed(fields, "at", MOVE)?)?;
                let long = long(at)?;
                ClipAt::Song { track, at, long }
            }
            (false, true) if !is_given("for") => {
                if over {
                    return Err(not_in_the_grid());
                }
                let moved = Some(clip).filter(|_| own == Some(track));
                let row = row_of(&reading, fields, track, moved)?;
                ClipAt::Grid { track, row }
            }
            (false, false) if is_given("to") => match (is_at, is_in) {
                (Some(at), _) => ClipAt::Song {
                    track,
                    at,
                    long: long(at)?,
                },
                (None, Some(row)) if !is_given("for") => {
                    if over {
                        return Err(not_in_the_grid());
                    }
                    row_is_free(&reading, track, row, Some(clip))?;
                    ClipAt::Grid {
                        track,
                        row: RowAt::In(row),
                    }
                }
                _ => return Err(one_of_the_two()),
            },
            (false, false) => {
                let fix = "Use \"at\": \"17|1\" for the timeline, \"row\": \"Scene 1\" for the grid, or \"to\" for another \
                           track";
                return Err(Refusal::new("A move needs a place", fix));
            }
            _ => return Err(one_of_the_two()),
        };
        let stays = own == Some(track)
            && name
                .as_deref()
                .is_none_or(|name| reading.song.name(clip) == Some(name))
            && match &to {
                ClipAt::Song { at, long, .. } => {
                    is_at == Some(*at)
                        && long.is_none_or(|long| time_in(reading.song, clip, "for") == Some(long))
                }
                ClipAt::Grid { row, .. } => is_in.is_some_and(|is_in| *row == RowAt::In(is_in)),
            };
        let is_renamed = own != Some(track)
            || name
                .as_deref()
                .is_some_and(|name| reading.song.name(clip) != Some(name));
        if stays {
            let said = format!("{} is there already", names.name(clip));
            return Ok(vec![Act::Said(said)]);
        }
        let mut before = clips_on(&reading, &[track]);
        before.retain(|was| was.clip != clip);
        let curves = reading.song.naming_of(clip, Kind::Curve);
        let curves = curves.filter_map(|curve| {
            let record = reading.song.get(curve)?;
            let node = record.get("node").and_then(Value::id)?;
            let setting = record.get("setting").and_then(Value::text)?;
            Some((curve, node, setting.to_string()))
        });
        let curves: Vec<(Id, Id, String)> = curves.collect();
        (to, name, names.name(clip), before, curves, is_renamed)
    };
    // Where it was counts as read, also what the step leaves as it is.
    let place = ["in", "at", "for", "row"];
    draft
        .reads
        .extend(place.map(|field| (clip, field.to_string())));
    let rows = draft.records().of(Kind::Row).count();
    from_draft(draft, |draft| {
        draft.move_clips(&[(clip, to)])?;
        if let Some(name) = name {
            draft.step(Step::set(clip, "name", name.as_str()))?;
        }
        Ok(())
    })?;
    if !over {
        nothing_was_cut(draft, &before, "a shorter \"for\"")?;
    }
    let cut = what_was_cut(&draft.reading(), &before, &[clip]);
    let gone = curves
        .into_iter()
        .filter(|(curve, ..)| draft.records().get(*curve).is_none())
        .map(|(_, node, setting)| (node, setting))
        .collect();
    let done = Done::Moved {
        from,
        clip,
        in_a_new_row: draft.records().of(Kind::Row).count() > rows,
        is_renamed,
        gone,
    };
    let mut acts = vec![Act::Copied(done)];
    acts.extend(cut.map(Act::Said));
    Ok(acts)
}

fn one_of_the_two() -> Refusal {
    let wrong = "A clip is either on the timeline or in the grid";
    let fix = "Use \"at\" and \"for\", or only \"row\"";
    Refusal::new(wrong, fix)
}

fn track(draft: &mut Making, fields: &Fields, source: Id) -> Result<Vec<Act>, Refusal> {
    only(fields, "copy", &["copy", "name"])?;
    if source == Id::MAIN {
        return Err(Refusal::new(
            "The final mix can't be copied",
            "Copy another track, or what's on this one",
        ));
    }
    let (name, from) = {
        let reading = draft.reading();
        let name = match maybe(fields, "name")? {
            Some(name) => {
                reading.names.can_call_a_new(Kind::Track, name)?;
                name.trim().to_string()
            }
            None => {
                let first = reading.song.name(source).unwrap_or_default();
                reading.song.free_name(Id::SONG, first)
            }
        };
        (name, reading.names.with_id(source))
    };
    let copy = from_draft(draft, |draft| {
        draft.copy_track(CopyTrack {
            track: source,
            name,
            colour: None,
        })
    })?;
    Ok(vec![Act::Copied(Done::Track { from, source, copy })])
}

/// `true` for every track, a list of names, or one name.
fn tracks(reading: &Reading, value: &Json, word: &str) -> Result<Vec<Id>, Refusal> {
    let wrong = || {
        let wrong = format!("\"{word}\" takes a list of tracks, or true for every track");
        Refusal::new(
            wrong,
            format!("Use [\"drums\", \"bass\"]. {}", reading.names.the_tracks()),
        )
    };
    let names: Vec<&Json> = match value {
        Json::Bool(true) => return Ok(in_order(reading.song, Kind::Track)),
        Json::String(_) => vec![value],
        Json::Array(all) if !all.is_empty() => all.iter().collect(),
        _ => return Err(wrong()),
    };
    let mut all = vec![];
    for name in names {
        let name = name.as_str().ok_or_else(wrong)?;
        let id = reading.names.find_one_of(name, &[Kind::Track])?.id;
        if id.kind() != Kind::Track {
            let wrong = format!("{} isn't a track", reading.names.name(id));
            return Err(Refusal::new(wrong, reading.names.the_tracks()));
        }
        if !all.contains(&id) {
            all.push(id);
        }
    }
    Ok(all)
}

/// Some bars of the song, and what a reply calls them.
struct Stretch {
    from: Ticks,
    until: Ticks,
    called: String,
}

fn called(reading: &Reading, from: Ticks, until: Ticks) -> String {
    let bars = reading.names.bars();
    let [first, last] = [from, Ticks(until.0 - 1)].map(|at| bars.bar(at));
    match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    }
}

fn stretch(reading: &Reading, fields: &Fields, example: &str) -> Result<Stretch, Refusal> {
    let bars = reading.names.bars();
    let (from, until) = bars.read_stretch(needed(fields, "bars", example)?)?;
    let called = called(reading, from, until);
    Ok(Stretch {
        from,
        until,
        called,
    })
}

fn names_of(reading: &Reading, tracks: &[Id]) -> Vec<String> {
    tracks.iter().map(|id| reading.names.name(*id)).collect()
}

/// A point of the song's own automation.
#[derive(Clone, PartialEq)]
struct Point {
    at: Ticks,
    value: Option<Value>,
    then: Option<Value>,
    id: Id,
}

/// A curve of the song's own automation, as it was before a step.
struct Line {
    curve: Id,
    called: String,
    /// Whether it has points that are at work in the bars.
    is_at_work: bool,
    points: Vec<Point>,
}

fn points_of(records: &Records, curve: Id) -> Vec<Point> {
    let points = records.naming_of(curve, Kind::Point);
    let mut points: Vec<Point> = points
        .filter_map(|id| {
            Some(Point {
                at: time_in(records, id, "at")?,
                value: records.value(id, "value"),
                then: records.value(id, "then"),
                id,
            })
        })
        .collect();
    points.sort_by_key(|point| point.at);
    points
}

/// The song's own automation on those tracks. With `is_all`, also what's on no track, such as a macro's.
fn lines_on(reading: &Reading, tracks: &[Id], is_all: bool, bars: &Stretch) -> Vec<Line> {
    let song = reading.song;
    let mut all = vec![];
    for (curve, record) in song.of(Kind::Curve) {
        let in_a_clip = record.owner().is_some_and(|of| of.kind() == Kind::Clip);
        let node = record.get("node").and_then(|node| node.id());
        let setting = record.get("setting").and_then(|setting| setting.text());
        let Some((node, setting)) = node.zip(setting).filter(|_| !in_a_clip) else {
            continue;
        };
        if !is_all && !track_of(song, node).is_some_and(|track| tracks.contains(&track)) {
            continue;
        }
        let points = points_of(song, curve);
        let starts = points.first().is_some_and(|point| point.at < bars.until);
        let goes_on = points.last().is_some_and(|point| point.at >= bars.from);
        all.push(Line {
            curve,
            called: reading.names.setting(node, setting),
            is_at_work: starts && goes_on,
            points,
        });
    }
    all
}

/// The settings of the song's own automation that are at work in those bars, on those tracks.
fn automated(reading: &Reading, tracks: &[Id], is_all: bool, bars: &Stretch) -> Option<String> {
    let lines = lines_on(reading, tracks, is_all, bars).into_iter();
    let all: Vec<String> = lines
        .filter(|line| line.is_at_work)
        .map(|line| line.called)
        .collect();
    (!all.is_empty()).then(|| format!("The automation of {} in those bars", few(&all)))
}

/// What a copy did to the automation.
#[derive(Default)]
struct Came {
    /// The settings that have in the new place what they had in the old one.
    along: Vec<String>,
    /// Of those, the ones that had points in the new place, which aren't as they were.
    replaced: Vec<String>,
    /// What the new place was made of, for whoever changed it without this agent seeing it.
    reads: Vec<Read>,
}

/// `lines` are how they were before the copy, and `from` and `until` are the new place.
fn came(records: &Records, lines: Vec<Line>, from: Ticks, until: Ticks) -> Came {
    let mut came = Came::default();
    for line in lines {
        let is_there = |point: &&Point| from <= point.at && point.at < until;
        let was: Vec<&Point> = line.points.iter().filter(is_there).collect();
        let now = points_of(records, line.curve);
        // By what they say, as a point that was written again has another id.
        let says = |point: &&Point| (point.at, point.value.clone(), point.then.clone());
        let is_new = !was
            .iter()
            .map(says)
            .eq(now.iter().filter(is_there).map(|point| says(&point)));
        if !line.is_at_work && !is_new {
            continue;
        }
        if is_new {
            if !was.is_empty() {
                came.replaced.push(line.called.clone());
            }
            // With the points on both sides: a line can run across the new place without a point in it.
            let before = line.points.iter().rfind(|point| point.at < from);
            let after = line.points.iter().find(|point| point.at >= until);
            for point in before.into_iter().chain(was).chain(after) {
                let fields = ["at", "value", "then"];
                came.reads
                    .extend(fields.map(|field| (point.id, field.to_string())));
            }
        }
        came.along.push(line.called);
    }
    came
}

fn bars(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    only(
        fields,
        "copy",
        &["copy", "bars", "at", "over", "automation"],
    )?;
    let over = over(fields)?;
    let with_it = with_automation(fields)?;
    let (asked, is_all, bars, at, before, lines, switches) = {
        let reading = draft.reading();
        let asked = tracks(&reading, &fields["copy"], "copy")?;
        let is_all = fields["copy"] == true;
        let bars = stretch(&reading, fields, SOME_BARS)?;
        let at = reading
            .names
            .bars()
            .read_place(needed(fields, "at", SOME_BARS)?)?;
        let lines = lines_on(&reading, &asked, is_all, &bars);
        let before = clips_on(&reading, &asked);
        let switches = fills(reading.song);
        (asked, is_all, bars, at, before, lines, switches)
    };
    let inside = before
        .iter()
        .filter(|was| was.at < bars.until && was.end > bars.from);
    let sources: Vec<Id> = inside.clone().map(|was| was.clip).collect();
    let (sources, says, mut more, copy) = {
        let reading = draft.reading();
        let automation = automated(&reading, &asked, is_all, &bars);
        if sources.is_empty() && !(with_it && automation.is_some()) {
            let of = match is_all {
                true => "any track".into(),
                false => few(&names_of(&reading, &asked)),
            };
            let called = &bars.called;
            let wrong = match with_it {
                true => format!("There's no clip and no automation in {called} of {of}"),
                false => format!("There's no clip in {called} of {of}"),
            };
            let fix = match automation.is_some() {
                true => "To copy only the automation there, add \"automation\": true",
                false => "Look at those tracks to see where their clips are",
            };
            return Err(Refusal::new(wrong, fix));
        }
        // The tracks that have something to copy: a clip, or automation if that comes along.
        let moving: Vec<Id> = lines_on(&reading, &asked, is_all, &bars)
            .iter()
            .filter(|line| with_it && line.is_at_work)
            .filter_map(|line| reading.song.get(line.curve)?.get("node")?.id())
            .filter_map(|node| track_of(reading.song, node))
            .collect();
        let with: Vec<Id> = asked
            .iter()
            .copied()
            .filter(|track| moving.contains(track) || inside.clone().any(|was| was.track == *track))
            .collect();
        // The final mix has no clips as a rule, so `true` doesn't say so of it.
        let without = asked
            .iter()
            .copied()
            .filter(|track| !with.contains(track) && !(is_all && *track == Id::MAIN));
        let without: Vec<Id> = without.collect();
        let mut more = vec![];
        if !without.is_empty() {
            let has = if without.len() == 1 { "has" } else { "have" };
            let names = few(&names_of(&reading, &without));
            more.push(format!("{names} {has} nothing in those bars"));
        }
        let place = reading.names.bars().place(at);
        let to = match place.strip_suffix("|1") {
            Some(bar) => format!("bar {bar}"),
            None => place,
        };
        let of = match with.is_empty() {
            true => String::new(),
            false => format!(" of {}", few(&names_of(&reading, &with))),
        };
        let says = format!("Copied {}{of} to {to}", bars.called);
        if let Some(automation) = automation.filter(|_| !with_it) {
            more.push(format!(
                "{automation} isn't copied. To have it too, undo this and copy again with \"automation\": true"
            ));
        }
        let copy = CopyBars {
            tracks: asked,
            from: bars.from,
            until: bars.until,
            to: at,
            along: match (with_it, is_all) {
                (false, _) => Along::Nothing,
                (true, false) => Along::Tracks,
                (true, true) => Along::Song,
            },
            fills: switches,
        };
        (sources, says, more, copy)
    };
    let copies = from_draft(draft, |draft| draft.copy_bars(copy))?;
    if !over {
        nothing_was_cut(draft, &before, "fewer bars")?;
    }
    if with_it {
        let end = Ticks(at.0 + bars.until.0 - bars.from.0);
        let came = came(draft.records(), lines, at, end);
        if !over && !came.replaced.is_empty() {
            let wrong = format!(
                "There's automation of {} in the way, in {}",
                few(&came.replaced),
                called(&draft.reading(), at, end)
            );
            let fix = "Choose another place, or say \"over\": true to replace it";
            return Err(Refusal::new(wrong, fix));
        }
        more.push(match came.along.is_empty() {
            true => "There's no automation in those bars".into(),
            false => format!(
                "The automation of {} in those bars is copied too",
                few(&came.along)
            ),
        });
        if !came.replaced.is_empty() {
            more.push(format!(
                "What was there before is replaced: the automation of {}",
                few(&came.replaced)
            ));
        }
        draft.reads.extend(came.reads);
    }
    let cut = what_was_cut(&draft.reading(), &before, &copies);
    let done = Done::Bars {
        says,
        sources,
        copies,
        more,
    };
    let mut acts = vec![Act::Copied(done)];
    acts.extend(cut.map(Act::Said));
    Ok(acts)
}

pub fn clear(draft: &mut Making, fields: &Fields) -> Result<Vec<Act>, Refusal> {
    only(fields, "clear", &["clear", "bars"])?;
    let (asked, bars, of, before, automation) = {
        let reading = draft.reading();
        let asked = tracks(&reading, &fields["clear"], "clear")?;
        let is_all = fields["clear"] == true;
        let bars = stretch(&reading, fields, CLEAR)?;
        let of = match is_all {
            true => "every track".into(),
            false => few(&names_of(&reading, &asked)),
        };
        let automation = automated(&reading, &asked, is_all, &bars);
        let before = clips_on(&reading, &asked);
        (asked, bars, of, before, automation)
    };
    from_draft(draft, |draft| draft.clear(&asked, bars.from, bars.until))?;
    let called = &bars.called;
    let mut says = match what_was_cut(&draft.reading(), &before, &[]) {
        Some(cut) => format!("Cleared {called} of {of}. {cut}"),
        None => {
            let was = if called.starts_with("bars") {
                "were"
            } else {
                "was"
            };
            let mut called = called.clone();
            called[..1].make_ascii_uppercase();
            format!("{called} of {of} {was} empty already")
        }
    };
    if let Some(automation) = automation {
        says.push_str(&format!(". {automation} stays"));
    }
    Ok(vec![Act::Said(says)])
}

/// Whether a clip has a curve like this one: for the same setting of a node of the same type and name.
fn has_one_like(records: &Records, clip: Id, curve: &Record) -> bool {
    let like = |curve: &Record| {
        let node = curve.get("node")?.id()?;
        let of = records.get(node)?.get("is").cloned();
        Some((of, records.name(node), curve.get("setting").cloned()))
    };
    let wanted = like(curve);
    let mut curves = records.naming_of(clip, Kind::Curve);
    curves.any(|one| records.get(one).and_then(like) == wanted)
}

/// What stayed with the first one: its players and connections, and the automation that a clip's `copy` has no place for.
/// The song says what stayed for the whole edit, and not for which copy.
pub(super) fn stayed(
    reading: &Reading,
    outcome: &Outcome,
    sources: &[Id],
    clip_copy: Option<Id>,
) -> Vec<String> {
    let song = reading.song;
    let belongs = |id: Id| {
        sources.iter().any(|source| match source.kind() {
            Kind::Track => track_of(song, id) == Some(*source),
            _ => id == *source,
        })
    };
    let mut says = vec![];
    for &id in &outcome.left_out {
        let Some(record) = song.get(id) else {
            continue;
        };
        let is_its = record
            .fields()
            .any(|(_, value)| value.id().is_some_and(belongs));
        if !is_its {
            continue;
        }
        let named = |field: &str| record.get(field).and_then(|value| value.id());
        let text = |field: &str| record.get(field).and_then(|value| value.text());
        let line = match id.kind() {
            Kind::Player => Some(format!(
                "Its player {} stays with the first",
                reading.names.name(id)
            )),
            Kind::Curve => clip_copy
                .filter(|copy| !has_one_like(song, *copy, record))
                .zip(named("node").zip(text("setting")))
                .map(|(copy, (node, setting))| {
                    let on = track_of(song, copy).unwrap_or(copy);
                    format!(
                        "Its automation of {} stays with the first: {} has nothing like that",
                        reading.names.setting(node, setting),
                        reading.names.name(on)
                    )
                }),
            Kind::Cable => named("from").zip(named("to")).map(|(from, to)| {
                let into = text("into").map_or(reading.names.name(to), |into| {
                    reading.names.setting(to, into)
                });
                format!(
                    "Its connection from {} to {into} stays with the first",
                    reading.names.name(from)
                )
            }),
            _ => None,
        };
        says.extend(line);
    }
    says
}

impl Done {
    pub fn lines(&self, reading: &Reading, outcome: &Outcome, unheard: &str) -> Vec<String> {
        let song = reading.song;
        let names = &reading.names;
        match self {
            Done::Clip {
                from,
                source,
                copy,
                in_a_new_row,
            } => {
                if song.get(*copy).is_none() {
                    return vec![];
                }
                let track = track_of(song, *copy).unwrap_or(*copy);
                let own = song.name(*copy).unwrap_or_default();
                let said = names.on_track(track, own);
                let tail = added_from(reading, *copy, *in_a_new_row);
                let mut line = format!("Copied {from} as {said} ({copy}) {tail}{unheard}");
                let is_twice = track_of(song, *source) == Some(track)
                    && song.name(*source).map(plain) == Some(plain(own));
                if is_twice {
                    let is = names.name(*copy);
                    match is == said {
                        false => line.push_str(&format!(
                            ". Both are called {own}, so this one is {}",
                            plain(&is)
                        )),
                        true => line.push_str(&format!(
                            ". Both are called {own}: {} is this one, and the first is {}",
                            plain(&said),
                            plain(&names.name(*source))
                        )),
                    }
                }
                let mut lines = vec![line];
                lines.extend(stayed(reading, outcome, &[*source], Some(*copy)));
                lines
            }
            Done::Moved {
                from,
                clip,
                in_a_new_row,
                is_renamed,
                gone,
            } => {
                // A later step can have taken it out again.
                if song.get(*clip).is_none() {
                    return vec![];
                }
                // By the name the agent knows it by: a name by its bar is another once it's moved.
                let is = match is_renamed {
                    false => from.clone(),
                    true => format!("{from} to {}", names.name(*clip)),
                };
                // Where it went: a row has only its name, and a place on the timeline the rest as for a new clip.
                let line = match song.value(*clip, "row") {
                    Some(_) => {
                        let place = names.clip_place(*clip);
                        let row = place.strip_prefix("in ").unwrap_or(&place);
                        let is_new = if *in_a_new_row { ", which is new" } else { "" };
                        match is_renamed {
                            false => format!("Moved {is} ({clip}) to {row}{is_new}{unheard}"),
                            true => format!("Moved {is} ({clip}), in {row}{is_new}{unheard}"),
                        }
                    }
                    None => {
                        let tail = added_from(reading, *clip, *in_a_new_row);
                        match is_renamed {
                            false => {
                                let tail = tail.strip_prefix("at ").unwrap_or(&tail);
                                format!("Moved {is} ({clip}) to {tail}")
                            }
                            true => format!("Moved {is} ({clip}), {tail}"),
                        }
                    }
                };
                let mut lines = vec![line];
                let on = track_of(song, *clip).unwrap_or(*clip);
                lines.extend(gone.iter().map(|(node, setting)| {
                    format!(
                        "Its automation of {} is gone: {} has nothing like that. Undo brings it back",
                        names.setting(*node, setting),
                        names.name(on)
                    )
                }));
                lines
            }
            Done::Bars {
                says,
                sources,
                copies,
                more,
            } => {
                let there = copies.iter().copied().filter(|id| song.get(*id).is_some());
                let mut there: Vec<(Ticks, Id, Id)> = there
                    .filter_map(|id| {
                        let at = time_in(song, id, "at")?;
                        Some((at, track_of(song, id)?, id))
                    })
                    .collect();
                // By track, in the order of the list above, and then by time.
                there.sort_by_key(|(at, track, id)| (*track, *at, *id));
                let each = there.iter().map(|(at, track, id)| {
                    let place = names.bars().place(*at);
                    let place = place.strip_suffix("|1").unwrap_or(&place);
                    format!("{}@{place} ({id})", names.name(*track))
                });
                let each: Vec<String> = each.collect();
                let mut lines = vec![match each.is_empty() {
                    true => says.clone(),
                    false => format!("{says}: {}", few(&each)),
                }];
                lines.extend(stayed(reading, outcome, sources, None));
                lines.extend(more.iter().cloned());
                lines
            }
            Done::Track { from, source, copy } => {
                if song.get(*copy).is_none() {
                    return vec![];
                }
                let with = remove::with(reading, *copy);
                let with = match with.is_empty() {
                    true => String::new(),
                    false => format!(", with {}", few(&with)),
                };
                let mut lines = vec![format!(
                    "Copied {from} as {}{with}. Both play the same now, so together they're louder: change one of them, or \
                     turn one down",
                    names.with_id(*copy)
                )];
                lines.extend(stayed(reading, outcome, &[*source], None));
                lines
            }
        }
    }
}
