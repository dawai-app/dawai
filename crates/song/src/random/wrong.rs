//! Edits that must be refused.
use super::{
    Dice, OF_A_RACK, allowed, always_there, any, can_hold, content, do_all, make, used, value,
};
use crate::lookup::{automated, is_so, node, settings, settled};
use crate::places::place;
use crate::value::Field;
use crate::{
    Fact, FieldInfo, Hold, Id, KINDS, Kind, LONGEST, Needed, Record, Records, Song, Step, Value,
};
use time::Ticks;

/// An edit that has to be refused, and what the refusal has to point at.
#[derive(Clone, Debug)]
pub struct Wrong {
    pub steps: Vec<Step>,
    pub how: &'static str,
    pub id: Id,
    /// Where only one field can be to blame.
    pub field: Option<String>,
}

pub fn refused(song: &mut Song, dice: &mut Dice) -> Wrong {
    // Often something good first, so that there's something to take back.
    let good = dice.one_in(2);
    let mut steps = if good { allowed(song, dice) } else { vec![] };
    let mut records = song.records().clone();
    do_all(&mut records, &steps);
    let new = song.new_id(Kind::Note).number();
    let facts = song.since(0).flat_map(|c| &c.facts);
    let gone = facts.filter_map(|fact| match fact {
        Fact::Gone(id, _) if records.get(*id).is_none() => Some(*id),
        _ => None,
    });
    let gone: Vec<Id> = gone.collect();
    // With dice of its own, so sessions without racks stay as they were.
    let mut own_dice = dice.clone();
    own_dice.0 = !own_dice.0;
    if own_dice.one_in(2)
        && let Some((how, id, step)) = wrong_in_a_rack(&records, new, &mut own_dice)
    {
        steps.push(step);
        return Wrong {
            steps,
            how,
            id,
            field: None,
        };
    }
    let mut tries = 0;
    let mut way = 0;
    loop {
        // Few records suit some of the ways, so look for one a while before trying another way.
        if tries % 100 == 0 {
            way = dice.whole(1, WAYS);
        }
        tries += 1;
        if let Some((how, id, field, step)) = one_refused(way, &records, new, &gone, dice) {
            steps.push(step);
            return Wrong {
                steps,
                how,
                id,
                field,
            };
        }
    }
}

