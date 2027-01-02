//! One thing in full, for `at`: everything it has, as `edit` takes it. What's on a track is here, and the rest is in
//! `others`.
use super::going::still_heard;
use super::others::{a_macro, a_player, other, whole_song};
use super::outline::{ends, first_in, knob, mix, patch, waiting, with_what_it_plays};
use super::page::{self, Block, Line, Rest};
use super::values::Reading;
use crate::Refusal;
use crate::about::{
    counted, entries, few, info, inside, kind_name, listed, shown_name, time_in, timeline,
};
use crate::edit::{can_be_a_line, is_macro, members, rack_of};
use crate::names::{Of, Thing};
use crate::performed::is_playing;
use crate::places::{Bars, Note, Rows, plain};
use song::{Hold, Id, Kind, Record, Value};
use time::Ticks;

/// Everything one line of `at` asks for. `bars` are as they were written, because what they count depends on the thing.
pub fn full(reading: &Reading, asked: &str, bars: Option<&str>) -> Result<Vec<Block>, Refusal> {
    let word = plain(asked);
    let song = reading.song;
    let some_or = |blocks: Vec<Block>, none: &str| match blocks.is_empty() {
        true => vec![said(&word, none)],
        false => blocks,
    };
    Ok(match word.as_str() {
        "macros" => {
            let macros = inside(song, Id::SONG, Kind::Node).map(|id| a_macro(reading, id));
            some_or(macros.collect(), "The song has no macros.")
        }
        "samples" => {
            let samples = song.of(Kind::Sample).map(|(id, _)| other(reading, id));
            some_or(samples.collect(), "The song has no samples.")
        }
        "waiting" if reading.while_playing() => vec![match &waiting(reading)[..] {
            [] => said(&word, "Nothing is waiting to land."),
            some => said(&word, &format!("Waiting to land:\n{}", some.join("\n"))),
        }],
        "players" => {
            let players = song.of(Kind::Player).map(|(id, _)| a_player(reading, id));
            some_or(players.collect(), "The song has no players.")
        }
        // Only a try gets here with it: of the song, `look` answers it before this.
        "now" => {
            let wrong = "A try isn't playing, so it has no \"now\"";
            return Err(Refusal::new(wrong, "Leave out `try`"));
        }
        "log" | "waiting" => {
            let wrong = format!("look can't show \"{word}\" yet");
            let also = match reading.while_playing() {
                true => "song, macros, samples, players, waiting or now",
                false => "song, macros, samples or players",
            };
            let fix = format!("It can show a track, clip, node or setting, and {also}");
            return Err(Refusal::new(wrong, fix));
        }
        _ => match reading.names.find(asked) {
            Ok(thing) => {
                let mut blocks = in_full(reading, thing, bars)?;
                // The name alone meant the track, so it says what else has it.
                let too = reading.names.track_and_sections(asked);
                blocks.extend(too.map(|(_, sections)| said(&word, &reading.names.too(&sections))));
                blocks
            }
            Err(no) => vec![said(&word, &still_heard(reading, asked).ok_or(no)?)],
        },
    })
}

/// The same for something that's found already.
pub fn in_full(reading: &Reading, thing: Thing, bars: Option<&str>) -> Result<Vec<Block>, Refusal> {
    let Thing { id, part } = thing;
    let owner = reading.song.get(id).and_then(Record::owner);
    Ok(match (id.kind(), part) {
        (Kind::Node, Some(Of::Setting(name))) => vec![setting(reading, id, name, bars)?],
        (Kind::Node, _) if owner == Some(Id::SONG) => vec![a_macro(reading, id)],
        (Kind::Node, _) => vec![node(reading, id)],
        (Kind::Rack, _) => rack(reading, id),
        (Kind::Track, _) => track(reading, id, bars)?,
        (Kind::Clip, _) => clip(reading, id, bars)?,
        (Kind::Curve, _) => vec![curve(reading, id, bars)?],
        (Kind::Song, _) => vec![whole_song(reading)],
        (Kind::Player, _) => vec![a_player(reading, id)],
        _ => vec![other(reading, id)],
    })
}

