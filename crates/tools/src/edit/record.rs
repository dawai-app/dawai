//! `add: "sample"` with `render`: plays some bars of the song where nobody hears it, and keeps that as a recording. The song
//! goes on meanwhile. The recording is in the song's folder before the edit is done, and goes again if it never is.
use super::act::Act;
use super::step::{Fields, maybe, only};
use super::{Found, Making, Wanted, from_draft, gone_by};
use crate::about::{capital, few, info, inside, nothing_plays, shown_name, time_in, track_of};
use crate::hear::{
    Asked, MOST, MOST_BARS, Pace, Stopped, Why, automated_by_the_timeline, bar_ends, busy,
    cant_play, grid, heard_in, held_up, is_in_grid, is_track, not_loaded, numbers_waiting,
    silent_in, track_for, what_fits, written,
};
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::plain;
use crate::players::clip_of;
use crate::slow::{self, Waits};
use crate::{BroughtIn, Call, Recorder, Recording, Refusal, Sound, Tail, ToHear};
use serde_json::Value as Json;
use song::{AddSample, Id, Kind, Records, Value};
use stage::Ask;
use std::time::Instant;
use time::{TICKS_PER_QUARTER, Ticks};

const EXAMPLE: &str =
    "{\"add\": \"sample\", \"name\": \"Chop\", \"render\": [\"bass\"], \"bars\": \"17-18\"}";
/// Below this peak nobody would hear it, but it may be meant.
const FAINT: f64 = -60.0; // dB

/// What a step asks for.
pub(crate) struct ToRecord {
    pub step: usize,
    name: String,
    what: Heard,
    /// For clips of the grid. Without it, it's bars of the timeline.
    round: Option<Round>,
    from: Ticks,
    to: Ticks,
    /// Without one it's cut at the last bar line.
    tail: Option<Tail>,
    /// The first and the last bar.
    bars: (i64, i64),
}

/// Clips of the grid, once round from silence.
struct Round {
    /// At most one on a track.
    clips: Vec<Id>,
    /// The rows and clips that were asked for, as they're called.
    named: Vec<String>,
}

/// Where the sound is taken.
enum Heard {
    /// As it leaves Master.
    Song,
    /// What arrives at Master of these.
    Tracks(Vec<Id>),
    /// What comes out of this one, before its track's level.
    Node(Id),
}

/// The recording for one of the steps.
pub(crate) struct Recorded {
    pub step: usize,
    pub name: String,
    pub new: BroughtIn,
    /// Which bars of what.
    of: String,
    beats: f64,
    tail: Option<Tail>,
    /// What only an agent is told, and first.
    says: Vec<String>,
    /// What else there is to say of it, to anyone.
    pub notes: Vec<String>,
    /// The players that run in those bars and aren't in it. An agent has been told in `says`.
    pub live: Vec<String>,
    /// How many changes are in it that nobody has heard yet. An agent has been told in `says`.
    pub unheard: usize,
}

/// What a step that recorded something says.
pub struct Done {
    sample: Id,
    says: Vec<String>,
}