type Refused = (&'static str, Id, Option<String>, Step);

const WAYS: i64 = 29;

/// One step that must be refused, in one of the [`WAYS`]. `None` if what was drawn doesn't suit it.
fn one_refused(
    way: i64,
    records: &Records,
    new: u64,
    gone: &[Id],
    dice: &mut Dice,
) -> Option<Refused> {
    let (id, record) = any(records, dice)?;
    let kind = id.kind();
    let fields = kind.info().fields.iter();
    let of_a_rack = |info: &&FieldInfo| kind == Kind::Node && OF_A_RACK.contains(&info.name);
    let info = dice.pick(fields.filter(|info| !of_a_rack(info)))?;
    let has_settings = kind.info().field("set").is_some();
    let nowhere = Id::new(kind, new + 1_000_000);
    let there = record.get(info.name).is_some();
    let on_field = |how, name: &str, to: Option<Value>| {
        let step = Step::Set {
            id,
            field: name.to_string().into(),
            to,
        };
        Some((how, id, Some(name.to_string()), step))
    };
    let on_record = |how, id, step| Some((how, id, None, step));
    match way {
        1 if has_settings => on_field("an unknown setting", "set.wobble", Some(1.0.into())),
        2 => on_field("an unknown field", "wobble", Some(1.0.into())),
        3 | 4 => {
            let (name, hold) = if info.name == "set" {
                let setting = dice.pick(settings(records, kind, &record))?;
                (format!("set.{}", setting.id), setting.holds)
            } else if there || matches!(info.needed, Needed::Must | Needed::May) {
                (info.name.to_string(), info.holds)
            } else {
                return None; // refused for not going with it, whatever the value
            };
            let hold = settled(records, &record, hold)?;
            let bad = bad(records, hold, new, dice);
            on_field("a value it can't have", &name, Some(bad))
        }
        5 if there && matches!(info.needed, Needed::Must | Needed::OnlyIf(_)) => {
            on_field("a needed field cleared", info.name, None)
        }
        15 if there && matches!(info.needed, Needed::Place(_)) => {
            on_record("half a place", id, Step::clear(id, info.name))
        }
        15 if there && matches!(info.needed, Needed::Together { .. }) => {
            on_record("half a pair", id, Step::clear(id, info.name))
        }
        6 if !there && matches!(info.needed, Needed::Place(_) | Needed::Together { .. }) => {
            let value = value(records, id, &record, info.holds, dice)?;
            let step = Step::set(id, info.name, value);
            on_record("two places, or half a pair", id, step)
        }
        7 => match info.needed {
            Needed::OnlyIf(so) if !is_so(records, &record, so) => {
                let how = "a field that doesn't go with it";
                on_field(how, info.name, Some(1.0.into()))
            }
            _ => None,
        },
        8 => {
            let made = content(records, Id::new(kind, new), dice)?;
            on_record("an id that's there", id, make(id, &made))
        }
        9 => {
            let id = dice.pick(gone)?;
            let made = content(records, *id, dice)?;
            on_record("an id used before", *id, make(*id, &made))
        }
        10 => {
            let made = content(records, nowhere, dice)?;
            on_record("an id nobody was given", nowhere, make(nowhere, &made))
        }
        11 => {
            let step = match dice.one_in(2) {
                true => Step::Remove(nowhere),
                false => Step::set(nowhere, info.name, 1.0),
            };
            on_record("a record that isn't there", nowhere, step)
        }
        12 if always_there(records, id) || used(records, id) => {
            on_record("something that has to stay", id, Step::Remove(id))
        }
        13 if kind.info().one_at_the_start => {
            let (other, its) = dice.pick(records.of(kind))?;
            if always_there(records, id) {
                let step = Step::set(id, "at", Ticks(dice.whole(1, 9999)));
                return on_record("nothing at the start", id, step);
            }
            let step = Step::set(id, "at", its.get("at")?.time()?);
            let how = "two at one time";
            (other != id).then_some((how, id, None, step))
        }
        13 if node(records, id).is_some_and(|n| n.holds_nodes) => {
            let inside = records.hanging_from(id).into_iter().filter(|other| {
                let holds = node(records, *other).is_some_and(|n| n.holds_nodes);
                holds && !can_hold(records, *other, id)
            });
            let inside = dice.pick(inside)?;
            on_field("a node inside itself", "in", Some(inside.into()))
        }
        14 if info.needed == Needed::Must => {
            let id = Id::new(kind, new);
            let mut made = content(records, id, dice)?;
            made.put(Field::own(info.name), None);
            on_record("made without a needed field", id, make(id, &made))
        }
        16.. => {
            let (how, id, step) = doesnt_fit(way, records, id, &record, new, dice)?;
            on_record(how, id, step)
        }
        _ => None,
    }
}

/// A node that can't be in that rack, one that can't be pinned, a rack that's said to be on, a macro that's connected to something
/// outside its rack, or a node that leaves the rack without the cable from its macro.
fn wrong_in_a_rack(
    records: &Records,
    number: u64,
    dice: &mut Dice,
) -> Option<(&'static str, Id, Step)> {
    let (rack, its) = dice.pick(records.of(Kind::Rack))?;
    let track = its.owner();
    let nodes = || records.of(Kind::Node).map(|(id, _)| id);
    let is_in = |id: &Id| records.value(*id, "rack") == Some(rack.into());
    let is_macro = |id: &Id| node(records, *id).is_some_and(|info| info.knob.is_some());
    // The last two are often not to be had.
    match dice.whole(1, 10) {
        3 => Some((
            "a rack that's on, and says so",
            rack,
            Step::set(rack, "on", true),
        )),
        1 => {
            let cant = |id: &Id| {
                let own = records.value(*id, "own").is_some();
                let sends = node(records, *id).is_some_and(|info| info.only_sends_on);
                own || sends || records.get(*id).and_then(Record::owner) != track
            };
            // One of a macro's cables would be wrong as well.
            let id = dice.pick(nodes().filter(cant).filter(|id| !is_macro(id)))?;
            Some(("a rack it can't be in", id, Step::set(id, "rack", rack)))
        }
        2 => {
            let cant = |id: &Id| !is_macro(id) || records.value(*id, "rack").is_none();
            let id = dice.pick(nodes().filter(cant))?;
            let step = Step::set(id, "pinned", true);
            Some(("pinned, and can't be", id, step))
        }
        4..=7 => {
            // In any rack: few macros move anything.
            let moves = |cable: &Record| {
                let from = cable.get("from")?.id().filter(is_macro)?;
                let to = cable.get("to")?.id().filter(|id| !is_macro(id))?;
                let rack = records.value(from, "rack")?;
                (records.value(to, "rack")? == rack).then_some(to)
            };
            let moved = records.of(Kind::Cable);
            let moved = moved.filter_map(|(id, cable)| Some((id, moves(cable)?)));
            let (cable, to) = dice.pick(moved)?;
            // Another one would be wrong as well.
            let mut others = records.naming_of(to, Kind::Cable).filter(|id| *id != cable);
            let is_alone = !others.any(|id| records.get(id).and_then(moves) == Some(to));
            let step = Step::clear(to, "rack");
            is_alone.then_some(("left the rack of its macro", cable, step))
        }
        _ => {
            let from = dice.pick(nodes().filter(|id| is_in(id) && is_macro(id)))?;
            let outside = |id: &Id| {
                let mut up = std::iter::successors(Some(*id), |id| records.get(*id)?.owner());
                !up.any(|id| is_in(&id))
            };
            let to = nodes().filter(|id| outside(id) && records.hanging_from(*id).len() == 1);
            let to = dice.pick(to)?;
            let mut settings = node(records, to)?.settings.iter();
            let setting = settings.find(|s| s.amount.is_some())?;
            let fields = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", setting.id.into()),
                ("amount", 1.0.into()),
            ];
            let cable = Id::new(Kind::Cable, number);
            let step = Step::make(cable, fields);
            Some(("a macro connected outside its rack", cable, step))
        }
    }
}

