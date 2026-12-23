//! A track's whole sound, to another track: the plain way that every new track has to the final mix, or a send with a level
//! of its own.
use super::connect::{Work, already, no_tap};
use super::ends::{TRIGGER, cables, feed, has_trigger};
use crate::Refusal;
use crate::about::{info, shown_name};
use crate::look::values::Reading;
use crate::places::plain;
use song::{Id, Kind, Send, Setting, Value};

/// What a send was before.
pub struct Was {
    level: String,
    before: bool,
}

/// The level that a send has.
fn level<'a>(reading: &Reading<'a>) -> Option<&'a Setting> {
    let mut nodes = reading.song.nodes().all().iter();
    nodes.find(|info| info.only_sends_on)?.settings.first()
}

fn read_tap(tap: Option<&str>) -> Result<Option<&'static str>, Refusal> {
    let Some(tap) = tap else { return Ok(None) };
    let word = plain(tap);
    let found = ["after", "before"].into_iter().find(|one| *one == word);
    found.map(Some).ok_or_else(|| {
        let wrong = format!("\"tap\" can't be \"{tap}\" for a send");
        Refusal::new(wrong, "It can be \"after\" or \"before\" the track's level")
    })
}

pub fn send(
    reading: &Reading,
    from: Id,
    to: Id,
    by: Option<&str>,
    tap: Option<&str>,
) -> Result<Work, Refusal> {
    let names = &reading.names;
    let (from_name, to_name) = (names.name(from), names.name(to));
    if to.kind() != Kind::Track {
        let mut fix: String = "A track goes to another track, or to a trigger".into();
        if has_trigger(reading, to) {
            fix.push_str(&format!(". Use \"to\": \"{}.{TRIGGER}\"", plain(&to_name)));
        }
        return Err(Refusal::new(
            format!("{from_name} can't go into {to_name}"),
            fix,
        ));
    }
    let level = level(reading);
    let read = |by: &str| {
        let value = level.and_then(|level| level.read(by).ok());
        value.and_then(|value| value.number()).ok_or_else(|| {
            let wrong = format!("\"{by}\" can't be how much a send lets through");
            Refusal::new(wrong, "It's a level, such as \"by\": \"-12 dB\"")
        })
    };
    let by = by.map(read).transpose()?;
    if !cables(reading, from, to, None).is_empty() {
        if by.is_some() {
            let wrong = format!("{from_name} already goes to {to_name} in full");
            let there = match to {
                Id::MAIN => "main".into(),
                _ => plain(&to_name),
            };
            let from = plain(&from_name);
            let fix = format!("Set {from}.level, or disconnect it from {there} first");
            return Err(Refusal::new(wrong, fix));
        }
        no_tap(tap)?;
        return Ok(already(&from_name, &to_name));
    }
    let there = feed(reading, from, to);
    if there.is_none() && by.is_none() && to == Id::MAIN {
        // That's the plain way, which every track starts with.
        no_tap(tap)?;
    }
    let tap = read_tap(tap)?;
    let was = there.zip(level).map(|(feed, level)| {
        let is = reading.song.value(feed, &format!("set.{}", level.id));
        let is = is.or(level.start.clone());
        let same = by.is_none() || is.and_then(|is| is.number()) == by;
        let was = Was {
            level: reading.before(feed, level),
            before: is_before(reading, from, to),
        };
        (was, same)
    });
    if let Some((was, true)) = &was
        && tap.is_none_or(|tap| (tap == "before") == was.before)
    {
        return Ok(already(&from_name, &to_name));
    }
    let send = Send {
        from,
        to,
        level: by,
        tap,
        name: names.free(from, &shown_name(reading.song, to)),
    };
    Ok(Work::Send(send, was.map(|(was, _)| was)))
}

fn is_before(reading: &Reading, from: Id, to: Id) -> bool {
    let mut sends = reading.sends(from).into_iter();
    sends.any(|send| send.to == to && send.tap.is_some())
}

/// What the reply says of it, once it's there.
pub fn sent(reading: &Reading, from: Id, to: Id, was: Option<Was>) -> String {
    let names = &reading.names;
    let (from_name, to_name) = (names.name(from), names.name(to));
    let there = feed(reading, from, to).zip(level(reading));
    let Some((feed, level)) = there else {
        return format!("{from_name} goes to {to_name}");
    };
    let (is, name) = (reading.before(feed, level), names.setting(feed, level.id));
    let before = is_before(reading, from, to);
    let Some(was) = was else {
        let tap = if before {
            ", from before its level"
        } else {
            ""
        };
        return format!("{from_name} goes to {to_name} too, at {is}{tap}: {name} ({feed})");
    };
    let mut says = vec![];
    if was.level != is {
        says.push(format!("{name} is {is}. It was {}", was.level));
    }
    if was.before != before {
        let place = if before { "before" } else { "after" };
        says.push(format!(
            "{from_name} goes to {to_name} from {place} its level now"
        ));
    }
    says.join(". ")
}

/// Whether a send lets so much through that the plain way beside it is probably a mistake.
pub fn is_loud(reading: &Reading, feed: Id) -> bool {
    let level = info(reading.song, feed).and_then(|info| info.settings.first());
    let is = level.and_then(|level| {
        let is = reading.song.value(feed, &format!("set.{}", level.id));
        is.or(level.start.clone())
    });
    is.as_ref()
        .and_then(Value::number)
        .is_some_and(|x| x >= -3.0)
}

/// The name of the track that a send goes to.
pub fn sent_to(reading: &Reading, from: Id, feed: Id) -> String {
    let mut sends = reading.sends(from).into_iter();
    let send = sends.find(|send| send.node == feed);
    reading.names.name(send.map_or(feed, |send| send.to))
}