fn read(making: &Making, fields: &Fields) -> Result<ToRecord, Refusal> {
    let is_given = |name: &str| fields.get(name).is_some_and(|value| !value.is_null());
    let Some(name) = maybe(fields, "name")? else {
        let fix = format!("Use {EXAMPLE}");
        return Err(Refusal::new("A new sample needs a name", fix));
    };
    let reading = making.reading();
    let names = &reading.names;
    names.can_call(None, None, name)?;
    only(fields, "add", &["add", "name", "render", "bars", "tail"])?;
    if !is_given("render") {
        let wrong =
            "A new sample needs \"render\": the tracks to record, or \"main\" for the whole song";
        return Err(Refusal::new(wrong, format!("Use {EXAMPLE}")));
    }
    let bars = maybe(fields, "bars")?;
    let round = round(
        names,
        &names_in(&fields["render"]).unwrap_or_default(),
        bars,
    )?;
    if bars.is_none() && round.is_none() {
        let wrong =
            "\"render\" needs \"bars\": which bars of the timeline to record, such as \"17-18\"";
        return Err(Refusal::new(wrong, format!("Use {EXAMPLE}")));
    }
    let tail = match fields.get("tail").filter(|tail| !tail.is_null()) {
        None => None,
        Some(tail) => match tail.as_str() {
            Some("cut") => None,
            Some("keep") => Some(Tail::Keep),
            Some("wrap") => Some(Tail::Wrap),
            _ => {
                let wrong = "`tail` is \"cut\", \"keep\" or \"wrap\"";
                return Err(Refusal::new(wrong, "Leave it out for \"cut\""));
            }
        },
    };
    // One that's only tried is refused for what it would take, wherever it stands.
    if making.step > 0 && !making.is_tried {
        let earlier = making.found.iter();
        let earlier = earlier.filter_map(Found::recorded).next().is_some();
        return Err(match earlier {
            true => {
                let fix = "Send the other as an edit of its own";
                Refusal::new("An edit can record once", fix)
            }
            false => Refusal::new(
                "A step with \"render\" comes first in its edit, because it hears the song as it was before the edit",
                "Put it first, or send it as an edit of its own",
            ),
        });
    }
    let render = names_in(&fields["render"])?;
    if let Some(round) = round {
        return of_a_round(names, making.step, name, round, tail);
    }
    let (from, to) = names.bars().read_stretch(bars.unwrap_or_default())?;
    let whole = |name: &&str| {
        let thing = names.find_one_of(name, &[Kind::Track]).ok()?;
        (thing.id.kind() == Kind::Node && thing.part.is_none()).then_some(thing.id)
    };
    if let Some(node) = render.iter().find_map(whole) {
        can_take(names, node)?;
        if render.len() > 1 {
            let wrong = "A node is recorded by itself";
            let fix = format!("Use \"render\": [\"{}\"]", plain(&names.name(node)));
            return Err(Refusal::new(wrong, fix));
        }
        return Ok(ToRecord {
            step: making.step,
            name: name.trim().into(),
            what: Heard::Node(node),
            round: None,
            from,
            to,
            tail,
            bars: (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1))),
        });
    }
    let mut tracks = vec![];
    for name in &render {
        let cant = |what: &str| match what {
            // A whole one was found above.
            "a node" => "dawai can't record a setting, only a node or a track".into(),
            _ => format!("dawai can't record {what} by itself yet"),
        };
        let track = track_for(names, name, "render", bars, &cant)?;
        if !tracks.contains(&track) {
            tracks.push(track);
        }
    }
    if tracks.contains(&Id::MAIN) {
        if tracks.len() > 1 {
            let fix = "Use \"render\": \"main\", or name only tracks";
            return Err(Refusal::new("\"main\" is the whole song already", fix));
        }
        tracks.clear();
    }
    arrives(names, &tracks)?;
    Ok(ToRecord {
        step: making.step,
        name: name.trim().into(),
        what: match tracks.is_empty() {
            true => Heard::Song,
            false => Heard::Tracks(tracks),
        },
        round: None,
        from,
        to,
        tail,
        bars: (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1))),
    })
}

/// The names in `render`.
fn names_in(render: &Json) -> Result<Vec<&str>, Refusal> {
    let all: Option<Vec<&str>> = match render {
        Json::Array(all) => all.iter().map(Json::as_str).collect(),
        one => one.as_str().map(|one| vec![one]),
    };
    all.filter(|all| !all.is_empty()).ok_or_else(|| {
        let fix = "Use \"render\": [\"bass\", \"chords\"], or \"main\" for the whole song";
        Refusal::new("\"render\" takes the names of tracks", fix)
    })
}

