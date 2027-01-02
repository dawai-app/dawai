//! Connects two things, and takes that away again. What goes into what is the song's own rule: what's refused here is what
//! can be said better with the names an agent used.
use super::ends::{
    End, TRIGGER, cables, can_move, end, feed, goes_to, into_sound, is_control, owner, start,
};
use super::step::{Fields, maybe, only};
use super::{Making, connect_tempo, from_draft, send};
use crate::Refusal;
use crate::about::{few, listed, shown_name, track_of};
use crate::look::values::Reading;
use crate::places::plain;
use song::{Id, Kind, Outcome, Record, Records, Setting, Step, Value};
use std::borrow::Cow;

/// What a `connect` comes down to.
pub enum Work {
    /// It was like that.
    Nothing(String),
    Steps(Vec<Make>, String),
    /// With what the send was before, if it was there.
    Send(song::AddSend, Option<send::Was>),
}

pub enum Make {
    Cable(Vec<(&'static str, Value)>),
    Set(Id, &'static str, Value),
}

pub fn connect(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "connect", &["connect", "to", "by", "tap"])?;
    let example =
        "Use {\"connect\": \"bass/envelope\", \"to\": \"bass/filter.cutoff\", \"by\": \"+12 st\"}";
    let Some(from) = maybe(fields, "connect")? else {
        return Err(Refusal::new("\"connect\" needs a name", example));
    };
    let Some(to) = maybe(fields, "to")? else {
        let fix = "Name a setting, a trigger, a node or a track";
        return Err(Refusal::new("\"connect\" needs \"to\"", fix));
    };
    let by = match fields.get("by") {
        // A plain number is fine here too.
        Some(serde_json::Value::Number(x)) => Some(x.to_string()),
        _ => maybe(fields, "by")?.map(str::to_string),
    };
    let (by, tap) = (by.as_deref(), maybe(fields, "tap")?);
    let work = {
        let reading = draft.reading();
        let from = start(&reading, from, "connect")?;
        match end(&reading, to)? {
            End::Setting(node, setting) => control(&reading, from, node, setting, by, tap)?,
            End::Trigger(node) => trigger(&reading, from, node, by, tap)?,
            End::Whole(to) if from.kind() == Kind::Track => {
                send::send(&reading, from, to, by, tap)?
            }
            End::Whole(to) => sound(&reading, from, to, by, tap)?,
            End::Tempo => connect_tempo::connect(&reading, from, by, tap)?,
        }
    };
    match work {
        Work::Nothing(says) => Ok(says),
        Work::Steps(make, says) => {
            from_draft(draft, |draft| {
                make.into_iter().try_for_each(|make| {
                    let step = match make {
                        Make::Cable(ends) => Step::make(draft.new_id(Kind::Cable), ends),
                        Make::Set(id, field, to) => Step::set(id, field, to),
                    };
                    draft.step(step)
                })
            })?;
            Ok(says)
        }
        Work::Send(send, was) => {
            let (from, to) = (send.from, send.to);
            from_draft(draft, |draft| draft.send(send))?;
            Ok(send::sent(&draft.reading(), from, to, was))
        }
    }
}

pub fn already(from: &str, to: &str) -> Work {
    Work::Nothing(format!("{from} was already connected to {to} like that"))
}

/// `tap` is only for what a track gives.
pub fn no_tap(tap: Option<&str>) -> Result<(), Refusal> {
    match tap {
        None => Ok(()),
        Some(_) => {
            let wrong = "Only a track's send or trigger has a \"tap\"";
            Err(Refusal::new(wrong, "Leave it out"))
        }
    }
}

/// Where a trigger or a sound that moves something leaves its track. A node has no such places.
fn read_tap(from: Id, tap: Option<&str>) -> Result<Option<&'static str>, Refusal> {
    if from.kind() != Kind::Track {
        return no_tap(tap).map(|()| None);
    }
    let Some(tap) = tap else { return Ok(None) };
    let word = plain(tap);
    let found = ["raw", "before", "after"]
        .into_iter()
        .find(|one| *one == word);
    found.map(Some).ok_or_else(|| {
        let fix = "It can be \"raw\", \"before\" or \"after\"";
        Refusal::new(format!("\"tap\" can't be \"{tap}\""), fix)
    })
}

/// Whether a cable's `tap` has to change, and what it is.
fn other_tap(reading: &Reading, cable: Id, tap: Option<&'static str>) -> Option<&'static str> {
    let is = reading.song.value(cable, "tap");
    tap.filter(|tap| is.as_ref().and_then(Value::text) != Some(*tap))
}

fn ends(
    from: Id,
    tap: Option<&'static str>,
    to: Id,
    into: &'static str,
) -> Vec<(&'static str, Value)> {
    let mut ends = vec![("from", Value::from(from))];
    if from.kind() == Kind::Track {
        ends.push(("tap", tap.unwrap_or("raw").into()));
    }
    ends.extend([("to", to.into()), ("into", into.into())]);
    ends
}

/// How far a control could move this setting, as an agent writes it.
fn such_as(setting: &Setting) -> &'static str {
    let one = setting.amount_written.write(1.0);
    match () {
        _ if one.ends_with("st") => "+12 st",
        _ if one.ends_with("dB") => "+6 dB",
        _ if one.ends_with('%') => "+20 %",
        _ if one.starts_with(['x', '×']) => "x2",
        _ => "+2",
    }
}

/// The `by` that the refusal would ask for, if it isn't in the unit the setting is in. `find` says it beside the setting, so
/// that an agent is right the first time.
pub fn by_in_another_unit(setting: &Setting) -> Option<&'static str> {
    setting.amount.as_ref()?;
    let by = such_as(setting);
    let own = setting.written.write(1.0);
    let another = by.starts_with('x') || (by.ends_with("st") && !own.ends_with("st"));
    another.then_some(by)
}