/// Something that's right by itself, and doesn't fit with the rest of the song.
fn doesnt_fit(
    way: i64,
    records: &Records,
    id: Id,
    record: &Record,
    number: u64,
    dice: &mut Dice,
) -> Option<(&'static str, Id, Step)> {
    let info = node(records, id);
    let owner = record.owner();
    let named = |field| record.get(field).and_then(Value::id);
    let time = |record: &Record, field| record.get(field).and_then(Value::time);
    let new = |kind| Id::new(kind, number);
    let cable = |how, fields: Vec<(&'static str, Value)>| {
        let id = new(Kind::Cable);
        Some((how, id, Step::make(id, fields)))
    };
    let from_main = || vec![("from", Id::MAIN.into()), ("tap", "after".into())];
    let in_a_box = owner.is_some_and(|of| of.kind() == Kind::Node);
    match way {
        16 | 17 => {
            // The same again: another note, point, slice, curve, clip or track's own node there.
            place(records.nodes(), id, record)?;
            let again = new(id.kind());
            Some(("two at one place", again, make(again, record)))
        }
        18 if id.kind() == Kind::Clip => {
            let clips = records.naming_of(owner?, Kind::Clip);
            let other = records.get(dice.pick(clips.filter(|other| *other != id))?)?;
            if let (Some(_), Some(row)) = (named("row"), other.get("row")) {
                let step = Step::set(id, "row", row.clone());
                return (record.get("row") != Some(row)).then_some(("a taken row", id, step));
            }
            let (from, next) = (time(record, "at")?, time(other, "at")?);
            let step = Step::set(id, "for", Ticks(next.0 - from.0 + 1));
            (next > from).then_some(("a clip over another", id, step))
        }
        19 => {
            // Back the way another cable came.
            let (from, to) = (named("from")?, named("to")?);
            let (back, start) = (node(records, from)?, node(records, to)?);
            if records.get(from)?.owner() != records.get(to)?.owner() {
                return None;
            }
            // Sound may go round through one of these.
            if back.late_on_purpose || start.late_on_purpose {
                return None;
            }
            let mut fields = vec![("from", to.into()), ("to", from.into())];
            if start.gives_sound {
                fields.push((
                    "into",
                    (*back.inputs.first().filter(|_| !back.holds_nodes)?).into(),
                ));
            } else {
                let setting = dice.pick(back.settings.iter().filter(|s| s.amount.is_some()))?;
                fields.extend([("into", setting.id.into()), ("amount", 1.0.into())]);
            }
            cable("a loop", fields)
        }
        20 if info?.runs_once => {
            let boxes = records.of(Kind::Node).map(|(id, _)| id);
            let boxes = boxes.filter(|id| node(records, *id).is_some_and(|n| n.holds_nodes));
            let step = Step::set(id, "in", dice.pick(boxes)?);
            Some(("in a box, and can't be", id, step))
        }
        21 if in_a_box && info?.gives_sound => {
            let fields = vec![("from", id.into()), ("to", Id::MAIN.into())];
            cable("sound out of a box", fields)
        }
        21 if !info?.gives_sound => {
            let fields = vec![("from", id.into()), ("to", Id::MAIN.into())];
            cable("a control where sound goes", fields)
        }
        22 if info?.holds_nodes => {
            let mut fields = from_main();
            fields.extend([("to", id.into()), ("into", (*info?.inputs.first()?).into())]);
            cable("into a box from outside", fields)
        }
        23 => {
            let slow = info?
                .settings
                .iter()
                .filter(|s| s.amount.is_some() && !s.fast);
            let mut fields = from_main();
            fields.extend([("to", id.into()), ("into", dice.pick(slow)?.id.into())]);
            fields.push(("amount", 1.0.into()));
            cable("a setting no sound can move", fields)
        }
        24 if id.kind() == Kind::Clip => {
            let (other, there) = dice.pick(records.of(Kind::Node))?;
            let setting = dice.pick(automated(node(records, other)?))?;
            let curve = new(Kind::Curve);
            let fields = [("in", id.into()), ("node", other.into())];
            let fields = fields.into_iter().chain([("setting", setting.into())]);
            let elsewhere = there.owner()?.kind() != Kind::Node && there.owner() != owner;
            let how = "a clip's curve for another track";
            elsewhere.then(|| (how, curve, Step::make(curve, fields)))
        }
        25 if record.get("own").is_some() => {
            let step = match dice.whole(1, 4) {
                1 => Step::set(id, "on", false),
                2 => Step::clear(id, "own"),
                3 => Step::set(id, "is", "compressor"),
                _ => {
                    let tracks = records.of(Kind::Track).map(|(id, _)| id);
                    Step::set(id, "in", dice.pick(tracks.filter(|id| Some(*id) != owner))?)
                }
            };
            Some(("a track's own node changed", id, step))
        }
        25 => {
            let step = Step::set(id, "loop_to", record.get("loop_from")?.whole()?);
            Some(("a loop that ends too soon", id, step))
        }
        26 => {
            let track = new(Kind::Track);
            let made = make(track, &content(records, track, dice)?);
            Some(("a track without its own nodes", track, made))
        }
        27 => {
            // Anything that uses a slice keeps the whole sample.
            let slices = records
                .of(Kind::Entry)
                .filter(|(id, _)| records.is_slice(*id));
            let mut samples = slices.filter_map(|(id, slice)| {
                records.naming(id).next()?;
                slice.owner()
            });
            let sample = samples.next()?;
            Some(("a sample with a slice in use", sample, Step::Remove(sample)))
        }
        28 => {
            // Out of a box, back to what moves something else in there.
            let (from, to) = (named("from")?, named("to")?);
            let holder = records
                .get(to)?
                .owner()
                .filter(|of| of.kind() == Kind::Node)?;
            let inside = records.hanging_from(holder).into_iter();
            let inside =
                inside.filter(|id| *id != to && node(records, *id).is_some_and(|n| !n.gives_sound));
            let other = dice.pick(inside)?;
            // Not even in a smaller box in there.
            let mut above = std::iter::successors(Some(from), |id| records.get(*id)?.owner());
            if above.any(|id| id == holder) {
                return None;
            }
            let settings = node(records, from)?.settings.iter();
            let setting = dice.pick(settings.filter(|s| s.amount.is_some()))?;
            let fields = vec![
                ("from", other.into()),
                ("to", from.into()),
                ("into", setting.id.into()),
                ("amount", 1.0.into()),
            ];
            cable("a loop through a box", fields)
        }
        29 => {
            let can = owner == Some(Id::SONG) && info?.knob.is_some();
            let step = Step::set(id, "tempo", dice.whole(-380, 380) as f64);
            (!can && id.kind() == Kind::Node).then_some(("a tempo it can't move", id, step))
        }
        _ => None,
    }
}