fn said(name: &str, text: &str) -> Block {
    Block {
        name: name.into(),
        head: text.into(),
        ..Block::default()
    }
}

/// How it's mixed, how it's joined up, then every node and every clip. With `bars`, only the clips on the timeline that
/// play in them.
fn track(reading: &Reading, id: Id, bars: Option<&str>) -> Result<Vec<Block>, Refusal> {
    let song = reading.song;
    let colour = song.value(id, "colour").and_then(|colour| colour.whole());
    let mix = mix(reading, id);
    let head = format!(
        "{}{mix}, colour {}",
        with_what_it_plays(reading, id),
        colour.unwrap_or(1)
    );
    let mut text = vec![head];
    text.extend(patch(reading, id));
    let rows = Rows::of_track(song, id).written();
    if !rows.is_empty() {
        text.push(format!("Its notes have names: {}", rows.join(", ")));
    }
    // Its own nodes are in the first line, with all they have.
    let is_own = |node: &Id| {
        song.get(*node)
            .is_some_and(|node| node.get("own").is_some())
    };
    let own = || inside(song, id, Kind::Node).filter(is_own);
    text.extend(
        reading
            .how_it_failed(id)
            .map(|how| format!("Part of it {how}")),
    );
    text.extend(own().filter_map(|node| {
        let how = reading.how_it_failed(node)?;
        Some(format!("{} {how}", reading.names.name(node)))
    }));
    let joins = reading.sound_from(id);
    let mut blocks = vec![Block {
        name: reading.names.name(id),
        head: text.join("\n  "),
        shows: own()
            .chain([id])
            .chain(inside(song, id, Kind::Rack))
            .chain(joins)
            .collect(),
        ..Block::default()
    }];
    let mut holders = vec![id];
    while let Some(holder) = holders.pop() {
        for node in inside(song, holder, Kind::Node).filter(|node| !is_own(node)) {
            blocks.push(self::node(reading, node));
            holders.push(node);
        }
    }
    let stretch = bars.map(|text| reading.names.bars().read_stretch(text));
    let mut clips = timeline(song, id);
    match stretch.transpose()? {
        Some((from, to)) => clips.retain(|clip| {
            time_in(song, *clip, "at") < Some(to) && ends(reading, *clip) > Some(from)
        }),
        None => {
            let grid = inside(song, id, Kind::Clip);
            clips.extend(grid.filter(|clip| time_in(song, *clip, "at").is_none()));
        }
    }
    for clip in clips {
        blocks.extend(self::clip(reading, clip, None)?);
    }
    Ok(blocks)
}

/// What's in it, in the order of the sound, and what each knob moves. Then each of those in full.
fn rack(reading: &Reading, id: Id) -> Vec<Block> {
    let song = reading.song;
    let track = song.get(id).and_then(Record::owner).unwrap_or(id);
    let sound = reading.flow(track);
    let mut held = members(song, id);
    held.sort_by_key(|node| (first_in(&sound, *node), *node));
    let off = match song.value(id, "on") {
        Some(Value::Switch(false)) => ", switched off",
        _ => "",
    };
    let mut text = vec![format!(
        "{}, a rack on {}{off}",
        reading.names.with_id(id),
        reading.names.name(track)
    )];
    let all: Vec<String> = held.iter().map(|node| reading.short(*node)).collect();
    text.push(format!("In it: {}", listed(&all)));
    for node in held.iter().filter(|node| is_macro(song, **node)) {
        let pinned = match song.value(*node, "pinned") {
            Some(_) => ", pinned",
            None => "",
        };
        text.push(format!("Knob {}{pinned}", knob(reading, *node)));
    }
    let mut blocks = vec![Block {
        name: reading.names.name(id),
        head: text.join("\n  "),
        shows: vec![id],
        ..Block::default()
    }];
    for node in held {
        blocks.push(self::node(reading, node));
        let mut boxed: Vec<Id> = inside(song, node, Kind::Node).collect();
        boxed.sort();
        blocks.extend(boxed.into_iter().map(|node| self::node(reading, node)));
    }
    blocks
}