/// Something that moves a setting: a control, or a sound if the setting is fast.
fn control(
    reading: &Reading,
    from: Id,
    node: Id,
    setting: &Setting,
    by: Option<&str>,
    tap: Option<&str>,
) -> Result<Work, Refusal> {
    let names = &reading.names;
    let (from_name, to_name) = (names.name(from), names.setting(node, setting.id));
    if setting.amount.is_none() {
        let is = reading.before(node, setting);
        let is = if is == "nothing" { "none" } else { &is };
        let wrong = format!("Nothing can move {to_name}");
        let fix = format!("Set it: {{\"set\": {{\"{}\": \"{is}\"}}}}", plain(&to_name));
        return Err(Refusal::new(wrong, fix));
    }
    if !is_control(reading, from) && !setting.fast {
        let wrong = format!("{from_name} is a sound, and can't move {to_name}");
        let fix = match &can_move(reading, node, true)[..] {
            [] => "Use an LFO or an envelope".into(),
            some => format!("Use an LFO or an envelope. It can move {}", few(some)),
        };
        return Err(Refusal::new(wrong, fix));
    }
    if owner(reading, from) == Some(node) {
        let on = names.name(node);
        let wrong = format!(
            "{} is in {on}, so it can't move {on} itself",
            shown_name(reading.song, from)
        );
        let fix = "Move a setting of a node in it, or use a control outside the box";
        return Err(Refusal::new(wrong, fix));
    }
    let example = such_as(setting);
    leaves_its_box(reading, from, node, &to_name, Some(by.unwrap_or(example)))?;
    let Some(by) = by else {
        let wrong = format!("\"connect\" needs \"by\" here: how far {from_name} moves {to_name}");
        return Err(Refusal::new(wrong, format!("Use \"by\": \"{example}\"")));
    };
    let amount = setting.read_amount(by);
    let amount = amount.map_err(|fix| match setting.amount_written.read(by) {
        Some(_) => Refusal::new(format!("\"{by}\" is too far for {to_name}"), fix),
        None => Refusal::new(
            format!("\"{by}\" can't be how far {to_name} moves"),
            format!("Use \"by\": \"{example}\""),
        ),
    })?;
    let amount = amount.number().unwrap_or_default();
    let write = |x: f64| setting.amount_written.write(x);
    let tap = read_tap(from, tap)?;
    let Some(cable) = cables(reading, from, node, Some(setting.id))
        .first()
        .copied()
    else {
        let mut ends = ends(from, tap, node, setting.id);
        ends.push(("amount", amount.into()));
        let says = format!(
            "Connected {from_name} to {to_name}, {} at full",
            write(amount)
        );
        return Ok(Work::Steps(vec![Make::Cable(ends)], says));
    };
    let was = reading.song.value(cable, "amount");
    let was = was.and_then(|was| was.number()).unwrap_or_default();
    let tap = other_tap(reading, cable, tap);
    if was == amount && tap.is_none() {
        return Ok(already(&from_name, &to_name));
    }
    let mut make = vec![Make::Set(cable, "amount", amount.into())];
    make.extend(tap.map(|tap| Make::Set(cable, "tap", tap.into())));
    let mut says = format!("{from_name} moves {to_name} {} at full", write(amount));
    if was != amount {
        says.push_str(&format!(". It was {}", write(was)));
    }
    if let Some(tap) = tap {
        says.push_str(&format!(". It's taken from {} now", tap_words(tap)));
    }
    Ok(Work::Steps(make, says))
}

