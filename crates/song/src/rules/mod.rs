//! What makes a song valid, in one place. Edits, undo, opened files and the sounding copy all come
//! through here. A change is checked by looking only at what it could have broken.
//!
//! - Here: every field is known and in range, what it names exists, and what depends on what.
//! - [`apart`]: what can't be at the same place, such as two clips on a timeline.
//! - [`boxes`]: what a cable or a curve can reach, and what gets out of a node that holds nodes.
//! - [`loops`]: nothing feeds itself.
//! - [`own`]: the nodes every track has.
//! - [`racks`]: which nodes can be in a rack, and what an edit may connect a rack's macro to.
//! - [`racks_off`]: no sound comes out twice where a rack is off. Files aren't asked that.
use crate::lookup::*;
use crate::refusal::IN_THE_SAME_EDIT;
use crate::sentence::{After, Before, Sides};
use crate::value::Field;
use crate::words::{may_be, one_of};
use crate::{
    Fact, FieldInfo, Hold, Id, If, KINDS, Kind, LONGEST, List, MODES, Needed, NodeInfo, Record,
    Records, Refusal, Value, Why,
};
use std::collections::HashSet;
use time::Ticks;

pub(crate) use crate::places::placed_by;

pub(crate) use loops::{feeds_back, feeds_itself, goes_round_an_edge};

mod apart;
mod boxes;
mod loops;
mod own;
mod racks;
mod racks_off;

pub use racks::is_on;
pub(crate) use racks::{cables_into, leads_out, rack_of, rack_round};

/// What an edit has to keep to: that the song is valid after it, and what's only asked of edits.
pub(crate) fn check_edit(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    check(records, facts)?;
    racks::check_edit(records, facts)
}

/// The same by looking at all of the song.
pub(crate) fn check_edit_whole(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    check_whole(records, facts)?;
    racks::check_edit(records, facts)
}

/// What undo and landing have to keep to, now that these facts have all been done.
pub(crate) fn check(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    check_again(records, facts)?;
    racks_off::check(records, facts)
}

/// The same by looking at all of the song.
pub(crate) fn check_whole(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    check_all(records)?;
    racks_off::check(records, facts)
}

/// For what was done before and is done again, such as the edits in a file: only what makes a song valid at all, by looking at
/// what these facts touched.
pub(crate) fn check_again(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    if let [fact @ Fact::Set { id, field, .. }] = facts
        && !decides(*id, *field)
    {
        touched(records, facts, *id)?;
        own::check(records, fact)?;
        starts(records, fact)?;
        apart::check(records, fact)?;
        return match id.kind() {
            Kind::Cable => loops::check(records, facts, &[*id]),
            _ => Ok(()),
        };
    }
    let mut ids = Vec::with_capacity(facts.len());
    let mut depend = vec![];
    for fact in facts {
        let id = fact.id();
        ids.push(id);
        let others_depend_on_it = match fact {
            Fact::Set { field, .. } => decides(id, *field),
            // It may have come back as something else.
            Fact::Gone(..) => records.get(id).is_some(),
            Fact::Made(..) => false,
        };
        if others_depend_on_it {
            depend.extend(records.hanging_from(id));
        }
    }
    // What was changed comes first, in the order of the table, so what's wrong is found before what
    // only depends on it. A slice comes right after its sample, before the nodes that play it.
    let order = |id: &Id| {
        let owner = || records.get(*id).and_then(Record::owner);
        let slice = id.kind() == Kind::Entry
            && owner().is_none_or(|of| of.kind() != Kind::Node || records.get(of).is_none());
        (if slice { Kind::Sample } else { id.kind() }, slice, *id)
    };
    let mut seen = HashSet::new();
    for some in [&mut ids, &mut depend] {
        some.sort_by_key(order);
        some.retain(|id| seen.insert(*id));
    }
    ids.extend(depend);
    // Moving a track's own node is what's wrong, and not what that does to a curve that moves it.
    let set = facts.iter().filter(|f| matches!(f, Fact::Set { .. }));
    set.rev().try_for_each(|fact| own::check(records, fact))?;
    ids.iter().try_for_each(|id| touched(records, facts, *id))?;
    // The newest first: with two at one place, that's the one that shouldn't have come.
    for fact in facts.iter().rev() {
        own::check(records, fact)?;
        starts(records, fact)?;
        apart::check(records, fact)?;
    }
    ids.retain(|id| id.kind() == Kind::Cable);
    loops::check(records, facts, &ids)
}

