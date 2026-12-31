//! The two ends of a connection: what an agent calls them, and the cables between them.
use super::add::{Role, role};
use super::connect_tempo;
use crate::about::{entries, few, info, track_of};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::plain;
use crate::{Refusal, tempo};
use song::{Id, Kind, Part, Record, Setting, Value};

pub const TRIGGER: &str = "trigger";

/// Where a connection goes.
pub enum End<'a> {
    Setting(Id, &'a Setting),
    Trigger(Id),
    Whole(Id),
    /// The song's own.
    Tempo,
}

impl End<'_> {
    pub fn name(&self, reading: &Reading) -> String {
        match self {
            End::Setting(id, setting) => reading.names.setting(*id, setting.id),
            End::Trigger(id) => format!("{}.{TRIGGER}", reading.names.name(*id)),
            End::Whole(id) => reading.names.name(*id),
            End::Tempo => tempo::NAME.into(),
        }
    }
}

pub fn has_trigger(reading: &Reading, node: Id) -> bool {
    info(reading.song, node).is_some_and(|info| info.inputs.contains(&TRIGGER))
}

pub fn is_control(reading: &Reading, id: Id) -> bool {
    info(reading.song, id).is_some_and(|info| role(info) == Role::Control)
}

pub fn owner(reading: &Reading, id: Id) -> Option<Id> {
    reading.song.get(id).and_then(Record::owner)
}

/// The settings that something can move, or only those that a sound can.
pub fn can_move(reading: &Reading, node: Id, fast: bool) -> Vec<String> {
    let settings = info(reading.song, node).into_iter();
    let settings = settings.flat_map(|info| &info.settings);
    let some = settings.filter(|s| s.amount.is_some() && (s.fast || !fast));
    some.map(|setting| setting.id.to_string()).collect()
}

/// What `to` or `from` means.
pub fn end<'a>(reading: &Reading<'a>, to: &str) -> Result<End<'a>, Refusal> {
    let names = &reading.names;
    if tempo::is_called(to, names) {
        return Ok(End::Tempo);
    }
    let before = to.trim().rsplit_once('.');
    if let Some((node, _)) = before.filter(|(_, last)| plain(last) == TRIGGER) {
        let node = names.find_one_of(node, &[Kind::Track, Kind::Node])?.id;
        if has_trigger(reading, node) {
            return Ok(End::Trigger(node));
        }
        let all = reading.song.nodes().all().iter();
        let all = all.filter(|info| info.inputs.contains(&TRIGGER));
        let all: Vec<String> = all.map(|info| info.id.to_string()).collect();
        let wrong = format!("{} has no trigger", names.name(node));
        return Err(Refusal::new(wrong, format!("These do: {}", few(&all))));
    }
    // A macro goes by its name alone too, and its knob can be moved.
    let Thing { id, part } = names.find_one_of(to, &[Kind::Track, Kind::Node])?;
    let name = match part {
        Some(Of::Setting(name)) => Some(name),
        // A macro's name alone is its knob.
        None => names.knob(id),
        Some(part) => {
            let wrong = format!("Nothing can move {}", names.part_of(id, part));
            return Err(Refusal::new(wrong, "Set it with \"set\" instead"));
        }
    };
    let setting = name.and_then(|name| info(reading.song, id)?.setting(name));
    if let Some(setting) = setting {
        return Ok(End::Setting(id, setting));
    }
    match id.kind() {
        Kind::Track | Kind::Node => Ok(End::Whole(id)),
        kind => {
            let wrong = format!("{} is a {kind}, so nothing connects to it", names.name(id));
            let fix = "Use a setting, a trigger, a node or a track";
            Err(Refusal::new(wrong, fix))
        }
    }
}

