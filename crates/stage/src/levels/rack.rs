//! Turning down a rack that comes in the place of a track's sound, by what was measured.
use super::heard::{IN_STEP, is_sound};
use super::{gives_sound, is, level_of, lowered};
use song::{Hold, Id, Kind, Records, Step, Value};
use std::collections::BTreeSet;

/// What says how loud everything is that came through one of these.
const LAST: [(&str, &str); 2] = [("drive", "level"), ("limiter", "ceiling")];

/// The steps that turn down the rack that's made of `all` by so many dB. If all its sound goes through one Drive or limiter with
/// nothing but [`IN_STEP`] after it, that's turned down: its sources could go down by a lot and hardly be quieter. Otherwise,
/// and for what its range has no room for, it's all its sources, by as much.
pub fn turned_down(records: &Records, all: &[Id], by: f64) -> Vec<Step> {
    let (mut steps, mut left) = (vec![], by.max(0.0));
    if let Some((node, setting, now, low)) = last(records, all) {
        let to = (now - by).max(low);
        steps.push(Step::set(node, format!("set.{setting}"), to));
        left -= now - to;
    }
    if left < 1e-6 {
        return steps;
    }
    let sources = all.iter().copied();
    let sources =
        sources.filter(|id| is(records, *id).is_some_and(|is| level_of(records, &is).is_some()));
    steps.extend(lowered(records, sources, left));
    steps
}

/// How far a limiter's ceiling can go down, if that's what [`turned_down`] turns down. After that its sources may have to go down by
/// a lot before anything is quieter.
pub fn room_of_ceiling(records: &Records, all: &[Id]) -> Option<f64> {
    let (_, setting, now, low) = last(records, all)?;
    (setting == "ceiling").then_some(now - low)
}

/// The one that's nearest to where the sound leaves the rack: its setting, what that is now, and the lowest it can be.
fn last(records: &Records, all: &[Id]) -> Option<(Id, &'static str, f64, f64)> {
    let holder = |id: Id| records.get(id).and_then(|one| one.owner());
    let in_it = |id: Id| all.contains(&id) && holder(id).is_some_and(|on| on.kind() == Kind::Track);
    let ends = |cable: Id| {
        let cable = records.get(cable)?;
        let (from, to) = (cable.get("from")?.id()?, cable.get("to")?.id()?);
        is_sound(records, to, cable).then_some((from, to))
    };
    // Only the ways of the sound, and not what triggers or moves something.
    let ways: BTreeSet<(Id, Id)> = { all.iter() }
        .flat_map(|id| records.naming_of(*id, Kind::Cable))
        .filter_map(ends)
        .filter(|(from, _)| in_it(*from) && gives_sound(records, *from))
        .collect();
    let mut near: Vec<Id> = ways
        .iter()
        .filter(|(_, to)| !in_it(*to))
        .map(|(from, _)| *from)
        .collect();
    let is_in_step = |id: Id| is(records, id).is_some_and(|is| IN_STEP.contains(&&*is));
    // From where it leaves, back through what's in step, as long as there's one way.
    let mut seen = BTreeSet::new();
    loop {
        near.sort_unstable();
        near.dedup();
        let &[one] = &near[..] else {
            return None;
        };
        let its = is(records, one)?;
        let found = LAST.iter().find(|(id, _)| *id == its);
        if let Some((_, setting)) = found.filter(|_| song::is_on(records, one)) {
            let setting = records.nodes().get(&its)?.setting(setting)?;
            let Hold::Number { low, .. } = setting.holds else {
                return None;
            };
            let set = records.value(one, &format!("set.{}", setting.id));
            let now = set.as_ref().and_then(Value::number);
            let now = now.or_else(|| setting.start.as_ref()?.number())?;
            return Some((one, setting.id, now, low));
        }
        if !is_in_step(one) || !seen.insert(one) {
            return None;
        }
        near = ways
            .iter()
            .filter(|(_, to)| *to == one)
            .map(|(from, _)| *from)
            .collect();
    }
}