pub(crate) fn check_all(records: &Records) -> Result<(), Refusal> {
    for id in [Id::SONG, Id::MAIN] {
        touched(records, &[], id)?;
    }
    for (id, _) in records.iter() {
        touched(records, &[], id)?;
        own::has_all(records, id)?;
        apart::has_its_place(records, id)?;
    }
    for info in KINDS {
        one_at_the_start(records, info.kind)?;
    }
    let cables: Vec<Id> = records.of(Kind::Cable).map(|(id, _)| id).collect();
    loops::check(records, &[], &cables)
}

fn decides(id: Id, field: Field) -> bool {
    let info = id.kind().info().field(field.name);
    !field.setting && info.is_some_and(|f| f.decides)
}

fn touched(records: &Records, facts: &[Fact], id: Id) -> Result<(), Refusal> {
    match records.get(id) {
        Some(record) => check_record(records, id, record),
        None => check_gone(records, facts, id),
    }
}

/// Nothing may name what isn't there.
fn check_gone(records: &Records, facts: &[Fact], id: Id) -> Result<(), Refusal> {
    let always = match id {
        Id::SONG => Some("the song itself"),
        Id::MAIN => Some("the final mix"),
        _ => None,
    };
    if let Some(what) = always {
        let wrong = format!("{what} can't be removed");
        return Err(Refusal::new(wrong, "Change its fields instead").on(id));
    }
    // Using a slice is using the sample.
    let kept = id.kind().info().kept_while_used;
    let looked_at = if kept { facts } else { &[] };
    let slices = looked_at.iter().filter_map(|fact| match fact {
        Fact::Gone(slice, record) if record.owner() == Some(id) => Some(*slice),
        _ => None,
    });
    let mut users: Vec<(Id, Vec<Field>)> = vec![];
    for used in [id].into_iter().chain(slices) {
        for user in records.naming(used) {
            let fields = records.get(user).into_iter().flat_map(Record::fields);
            let names = fields.filter(|(_, value)| **value == Value::Id(used));
            users.push((user, names.map(|(field, _)| field).collect()));
        }
    }
    users.sort();
    users.dedup_by_key(|(user, _)| *user);
    if users.is_empty() {
        return Ok(());
    }
    let wrong = if id.kind() == Kind::Sample {
        still_played(records, facts, id, users.iter().map(|(user, _)| *user))
    } else {
        let more = if users.len() > 3 { " and others" } else { "" };
        let first: Vec<_> = users.iter().take(3).map(|u| u.0.to_string()).collect();
        format!("it can't go while it's used by {}{more}", first.join(", "))
    };
    let fix = format!("Remove or change those too{IN_THE_SAME_EDIT}");
    let refusal = Refusal::new(wrong, fix).on(id).why(Why::InUse);
    Err(refusal.about(records, users))
}