/// Where a connection starts: a track or a node. `word` is the field it's in.
pub fn start(reading: &Reading, from: &str, word: &str) -> Result<Id, Refusal> {
    let names = &reading.names;
    let found = names
        .find_one_of(from, &[Kind::Track, Kind::Node])
        .map_err(|no| a_row(reading, from).unwrap_or(no))?;
    let knob = names.knob(found.id).map(Of::Setting);
    let is_whole = found.part.is_none() || found.part == knob;
    if is_whole && [Kind::Track, Kind::Node].contains(&found.id.kind()) {
        return Ok(found.id);
    }
    let what = match found.part {
        Some(part) => names.part_of(found.id, part),
        None => names.name(found.id),
    };
    let wrong = format!("{what} isn't a track or a node, so no connection starts there");
    let fix = format!("\"{word}\" takes the name of a track or a node, such as bass/envelope");
    Err(Refusal::new(wrong, fix))
}

/// Whoever sees a drum by its row may well try to connect that.
fn a_row(reading: &Reading, from: &str) -> Option<Refusal> {
    let row = plain(from.rsplit('/').next()?);
    let is_called = |entry: &Id| {
        let name = reading.song.value(*entry, "set.name");
        name.is_some_and(|name| name.text().map(plain).as_ref() == Some(&row))
    };
    let mut nodes = reading.song.of(Kind::Node).map(|(id, _)| id);
    let node = nodes.find(|node| entries(reading.song, *node, "rows").iter().any(is_called))?;
    let on = reading.names.name(node);
    let wrong = format!("\"{row}\" is a row in {on}, and a row can't be connected");
    let fix = format!(
        "Use the whole box, {}, or give the {row} a Notes box of its own",
        plain(&on)
    );
    Some(Refusal::new(wrong, fix))
}

/// The cables from one thing right into this part of another.
pub fn cables(reading: &Reading, from: Id, to: Id, into: Option<&str>) -> Vec<Id> {
    let cables = reading.song.naming_of(from, Kind::Cable);
    let same = cables.filter(|id| {
        reading.song.get(*id).is_some_and(|cable| {
            let is = |field| cable.get(field).and_then(Value::id);
            let there = cable.get("into").and_then(Value::text) == into;
            is("from") == Some(from) && is("to") == Some(to) && there
        })
    });
    same.collect()
}

/// What a sound goes into there: a node's own input, the way out of the box that has it, or the end of its track.
pub fn into_sound(reading: &Reading, from: Id, to: Id) -> Option<(Id, &'static str)> {
    let node = match to.kind() {
        Kind::Track => reading.song.own_node(to, Part::Mute)?,
        _ => to,
    };
    let info = info(reading.song, node)?;
    let is_way_out = info.holds_nodes && owner(reading, from) == Some(node);
    let input = info.inputs.first().map(|input| (node, *input));
    input.filter(|_| info.takes_sound() || is_way_out)
}

/// The send from one track to another.
pub fn feed(reading: &Reading, from: Id, to: Id) -> Option<Id> {
    let mut sends = reading.sends(from).into_iter();
    sends.find(|send| send.to == to).map(|send| send.node)
}

/// Everything something goes to, by the names `connect` takes.
pub fn goes_to(reading: &Reading, from: Id) -> Vec<String> {
    let (song, names) = (reading.song, &reading.names);
    // A send's own node stands for the track it goes to.
    let sends = match from.kind() {
        Kind::Track => reading.sends(from),
        _ => vec![],
    };
    let mut all = vec![];
    for cable in song.naming_of(from, Kind::Cable) {
        let Some(cable) = song.get(cable) else {
            continue;
        };
        let is = |field| cable.get(field).and_then(Value::id);
        let Some(to) = is("to").filter(|_| is("from") == Some(from)) else {
            continue;
        };
        if sends.iter().any(|send| send.node == to) {
            continue;
        }
        let into = cable.get("into").and_then(Value::text).unwrap_or_default();
        let setting = info(song, to).and_then(|info| info.setting(into));
        let track = track_of(song, to);
        let at_the_end = track.filter(|track| song.own_node(*track, Part::Mute) == Some(to));
        all.push(match (setting, at_the_end) {
            (Some(setting), _) => names.setting(to, setting.id),
            (None, Some(track)) => names.name(track),
            (None, None) if into == TRIGGER => format!("{}.{TRIGGER}", names.name(to)),
            (None, None) => names.name(to),
        });
    }
    all.extend(connect_tempo::is_on(reading, from).map(|_| tempo::NAME.into()));
    all.extend(sends.iter().map(|send| names.name(send.to)));
    all
}
