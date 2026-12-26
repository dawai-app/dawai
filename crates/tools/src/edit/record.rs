//! `add: "sample"` with `render`: plays some bars of the song where nobody hears it, and keeps that as a recording. The song
//! goes on meanwhile. The recording is in the song's folder before the edit is done, and goes again if it never is.
use super::act::Act;
use super::step::{Fields, maybe, only};
use super::{Found, Making, Wanted, from_draft, gone_by};
use crate::about::{capital, few, inside, nothing_plays, shown_name};
use crate::hear::{
    MOST, MOST_BARS, Pace, Stopped, Why, bar_ends, busy, cant_play, heard_in, held_up, not_loaded,
    numbers_waiting, track_for, what_fits, written,
};
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::plain;
use crate::slow::{self, Waits};
use crate::{BroughtIn, Call, Recorder, Recording, Refusal, Sound, ToHear};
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
    /// None of them is the whole song.
    tracks: Vec<Id>,
    from: Ticks,
    to: Ticks,
    /// The first and the last bar.
    bars: (i64, i64),
}

/// The recording for one of the steps.
pub(crate) struct Recorded {
    pub step: usize,
    pub name: String,
    pub new: BroughtIn,
    /// Which bars of what.
    of: String,
    beats: f64,
    /// What else there is to say of it.
    says: Vec<String>,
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
    if is_given("tail") {
        let fix = "Leave it out: the recording ends at the last bar line";
        return Err(Refusal::new("dawai can't use \"tail\" yet", fix));
    }
    only(fields, "add", &["add", "name", "render", "bars"])?;
    if !is_given("render") {
        let wrong =
            "A new sample needs \"render\": the tracks to record, or \"main\" for the whole song";
        return Err(Refusal::new(wrong, format!("Use {EXAMPLE}")));
    }
    let Some(bars) = maybe(fields, "bars")? else {
        let wrong =
            "\"render\" needs \"bars\": which bars of the timeline to record, such as \"17-18\"";
        return Err(Refusal::new(wrong, format!("Use {EXAMPLE}")));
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
    let (from, to) = names.bars().read_stretch(bars)?;
    let render: Option<Vec<&str>> = match &fields["render"] {
        Json::Array(all) => all.iter().map(Json::as_str).collect(),
        one => one.as_str().map(|one| vec![one]),
    };
    let render: Vec<&str> = render.filter(|all| !all.is_empty()).ok_or_else(|| {
        let fix = "Use \"render\": [\"bass\", \"chords\"], or \"main\" for the whole song";
        Refusal::new("\"render\" takes the names of tracks", fix)
    })?;
    let mut tracks = vec![];
    for name in &render {
        let cant = |what: &str| format!("dawai can't record {what} by itself yet");
        let track = track_for(names, name, "render", Some(bars), &cant)?;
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
    let nowhere = |track: &Id| reading.song.goes_nowhere(*track);
    if !tracks.is_empty() && tracks.iter().all(nowhere) {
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
        return Err(Refusal::new(wrong, fix));
    }
    Ok(ToRecord {
        step: making.step,
        name: name.trim().into(),
        tracks,
        from,
        to,
        bars: (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1))),
    })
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
    let add = AddSample {
        name: name.trim().into(),
        of: song::Recording {
            file: recorded.new.file.clone(),
            source: Some(recorded.of.clone()),
            rate: i64::from(*rate),
            frames: sound.len() as i64,
            channels: 2,
        },
        root: None,
        beats: Some(recorded.beats),
        loops: None,
    };
    let sample = from_draft(making, |draft| draft.add_sample(add))?;
    Ok(Act::Recorded(Done {
        sample,
        says: recorded.says.clone(),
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
        tracks,
        from,
        to,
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
    let known: Vec<Track> = tracks
        .iter()
        .map(|&track| Track {
            name: names.name(track),
            why: Why::new(&names, track, Some((from, to))),
            goes_nowhere: records.goes_nowhere(track),
            held_up: held_up(&names, track),
        })
        .collect();
    let ends = bar_ends(&names, from, bars);
    let all: Vec<String> = known.iter().map(|track| track.name.clone()).collect();
    let which = match one == last {
        true => format!("bar {one}"),
        false => format!("bars {one}-{last}"),
    };
    let of = match all.is_empty() {
        true => format!("{which} of the song"),
        false => format!("{which} of {}", few(&all)),
    };
    let beats = names.bars().beats(Ticks(to.0 - from.0));
    let beats = match beats.as_str() {
        "1" => "1 beat".into(),
        _ => format!("{beats} beats"),
    };
    let mut says = vec![format!("Recorded {name}: {of}, {beats} long")];
    match &numbers_waiting(stage)[..] {
        [] => {}
        [one] => says.push(format!("{one} hadn't landed yet, and is in it")),
        some => says.push(format!("{} hadn't landed yet, and are in it", few(some))),
    }
    if tracks.is_empty() && has_effects(records) {
        says.push(format!(
            "It has {}'s own effects in it, and goes through them again when it's played. To leave them out, name the \
             tracks",
            names.name(Id::MAIN)
        ));
    }
    let heard = match tracks.is_empty() {
        true => {
            let all = records.of(Kind::Track).map(|(id, _)| id);
            all.collect()
        }
        false => tracks.clone(),
    };
    match &not_loaded(&*call.dawai, records, &heard)[..] {
        [] => {}
        [one] => says.push(format!(
            "The recording \"{one}\" isn't loaded, so it's silent in it"
        )),
        some => says.push(format!(
            "The recordings {} aren't loaded, so they're silent in it",
            few(some)
        )),
    }
    // Of one that's on the song nobody knows which tracks it gives something for.
    let mut left_out = stage.left_out_of_a_file(Some((from, to)), !tracks.is_empty());
    left_out.retain(|one| {
        let is_in = |track| tracks.is_empty() || heard_in(records, track, &tracks);
        one.track.is_none_or(is_in)
    });
    let line = crate::players::left_out(&names, &left_out, "recording", "record");
    // Whoever puts these together ends each.
    says.extend(line.map(|line| line.trim_end_matches('.').to_string()));
    let what = match tracks.is_empty() {
        true => ToHear::Bars {
            from,
            to,
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        },
        false => ToHear::Arriving { from, to, tracks },
    };
    let beats = (to.0 - from.0) as f64 / TICKS_PER_QUARTER as f64;
    slow::render(call, found, busy(), what, move |sound, is_wanted| {
        let sound = sound.map_err(|why| no(cant_play(why)))?;
        let taken = take(sound, &*recorder, called, is_wanted);
        let taken = taken.map_err(|stopped| {
            no(match stopped {
                Cant::Stopped(Stopped::Busy) => busy(),
                Cant::Stopped(Stopped::CantPlay(why)) => cant_play(why),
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
            return Err(no(silent(&known, &taken, &which)));
        }
        let mut says = says;
        for ((track, sounds), pitches) in known.iter().zip(&taken.each).zip(&taken.pitches) {
            if track.goes_nowhere {
                says.push(format!("{} goes nowhere, so it isn't in it", track.name));
            } else if let Some(why) = why(track, *sounds, pitches) {
                says.push(format!("Nothing is heard from {} in it. {why}", track.name));
            }
        }
        let peak = 20.0 * f64::from(taken.peak).log10();
        if peak < FAINT {
            says.push(format!("It's almost silent: its peak is {peak:.0} dB"));
        }
        if !taken.broken.is_empty() {
            let broken = few(&taken.broken);
            says.push(format!(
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
            beats,
            says,
        }))
    })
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
    /// The highest of all its samples. 0 if nothing arrived.
    peak: f32,
    /// Whether anything came out of each track.
    each: Vec<bool>,
    pitches: Vec<Vec<i64>>,
    broken: Vec<String>,
}

/// All of the last place that's listened to: what arrives at Master after the tracks, or the final mix by itself.
fn take(
    sound: &mut dyn Sound,
    recorder: &dyn Recorder,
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
    let mut peak = 0.0f32;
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
            peak = peak.max(sample[0].abs()).max(sample[1].abs());
            all.push(sample);
        }
        let pace = Pace {
            times: 1.0,
            done: all.len() as f64 / f64::from(rate),
            all: samples as f64 / f64::from(rate),
            took: began.elapsed(),
        };
        pace.is_in_time(waited, MOST).map_err(Cant::Stopped)?;
    }
    let broken = sound.broken();
    let song = sound.song();
    let broken = broken.into_iter().map(|node| shown_name(song, node));
    let broken = broken.collect();
    Ok(Taken {
        recording: Recording {
            rate,
            sound: all.into(),
        },
        peak,
        each,
        pitches,
        broken,
    })
}