/// Every setting it has, what moves each, and the lines of its lists.
fn node(reading: &Reading, id: Id) -> Block {
    let song = reading.song;
    let name = reading.names.name(id);
    let Some(info) = info(song, id) else {
        let text = format!("{} isn't a node dawai knows.", reading.short(id));
        return said(&name, &text);
    };
    let mut text = format!("{}, {}", reading.names.with_id(id), kind_name(info));
    let holder = song.get(id).and_then(Record::owner);
    if let Some(holder) = holder.filter(|holder| holder.kind() == Kind::Node) {
        text.push_str(&format!(" in {}", shown_name(song, holder)));
    }
    let in_rack = rack_of(song, id);
    if let Some(rack) = in_rack {
        text.push_str(&format!(", in the rack {}", reading.names.name(rack)));
    }
    if song.value(id, "pinned").is_some() {
        text.push_str(", pinned");
    }
    if song.value(id, "on") == Some(Value::Switch(false)) {
        text.push_str(", switched off");
    } else if !song::is_on(song, id) {
        text.push_str(", off with its rack");
    }
    if reading.is_new(id) {
        text.push_str(", not heard yet");
    }
    let settings = info.settings.iter().map(|s| reading.setting(id, s));
    let settings: Vec<String> = settings.collect();
    if !settings.is_empty() {
        text.push_str(&format!(": {}", settings.join(", ")));
    }
    let moves = reading.moves(id);
    if !moves.is_empty() {
        text.push_str(&format!(". It moves {}", moves.join(", ")));
    }
    let triggered = reading.triggers(id);
    if !triggered.is_empty() {
        text.push_str(&format!(". It triggers {}", triggered.join(", ")));
    }
    let triggers = reading.moving(id, "trigger");
    let triggers = triggers.filter_map(|(_, cable)| cable.get("from")?.id());
    let triggers: Vec<String> = triggers.map(|from| reading.names.name(from)).collect();
    if !triggers.is_empty() {
        text.push_str(&format!(". It's triggered by {}", listed(&triggers)));
    }
    if let Some(how) = reading.how_it_failed(id) {
        text.push_str(&format!(". It {how}"));
    }
    let mut lines = vec![];
    for list in &info.lists {
        for (n, entry) in entries(song, id, list.id).into_iter().enumerate() {
            let values = list.values.iter().map(|value| {
                let is = song.value(entry, &format!("set.{}", value.id));
                format!("{} {}", value.id, reading.value(Some(value), is.as_ref()))
            });
            let values = values.collect::<Vec<_>>().join(", ");
            lines.push(Line {
                text: format!("  {} {} ({entry}): {values}", list.id, n + 1),
                shows: vec![entry],
                rest: Rest::Named(entry.to_string()),
            });
        }
    }
    // Where its sound comes from and goes to is only said of its track.
    let cables = song.naming_of(id, Kind::Cable);
    let cables = cables.filter(|cable| !reading.is_sound(*cable));
    Block {
        name,
        head: text,
        shows: cables.chain([id]).collect(),
        lines,
        ..Block::default()
    }
}