fn tap_words(tap: &str) -> &'static str {
    match tap {
        "before" => "before its level",
        "after" => "after its level",
        _ => "before its mute",
    }
}

fn trigger(
    reading: &Reading,
    from: Id,
    node: Id,
    by: Option<&str>,
    tap: Option<&str>,
) -> Result<Work, Refusal> {
    let (from_name, node_name) = (reading.names.name(from), reading.names.name(node));
    if is_control(reading, from) {
        return Err(only_a_setting(reading, from, node));
    }
    if by.is_some() {
        let fix = format!("Leave it out, and set {node_name} to say how much it does");
        return Err(Refusal::new("A trigger has no \"by\"", fix));
    }
    let tap = read_tap(from, tap)?;
    let to_name = format!("{node_name}.{TRIGGER}");
    leaves_its_box(reading, from, node, &to_name, None)?;
    let there = cables(reading, from, node, Some(TRIGGER));
    let Some(cable) = there.first().copied() else {
        let make = Make::Cable(ends(from, tap, node, TRIGGER));
        let says = format!("Connected {from_name} to {to_name}");
        return Ok(Work::Steps(vec![make], says));
    };
    let Some(tap) = other_tap(reading, cable, tap) else {
        return Ok(already(&from_name, &to_name));
    };
    let says = format!(
        "{from_name} triggers {node_name} from {} now",
        tap_words(tap)
    );
    Ok(Work::Steps(vec![Make::Set(cable, "tap", tap.into())], says))
}

/// A control only moves settings.
fn only_a_setting(reading: &Reading, from: Id, to: Id) -> Refusal {
    let from = reading.names.name(from);
    let wrong = format!("{from} is a control, so it moves a setting");
    let can = can_move(reading, to, false);
    let fix = match can.first() {
        Some(first) => {
            let setting = reading.names.setting(to, first);
            format!("Use \"to\": \"{}\"", plain(&setting))
        }
        None => "Use the name of a setting for \"to\", such as bass/filter.cutoff".into(),
    };
    Refusal::new(wrong, fix)
}

/// The sound of a node in a Notes box only leaves through the box, wherever it goes. `end` is what `to` has to be, and `by`
/// how far, if it moves a setting.
fn leaves_its_box(
    reading: &Reading,
    from: Id,
    to: Id,
    end: &str,
    by: Option<&str>,
) -> Result<(), Refusal> {
    let holder = owner(reading, from).filter(|holder| holder.kind() == Kind::Node);
    let Some(holder) = holder.filter(|_| !is_control(reading, from)) else {
        return Ok(());
    };
    if to == holder || owner(reading, to) == Some(holder) {
        return Ok(());
    }
    let on = reading.names.name(holder);
    let from = shown_name(reading.song, from);
    let wrong = format!("{from} is in {on}, and its sound only leaves through that");
    let by = by.map_or(String::new(), |by| format!(", \"by\": \"{by}\""));
    let [on, end] = [on.as_str(), end].map(plain);
    let fix = format!("Use {{\"connect\": \"{on}\", \"to\": \"{end}\"{by}}}");
    Err(Refusal::new(wrong, fix))
}