/// `"Chop" can't be removed while Sampler on Bass and Grains on Pad play it`. Everything is called what it was
/// before the refused edit, because that's what it's still called.
fn still_played(
    records: &Records,
    facts: &[Fact],
    sample: Id,
    users: impl Iterator<Item = Id>,
) -> String {
    const MOST: usize = 3;
    let sides = Sides::new(records, facts);
    // A line of a list goes by its node. A slice that's still in the sample isn't on any, so it has none.
    let place = |user: Id| match user.kind() {
        Kind::Entry => {
            let owner = records.get(user).and_then(Record::owner);
            owner.filter(|of| of.kind() == Kind::Node)
        }
        _ => Some(user),
    };
    let mut seen = HashSet::new();
    let places: Vec<Option<Id>> = users.map(place).filter(|at| seen.insert(*at)).collect();
    let called = |at: &Option<Id>| {
        let Some(node) = *at else {
            return "a slice of it".to_string();
        };
        let was_there = sides.get(Before, node).is_some();
        let side = if was_there { Before } else { After };
        let name = sides.name(side, node);
        match sides.track(side, node) {
            Some(track) => format!("{name} on {}", sides.name(side, track)),
            None => name,
        }
    };
    let mut names: Vec<String> = places.iter().take(MOST).map(called).collect();
    if places.len() > MOST {
        names.push(format!("{} more", places.len() - MOST));
    }
    let all = match &names[..] {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => names.concat(),
    };
    let does = match (places.contains(&None), places.len()) {
        (false, 1) => "plays",
        (false, _) => "play",
        (true, 1) => "needs",
        (true, _) => "need",
    };
    let sample = sides.name(Before, sample);
    format!("\"{sample}\" can't be removed while {all} {does} it")
}

/// Whether this record is allowed as it is now, looking at nothing but itself and what it names.
pub(crate) fn fits(records: &Records, id: Id) -> bool {
    records
        .get(id)
        .is_some_and(|record| check_record(records, id, record).is_ok())
}

/// The same for one of its settings.
pub(crate) fn setting_fits(records: &Records, id: Id, field: Field) -> bool {
    let fits = || {
        let record = records.get(id)?;
        let holds = setting(records, id.kind(), record, field.name)?.holds;
        Some(check_value(records, id, record, field, holds, record.at(field)?).is_ok())
    };
    fits() == Some(true)
}

fn check_record(records: &Records, id: Id, record: &Record) -> Result<(), Refusal> {
    for info in id.kind().info().fields {
        if let Hold::Settings | Hold::ListValues = info.holds {
            for (field, value) in record.fields().filter(|(field, _)| field.setting) {
                let Some(setting) = setting(records, id.kind(), record, field.name) else {
                    let refusal = unknown_setting(records, id, record, &field.to_string());
                    let behind = || depends_on(id, record, field, info, info.holds);
                    return Err(refusal.or_hangs_on(behind));
                };
                check_value(records, id, record, field, setting.holds, value).map_err(|r| {
                    r.or_hangs_on(|| depends_on(id, record, field, info, setting.holds))
                })?;
            }
            continue;
        }
        let field = Field::own(info.name);
        let value = record.at(field);
        let there = value.is_some();
        let mut checked = check_needed(records, id, record, field, info.needed, there);
        if let (Ok(()), Some(value)) = (&checked, value) {
            checked = check_value(records, id, record, field, info.holds, value);
        }
        checked.map_err(|r| r.or_hangs_on(|| depends_on(id, record, field, info, info.holds)))?;
    }
    match id.kind() {
        Kind::Node => {
            own::check_node(records, id, record)?;
            check_tempo(records, id, record)?;
            racks::check_node(records, id, record)
        }
        Kind::Cable => boxes::check_cable(records, id, record),
        Kind::Curve => boxes::check_curve(records, id, record),
        Kind::Sample => check_loop_points(id, record),
        _ => Ok(()),
    }
}

