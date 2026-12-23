//! Random edits made from the table and the list of nodes alone: ones that are allowed, and ones that
//! must be refused. For tests here and in the crates above. The same seed gives the same edits.
use crate::lookup::{
    automated, cable_inputs, is_own, is_so, lists, node, node_in, places, settings, settled,
};
use crate::value::Field;
use crate::{FieldInfo, Hold, Id, If, KINDS, Kind, LONGEST, MODES, Needed, Record, Records};
use crate::{Song, Step, Value};
use time::Ticks;

mod wrong;
pub use wrong::{Wrong, refused};

/// Random numbers from a seed.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed)
    }

    /// From `low` up to and including `high`.
    pub fn whole(&mut self, low: i64, high: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        low + ((n ^ (n >> 31)) % (high - low + 1) as u64) as i64
    }

    /// True once in so many times.
    pub fn one_in(&mut self, times: i64) -> bool {
        self.whole(1, times) == 1
    }

    pub fn pick<T>(&mut self, from: impl IntoIterator<Item = T>) -> Option<T> {
        let mut from: Vec<T> = from.into_iter().collect();
        if from.is_empty() {
            return None;
        }
        let n = self.whole(0, from.len() as i64 - 1);
        Some(from.swap_remove(n as usize))
    }
}

/// An edit that has to be accepted. Mostly one step, sometimes several that build on each other.
pub fn allowed(song: &mut Song, dice: &mut Dice) -> Vec<Step> {
    let count = if dice.one_in(3) { dice.whole(2, 5) } else { 1 };
    let mut ahead = song.records().clone();
    let mut all = vec![];
    for _ in 0..count {
        let number = numbers(song);
        all.extend(loop {
            let steps = one_proposed(&ahead, number, dice);
            if ahead.edit(steps.clone()).is_ok() {
                break steps;
            }
        });
    }
    all
}

/// An edit in which each thing is right by itself, but that may not fit with the rest of the song: a
/// clip that overlaps another, or a loop. For checking the rules on that against another way to work
/// them out.
pub fn proposed(song: &mut Song, dice: &mut Dice) -> Vec<Step> {
    let number = numbers(song);
    one_proposed(song.records(), number, dice)
}

/// Enough new ids for a track with its own nodes. This is the first of them.
fn numbers(song: &mut Song) -> u64 {
    let first = song.new_id(Kind::Note).number();
    let more = song.records().nodes().numbers_for_a_track() + 1;
    for _ in 0..more {
        song.new_id(Kind::Note);
    }
    first
}

fn do_all(records: &mut Records, steps: &[Step]) {
    if let Err(refusal) = records.edit(steps.to_vec()) {
        panic!("this should be allowed: {steps:?}\n{refusal}");
    }
}

fn one_proposed(records: &Records, number: u64, dice: &mut Dice) -> Vec<Step> {
    loop {
        let steps = match dice.whole(1, 10) {
            1..=5 => {
                let kind = dice.pick(KINDS).map(|k| k.kind);
                let kind = kind.filter(|k| *k != Kind::Song);
                kind.and_then(|kind| {
                    let id = Id::new(kind, number);
                    let record = content(records, id, dice)?;
                    let mut steps = vec![make(id, &record)];
                    if kind == Kind::Track {
                        steps.extend(whole_track(records, id, dice));
                    }
                    Some(steps)
                })
            }
            6..=9 => change(records, dice),
            _ => remove(records, dice),
        };
        if let Some(steps) = steps {
            return steps;
        }
    }
}

/// What a new track needs besides itself. Mostly it goes to the final mix.
fn whole_track(records: &Records, track: Id, dice: &mut Dice) -> Vec<Step> {
    let mut steps = records.nodes().own_nodes(track, track.number() + 1);
    if !dice.one_in(4) {
        let last = track.number() + 1 + records.nodes().numbers_for_a_track();
        let fields = [
            ("from", Value::Id(track)),
            ("tap", "after".into()),
            ("to", Id::MAIN.into()),
        ];
        steps.push(Step::make(Id::new(Kind::Cable, last), fields));
    }
    steps
}

fn make(id: Id, record: &Record) -> Step {
    let fields = record.fields().map(|(f, v)| (f.to_string(), v.clone()));
    Step::make(id, fields)
}

/// The kind is drawn first, so a song full of notes still gets its tracks changed.
fn any(records: &Records, dice: &mut Dice) -> Option<(Id, Record)> {
    let kind = dice.pick(KINDS)?.kind;
    let (id, record) = dice.pick(records.of(kind))?;
    Some((id, record.clone()))
}