/// Sound from one node to another on the same track.
fn sound(
    reading: &Reading,
    from: Id,
    to: Id,
    by: Option<&str>,
    tap: Option<&str>,
) -> Result<Work, Refusal> {
    let (song, names) = (reading.song, &reading.names);
    let (from_name, to_name) = (names.name(from), names.name(to));
    if is_control(reading, from) {
        return Err(only_a_setting(reading, from, to));
    }
    let (from_track, to_track) = (track_of(song, from), track_of(song, to));
    if from_track != to_track {
        let [a, b] = [from_track, to_track]
            .map(|track| track.map_or("song".into(), |track| plain(&names.name(track))));
        return Err(match to.kind() {
            Kind::Track => Refusal::new(
                "Only a whole track can be sent",
                format!("Use {{\"connect\": \"{a}\", \"to\": \"{b}\", \"by\": \"-12 dB\"}}"),
            ),
            _ => Refusal::new(
                format!("{from_name} and {to_name} are on different tracks"),
                format!(
                    "Only a whole track goes to another: {{\"connect\": \"{a}\", \"to\": \"{b}\"}}"
                ),
            ),
        });
    }
    leaves_its_box(reading, from, to, &to_name, None)?;
    no_tap(tap)?;
    if by.is_some() {
        let wrong = "\"by\" is for a control or a send, and this is sound from one node to another";
        return Err(Refusal::new(wrong, "Leave it out"));
    }
    let Some((node, into)) = into_sound(reading, from, to) else {
        let why = match is_control(reading, to) {
            true => "it's a control",
            false => "it makes its own",
        };
        let wrong = format!("No sound can go into {to_name}, because {why}");
        let fix = match can_move(reading, to, true).first() {
            Some(first) => {
                let setting = plain(&names.setting(to, first));
                format!("To move a setting with it, use \"to\": \"{setting}\"")
            }
            None => "Use an effect for \"to\", or the track or box it's in".into(),
        };
        return Err(Refusal::new(wrong, fix));
    };
    if !cables(reading, from, node, Some(into)).is_empty() {
        return Ok(already(&from_name, &to_name));
    }
    let make = Make::Cable(ends(from, None, node, into));
    let says = format!("Connected {from_name} to {to_name}");
    Ok(Work::Steps(vec![make], says))
}

/// An edit that takes the only cable off a trigger and puts one other on sets where the one that's there comes from. Then it's a
/// value: a person who picks that source before the edit lands hears only that at once, and an undo gives back what was heard.
/// `song` is the one before the edit, and `of` which of the agent's steps each step is part of. In `outcome` the cable that stays
/// takes the place of the new one, so the reply is the same.
pub fn keep_a_triggers_cable(
    song: &Records,
    steps: &mut Vec<Step>,
    of: &mut Vec<usize>,
    outcome: &mut Outcome,
) {
    let mut at = 0;
    while at < steps.len() {
        if let Some(kept) = kept_instead(song, steps, at) {
            for made in outcome.made.iter_mut().filter(|id| **id == kept.new) {
                *made = kept.cable;
            }
            outcome.gone.retain(|id| *id != kept.cable);
            let its = vec![of[at]; kept.sets.len()];
            of.splice(at..=at, its);
            steps.splice(at..=at, kept.sets);
            let is_removal = |step: &Step| matches!(step, Step::Remove(id) if *id == kept.cable);
            if let Some(removal) = steps.iter().position(is_removal) {
                steps.remove(removal);
                of.remove(removal);
            }
        }
        at += 1;
    }
}

/// A cable that stays, in place of a new one.
struct Kept {
    cable: Id,
    new: Id,
    sets: Vec<Step>,
}

/// If this step makes the one new cable into a trigger, and the edit takes off the only one that was there.
fn kept_instead(song: &Records, steps: &[Step], at: usize) -> Option<Kept> {
    let (new, node, fields) = into_a_trigger(&steps[at])?;
    let goes_there = |id: &Id| {
        let is = |field, value: Value| song.value(*id, field) == Some(value);
        is("to", node.into()) && is("into", TRIGGER.into())
    };
    let mut there = song.naming_of(node, Kind::Cable).filter(goes_there);
    let cable = there.next().filter(|_| there.next().is_none())?;
    let others = || steps.iter().enumerate().filter(|(n, _)| *n != at);
    let is_about = |id: Id| others().filter(move |(_, step)| super::about(step) == id);
    let mut about_it = is_about(cable);
    let is_taken_off = matches!(about_it.next()?.1, Step::Remove(_)) && about_it.next().is_none();
    let is_the_only =
        others().all(|(_, step)| into_a_trigger(step).is_none_or(|one| one.1 != node));
    // It would go along with what it came from.
    let from = song.value(cable, "from")?.id();
    let holder = |id: &Id| song.get(*id).and_then(Record::owner);
    let came_from: Vec<Id> = std::iter::successors(from, holder).collect();
    let goes_along = steps[..at]
        .iter()
        .any(|step| matches!(step, Step::Remove(id) if came_from.contains(id)));
    if !is_taken_off || !is_the_only || goes_along || is_about(new).next().is_some() {
        return None;
    }
    let field = |name: &str| fields.iter().find(|(field, _)| field == name);
    let mut sets = vec![Step::set(cable, "from", field("from")?.1.clone())];
    match field("tap") {
        Some((_, tap)) => sets.push(Step::set(cable, "tap", tap.clone())),
        None if song.value(cable, "tap").is_some() => sets.push(Step::clear(cable, "tap")),
        None => {}
    }
    Some(Kept { cable, new, sets })
}