/// This field, and those that decide what it may hold, here and in what they name. When something was fine
/// once and isn't now, one of these has changed.
fn depends_on(
    id: Id,
    record: &Record,
    field: Field,
    info: &FieldInfo,
    hold: Hold,
) -> Vec<(Id, Vec<Field>)> {
    let mut own: Vec<&'static str> = match info.holds {
        Hold::Settings => vec!["is"],
        Hold::ListValues => vec!["in", "list"],
        Hold::NamesHolder(_) => vec!["in", "is"],
        _ => vec![],
    };
    own.extend(info.holds.depends_on().into_iter().flatten());
    own.extend(hold.depends_on().into_iter().flatten());
    match info.needed {
        Needed::OnlyIf(If::Names(field, _)) => own.push(field),
        Needed::OnlyIf(If::Moves { node, input }) => own.extend([node, input]),
        Needed::Together { all, beside } => own.extend(all.iter().chain(&beside)),
        Needed::Place(_) => own.extend(places(id.kind()).map(|p| p.1)),
        Needed::Must | Needed::May => {}
    }
    let named: Vec<Id> = own
        .iter()
        .filter_map(|field| record.get(field)?.id())
        .collect();
    let own = own.into_iter().map(Field::own);
    let mut all = vec![(id, [field].into_iter().chain(own).collect())];
    for named in named {
        let decides: &[&'static str] = match named.kind() {
            Kind::Node => &["is", "in"],
            Kind::Curve => &["node", "setting"],
            Kind::Sample => &["frames"],
            Kind::Rack => &["in"],
            _ => continue,
        };
        all.push((named, decides.iter().map(|f| Field::own(f)).collect()));
    }
    // A slice that has moved to a node's list isn't one any more.
    let slice = record.at(field).and_then(Value::id);
    let slice = slice.filter(|named| named.kind() == Kind::Entry);
    all.extend(slice.map(|slice| (slice, vec![Field::own("in")])));
    all
}

/// Only a macro in the song itself moves the tempo.
fn check_tempo(records: &Records, id: Id, record: &Record) -> Result<(), Refusal> {
    let is_knob = || node(records, id).is_some_and(|info| info.knob.is_some());
    if record.get("tempo").is_none() || record.owner() == Some(Id::SONG) && is_knob() {
        return Ok(());
    }
    let own = ["tempo", "is", "in"].map(Field::own).to_vec();
    let fix = "Leave 'tempo' out here, and give it to a macro";
    Err(
        Refusal::new("only a macro in the song itself can move the tempo", fix)
            .at(id, "tempo")
            .or_hangs_on(|| vec![(id, own)]),
    )
}

/// Where a sample goes back to, and from where, to hold it for longer.
fn check_loop_points(id: Id, record: &Record) -> Result<(), Refusal> {
    let whole = |field| record.get(field).and_then(Value::whole);
    let (Some(from), Some(to)) = (whole("loop_from"), whole("loop_to")) else {
        return Ok(());
    };
    let frames = whole("frames").unwrap_or(0);
    if from < to && to <= frames {
        return Ok(());
    }
    let wrong = format!("it can't loop from {from} to {to}");
    let fix = format!("It has to end after it starts, and by {frames}, where the sample ends");
    let own = ["loop_from", "loop_to", "frames"].map(Field::own).to_vec();
    Err(Refusal::new(wrong, fix)
        .at(id, "loop_to")
        .or_hangs_on(|| vec![(id, own)]))
}

fn check_needed(
    records: &Records,
    id: Id,
    record: &Record,
    field: Field,
    needed: Needed,
    there: bool,
) -> Result<(), Refusal> {
    let kind = id.kind().called();
    let refuse = |wrong: String, fix: &str| Err(Refusal::new(wrong, fix).at(id, field));
    match needed {
        Needed::Must if !there => refuse(format!("a {kind} needs '{field}'"), "Give it a value"),
        Needed::Must | Needed::May => Ok(()),
        Needed::Place(number) => {
            // Said once, for the first of these fields.
            if places(id.kind()).next() == Some((number, field.name)) {
                return check_place(id, record);
            }
            Ok(())
        }
        Needed::Together { all, beside } if there => {
            let missing = |name: &&&str| record.get(name).is_none();
            if let Some(beside) = beside.iter().find(missing) {
                let wrong = format!("'{field}' only goes with '{beside}'");
                return refuse(wrong, "Leave it out, or give both");
            }
            match all.iter().find(missing) {
                Some(other) => refuse(
                    format!("'{field}' needs '{other}' too"),
                    "Give both, or neither",
                ),
                None => Ok(()),
            }
        }
        Needed::Together { .. } => Ok(()),
        Needed::OnlyIf(so) => {
            let holds = is_so(records, record, so);
            let when = match so {
                If::Names(other, kind) => format!("when '{other}' is {}", kind.with_article()),
                If::Moves { input, .. } => format!("when '{input}' is a setting, not an input"),
            };
            if there && !holds {
                let wrong = format!("a {kind} only has '{field}' {when}");
                refuse(wrong, "Leave it out")
            } else if !there && holds {
                let wrong = format!("a {kind} needs '{field}' {when}");
                refuse(wrong, "Give it a value")
            } else {
                Ok(())
            }
        }
    }
}

