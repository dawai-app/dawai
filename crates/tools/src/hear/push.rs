//! `aim`: how far to turn up the limiter on the final mix to reach a loudness. The finding is done by whoever renders
//! ([`Sound::find_push`](crate::Sound::find_push)). Here is what it's handed and gives back, and why it's refused.
use crate::Refusal;
use crate::names::Names;
use song::{Id, Kind, Records, Value, Written};
use std::time::Instant;

/// What a push is looked for with.
pub struct Find<'a> {
    /// What [`Records::final_mix_louder`] gives.
    pub limiter: (Id, &'static str),
    pub aim: f64,
    /// How loud the bars are as the song is, as [`loudness`](crate::loudness) measures it. Nothing if it's silent.
    pub now: Option<f64>,
    /// It takes no longer than until this, as far as it can tell from the last try.
    pub done_by: Instant,
    /// Whether anybody still waits for the answer. It's asked before each try.
    pub is_wanted: &'a dyn Fn() -> bool,
}

/// Whether the loudness was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Reached,
    /// No push reaches it: the range ends before it, or it falls between two tenths.
    CantReach,
    /// The tries ran out first. It might be reachable.
    NotFound,
}

/// What was found.
#[derive(Clone, Debug, PartialEq)]
pub enum Push {
    /// This push, and what the bars measured with it. If it didn't get there, it's the closest that was tried.
    Found {
        push: f64,
        loudness: f64,
        how: Reach,
    },
    /// There's no loudness to start from, such as when it's silent.
    Nothing,
    /// There was no time for another try, or nobody waits any more. That says nothing about whether the loudness can be
    /// reached.
    OutOfTime,
    /// These nodes went wrong on the way, so what was measured isn't the song.
    Broke(Vec<Id>),
}

/// Why no push can be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPush {
    NoLimiter,
    /// This limiter is switched off, or this rack that it's in.
    Off(Id),
    /// A cable from this moves it.
    MovedBy(Id),
    /// This curve does.
    Automated(Id),
}

/// The limiter that decides how loud the final mix is, and its setting for that. Only if one number says it: with one that's
/// off, or that something moves, every try would sound the same.
pub fn can_find_push(records: &Records) -> Result<(Id, &'static str), NoPush> {
    let (node, setting) = records.final_mix_louder().ok_or(NoPush::NoLimiter)?;
    let rack = records.value(node, "rack").and_then(|rack| rack.id());
    let is_off = |id: &Id| records.value(*id, "on") == Some(false.into());
    if let Some(off) = [Some(node), rack].into_iter().flatten().find(is_off) {
        return Err(NoPush::Off(off));
    }
    let from = records.naming_of(node, Kind::Cable).find_map(|cable| {
        let cable = records.get(cable)?;
        let into = cable.get("into").and_then(Value::text) == Some(setting);
        let to = cable.get("to").and_then(Value::id) == Some(node);
        cable.get("from")?.id().filter(|_| into && to)
    });
    if let Some(from) = from {
        return Err(NoPush::MovedBy(from));
    }
    let curve = records.naming_of(node, Kind::Curve).find(|curve| {
        let its = records.get(*curve).and_then(|c| c.get("setting")?.text());
        its == Some(setting) && records.naming_of(*curve, Kind::Point).next().is_some()
    });
    match curve {
        Some(curve) => Err(NoPush::Automated(curve)),
        None => Ok((node, setting)),
    }
}

/// The limiter of an `aim`, and what the line about it needs, once the song has been let go.
pub(super) struct Aimed {
    pub limiter: (Id, &'static str),
    pub aim: f64,
    /// Such as `Master/Limiter.push`.
    pub name: String,
    /// The push that's set.
    pub set: f64,
    pub written: Written,
}

/// The limiter whose push can be found, or why none can.
pub(super) fn aimed(names: &Names, aim: f64) -> Result<Aimed, Refusal> {
    let records = names.records;
    let master = names.name(Id::MAIN);
    let Some(limiter) = records.final_mix_louder() else {
        return Err(no_limiter(records, &master));
    };
    let (node, setting) = limiter;
    let name = names.setting(node, setting);
    let moved = |how: String| format!("{name} is {how}, so no one number reaches a loudness");
    match can_find_push(records) {
        Ok(_) => {}
        Err(NoPush::NoLimiter) => return Err(no_limiter(records, &master)),
        Err(NoPush::Off(rack)) if rack.kind() == Kind::Rack => {
            let rack = records.name(rack).unwrap_or("Untitled");
            return Err(Refusal::new(
                format!("{master}'s limiter is in the rack {rack}, which is off"),
                "Switch the rack on first",
            ));
        }
        Err(NoPush::Off(node)) => {
            let on = format!("{}.on", names.name(node));
            return Err(Refusal::new(
                format!("{master}'s limiter is off"),
                format!(r#"Turn it on first: {{"set": {{"{on}": "on"}}}}"#),
            ));
        }
        Err(NoPush::MovedBy(from)) => {
            let by = format!("moved by {}", names.name(from));
            let fix = "If that can go, disconnect it and ask again";
            return Err(Refusal::new(moved(by), fix));
        }
        Err(NoPush::Automated(curve)) => {
            // One that's in a clip is only found with the clip.
            let clip = records.get(curve).and_then(|c| c.get("in")?.id());
            let clip = clip.map_or(String::new(), |clip| {
                format!(r#""in": "{}", "#, names.name(clip))
            });
            let fix = format!(
                r#"If that can go, take its points away and ask again: {{"curve": "{name}", {clip}"are": ""}}"#
            );
            return Err(Refusal::new(moved("automated".into()), fix));
        }
    }
    let info = crate::about::info(records, node).and_then(|info| info.setting(setting));
    let set = records.value(node, &format!("set.{setting}"));
    let set = set.and_then(|x| x.number());
    let (Some(info), Some(set)) = (info, set) else {
        return Err(no_limiter(records, &master));
    };
    Ok(Aimed {
        limiter,
        aim,
        name,
        set,
        written: info.written.clone(),
    })
}

fn no_limiter(records: &Records, master: &str) -> Refusal {
    let is = records.nodes().final_mix_is().unwrap_or("limiter");
    let has_one = records.naming_of(Id::MAIN, Kind::Node).any(|node| {
        let its = records.get(node).and_then(|n| n.get("is")?.text());
        its == Some(is)
    });
    if has_one {
        return Refusal::new(
            format!(
                "{master} has a limiter, but not where it decides how loud the song is, so there's no push to find"
            ),
            format!(
                r#"Look at "{master}": it has to come after the level, with all of the sound going through it"#
            ),
        );
    }
    Refusal::new(
        format!("{master} has no limiter, so there's no push to find"),
        format!(r#"Add one: {{"add": "node", "is": "{is}", "to": "{master}", "after": "level"}}"#),
    )
}