/// The rows and clips of the grid that are asked for, if it's those. Without `bars` a name means one of them first, as in `hear`.
fn round(names: &Names, render: &[&str], bars: Option<&str>) -> Result<Option<Round>, Refusal> {
    // With bars, one that a track has too is for the tracks to say, also when two of them have it.
    let is_a_tracks = |name: &str| {
        let is_it = |id| {
            let called = names.records.name(id);
            called.is_some_and(|called| called.eq_ignore_ascii_case(name.trim()))
        };
        is_track(names, name) || names.records.of(Kind::Track).any(|(id, _)| is_it(id))
    };
    let is_round = |name: &&str| is_in_grid(names, name) && (bars.is_none() || !is_a_tracks(name));
    if bars.is_none() {
        on_the_timeline(names, render)?;
    }
    if !render.iter().any(is_round) {
        return Ok(None);
    }
    if bars.is_some() {
        let wrong = "A row or a clip of the grid is recorded once round, without \"bars\"";
        return Err(Refusal::new(wrong, "Leave \"bars\" out"));
    }
    if let Some(other) = render.iter().find(|name| !is_in_grid(names, name)) {
        let other = names.name(names.find_one_of(other, &[Kind::Track])?.id);
        let wrong = "\"render\" takes tracks with \"bars\", or a row or clips of the grid without, and not both";
        let fix = format!("Record {other} in an edit of its own, with \"bars\"");
        return Err(Refusal::new(wrong, fix));
    }
    let Asked::Grid(all) = grid(names, render)? else {
        return Ok(None);
    };
    Ok(Some(Round {
        clips: all.clips,
        named: all.named,
    }))
}

/// A clip that's on the timeline is recorded by its track and its bars.
fn on_the_timeline(names: &Names, render: &[&str]) -> Result<(), Refusal> {
    let records = names.records;
    for name in render {
        let Ok(thing) = names.find_one_of(name, &[Kind::Track]) else {
            continue;
        };
        let clip = thing.id;
        if clip.kind() != Kind::Clip || thing.part.is_some() || is_in_grid(names, name) {
            continue;
        }
        let place = time_in(records, clip, "at").zip(time_in(records, clip, "for"));
        let track = records.get(clip).and_then(song::Record::owner);
        let Some(((at, long), track)) = place.zip(track) else {
            continue;
        };
        let bars = names.bars();
        let bars = written(bars.bar(at), bars.bar(Ticks(at.0 + long.0.max(1) - 1)));
        let wrong = format!("{} is on the timeline, not in the grid", names.name(clip));
        let track = plain(&names.name(track));
        let fix = format!("Record its track: \"render\": [\"{track}\"], \"bars\": \"{bars}\"");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(())
}

/// Once round for the longest of its loops.
fn of_a_round(
    names: &Names,
    step: usize,
    name: &str,
    round: Round,
    tail: Option<Tail>,
) -> Result<ToRecord, Refusal> {
    let records = names.records;
    let loops = round.clips.iter();
    let to = loops
        .filter_map(|&clip| time_in(records, clip, "loop"))
        .max();
    let to = to.unwrap_or_default();
    let owners = round.clips.iter();
    let tracks: Vec<Id> = owners
        .filter_map(|&clip| records.get(clip)?.owner())
        .collect();
    arrives(names, &tracks)?;
    Ok(ToRecord {
        step,
        name: name.trim().into(),
        what: Heard::Tracks(tracks),
        round: Some(round),
        from: Ticks(0),
        to,
        tail,
        bars: (1, names.bars().bar(Ticks(to.0 - 1))),
    })
}

/// Whether anything of these tracks gets to Master.
fn arrives(names: &Names, tracks: &[Id]) -> Result<(), Refusal> {
    let nowhere = |track: &Id| names.records.goes_nowhere(*track);
    if tracks.is_empty() || !tracks.iter().all(nowhere) {
        return Ok(());
    }
    let all: Vec<String> = tracks.iter().map(|track| names.name(*track)).collect();
    let (go, them) = match all.len() {
        1 => ("goes", "it"),
        _ => ("go", "them"),
    };
    let wrong = format!(
        "{} {go} nowhere, so none of {them} reaches {}, and there's nothing to record",
        few(&all),
        names.name(Id::MAIN)
    );
    let fix = format!(
        "{{\"connect\": \"{}\", \"to\": \"main\"}} puts it back",
        plain(&all[0])
    );
    Err(Refusal::new(wrong, fix))
}

/// Whether what comes out of this node can be recorded: it gives sound, and once, not for each note.
fn can_take(names: &Names, node: Id) -> Result<(), Refusal> {
    let records = names.records;
    let instead = |id: Option<Id>| {
        let called = match id {
            None | Some(Id::MAIN) => "main".into(),
            Some(id) => plain(&names.name(id)),
        };
        format!("Use \"render\": [\"{called}\"]")
    };
    let record = records.get(node);
    let owner = record.and_then(song::Record::owner);
    if let Some(holder) = owner.filter(|owner| owner.kind() == Kind::Node) {
        let wrong = format!(
            "{} plays inside {}, once for each note, so dawai can't record it by itself",
            names.name(node),
            names.name(holder)
        );
        return Err(Refusal::new(wrong, instead(Some(holder))));
    }
    let is_own = record.is_some_and(|it| it.get("own").is_some());
    let gives_sound = info(records, node).is_some_and(|info| info.gives_sound);
    if is_own || !gives_sound {
        let wrong = format!(
            "dawai can't record {}. Only a node on a track that sound comes out of",
            names.name(node)
        );
        return Err(Refusal::new(wrong, instead(track_of(records, node))));
    }
    Ok(())
}

/// What has to be recorded for this step, if it isn't yet.
pub fn wants(making: &Making, fields: &Fields) -> Result<Option<Wanted>, Refusal> {
    if making.recorded().is_some() {
        return Ok(None);
    }
    read(making, fields).map(|asked| Some(Wanted::Recording(asked)))
}

/// Puts the recording in the song that's being put together. What the step asks for isn't read again: a track of it can have
/// gone since, and it was there when it was recorded.
pub fn add(making: &mut Making, fields: &Fields) -> Result<Act, Refusal> {
    let Some(recorded) = making.recorded() else {
        return Err(Refusal::new("The recording isn't there", "Try again"));
    };
    let name = maybe(fields, "name")?.unwrap_or_default();
    making.reading().names.can_call(None, None, name)?;
    let Recording { rate, sound } = &recorded.new.recording;
    // One with what rings folded onto its start goes round as it is.
    let is_round = recorded.tail == Some(Tail::Wrap);
    let frames = sound.len() as i64;
    let add = AddSample {
        name: name.trim().into(),
        of: song::Recording {
            file: recorded.new.file.clone(),
            source: Some(recorded.of.clone()),
            rate: i64::from(*rate),
            frames,
            channels: 2,
        },
        root: None,
        beats: Some(recorded.beats),
        loops: is_round.then_some((0, frames)),
    };
    let sample = from_draft(making, |draft| draft.add_sample(add))?;
    Ok(Act::Recorded(Done {
        sample,
        says: [&recorded.says[..], &recorded.notes].concat(),
    }))
}

impl Done {
    pub fn lines(&self, reading: &Reading) -> Vec<String> {
        if reading.song.get(self.sample).is_none() {
            return vec![];
        }
        let mut lines = self.says.clone();
        lines.extend(nothing_plays(reading, self.sample));
        lines
    }
}

impl<'a> Making<'a> {
    fn recorded(&self) -> Option<&'a Recorded> {
        let mut all = self.found.iter().filter_map(Found::recorded);
        all.find(|one| one.step == self.step)
    }
}