/// It's in exactly one place, such as a row or the timeline, with all that place's fields.
fn check_place(id: Id, record: &Record) -> Result<(), Refusal> {
    let kind = id.kind();
    let there = |name| record.get(name).is_some();
    let count = places(kind).map(|p| p.0 + 1).max().unwrap_or(0);
    let only = |n| places(kind).all(|(place, name)| there(name) == (place == n));
    if (0..count).any(only) {
        return Ok(());
    }
    let each = (0..count).map(|n| {
        let own = places(kind).filter(|p| p.0 == n).map(|p| p.1);
        own.collect::<Vec<_>>().join(" and ")
    });
    let each: Vec<_> = each.collect();
    let wrong = format!("a {} has to be in exactly one place", kind.called());
    let fix = format!("Give it only {}", each.join(", or only "));
    Err(Refusal::new(wrong, fix).on(id))
}

/// Finds a field by the name someone gave it.
pub(crate) fn field(
    records: &Records,
    id: Id,
    record: &Record,
    name: &str,
) -> Result<Field, Refusal> {
    let kind = id.kind();
    if let Some(short) = name.strip_prefix("set.")
        && kind.info().field("set").is_some()
    {
        return match setting(records, kind, record, short) {
            Some(setting) => Ok(Field::setting(setting.id)),
            None => Err(unknown_setting(records, id, record, name)),
        };
    }
    match kind.info().field(name) {
        Some(info) if matches!(info.holds, Hold::Settings | Hold::ListValues) => {
            let wrong = "that's all of its settings at once";
            Err(Refusal::new(wrong, "Name one, such as set.level").at(id, name))
        }
        Some(info) => Ok(Field::own(info.name)),
        None => {
            let names = kind.info().fields.iter().map(|f| f.name);
            let wrong = format!("a {} has no '{name}'", kind.called());
            Err(Refusal::new(wrong, one_of(names)).at(id, name))
        }
    }
}

fn unknown_setting(records: &Records, id: Id, record: &Record, name: &str) -> Refusal {
    // What it is may be what's wrong.
    for info in id.kind().info().fields {
        let own = Field::own(info.name);
        if let (true, Some(value)) = (info.name != "set", record.at(own))
            && let Err(refusal) = check_value(records, id, record, own, info.holds, value)
        {
            return refusal;
        }
    }
    let what = match record.get("is").or(record.get("list")) {
        Some(is) => is.to_string(),
        None => id.kind().with_article(),
    };
    let names = settings(records, id.kind(), record).iter().map(|s| s.id);
    let wrong = format!("{what} has no such setting");
    Refusal::new(wrong, one_of(names)).at(id, name)
}