/// Where it is, how it goes round and its notes, and then each of its curves. `bars` are its own.
fn clip(reading: &Reading, id: Id, bars: Option<&str>) -> Result<Vec<Block>, Refusal> {
    let song = reading.song;
    let count = Bars::of_clip(song, id);
    let stretch = bars.map(|text| count.read_stretch(text)).transpose()?;
    let time = |field| time_in(song, id, field).unwrap_or_default();
    let (round, from) = (time("loop"), time("from"));
    let track = song.get(id).and_then(Record::owner);
    let on = track.map_or(String::new(), |track| shown_name(song, track));
    let place = match time_in(song, id, "for") {
        Some(long) => format!("at {}, for {}", reading.starts(id), count.length(long)),
        None => {
            let plays = reading.room.and_then(|room| is_playing(room.stage, id));
            let plays = plays.map_or("not playing".into(), |line| {
                let bars = Bars::of_song(reading.sound);
                let since = bars.bar(line.told_at.unwrap_or_default());
                format!("playing since bar {since}")
            });
            format!("{}, {plays}", reading.names.clip_place(id))
        }
    };
    let mut about = vec![
        format!("{}, a clip on {on} {place}", reading.names.with_id(id)),
        match from.0 {
            0 => format!("It goes round every {}", count.round(round)),
            _ => format!(
                "It goes round every {}, and starts {} into that",
                count.round(round),
                count.length(from)
            ),
        },
        format!("It counts in {}", count.signature()),
    ];
    if reading.is_new(id) {
        about.push("It isn't heard yet".into());
    }
    let rows = track.map(|track| Rows::of_track(song, track));
    let rows = rows.unwrap_or_default();
    let notes = song.naming_of(id, Kind::Note);
    let notes = notes.filter_map(|note| Some((Note::from(song.get(note)?)?, note)));
    let mut notes: Vec<(Note, Id)> = notes.collect();
    notes.sort();
    let all = counted(notes.len(), "note");
    let late = notes.iter().filter(|(note, _)| note.at >= round).count();
    if late > 0 {
        about.push(match late {
            1 => "1 note starts after its loop ends, so nobody hears it".into(),
            _ => format!("{late} notes start after its loop ends, so nobody hears them"),
        });
    }
    let every: Vec<Note> = notes.iter().map(|(note, _)| *note).collect();
    if let Some((from, to)) = stretch {
        notes.retain(|(note, _)| (from..to).contains(&note.at));
    }
    let before = about.join(". ");
    about.push(match (notes.len(), bars) {
        (0, None) => "It has no notes".into(),
        (_, None) => format!("{all}:"),
        (n, Some(bars)) => format!("{n} of its {all} in bars {}:", bars.trim()),
    });
    let lines = notes.iter().map(|(note, id)| Line {
        text: note.written(&count, &rows),
        shows: vec![*id],
        rest: Rest::FromBar(count.bar(note.at)),
    });
    let same = page::Clip {
        notes: every,
        round,
        signature: count.signature(),
        with_id: reading.names.with_id(id),
        before,
    };
    let mut blocks = vec![Block {
        clip: Some(same),
        name: reading.names.name(id),
        head: about.join(". "),
        shows: vec![id],
        lines: lines.collect(),
        noun: Some("note"),
        shows_field: None,
        last_bar: notes.last().map_or(1, |(note, _)| count.bar(note.at)),
        bars: bars.map(|bars| bars.trim().to_string()),
    }];
    for curve in song.naming_of(id, Kind::Curve) {
        blocks.push(self::curve(reading, curve, bars)?);
    }
    Ok(blocks)
}