/// A track that's recorded, as it was when that began.
struct Track {
    name: String,
    why: Why,
    goes_nowhere: bool,
    /// Why nothing of it arrives, though it plays.
    held_up: Option<String>,
}

/// Has it recorded, unless it's clear at once that it can't be.
pub(crate) fn record(
    call: &mut Call,
    found: Vec<Found>,
    asked: ToRecord,
    steps: usize,
    ask: &Ask,
) -> Result<Waits, Refusal> {
    let called = Instant::now();
    let ToRecord {
        step,
        name,
        what,
        round,
        from,
        to,
        tail,
        bars,
    } = asked;
    let no = move |no| super::in_step(step, steps, no);
    if let Some(bar) = gone_by(call, ask) {
        let wrong = format!("Bar {bar} has already gone by");
        let fix = "Ask for a later bar, or leave `when` out";
        return Err(Refusal::new(wrong, fix));
    }
    let (one, last) = bars;
    if last - one >= MOST_BARS {
        let wrong = "That's more than dawai can record at once";
        let fix = format!("Use fewer bars, such as \"{}\"", written(one, one + 7));
        return Err(no(Refusal::new(wrong, fix)));
    }
    let recorder = call.dawai.recorder().map_err(|why| {
        let fix = "Build the sound from nodes instead";
        no(Refusal::new(format!("dawai can't record: {why}"), fix))
    })?;
    let stage = call.dawai.stage();
    let records = stage.song().records();
    let names = Names::new(records);
    let node = match what {
        Heard::Node(node) => Some(node),
        Heard::Song | Heard::Tracks(_) => None,
    };
    let is_song = matches!(what, Heard::Song);
    let tracks = match what {
        Heard::Tracks(tracks) => tracks,
        Heard::Song | Heard::Node(_) => vec![],
    };
    // Where its sound comes from. None of them is all of the song.
    let sources = match node.and_then(|node| track_of(records, node)) {
        Some(track) if track != Id::MAIN => vec![track],
        _ => tracks.clone(),
    };
    let known: Vec<Track> = tracks
        .iter()
        .map(|&track| {
            let mut why = Why::new(&names, track, round.is_none().then_some((from, to)));
            why.lacks(&not_loaded(&*call.dawai, records, &[track]));
            Track {
                name: names.name(track),
                why,
                goes_nowhere: records.goes_nowhere(track),
                held_up: held_up(&names, track),
            }
        })
        .collect();
    let ends = bar_ends(&names, from, bars);
    let node_name = node.map(|node| names.name(node));
    let all = known.iter().map(|track| &track.name).chain(&node_name);
    let all: Vec<String> = all.cloned().collect();
    let which = match &round {
        Some(round) => few(&round.named),
        None if one == last => format!("bar {one}"),
        None => format!("bars {one}-{last}"),
    };
    let of = match all.is_empty() {
        _ if round.is_some() => format!("{which}, once round"),
        true => format!("{which} of the song"),
        false => format!("{which} of {}", few(&all)),
    };
    let beats = names.bars().beats(Ticks(to.0 - from.0));
    let beats = match beats.as_str() {
        "1" => "1 beat".into(),
        _ => format!("{beats} beats"),
    };
    let mut says = vec![format!("Recorded {name}: {of}, {beats} long")];
    let waiting = numbers_waiting(stage);
    match &waiting[..] {
        [] => {}
        [one] => says.push(format!("{one} hadn't landed yet, and is in it")),
        some => says.push(format!("{} hadn't landed yet, and are in it", few(some))),
    }
    let mut notes = vec![];
    if is_song && has_effects(records) {
        says.push(format!(
            "It has {}'s own effects in it, and goes through them again when it's played. To leave them out, name the \
             tracks",
            names.name(Id::MAIN)
        ));
    }
    let heard = match sources.is_empty() {
        true => {
            let all = records.of(Kind::Track).map(|(id, _)| id);
            all.collect()
        }
        false => sources.clone(),
    };
    let lacks = not_loaded(&*call.dawai, records, &heard);
    notes.extend(silent_in(&lacks, "in it"));
    let lost = silent_in(&lacks, "there");
    if round.is_some() {
        let heard = [&sources[..], &[Id::MAIN]].concat();
        let automated = automated_by_the_timeline(&names, &heard, last);
        let automated = automated.trim().trim_end_matches('.');
        says.extend((!automated.is_empty()).then(|| automated.to_string()));
    }
    // Of one that's on the song nobody knows which tracks it gives something for.
    let mut left_out = match &round {
        Some(_) => vec![],
        None => stage.left_out_of_a_file(Some((from, to)), !sources.is_empty()),
    };
    left_out.retain(|one| {
        let is_in = |track| sources.is_empty() || heard_in(records, track, &sources);
        one.track.is_none_or(is_in)
    });
    let live = left_out.iter().map(|one| shown_name(records, one.player));
    let mut live: Vec<String> = live.collect();
    let line = crate::players::left_out(&names, &left_out, "recording", "record");
    if let Some(round) = &round {
        live = running_on(stage, records, &round.clips);
        says.extend((!live.is_empty()).then(|| {
            format!(
                "What {} plays live isn't in it, only the written notes",
                few(&live)
            )
        }));
    }
    // Whoever puts these together ends each.
    says.extend(line.map(|line| line.trim_end_matches('.').to_string()));
    let what = match node {
        Some(node) => ToHear::Leaving { from, to, node },
        None if is_song => ToHear::Bars {
            from,
            to,
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        },
        None => ToHear::Arriving {
            from,
            to,
            tracks,
            launched: round
                .as_ref()
                .map_or_else(Vec::new, |round| round.clips.clone()),
        },
    };
    let what = match tail {
        Some(tail) => ToHear::Tailed {
            what: Box::new(what),
            tail,
        },
        None => what,
    };
    let beats = (to.0 - from.0) as f64 / TICKS_PER_QUARTER as f64;
    slow::render(call, found, busy(), what, move |sound, is_wanted| {
        let sound = sound.map_err(|why| no(cant_play(why)))?;
        let taken = take(sound, &*recorder, tail, called, is_wanted);
        let taken = taken.map_err(|stopped| {
            no(match stopped {
                Cant::Stopped(Stopped::Busy) => busy(),
                Cant::Stopped(Stopped::CantPlay(why)) => cant_play(why),
                Cant::Stopped(Stopped::TooLong(_)) if round.is_some() => Refusal::new(
                    format!("{which} would take too long to record"),
                    "Record fewer clips at once, or ones with a shorter loop",
                ),
                Cant::Stopped(Stopped::TooLong(fits)) => {
                    let (what, can, bars) = what_fits(bars, &ends, fits);
                    Refusal::new(
                        format!("{what} would take too long to record"),
                        format!(
                            "dawai can do about {can} of this song at once. Use \"bars\": \"{bars}\""
                        ),
                    )
                }
                Cant::Room(why) => {
                    let wrong = format!("{name} doesn't fit: {why}");
                    Refusal::new(wrong, "Record fewer bars")
                }
            })
        })?;
        if taken.peak == 0.0 && !taken.broken.is_empty() {
            let broken = few(&taken.broken);
            let fix = "If you've just changed it, undo that. Otherwise remove it";
            let wrong =
                format!("Nothing is heard in {which}, because {broken} broke while it played");
            return Err(no(Refusal::new(wrong, fix)));
        }
        if taken.peak == 0.0 {
            return Err(no(match &node_name {
                Some(node) => Refusal::new(
                    match &lost {
                        Some(lost) => format!("Nothing comes out of {node} in {which}. {lost}"),
                        None => format!("Nothing comes out of {node} in {which}"),
                    },
                    "Use bars where something plays through it",
                ),
                None => silent(&known, &taken, &which),
            }));
        }
        // It would pile up on itself, louder than the track ever is.
        if tail == Some(Tail::Wrap) && taken.rang.as_ref().is_some_and(|rang| rang.is_faded) {
            let (end, cut) = match round.is_some() {
                true => ("loop", "the loop's end"),
                false => ("last bar", "the last bar"),
            };
            let wrong = format!(
                "It still sounds 30 s after the {end}, so what rings can't be folded onto the start"
            );
            return Err(no(Refusal::new(wrong, format!("Cut it at {cut} instead"))));
        }
        let (mut says, mut notes) = (says, notes);
        let end = if round.is_some() { "loop" } else { "bars" };
        if let (Some(tail), Some(rang)) = (tail, &taken.rang) {
            match (tail, &rang.long) {
                (_, None) => notes.push(format!("Nothing rang on after the {end}")),
                (Tail::Keep, Some(long)) => {
                    notes.push(format!("It rings on for {long} after the {end}"));
                }
                (Tail::Wrap, Some(long)) => {
                    let peak = 20.0 * f64::from(taken.peak).log10();
                    let turn_down = match peak > 0.0 {
                        true => ", so turn down what plays it",
                        false => "",
                    };
                    let line = format!(
                        "What rang on for {long} is folded onto the start. Its peak is {peak:+.1} dB{turn_down}"
                    );
                    // One that's too loud is for a person to know too.
                    match peak > 0.0 {
                        true => notes.push(line),
                        false => says.push(line),
                    }
                }
            }
            if rang.is_faded {
                notes.push("It still sounded after 30 s, and is faded out there".into());
            }
        }
        for ((track, sounds), pitches) in known.iter().zip(&taken.each).zip(&taken.pitches) {
            if track.goes_nowhere {
                notes.push(format!("{} goes nowhere, so it isn't in it", track.name));
            } else if let Some(why) = why(track, *sounds, pitches) {
                notes.push(format!("Nothing is heard from {} in it. {why}", track.name));
            }
        }
        let peak = 20.0 * f64::from(taken.peak).log10();
        if peak < FAINT {
            notes.push(format!("It's almost silent: its peak is {peak:.0} dB"));
        }
        if !taken.broken.is_empty() {
            let broken = few(&taken.broken);
            notes.push(format!(
                "{broken} broke while this was recorded, and is silent in it from there on"
            ));
        }
        let new = recorder.keep(taken.recording).map_err(|why| {
            let wrong = format!("{name} couldn't be kept: {why}");
            no(Refusal::new(wrong, "Ask the person to look at it"))
        })?;
        Ok(Found::Recorded(Recorded {
            step,
            name,
            new,
            of,
            // What it lasts beyond its bars goes at the same pace, so a place in beats stays where it was.
            beats: beats * taken.times,
            tail,
            says,
            notes,
            live,
            unheard: waiting.len(),
        }))
    })
}