fn check_value(
    records: &Records,
    id: Id,
    record: &Record,
    field: Field,
    hold: Hold,
    value: &Value,
) -> Result<(), Refusal> {
    let refuse = |wrong: String, fix: String| Err(Refusal::new(wrong, fix).at(id, field));
    let Some(hold) = settled(records, record, hold) else {
        let wrong = format!("what '{field}' may be depends on something that isn't there");
        return refuse(wrong, "Check the records it names".into());
    };
    let fits = match (hold, value) {
        (Hold::Time { from }, Value::Time(Ticks(t))) => (from..=LONGEST).contains(t),
        (Hold::Whole { low, high }, Value::Whole(n)) => (low..=high).contains(n),
        (Hold::OneOf(all), Value::Whole(n)) => all.contains(n),
        (Hold::Number { low, high }, Value::Number(x)) => (low..=high).contains(x),
        (Hold::Order, Value::Number(x)) => x.is_finite(),
        (Hold::Text { longest, lines }, Value::Text(text)) => {
            let odd = |c: char| c.is_control() && !(lines && matches!(c, '\n' | '\t' | '\r'));
            text.chars().count() <= longest && !text.contains(odd)
        }
        (Hold::File, Value::Text(text)) => {
            let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
            (1..=200).contains(&text.len()) && !text.starts_with('.') && text.chars().all(plain)
        }
        (Hold::Choice(all), Value::Text(text)) => all.contains(&&**text),
        (Hold::Switch, Value::Switch(_)) => true,
        (Hold::Names(kinds) | Hold::NamesHolder(kinds), Value::Id(named)) => {
            if !kinds.contains(&named.kind()) {
                let wrong = format!("it can't be {named}, {}", named.kind().with_article());
                return refuse(wrong, may_be(hold));
            }
            if records.get(*named).is_none() {
                let fix = "Name one that's there, or make it in the same edit";
                return refuse(format!("there's no {named}"), fix.into())
                    .map_err(|r| r.why(Why::NotThere).about(records, vec![(*named, vec![])]));
            }
            return match hold {
                Hold::NamesHolder(_) => check_holder(records, id, field, *named),
                _ => Ok(()),
            };
        }
        (Hold::Recording, Value::Id(named)) => {
            let known = records.get(*named).is_some();
            if !known && matches!(named.kind(), Kind::Sample | Kind::Entry) {
                let fix = "Name a sample or a slice that's there";
                return refuse(format!("there's no {named}"), fix.into())
                    .map_err(|r| r.why(Why::NotThere).about(records, vec![(*named, vec![])]));
            }
            if named.kind() != Kind::Sample && !records.is_slice(*named) {
                let what = named.kind().with_article();
                return refuse(format!("it can't be {named}, {what}"), may_be(hold));
            }
            true
        }
        (Hold::Key, Value::Text(text)) => is_key(text),
        (Hold::Own, Value::Switch(on)) => *on,
        (Hold::Off, Value::Switch(on)) => !*on,
        (Hold::NodeId, Value::Text(text)) => {
            if records.nodes().get(text).is_none() {
                let names = records.nodes().all().iter().map(|n| n.id);
                return refuse(format!("there's no device called {value}"), one_of(names));
            }
            true
        }
        (Hold::ListOf(of), Value::Text(text)) => {
            let owner = record.get(of).and_then(Value::id);
            let lists = owner.map_or(&[][..], |owner| lists(records, owner));
            if !lists.iter().any(|l| *l.id == **text) {
                let wrong = format!("there's no list called {value} there");
                return refuse(wrong, one_of(lists.iter().map(|l| l.id)));
            }
            true
        }
        (Hold::InputOf(of), Value::Text(text)) => {
            let node = node_in(records, record, of);
            let names = || node.into_iter().flat_map(cable_inputs);
            if !names().any(|name| *name == **text) {
                if node.is_some_and(|n| in_a_list(n, text)) {
                    return refuse(format!("{value} is in a list"), ONLY_SET.into());
                }
                let wrong = format!("no cable can go into {value} there");
                return refuse(wrong, one_of(names()));
            }
            true
        }
        (Hold::SettingOf(of), Value::Text(text)) => {
            let node = node_in(records, record, of);
            let names = || node.into_iter().flat_map(automated);
            if !names().any(|name| *name == **text) {
                if node.is_some_and(|n| in_a_list(n, text)) {
                    return refuse(format!("{value} is in a list"), ONLY_SET.into());
                }
                let wrong = format!("there's no {value} there that can be automated");
                return refuse(wrong, one_of(names()));
            }
            true
        }
        _ => false,
    };
    if fits {
        return Ok(());
    }
    refuse(format!("it can't be {value}"), may_be(hold))
}