fn change(records: &Records, dice: &mut Dice) -> Option<Vec<Step>> {
    let (id, record) = any(records, dice)?;
    let fields = id.kind().info().fields;
    let mut info = dice.pick(fields)?;
    // Moving something can upset everything that comes with it.
    if matches!(id.kind(), Kind::Clip | Kind::Node) && dice.one_in(3) {
        info = fields.iter().find(|f| f.name == "in")?;
    }
    if let Hold::Settings | Hold::ListValues = info.holds {
        let setting = dice.pick(settings(records, id.kind(), &record))?;
        let name = format!("set.{}", setting.id);
        if dice.one_in(4) {
            return Some(vec![Step::clear(id, name)]);
        }
        let value = value(records, id, &record, setting.holds, dice)?;
        return Some(vec![Step::set(id, name, value)]);
    }
    if info.name == "at" && always_there(records, id) {
        return None;
    }
    if is_own(records, id) && !matches!(info.name, "name" | "x" | "y") {
        return None;
    }
    let free = matches!(info.needed, Needed::Must | Needed::May);
    // A clip or a node can move with everything in it, though that may not fit where it goes.
    let moves = info.name == "in" && matches!(id.kind(), Kind::Clip | Kind::Node);
    if free && (moves || !info.decides) && !others_depend_on(id.kind(), info.name) {
        if matches!(info.holds, Hold::Own) {
            return None;
        }
        if info.needed == Needed::May && dice.one_in(3) {
            return Some(vec![Step::clear(id, info.name)]);
        }
        let value = field_value(records, id, &record, info, dice)?;
        return Some(vec![Step::set(id, info.name, value)]);
    }
    // Its other fields depend on this one, so change them all together.
    let decides = id.kind().info().fields.iter().any(|f| f.decides);
    if decides && records.naming(id).next().is_some() {
        return None;
    }
    let new = content(records, id, dice)?;
    let mut old: Vec<Field> = record.fields().map(|(field, _)| field).collect();
    old.retain(|field| new.at(*field).is_none());
    let clears = old.iter().map(|f| Step::clear(id, f.to_string()));
    let mut now: Vec<_> = new.fields().collect();
    // What it is decides which settings it can be given.
    now.sort_by_key(|(field, _)| field.setting);
    let sets = now.iter().map(|(f, v)| Step::Set {
        id,
        field: f.to_string().into(),
        to: Some((*v).clone()),
    });
    Some(clears.chain(sets).collect())
}

fn remove(records: &Records, dice: &mut Dice) -> Option<Vec<Step>> {
    let (id, _) = any(records, dice)?;
    let stays = always_there(records, id) || used(records, id);
    (!stays).then(|| vec![Step::Remove(id)])
}

/// The song, the final mix, the first tempo and signature, and a track's own nodes.
fn always_there(records: &Records, id: Id) -> bool {
    let at = records.get(id).and_then(|r| r.get("at"));
    let starts = id.kind().info().one_at_the_start && at == Some(&Value::Time(Ticks(0)));
    id == Id::SONG || id == Id::MAIN || starts || is_own(records, id)
}

/// Whether it's kept because something else uses it, or a slice of it.
fn used(records: &Records, id: Id) -> bool {
    let mut users = records.naming(id).filter(|user| {
        let owner = records.get(*user).and_then(Record::owner);
        owner != Some(id) || records.naming(*user).next().is_some()
    });
    id.kind().info().kept_while_used && users.next().is_some()
}

fn others_depend_on(kind: Kind, name: &str) -> bool {
    kind.info().fields.iter().any(|f| {
        let needs = match f.needed {
            Needed::Together { all, beside } => all.contains(&name) || beside == Some(name),
            Needed::OnlyIf(so) => match so {
                If::Names(field, _) => field == name,
                If::Moves { node, input } => node == name || input == name,
            },
            _ => false,
        };
        needs || f.holds.depends_on().contains(&Some(name))
    })
}

/// Everything a record of this kind needs, and some of what it may have.
fn content(records: &Records, id: Id, dice: &mut Dice) -> Option<Record> {
    let kind = id.kind();
    let place = dice.whole(0, places(kind).map(|p| p.0).max().unwrap_or(0).into());
    let mut record = Record::default();
    for info in kind.info().fields {
        let wanted = match info.needed {
            Needed::Must => true,
            Needed::May => dice.one_in(2) && info.holds != Hold::Own,
            Needed::Place(n) => i64::from(n) == place,
            // The first of them decides for all.
            Needed::Together { all, .. } if all[0] != info.name => record.get(all[0]).is_some(),
            Needed::Together { beside, .. } => {
                beside.is_none_or(|b| record.get(b).is_some()) && dice.one_in(2)
            }
            Needed::OnlyIf(so) => is_so(records, &record, so),
        };
        if !wanted {
            continue;
        }
        if let Hold::Settings | Hold::ListValues = info.holds {
            for setting in settings(records, kind, &record) {
                if dice.one_in(2)
                    && let Some(value) = value(records, id, &record, setting.holds, dice)
                {
                    record.put(Field::setting(setting.id), Some(value));
                }
            }
            continue;
        }
        let value = field_value(records, id, &record, info, dice)?;
        record.put(Field::own(info.name), Some(value));
    }
    Some(record)
}