/// The players that run on these clips.
fn running_on(stage: &stage::Stage, records: &Records, clips: &[Id]) -> Vec<String> {
    let running = stage.players().into_iter().filter(|(player, is)| {
        let on = clip_of(records, *player);
        matches!(is, stage::PlayerIs::Running { .. }) && on.is_some_and(|on| clips.contains(&on))
    });
    running
        .map(|(player, _)| shown_name(records, player))
        .collect()
}

/// Whether Master does something to the sound besides its own mute and level.
fn has_effects(records: &Records) -> bool {
    let mut nodes = inside(records, Id::MAIN, Kind::Node);
    nodes.any(|node| {
        let is_own = records.get(node).is_some_and(|it| it.get("own").is_some());
        !is_own && records.value(node, "on") == Some(Value::Switch(true))
    })
}

/// `It's muted`: why nothing is heard from a track. `None` if it is heard.
fn why(track: &Track, sounds: bool, pitches: &[i64]) -> Option<String> {
    if sounds {
        return track.held_up.clone();
    }
    let says = track.why.reason(pitches);
    let rest = says.strip_prefix("silent").unwrap_or(&says);
    let rest = rest.strip_prefix(", and ").or(rest.strip_prefix(". "));
    Some(capital(rest.unwrap_or(&says)))
}