type Named = (Cow<'static, str>, Value);

/// The new cable that this step makes, the node whose trigger it goes into, and all its fields.
fn into_a_trigger(step: &Step) -> Option<(Id, Id, &[Named])> {
    let Step::Make { id, fields } = step else {
        return None;
    };
    let field = |name: &str| Some(&fields.iter().find(|(field, _)| field == name)?.1);
    let is_one = id.kind() == Kind::Cable && field("into")?.text() == Some(TRIGGER);
    is_one.then_some((*id, field("to")?.id()?, fields))
}

/// The track that this is the send of, if it goes there.
fn sender(reading: &Reading, send: Id, to: Id) -> Option<Id> {
    let track = owner(reading, send).filter(|track| track.kind() == Kind::Track)?;
    (feed(reading, track, to) == Some(send)).then_some(track)
}

pub fn disconnect(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "disconnect", &["disconnect", "from"])?;
    let example = "Use {\"disconnect\": \"bass/slow\", \"from\": \"bass/filter.cutoff\"}";
    let Some(what) = maybe(fields, "disconnect")? else {
        return Err(Refusal::new("\"disconnect\" needs a name", example));
    };
    let Some(from) = maybe(fields, "from")? else {
        let wrong = "\"disconnect\" needs \"from\"";
        return Err(Refusal::new(wrong, example));
    };
    let (gone, says) = {
        let reading = draft.reading();
        let start = start(&reading, what, "disconnect")?;
        let end = end(&reading, from)?;
        // A send has a name of its own, and an agent may well use that.
        let start = match end {
            End::Whole(to) => sender(&reading, start, to).unwrap_or(start),
            _ => start,
        };
        let (start_name, end_name) = (reading.names.name(start), end.name(&reading));
        let is_track = start.kind() == Kind::Track;
        let mut says = format!("Disconnected {start_name} from {end_name}");
        // It's no cable, but `tempo` on the macro.
        let is_the_tempo = matches!(end, End::Tempo);
        let gone = match end {
            End::Tempo if connect_tempo::is_on(&reading, start).is_some() => {
                vec![start]
            }
            End::Tempo => vec![],
            End::Setting(node, setting) => cables(&reading, start, node, Some(setting.id)),
            End::Trigger(node) => cables(&reading, start, node, Some(TRIGGER)),
            End::Whole(to) if is_track => {
                says = format!("{start_name} doesn't go to {end_name} any more");
                match feed(&reading, start, to) {
                    // It's no use without the way out, so it goes as a whole.
                    Some(feed) => {
                        says.push_str(". Its send went with it");
                        vec![feed]
                    }
                    None => cables(&reading, start, to, None),
                }
            }
            End::Whole(to) => {
                let into = into_sound(&reading, start, to);
                into.map_or(vec![], |(node, into)| {
                    cables(&reading, start, node, Some(into))
                })
            }
        };
        if gone.is_empty() {
            let wrong = format!("{start_name} isn't connected to {end_name}");
            let fix = match &goes_to(&reading, start)[..] {
                [] => "It goes nowhere".into(),
                some => format!("It goes to {}", listed(some)),
            };
            return Err(Refusal::new(wrong, fix));
        }
        let takes_off = |id| match is_the_tempo {
            true => Step::clear(id, connect_tempo::FIELD),
            false => Step::Remove(id),
        };
        (gone.into_iter().map(takes_off).collect::<Vec<_>>(), says)
    };
    from_draft(draft, |draft| {
        gone.into_iter().try_for_each(|step| draft.step(step))
    })?;
    Ok(says)
}