/// Any value, but for a kind with never two at one time, only a time that's free.
fn field_value(
    records: &Records,
    id: Id,
    record: &Record,
    info: &FieldInfo,
    dice: &mut Dice,
) -> Option<Value> {
    let value = value(records, id, record, info.holds, dice)?;
    let taken = |(_, r): (Id, &Record)| r.get("at") == Some(&value);
    let alone = id.kind().info().one_at_the_start && info.name == "at";
    if alone && records.of(id.kind()).any(taken) {
        return None;
    }
    Some(value)
}

/// Any value a field may hold. Often the very lowest or highest.
fn value(records: &Records, id: Id, record: &Record, hold: Hold, dice: &mut Dice) -> Option<Value> {
    let edge = dice.whole(1, 12);
    let text = |text: Option<&str>| text.map(Value::from);
    match settled(records, record, hold)? {
        Hold::Time { from } => Some(Value::Time(Ticks(match edge {
            1 => from,
            2 => LONGEST,
            3..=6 => dice.whole(from, 64 * 960),
            _ => dice.whole(1, 64) * 240,
        }))),
        Hold::Whole { low, high } => Some(Value::Whole(match edge {
            1 => low,
            2 => high,
            _ => dice.whole(low, high),
        })),
        Hold::OneOf(all) => dice.pick(all).map(|n| Value::Whole(*n)),
        Hold::Number { low, high } => Some(Value::Number(match edge {
            1 => low,
            2 => high,
            _ => low + (high - low) * (dice.whole(0, 1 << 40) as f64 / (1u64 << 40) as f64),
        })),
        Hold::Order => Some(Value::Number(dice.whole(-1 << 40, 1 << 40) as f64 / 1e9)),
        Hold::Text { longest, lines } => Some(match edge {
            1 => "x".repeat(longest).into(),
            2 => "".into(),
            3 => "é 日本 🎹 \"\\".into(),
            4 if lines => "one\n\ttwo\r\n".into(),
            _ => format!("Name {}", dice.whole(1, 99)).into(),
        }),
        Hold::File => Some(format!("{:x}.wav", dice.whole(0, 1 << 60)).into()),
        Hold::Choice(all) => text(dice.pick(all.iter().copied())),
        Hold::Switch => Some(Value::Switch(dice.one_in(2))),
        hold @ (Hold::Names(kinds) | Hold::NamesHolder(kinds)) => {
            let ids = kinds.iter().flat_map(|k| records.of(*k)).map(|(id, _)| id);
            let holder = matches!(hold, Hold::NamesHolder(_));
            let ids = ids.filter(|other| !holder || can_hold(records, *other, id));
            let mut ids: Vec<Id> = ids.collect();
            // Few nodes hold others, so half of the time only those.
            if holder && dice.one_in(2) && ids.iter().any(|id| id.kind() == Kind::Node) {
                ids.retain(|id| id.kind() == Kind::Node);
            }
            dice.pick(ids).map(Value::Id)
        }
        Hold::Recording => {
            let slices = records.of(Kind::Entry).map(|(id, _)| id);
            let slices = slices.filter(|id| records.is_slice(*id));
            let samples = records.of(Kind::Sample).map(|(id, _)| id);
            dice.pick(samples.chain(slices)).map(Value::Id)
        }
        Hold::Key => {
            let note = dice.pick(["C", "F#", "Bb", "Cb", "A", "G"])?;
            Some(format!("{note} {}", dice.pick(MODES)?).into())
        }
        Hold::NodeId => {
            let part = |is| records.nodes().part(is);
            let all = records.nodes().all().iter().map(|n| n.id);
            let all = all.filter(|is| !part(is).is_some_and(|p| p.only_a_tracks_own()));
            text(dice.pick(all))
        }
        Hold::ListOf(of) => {
            let lists = lists(records, record.get(of)?.id()?);
            text(dice.pick(lists.iter().map(|l| l.id)))
        }
        Hold::InputOf(of) => text(dice.pick(cable_inputs(node_in(records, record, of)?))),
        Hold::SettingOf(of) => text(dice.pick(automated(node_in(records, record, of)?))),
        _ => None,
    }
}

/// Whether `id` can go in `holder` without ending up inside itself.
fn can_hold(records: &Records, holder: Id, id: Id) -> bool {
    let mut above = Some(holder);
    while let Some(at) = above {
        if at == id {
            return false;
        }
        above = records.get(at).and_then(Record::owner);
    }
    holder.kind() != Kind::Node || node(records, holder).is_some_and(|n| n.holds_nodes)
}