/// For when nothing at all arrived.
fn silent(known: &[Track], taken: &Taken, bars: &str) -> Refusal {
    let heard: Vec<&Track> = known.iter().filter(|track| !track.goes_nowhere).collect();
    let names: Vec<String> = heard.iter().map(|track| track.name.clone()).collect();
    if names.is_empty() {
        return Refusal::new(
            format!("Nothing is heard in {bars}"),
            "Use bars where something plays",
        );
    }
    let reasons = known.iter().zip(&taken.each).zip(&taken.pitches);
    let reasons = reasons.filter(|((track, _), _)| !track.goes_nowhere);
    let reasons: Vec<String> = reasons
        .map(|((track, sounds), pitches)| {
            let why = why(track, *sounds, pitches);
            let why = why.unwrap_or_else(|| "It isn't clear why".into());
            match heard.len() {
                1 => why,
                _ => format!("{}: {why}", track.name),
            }
        })
        .collect();
    let wrong = format!("Nothing is heard from {} in {bars}", few(&names));
    Refusal::new(wrong, reasons.join(". "))
}

enum Cant {
    Stopped(Stopped),
    Room(String),
}

struct Taken {
    recording: Recording,
    /// How many times as long as its bars it is.
    times: f64,
    /// Only with a tail.
    rang: Option<Rang>,
    /// The highest of all its samples. 0 if nothing arrived.
    peak: f32,
    /// Whether anything came out of each track.
    each: Vec<bool>,
    pitches: Vec<Vec<i64>>,
    broken: Vec<String>,
}