/// A value this can't hold.
fn bad(records: &Records, hold: Hold, new: u64, dice: &mut Dice) -> Value {
    if dice.one_in(3) {
        // The wrong sort of thing altogether.
        return match hold {
            Hold::Switch | Hold::Own | Hold::Off => Value::Whole(1),
            _ => Value::Switch(true),
        };
    }
    let below = dice.one_in(2);
    match hold {
        Hold::Time { from } if below => Value::Time(Ticks(from - 1)),
        Hold::Time { .. } => Value::Time(Ticks(LONGEST + 1)),
        Hold::Whole { low, high } => Value::Whole(if below { low - 1 } else { high + 1 }),
        Hold::OneOf(all) => Value::Whole(all.iter().max().unwrap_or(&0) + 1),
        Hold::Number { low, high } => Value::Number(match dice.whole(1, 4) {
            1 => f64::NAN,
            2 => f64::INFINITY,
            3 => low - 0.001 - low.abs() / 1000.0,
            _ => high + 0.001 + high.abs() / 1000.0,
        }),
        Hold::Order => Value::Number(f64::NAN),
        Hold::Text { longest, .. } if below => "x".repeat(longest + 1).into(),
        Hold::Text { .. } => "a\u{7}bell".into(),
        Hold::File => "../secret".into(),
        Hold::Key => dice
            .pick(["H minor", "F", "F Minor", "Fminor", "F## major", ""])
            .unwrap_or("")
            .into(),
        Hold::Own => false.into(),
        Hold::Off => true.into(),
        Hold::Recording if below => Id::SONG.into(),
        Hold::Recording => Id::new(Kind::Sample, new + 1_000_000).into(),
        // Such as a line between on and off.
        Hold::Choice(all) if !all.contains(&"line") => "line".into(),
        Hold::Names(kinds) | Hold::NamesHolder(kinds) => {
            let others = KINDS.iter().map(|k| k.kind);
            let others = others.filter(|k| !kinds.contains(k));
            match dice.pick(others.flat_map(|k| records.of(k))) {
                Some((id, _)) if below => id.into(),
                _ => Id::new(kinds[0], new + 1_000_000).into(),
            }
        }
        _ => "wobble".into(),
    }
}