const ONLY_SET: &str = "Values in a list can be set, but nothing can automate or move them";

/// Whether this is a list of the node, or a value in one, such as `rows` or `rows.note`.
fn in_a_list(node: &NodeInfo, name: &str) -> bool {
    let (list, value) = name.split_once('.').unwrap_or((name, name));
    let has = |l: &List, value| l.values.iter().any(|v| v.id == value);
    let mut lists = node.lists.iter();
    lists.any(|l| l.id == name || has(l, name) || (l.id == list && has(l, value)))
}

/// A note and a mode, such as `F minor` or `Bb dorian`.
fn is_key(text: &str) -> bool {
    let Some((note, mode)) = text.split_once(' ') else {
        return false;
    };
    let note = note.strip_suffix(['#', 'b']).unwrap_or(note);
    MODES.contains(&mode) && matches!(note.as_bytes(), [b'A'..=b'G'])
}

/// A node can only be in one that holds nodes, and never end up inside itself.
fn check_holder(records: &Records, id: Id, field: Field, holder: Id) -> Result<(), Refusal> {
    if holder.kind() != Kind::Node {
        return Ok(());
    }
    let Some(info) = node(records, holder) else {
        return touched(records, &[], holder); // that one says what's wrong with it
    };
    if let Some(own) = node(records, id).filter(|own| own.runs_once && info.holds_nodes) {
        let is = own.id;
        let wrong = format!("{is:?} runs once, and {holder} runs what's in it for each note");
        let fix = "Put it on the track, or in the song";
        return Err(Refusal::new(wrong, fix).at(id, field));
    }
    if !info.holds_nodes {
        let wrong = format!("{holder} isn't a device that holds other devices");
        let fix = "Put it in the song, a track, or a device that holds others";
        return Err(Refusal::new(wrong, fix).at(id, field));
    }
    // Go up from there. If something above goes round in a circle without this, that's for the
    // check on one of those: whatever closed the circle is being checked too.
    let (mut above, mut seen) = (holder, HashSet::new());
    while above.kind() == Kind::Node && seen.insert(above) {
        if above == id {
            let wrong = format!("{id} would end up inside itself");
            let fix = "Put it in something that isn't in it";
            return Err(Refusal::new(wrong, fix).at(id, field));
        }
        match records.get(above).and_then(Record::owner) {
            Some(next) => above = next,
            None => break,
        }
    }
    Ok(())
}

/// Some kinds always have one at the start of the song, and never two at one time.
fn starts(records: &Records, fact: &Fact) -> Result<(), Refusal> {
    let id = fact.id();
    if !id.kind().info().one_at_the_start {
        return Ok(());
    }
    let (moved, was) = match fact {
        Fact::Set { field, was, .. } => (field.is("at"), was.as_ref()),
        Fact::Made(..) => (true, None),
        Fact::Gone(_, record) => (true, record.get("at")),
    };
    if moved {
        if was == Some(&START) {
            one_at_the_start(records, id.kind()).map_err(|refusal| refusal.on(id))?;
        }
    }
    Ok(())
}

const START: Value = Value::Time(Ticks(0));

fn one_at_the_start(records: &Records, kind: Kind) -> Result<(), Refusal> {
    if !kind.info().one_at_the_start || records.places.at_the_start(kind).is_some() {
        return Ok(());
    }
    let wrong = format!("a song always has a {kind} at the start");
    let fix = "Change that one's other fields instead of moving or removing it";
    Err(Refusal::new(wrong, fix))
}