/// The points of one curve, as `edit` takes them. One in a clip counts the clip's bars.
fn curve(reading: &Reading, id: Id, bars: Option<&str>) -> Result<Block, Refusal> {
    let song = reading.song;
    let record = song.get(id);
    let node = record.and_then(|curve| curve.get("node")?.id());
    let name = record.and_then(|curve| curve.get("setting")?.text());
    let Some((node, name)) = node.zip(name) else {
        return Ok(other(reading, id));
    };
    let clip = record.and_then(Record::owner);
    let count = clip.map(|clip| Bars::of_clip(song, clip));
    let count = count.as_ref().unwrap_or(reading.names.bars());
    let stretch = bars.map(|text| count.read_stretch(text)).transpose()?;
    let setting = info(song, node).and_then(|info| info.setting(name));
    let points = song.naming_of(id, Kind::Point);
    let points = points.filter_map(|point| Some((time_in(song, point, "at")?, point)));
    let mut points: Vec<(Ticks, Id)> = points.collect();
    points.retain(|(at, _)| stretch.is_none_or(|(from, to)| (from..=to).contains(at)));
    points.sort();
    let lines = points.iter().map(|(at, point)| {
        let value = song.value(*point, "value");
        let value = reading.point(setting, value.as_ref());
        let then = song.value(*point, "then");
        let then = then.as_ref().and_then(Value::text).unwrap_or_default();
        // Without a word where it can only hold: "on hold" reads like "paused".
        let only_holds = setting.is_some_and(|setting| !can_be_a_line(setting));
        let then = match only_holds {
            true => String::new(),
            false => format!(" {then}"),
        };
        Line {
            text: format!("{} {value}{then}", count.place(*at)),
            shows: vec![*point],
            rest: Rest::FromBar(count.bar(*at)),
        }
    });
    let place = clip.map_or("the song".into(), |clip| reading.names.name(clip));
    let full_name = reading.names.setting(node, name);
    Ok(Block {
        name: id.to_string(),
        head: format!("{full_name} is automated in {place} ({id}):"),
        shows: vec![id],
        lines: lines.collect(),
        noun: Some("point"),
        shows_field: None,
        last_bar: points.last().map_or(1, |(at, _)| count.bar(*at)),
        bars: bars.map(|bars| bars.trim().to_string()),
        clip: None,
    })
}

/// One setting: its value, its range and what moves it, and the points of its curves.
fn setting(
    reading: &Reading,
    node: Id,
    name: &'static str,
    bars: Option<&str>,
) -> Result<Block, Refusal> {
    let song = reading.song;
    let Some(setting) = info(song, node).and_then(|info| info.setting(name)) else {
        return Ok(self::node(reading, node));
    };
    let movers = reading.movers(node, setting);
    let is_moved = !movers.is_empty() || reading.curves(node, name).next().is_some();
    let moved = reading.moved(node, setting);
    let is = match &moved {
        Some((is, how)) => format!("{is} now: {how}"),
        None if is_moved => format!("{} before anything moves it", reading.before(node, setting)),
        None => reading.now(node, setting),
    };
    let movers = movers.iter().map(|mover| format!(". {mover}"));
    let movers: String = movers.collect();
    let write = |x: f64| setting.write(x, reading.names.notes);
    let range = match setting.holds {
        Hold::Number { low, high } => format!(". It goes from {} to {}", write(low), write(high)),
        Hold::Whole { low, high } => {
            format!(
                ". It goes from {} to {}",
                write(low as f64),
                write(high as f64)
            )
        }
        Hold::Choice(all) => format!(". It can be {}", all.join(", ")),
        _ => String::new(),
    };
    let full_name = reading.names.setting(node, name);
    let mut head = format!("{full_name} is {is}{movers}{range}");
    let in_clip = |curve: &Id| song.get(*curve).and_then(Record::owner);
    let (clips, own): (Vec<Id>, Vec<Id>) = reading
        .curves(node, name)
        .partition(|curve| in_clip(curve).is_some());
    if !clips.is_empty() {
        // A clip counts its own bars, so its curve goes with it.
        let clips = clips.iter().filter_map(in_clip);
        let clips: Vec<String> = clips.map(|clip| reading.names.name(clip)).collect();
        head.push_str(&format!(". It's automated in {}", few(&clips)));
    }
    let mut block = Block::default();
    // The song itself has at most one.
    if let Some(curve) = own.first() {
        block = self::curve(reading, *curve, bars)?;
        head.push_str(match moved {
            Some(_) => ". These are the points of its automation in the song, which isn't heard now:",
            None => {
                ". It's automated in the song, and these points are heard instead of the value above:"
            }
        });
    }
    // Only this setting is shown, so the node itself doesn't count as seen.
    let cables = reading.moving(node, name).map(|(cable, _)| cable);
    block.shows.extend(cables);
    Ok(Block {
        name: full_name,
        head,
        shows_field: Some((node, format!("set.{name}"))),
        ..block
    })
}