/// What rang after the last bar.
struct Rang {
    /// `3.2 s`. None if nothing did.
    long: Option<String>,
    /// It never went quiet.
    is_faded: bool,
}

/// Adds what comes after the first `long` samples onto the start, round and round. What's left is exactly that long.
fn fold(sound: &mut Vec<[f32; 2]>, long: usize) {
    for at in long..sound.len() {
        let [left, right] = sound[at];
        let onto = &mut sound[at % long];
        *onto = [onto[0] + left, onto[1] + right];
    }
    sound.truncate(long);
}

fn peak_of(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |peak, x| peak.max(x.abs()))
}

/// All of the last place that's listened to: what arrives at Master after the tracks, or the final mix by itself.
fn take(
    sound: &mut dyn Sound,
    recorder: &dyn Recorder,
    tail: Option<Tail>,
    called: Instant,
    is_wanted: &dyn Fn() -> bool,
) -> Result<Taken, Cant> {
    let (waited, began) = (called.elapsed(), Instant::now());
    if waited >= MOST {
        return Err(Cant::Stopped(Stopped::Busy));
    }
    let (rate, samples) = (sound.rate(), sound.samples());
    recorder.has_room(samples).map_err(Cant::Room)?;
    let pitches = sound.pitches();
    let mut each = vec![false; pitches.len()];
    let mut all: Vec<[f32; 2]> = Vec::with_capacity(samples);
    while let Some(pieces) = sound.piece() {
        // Whoever asked has gone. Nothing has been written yet.
        if !is_wanted() {
            return Err(Cant::Stopped(Stopped::Busy));
        }
        for (sounds, piece) in each.iter_mut().zip(pieces.iter().skip(1)) {
            *sounds |= piece.iter().any(|sample| *sample != [0.0; 2]);
        }
        for sample in pieces.last().into_iter().flatten() {
            // As the file has it.
            let sample = sample.map(|x| if x.is_finite() { x } else { 0.0 });
            all.push(sample);
        }
        // With a tail there can be more to come than at first.
        let samples = match tail {
            Some(_) => sound.samples(),
            None => samples,
        };
        let pace = Pace {
            times: 1.0,
            done: all.len() as f64 / f64::from(rate),
            all: samples as f64 / f64::from(rate),
            took: began.elapsed(),
        };
        pace.is_in_time(waited, MOST).map_err(|stopped| {
            // What's said to fit is a number of bars, and what's listened to after them takes its time too.
            let after = sound
                .rings()
                .map_or(0, |(bars, _)| samples.saturating_sub(bars));
            Cant::Stopped(match stopped {
                Stopped::TooLong(fits) => {
                    Stopped::TooLong((fits - after as f64 / f64::from(rate)).max(0.0))
                }
                other => other,
            })
        })?;
    }
    let mut times = 1.0;
    let rang = sound.rings().filter(|(bars, _)| *bars > 0);
    let rang = rang.map(|(bars, ends)| {
        all.truncate(ends);
        if tail == Some(Tail::Wrap) {
            fold(&mut all, bars);
        }
        times = all.len() as f64 / bars as f64;
        let long = (ends > bars).then(|| (ends - bars) as f64 / f64::from(rate));
        Rang {
            long: long.map(|long| format!("{long:.1} s")),
            is_faded: sound.still_sounding(),
        }
    });
    if tail.is_some() {
        recorder.has_room(all.len()).map_err(Cant::Room)?;
    }
    let peak = peak_of(&all);
    let broken = sound.broken();
    let song = sound.song();
    let broken = broken.into_iter().map(|node| shown_name(song, node));
    let broken = broken.collect();
    Ok(Taken {
        recording: Recording {
            rate,
            sound: all.into(),
        },
        times,
        rang,
        peak,
        each,
        pitches,
        broken,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_rings_is_added_round_and_round() {
        let mut sound: Vec<[f32; 2]> = (1..=8).map(|n| [n as f32, -(n as f32)]).collect();
        fold(&mut sound, 3);
        assert_eq!(sound, [[12.0, -12.0], [15.0, -15.0], [9.0, -9.0]]);
        // Nothing rings, or not even all of it is there.
        fold(&mut sound, 3);
        assert_eq!(sound[0], [12.0, -12.0]);
        fold(&mut sound, 5);
        assert_eq!(sound.len(), 3);
    }
}
