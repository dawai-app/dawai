//! Random edits made from the table and the list of nodes alone: ones that are allowed, and ones that
//! must be refused. For tests here and in the crates above. The same seed gives the same edits.
use crate::lookup::{
    automated, cable_inputs, is_own, is_so, lists, node, node_in, places, settings, settled,
};
use crate::records::Draft;
use crate::rules;
use crate::saving::Sound;
use crate::value::Field;
use crate::{
    AddNode, AddSend, AddTrack, Along, ClipAt, CopyBars, CopyNode, CopyTrack, CurveOf, Ends, Fact,
    HoldSwitch, MoveNote, MovePoint, MoveRow, NewClip, NewCurve, NewNote, Order, Place, PutPoints,
    Refusal, ReplaceNotes, ReplaceStretch, RowAt, Setting, Song, SongDraft, Step, Swap,
    SwapInstrument, Switched, Timed, Value,
};
use crate::{
    FieldInfo, Hold, Id, If, KINDS, Kind, KindInfo, LONGEST, MODES, Needed, NodeInfo, Nodes,
    Record, Records,
};
use std::collections::BTreeSet;
use time::Ticks;

mod racks;
mod wrong;
pub use racks::racks;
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
    let own_dice = dice.clone();
    let count = if dice.one_in(3) { dice.whole(2, 5) } else { 1 };
    let mut ahead = song.records().clone();
    let mut all = vec![];
    // Looking ahead uses up nothing, so without an action it all goes as it did before there were any.
    if dice.clone().one_in(12)
        && let Some((_, steps)) = acted(song, dice)
        && ahead.edit(steps.clone()).is_ok()
    {
        all = steps;
    }
    for _ in 0..count {
        let number = numbers(song);
        all.extend(loop {
            let steps = one_proposed(&ahead, number, dice);
            if fits_as_one(song.records(), &all, &steps) && ahead.edit(steps.clone()).is_ok() {
                break steps;
            }
        });
    }
    all.extend(moves_the_tempo(&ahead, own_dice.clone()));
    all.extend(moves_the_end(&ahead, own_dice));
    all
}

/// Whether these still fit in one edit with the ones before. Only a rack's macro is asked about at the end of an edit: it can be
/// connected to something that a later step then takes out of the rack.
fn fits_as_one(records: &Records, before: &[Step], steps: &[Step]) -> bool {
    let no_racks = records.of(Kind::Rack).next().is_none();
    no_racks || before.is_empty() || {
        let all = [before, steps].concat();
        records.clone().edit(all).is_ok()
    }
}

/// Another tempo on a macro in the song, or none. It has dice of its own, so sessions with no such node stay as they were.
fn moves_the_tempo(records: &Records, mut dice: Dice) -> Option<Step> {
    // The same number is thrown again by the others.
    dice.0 = !dice.0;
    if !dice.one_in(6) {
        return None;
    }
    let is_knob = |id: &Id| node(records, *id).is_some_and(|info| info.knob.is_some());
    let id = dice.pick(records.naming_of(Id::SONG, Kind::Node).filter(is_knob))?;
    match records.value(id, TEMPO) {
        Some(_) if dice.one_in(3) => Some(Step::clear(id, TEMPO)),
        _ => Some(Step::set(id, TEMPO, dice.whole(-380, 380) as f64)),
    }
}

/// Another end of the song, or none. With dice of its own, for the same reason.
fn moves_the_end(records: &Records, mut dice: Dice) -> Option<Step> {
    dice.0 = dice.0.rotate_left(32);
    if !dice.one_in(12) {
        return None;
    }
    if records.set_end().is_some() && dice.one_in(3) {
        return Some(Step::clear(Id::SONG, END));
    }
    let info = Kind::Song.info().field(END)?;
    let end = value(
        records,
        Id::SONG,
        records.get(Id::SONG)?,
        info.holds,
        &mut dice,
    )?;
    Some(Step::set(Id::SONG, END, end))
}

/// The field of the song that [`moves_the_end`] is for.
const END: &str = "end";

/// The field of a node that [`moves_the_tempo`] is for. The others leave it alone.
const TEMPO: &str = "tempo";

/// What a node has for being in a rack. [`racks`] is for those, and the others leave them alone.
const OF_A_RACK: [&str; 2] = ["rack", "pinned"];

fn has_its_own_dice(kind: Kind, info: &FieldInfo) -> bool {
    kind == Kind::Node && (info.name == TEMPO || OF_A_RACK.contains(&info.name))
        || kind == Kind::Song && info.name == END
}

/// Every kind but the rack, which only [`racks`] makes. So sessions without them stay as they were.
fn kinds() -> impl Iterator<Item = &'static KindInfo> {
    KINDS.iter().filter(|info| info.kind != Kind::Rack)
}

/// An edit in which each thing is right by itself, but that may not fit with the rest of the song: a
/// clip that overlaps another, or a loop. For checking the rules on that against another way to work
/// them out.
pub fn proposed(song: &mut Song, dice: &mut Dice) -> Vec<Step> {
    let number = numbers(song);
    one_proposed(song.records(), number, dice)
}

/// What looking at the whole song says about these steps, instead of only at what they touch. It says
/// yes or no as an edit does, though maybe for another reason.
pub fn edit_seen_whole(records: &Records, steps: Vec<Step>) -> Result<(), Refusal> {
    records
        .clone()
        .edit_if(steps, rules::check_edit_whole)
        .map(drop)
}

/// The same for facts.
pub fn apply_seen_whole(records: &Records, facts: Vec<Fact>) -> Result<(), Refusal> {
    let put = |draft: &mut Draft| facts.into_iter().try_for_each(|fact| draft.put(fact));
    records.clone().change_if(put, rules::check_whole).map(drop)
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

/// The steps of one of the larger actions, on whatever the dice pick. Nothing if it's refused.
fn acted(song: &mut Song, dice: &mut Dice) -> Option<(&'static str, Vec<Step>)> {
    // Whether to do this was seen by looking ahead, so the next number is one that divides by 12, and would pick the first of
    // everything: the final mix.
    dice.whole(0, 1);
    let records = song.records();
    let one_of = |kind, dice: &mut Dice| dice.pick(records.of(kind)).map(|(id, _)| id);
    let (track, other) = (one_of(Kind::Track, dice)?, one_of(Kind::Track, dice)?);
    let node = one_of(Kind::Node, dice);
    let is = dice.pick(records.nodes().all()).map(|node| node.id);
    let what = dice.whole(1, 30);
    // One that isn't a track's own, and another that could be in its place. By chance alone that would hardly ever come.
    let nodes = records.of(Kind::Node);
    let nodes = nodes.filter(|(_, node)| node.get("own").is_none());
    let old = dice.pick(nodes).map(|(id, _)| id);
    let all = records.nodes().all().iter();
    let like = |info: &&NodeInfo| {
        let of = |info: &NodeInfo| (info.gives_sound, info.takes_sound(), info.holds_nodes);
        let old = old.and_then(|id| crate::lookup::node(records, id));
        match what {
            7 => old.is_some_and(|old| of(old) == of(info)),
            _ => info.gives_sound && !info.takes_sound(),
        }
    };
    let new = dice.pick(all.filter(like)).map(|info| info.id);
    // Looked for ahead, so a session without it stays as it was.
    let has_bars = dice.clone().one_in(16);
    let has_a_sound = !has_bars && dice.clone().one_in(17);
    let mut draft = song.draft();
    let (name, done) = match (what, node, is) {
        _ if has_bars => bars(&mut draft, dice)?,
        _ if has_a_sound => {
            // The next number divides by 17, as the one for bars does by 16.
            dice.whole(0, 1);
            let sound = a_sound(draft.records().nodes(), dice)?;
            ("put a sound", draft.put_sound(&sound, track))
        }
        (7, ..) => {
            let swap = Swap {
                node: old?,
                is: new?.into(),
                name: Some("New".into()).filter(|_| dice.one_in(2)),
                box_name: "Box".into(),
                set: vec![],
            };
            ("swap a node", draft.swap(swap).map(drop))
        }
        // Or copies of copies would make a long session longer and longer.
        (9 | 10 | 25 | 29, ..) if draft.records().len() > 3_000 => return None,
        (9, ..) => {
            let copy = CopyTrack {
                track,
                name: "New".into(),
                colour: None,
            };
            ("copy a track", draft.copy_track(copy).map(drop))
        }
        (10, ..) => {
            let after = node.filter(|_| dice.one_in(2));
            let copy = CopyNode {
                node: old?,
                place: after.map_or(Place::In(track), Place::After),
                name: "New".into(),
                box_name: "Box".into(),
            };
            ("copy a node", draft.copy_node(copy).map(drop))
        }
        (11, ..) => {
            let old = old?;
            let on = draft.records().get(old)?.owner()?;
            // After something that's in the same, or last there.
            let beside = dice.pick(draft.records().naming_of(on, Kind::Node));
            let after = beside.filter(|_| !dice.one_in(3));
            let place = after.map_or(Place::In(on), Place::After);
            // Looked for ahead, so the numbers after it stay what they were.
            let place = match dice.clone().one_in(3) {
                true => Place::In(track),
                false => place,
            };
            ("move a node", draft.move_node(old, place).map(drop))
        }
        (12, ..) => {
            let row = dice.pick(draft.records().of(Kind::Row)).map(|(id, _)| id);
            let id = row.filter(|_| dice.one_in(2)).unwrap_or(track);
            let others: Vec<Id> = draft.records().of(id.kind()).map(|(id, _)| id).collect();
            let place = match dice.whole(1, 4) {
                1 => Order::First,
                2 => Order::Last,
                _ => Order::After(dice.pick(others)?),
            };
            ("move a track or a row", draft.reorder(id, place).map(drop))
        }
        (8, ..) => {
            let swap = SwapInstrument {
                track,
                is: new?.into(),
                name: "New".into(),
                box_name: "Box".into(),
                set: vec![],
            };
            ("swap an instrument", draft.swap_instrument(swap).map(drop))
        }
        (17..=19, ..) => {
            // Mostly a clip that has notes.
            let note = dice.pick(draft.records().of(Kind::Note));
            let clip = note.and_then(|(_, note)| note.owner());
            let any = dice.pick(draft.records().of(Kind::Clip)).map(|(id, _)| id);
            let clip = clip.filter(|_| !dice.one_in(4)).or(any)?;
            let there: Vec<Id> = draft.records().naming_of(clip, Kind::Note).collect();
            let (from, until) = (dice.whole(0, 20), dice.whole(21, 40));
            let new = (0..dice.whole(0, 5)).map(|_| NewNote {
                at: Ticks(dice.whole(from, until - 1)),
                pitch: dice.whole(35, 40),
                len: Ticks(dice.whole(1, 20)),
                vel: dice.whole(1, 127),
            });
            let notes: Vec<NewNote> = new.collect();
            match what {
                17 => {
                    let stretch = Some((Ticks(from), Ticks(until)));
                    let change = ReplaceNotes {
                        clip,
                        stretch: stretch.filter(|_| !dice.one_in(3)),
                        notes,
                    };
                    ("replace notes", draft.replace_notes(change))
                }
                18 => ("put notes", draft.put_notes(clip, notes)),
                _ => {
                    let (later, higher) = (dice.whole(-5, 5), dice.whole(-2, 2));
                    let there = there.into_iter().filter(|_| dice.one_in(2));
                    let moves = there.filter_map(|id| {
                        let value = |field| draft.records().value(id, field);
                        Some(MoveNote {
                            id,
                            at: Ticks(value("at")?.time()?.0 + later),
                            pitch: value("pitch")?.whole()? + higher,
                        })
                    });
                    let moves: Vec<MoveNote> = moves.collect();
                    if moves.is_empty() {
                        return None;
                    }
                    ("move notes", draft.move_notes(&moves))
                }
            }
        }
        (20, ..) => {
            // Anything that's a whole number will do for the note a drum is on.
            let all = draft.records().iter();
            let all = all.filter(|(id, _)| [Kind::Node, Kind::Entry].contains(&id.kind()));
            let whole = all.flat_map(|(id, record)| {
                let settings = settings(draft.records(), id.kind(), record).iter();
                settings.filter_map(move |setting| match setting.holds {
                    Hold::Whole { low, high } => Some((id, setting.id, low, high.min(127))),
                    _ => None,
                })
            });
            let (id, setting, low, high) = dice.pick(whole)?;
            let row = MoveRow {
                settings: vec![(id, format!("set.{setting}"))],
                to: dice.whole(low.max(0), high.max(low)),
            };
            ("move a row", draft.move_row(row))
        }
        (21, ..) => {
            let at = Ticks(dice.whole(0, 8) * 960);
            let bpm = dice.whole(60, 180) as f64;
            let (kind, fields) = match dice.whole(1, 3) {
                1 => (
                    Kind::Tempo,
                    vec![("bpm", bpm.into()), ("then", "hold".into())],
                ),
                2 => {
                    let top = dice.whole(2, 7);
                    (
                        Kind::Signature,
                        vec![("top", top.into()), ("bottom", 4i64.into())],
                    )
                }
                _ => (Kind::Section, vec![("name", "New".into())]),
            };
            ("put a mark", draft.put_mark(kind, at, fields).map(drop))
        }
        (22, ..) => {
            let kind = dice.pick([Kind::Tempo, Kind::Signature, Kind::Section])?;
            let all = draft.records().of(kind).map(|(id, _)| id);
            let moves = all.filter(|_| dice.one_in(2));
            let moves: Vec<Id> = moves.collect();
            let moves = moves
                .into_iter()
                .map(|id| (id, Ticks(dice.whole(0, 8) * 960)));
            let moves: Vec<(Id, Ticks)> = moves.collect();
            if moves.is_empty() {
                return None;
            }
            ("move marks", draft.move_marks(&moves))
        }
        (30, ..) => {
            // Mostly one that's held somewhere already.
            let switches = |records: &Records, only_held: bool| -> Vec<(Id, &'static str)> {
                let all = records.of(Kind::Node).filter_map(|(id, _)| {
                    let mut settings = crate::lookup::node(records, id)?.settings.iter();
                    let switch = settings.find(|setting| setting.holds == Hold::Switch)?;
                    let is_held = records.naming_of(id, Kind::Curve).next().is_some();
                    (is_held || !only_held).then_some((id, switch.id))
                });
                all.collect()
            };
            let records = draft.records();
            let held = dice.pick(switches(records, true));
            let (node, switch) = held.or_else(|| dice.pick(switches(records, false)))?;
            let (from, long) = (dice.whole(0, 40), dice.whole(1, 20));
            let (from, until) = (Ticks(from), Ticks(from + long));
            let of = Switched {
                node,
                switch: switch.into(),
                with: vec![],
            };
            let to = Ticks(dice.whole(0, 40));
            let done = match dice.whole(1, 6) {
                1 => draft.let_go(&of, from, until),
                2 => draft.move_held(&of, from, until, to),
                3 => draft.resize_held(&of, (from, until), (from, Ticks(until.0 + 5))),
                4 => draft.cut_held(&of, until),
                _ => {
                    let hold = HoldSwitch {
                        track: records.track_of(node)?,
                        node: Some(node),
                        is: records.get(node)?.get("is")?.text()?.into(),
                        name: "New".into(),
                        switch: of.switch,
                        with: vec![],
                        from,
                        until,
                    };
                    draft.hold_switch(hold).map(drop)
                }
            };
            ("hold a switch", done)
        }
        (23..=29, ..) => {
            let clips = |draft: &SongDraft, dice: &mut Dice| -> Vec<Id> {
                let all = draft.records().of(Kind::Clip).map(|(id, _)| id);
                let all: Vec<Id> = all.collect();
                let some = (0..dice.whole(1, 3)).filter_map(|_| dice.pick(all.clone()));
                some.collect::<BTreeSet<_>>().into_iter().collect()
            };
            let some = clips(&draft, dice);
            let (from, long) = (dice.whole(0, 16) * 240, dice.whole(1, 8) * 240);
            let until = Ticks(from + long);
            let to = Ticks(dice.whole(0, 16) * 240);
            match what {
                23 => ("put a clip", put_a_clip(&mut draft, dice)?),
                24 | 25 => {
                    let mut at = |clip| Some((clip, clip_at(draft.records(), dice)?));
                    let places = some.into_iter().map(&mut at).collect::<Option<Vec<_>>>()?;
                    match (places.is_empty(), what) {
                        (true, _) => return None,
                        (_, 24) => ("move clips", draft.move_clips(&places)),
                        _ => ("copy clips", draft.copy_clips(&places).map(drop)),
                    }
                }
                26 => {
                    let done = draft.trim_clip(*some.first()?, Ticks(from), until);
                    ("trim a clip", done)
                }
                27 => {
                    let clip = *some.first()?;
                    let time = |field| draft.records().value(clip, field)?.time();
                    // By looking ahead, so the other sessions stay what they were. Again and again, it would have thousands
                    // of notes.
                    if dice.clone().one_in(4) && time("loop")? <= Ticks(16 * 960) {
                        ("double a loop", draft.double_loop(clip))
                    } else {
                        let (at, long) = (time("at")?.0, time("for")?.0);
                        let at = Ticks(at + dice.whole(1, long.max(1)));
                        ("split a clip", draft.split_clip(clip, at).map(drop))
                    }
                }
                28 => (
                    "clear bars",
                    draft.clear(&[track, other], Ticks(from), until),
                ),
                _ => {
                    // By looking ahead, so the sessions stay what they were.
                    let mut ahead = dice.clone();
                    let along = [Along::Nothing, Along::Tracks, Along::Song];
                    let along = along[ahead.whole(0, 2) as usize];
                    let fills = held_switches(draft.records());
                    let copy = CopyBars {
                        tracks: vec![track, other],
                        from: Ticks(from),
                        until,
                        to,
                        along,
                        fills,
                    };
                    ("copy bars", draft.copy_bars(copy).map(drop))
                }
            }
        }
        (13..=16, ..) => {
            let (of, setting) = curve_or_new(draft.records(), dice)?;
            let curve = draft.records().of(Kind::Curve).find(|(_, curve)| {
                let is = |field| curve.get(field).cloned();
                is("node") == Some(of.node.into())
                    && is("setting") == Some(of.setting.as_str().into())
                    && curve.owner() == of.clip
            });
            let on = curve.map(|(id, _)| draft.records().naming_of(id, Kind::Point).collect());
            let on: Vec<Id> = on.unwrap_or_default();
            let jump = dice.one_in(2);
            match what {
                13 => {
                    let from = dice.whole(0, 40);
                    let until = from + dice.whole(1, 30);
                    let change = ReplaceStretch {
                        points: timed(&setting, from, until, dice),
                        of,
                        from: Ticks(from),
                        until: Ticks(until),
                        within: Some(0.02).filter(|_| dice.one_in(3)),
                        ends: match dice.one_in(3) {
                            true => Ends::GoesOn { group: None },
                            false => Ends::AsBefore,
                        },
                    };
                    let done = draft.replace_stretch(change);
                    ("replace a stretch of a curve", done.map(drop))
                }
                14 => {
                    let points = timed(&setting, 0, 40, dice);
                    let put = PutPoints { of, points, jump };
                    ("put points on a curve", draft.put_points(put).map(drop))
                }
                15 => {
                    let ids: Vec<Id> = on.into_iter().filter(|_| dice.one_in(2)).collect();
                    let by = dice.whole(-10, 10);
                    let moves = ids.into_iter().filter_map(|id| {
                        let at = draft.records().value(id, "at")?.time()?.0 + by;
                        let value = draft.records().value(id, "value")?;
                        let at = Ticks(at.max(0));
                        Some(MovePoint { id, at, value })
                    });
                    let moves: Vec<MovePoint> = moves.collect();
                    if moves.is_empty() {
                        return None;
                    }
                    ("move points", draft.move_points(&moves, jump))
                }
                _ => {
                    let ids: Vec<Id> = on.into_iter().filter(|_| dice.one_in(2)).collect();
                    if ids.is_empty() {
                        return None;
                    }
                    ("remove points", draft.remove_points(&ids))
                }
            }
        }
        (1, ..) => {
            let after = Some(track).filter(|_| dice.one_in(2));
            let add = AddTrack {
                name: "New".into(),
                colour: None,
                after,
            };
            ("add a track", draft.add_track(add).map(drop))
        }
        (2, ..) => {
            let level = Some(dice.whole(-40, 0) as f64).filter(|_| dice.one_in(2));
            let tap = dice.pick(["before", "after"]).filter(|_| dice.one_in(2));
            let send = AddSend {
                from: track,
                to: other,
                level,
                tap,
                name: "New".into(),
            };
            ("send a track", draft.send(send).map(drop))
        }
        (3, Some(node), _) => ("take one out", draft.take_out(node)),
        (_, _, Some(is)) => {
            let after = node.filter(|_| dice.one_in(2));
            let add = AddNode {
                place: after.map_or(Place::In(track), Place::After),
                is: is.into(),
                name: "New".into(),
                box_name: "Box".into(),
                set: vec![],
            };
            ("add a node", draft.add_node(add).map(drop))
        }
        _ => return None,
    };
    done.ok().map(|()| (name, draft.done().0))
}

/// A source, sometimes through an effect, and in a box if one of them needs that.
fn a_sound(nodes: &Nodes, dice: &mut Dice) -> Option<Sound> {
    let all = nodes.all().iter();
    let all = all.filter(|n| n.gives_sound && !n.only_sends_on && nodes.part(n.id).is_none());
    let (boxes, all): (Vec<_>, Vec<_>) = all.partition(|node| node.holds_nodes);
    let (effects, sources): (Vec<_>, Vec<_>) = all.into_iter().partition(|n| n.takes_sound());
    let source = dice.pick(sources)?;
    let effect = dice.pick(effects).filter(|_| dice.one_in(2));
    let plays_notes = source.plays_notes || effect.is_some_and(|effect| effect.plays_notes);
    let around = boxes.first().filter(|_| plays_notes);
    let mut records = vec![];
    let mut record = |kind, fields: Vec<(&'static str, Value)>| {
        let mut record = Record::default();
        for (name, to) in fields {
            record.put(Field::own(name), Some(to));
        }
        let id = Id::new(kind, records.len() as u64 + 1);
        records.push((id, record));
        id
    };
    let mut holder = Sound::TRACK;
    // What came last, and what the next one's cable goes out of.
    let mut last = None;
    for (node, is_box) in around
        .map(|around| (*around, true))
        .into_iter()
        .chain([(source, false)])
        .chain(effect.map(|effect| (effect, false)))
    {
        let id = record(
            Kind::Node,
            vec![
                ("in", holder.into()),
                ("is", node.id.into()),
                ("name", node.id.into()),
                ("on", true.into()),
            ],
        );
        if is_box {
            holder = id;
            continue;
        }
        if let Some(from) = last.replace(id) {
            let into = node.inputs.first().copied()?;
            let ends = vec![("from", Value::Id(from)), ("to", id.into())];
            let into = [("into", into.into())];
            record(Kind::Cable, ends.into_iter().chain(into).collect());
        }
    }
    let mut out = vec![("from", Value::Id(last?)), ("to", holder.into())];
    if let Some(around) = around {
        out.push(("into", around.inputs.first().copied()?.into()));
        let the_box = vec![("from", holder.into()), ("to", Sound::TRACK.into())];
        record(Kind::Cable, the_box);
    }
    record(Kind::Cable, out);
    Some(Sound::untried(records))
}

/// Every switch that's held somewhere, and what else its node has.
fn held_switches(records: &Records) -> Vec<Switched> {
    let held = records.of(Kind::Curve).filter_map(|(_, curve)| {
        let id = curve.get("node")?.id()?;
        let info = node(records, id)?;
        let switch = info
            .settings
            .iter()
            .find(|one| one.holds == Hold::Switch)?
            .id;
        let is_it = curve.get("setting")?.text()? == switch && curve.owner().is_none();
        let with = automated(info).filter(|one| *one != switch);
        is_it.then(|| Switched {
            node: id,
            switch: switch.into(),
            with: with.map(String::from).collect(),
        })
    });
    held.collect()
}

/// Bars that are put into the whole song, or taken out. After another signature there may be no bar line there, and then it's
/// refused.
fn bars(draft: &mut SongDraft, dice: &mut Dice) -> Option<(&'static str, Result<(), Refusal>)> {
    // Seen by looking ahead too: the next number divides by 16.
    dice.whole(0, 1);
    let records = draft.records();
    let first = records.of(Kind::Signature);
    let (_, first) = first.min_by_key(|(_, one)| one.get("at").and_then(Value::time))?;
    let beats = |field| first.get(field)?.whole();
    let bar = beats("top")? * 3_840 / beats("bottom")?;
    let held = held_switches(records);
    let fills: Vec<Switched> = held.into_iter().filter(|_| dice.one_in(2)).collect();
    let at = dice.whole(0, 3) * bar;
    let long = dice.whole(1, 2) * bar;
    Some(match dice.one_in(2) {
        true => (
            "put bars in",
            draft.insert_bars(Ticks(at), Ticks(long), &fills),
        ),
        false => {
            let done = draft.remove_bars(Ticks(at), Ticks(at + long), &fills);
            ("take bars out", done)
        }
    })
}

/// Mostly near the start, so that clips meet.
fn clip_at(records: &Records, dice: &mut Dice) -> Option<ClipAt> {
    let track = dice.pick(records.of(Kind::Track))?.0;
    if !dice.one_in(4) {
        let long = Some(Ticks(dice.whole(1, 8) * 240)).filter(|_| dice.one_in(3));
        let at = Ticks(dice.whole(0, 16) * 240);
        return Some(ClipAt::Song { track, at, long });
    }
    let row = dice.pick(records.of(Kind::Row)).map(|(id, _)| id);
    let row = match (dice.whole(1, 3), row) {
        (1, Some(row)) => RowAt::In(row),
        (2, _) => RowAt::New("New".into()),
        _ => RowAt::Free("New".into()),
    };
    Some(ClipAt::Grid { track, row })
}

/// Its curve can be for a node on another track.
fn put_a_clip(draft: &mut SongDraft, dice: &mut Dice) -> Option<Result<(), Refusal>> {
    let to = clip_at(draft.records(), dice)?;
    let notes = (0..dice.whole(0, 4)).map(|at| NewNote {
        at: Ticks(at * 120),
        pitch: dice.whole(35, 40),
        len: Ticks(dice.whole(1, 240)),
        vel: 100,
    });
    let notes = notes.collect();
    let curve = curve_or_new(draft.records(), dice).map(|(of, setting)| NewCurve {
        node: of.node,
        setting: of.setting,
        points: timed(&setting, 0, 960, dice),
    });
    let new = NewClip {
        name: "New".into(),
        repeats: Ticks(dice.whole(1, 8) * 240),
        from: Ticks(dice.whole(0, 3) * 120),
        notes,
        curves: curve.into_iter().collect(),
        signature: Some((3, 4)).filter(|_| dice.one_in(3)),
        to,
    };
    Some(draft.put_clip(new).map(drop))
}

/// A setting that can be automated, mostly one that has a curve already, and its curve or a place for one.
fn curve_or_new(records: &Records, dice: &mut Dice) -> Option<(CurveOf, Setting)> {
    let there = dice.pick(records.of(Kind::Curve)).map(|(_, curve)| curve);
    let of = match there.filter(|_| !dice.one_in(4)) {
        Some(curve) => CurveOf {
            node: curve.get("node")?.id()?,
            setting: curve.get("setting")?.text()?.into(),
            clip: curve.owner(),
        },
        None => {
            let all = records.of(Kind::Node);
            let all = all.filter_map(|(id, _)| Some((id, automated(node(records, id)?).next()?)));
            let (node, setting) = dice.pick(all)?;
            let clip = None;
            let setting = setting.into();
            CurveOf {
                node,
                setting,
                clip,
            }
        }
    };
    let setting = node(records, of.node)?.setting(&of.setting)?.clone();
    Some((of, setting))
}

/// A few values between these two moments, that one included.
fn timed(setting: &Setting, from: i64, until: i64, dice: &mut Dice) -> Vec<Timed> {
    let count = dice.whole(0, 5);
    let points = (0..count).filter_map(|_| {
        let (value, line) = match setting.holds {
            Hold::Number { low, high } => {
                let x = low + (high - low) * dice.whole(0, 8) as f64 / 8.0;
                (x.into(), dice.one_in(2))
            }
            Hold::Whole { low, high } => (dice.whole(low, high).into(), dice.one_in(2)),
            Hold::Choice(all) => ((*dice.pick(all)?).into(), false),
            Hold::Switch => (dice.one_in(2).into(), false),
            _ => return None,
        };
        let at = Ticks(dice.whole(from, until));
        Some(Timed { at, value, line })
    });
    points.collect()
}

fn one_proposed(records: &Records, number: u64, dice: &mut Dice) -> Vec<Step> {
    loop {
        let steps = match dice.whole(1, 12) {
            11 => cable_of_a_box(records, Id::new(Kind::Cable, number), dice),
            12 if dice.one_in(3) => filled_box(records, number, dice),
            12 if goes_into_a_delay(records) && dice.clone().one_in(4) => {
                round_a_delay(records, Id::new(Kind::Cable, number), dice)
            }
            12 if dice.one_in(2) => up_to_the_next(records, dice),
            12 => slice_in_use(records, Id::new(Kind::Entry, number), dice),
            1..=5 => {
                let kind = dice.pick(kinds()).map(|k| k.kind);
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

/// A cable from something in a box to that box, or to what's joined to something in there already.
/// Others seldom come up by chance.
fn cable_of_a_box(records: &Records, id: Id, dice: &mut Dice) -> Option<Vec<Step>> {
    let owner = |id| records.get(id).and_then(Record::owner);
    let boxed = records.of(Kind::Node).filter_map(|(id, record)| {
        let holder = record.owner().filter(|of| of.kind() == Kind::Node)?;
        Some((id, holder))
    });
    let (from, holder) = dice.pick(boxed)?;
    let cables = records.of(Kind::Cable);
    let into_it = cables.filter_map(|(_, cable)| {
        let end = |field| cable.get(field).and_then(Value::id);
        (owner(end("to")?) == Some(holder)).then(|| end("from"))?
    });
    let outside = dice.pick(into_it.filter(|id| owner(*id) != Some(holder)));
    let to = outside.filter(|_| dice.one_in(2)).unwrap_or(holder);
    let ends = [("from", from.into()), ("to", to.into())];
    let cable = content_with(records, id, &ends, dice)?;
    Some(vec![make(id, &cable)])
}

fn is_delay(records: &Records, id: Id) -> bool {
    node(records, id).is_some_and(|info| info.late_on_purpose)
}

/// Asked first, and with dice that are looked ahead of, so sessions without such a cable stay as they were.
fn goes_into_a_delay(records: &Records) -> bool {
    let to = |cable: &Record| cable.get("to").and_then(Value::id);
    let mut cables = records.of(Kind::Cable);
    cables.any(|(_, cable)| to(cable).is_some_and(|to| is_delay(records, to)))
}

/// A cable from a Delay, or from what it goes to, back to what goes into it.
fn round_a_delay(records: &Records, id: Id, dice: &mut Dice) -> Option<Vec<Step>> {
    let end = |cable: &Record, field| cable.get(field).and_then(Value::id);
    let cables = || records.of(Kind::Cable).map(|(_, cable)| cable);
    let into = cables().filter(|cable| end(cable, "to").is_some_and(|to| is_delay(records, to)));
    let into = dice.pick(into)?;
    let (first, delay) = (end(into, "from")?, end(into, "to")?);
    let after = cables().filter(|cable| end(cable, "from") == Some(delay));
    let after = dice.pick(after.filter_map(|cable| end(cable, "to")));
    let last = after.filter(|_| dice.one_in(2)).unwrap_or(delay);
    let ends = [("from", last.into()), ("to", first.into())];
    let cable = content_with(records, id, &ends, dice)?;
    Some(vec![make(id, &cable)])
}

/// A new box with a control in it that something outside moves.
fn filled_box(records: &Records, number: u64, dice: &mut Dice) -> Option<Vec<Step>> {
    let kind_of = |fits: fn(&NodeInfo) -> bool, dice: &mut Dice| {
        let all = records.nodes().all().iter().filter(|n| fits(n));
        dice.pick(all.map(|n| n.id))
    };
    let moved = |n: &NodeInfo| n.settings.iter().any(|s| s.amount.is_some());
    let controls = records.of(Kind::Node).map(|(id, _)| id);
    let controls =
        controls.filter(|id| node(records, *id).is_some_and(|n| !n.gives_sound && moved(n)));
    let outside = dice.pick(controls)?;
    let track = dice.pick(records.of(Kind::Track))?.0;
    let mut ahead = records.clone();
    let mut steps = vec![];
    let mut add = |id, given: &[(&str, Value)], dice: &mut Dice| {
        let step = make(id, &content_with(&ahead, id, given, dice)?);
        ahead.edit(vec![step.clone()]).ok()?;
        steps.push(step);
        Some(())
    };
    let holder = Id::new(Kind::Node, number);
    let is = kind_of(|n| n.holds_nodes, dice)?;
    add(holder, &[("in", track.into()), ("is", is.into())], dice)?;
    let control = |n: &NodeInfo| {
        !n.gives_sound && !n.runs_once && n.settings.iter().any(|s| s.amount.is_some())
    };
    let is = kind_of(control, dice)?;
    let inside = [1, 2].map(|n| Id::new(Kind::Node, number + n));
    for id in inside {
        add(id, &[("in", holder.into()), ("is", is.into())], dice)?;
    }
    let cable = Id::new(Kind::Cable, number + 3);
    add(
        cable,
        &[("from", outside.into()), ("to", inside[0].into())],
        dice,
    )?;
    Some(steps)
}

/// A clip that ends just where another starts.
fn up_to_the_next(records: &Records, dice: &mut Dice) -> Option<Vec<Step>> {
    let at = |record: &Record| record.get("at").and_then(Value::time);
    let on_timeline = records.of(Kind::Clip).filter(|(_, r)| at(r).is_some());
    let (id, record) = dice.pick(on_timeline)?;
    let clips = records.naming_of(record.owner()?, Kind::Clip);
    let starts = clips.filter_map(|other| at(records.get(other)?));
    let next = starts
        .filter(|start| *start > at(record).unwrap_or(*start))
        .min()?;
    Some(vec![Step::set(id, "for", Ticks(next.0 - at(record)?.0))])
}

/// A new slice, and something that plays it.
fn slice_in_use(records: &Records, id: Id, dice: &mut Dice) -> Option<Vec<Step>> {
    let sample = dice.pick(records.of(Kind::Sample))?.0;
    let slice = content_with(records, id, &[("in", sample.into())], dice)?;
    let players = [Kind::Node, Kind::Entry].into_iter();
    let players = players
        .flat_map(|kind| records.of(kind))
        .flat_map(|(id, record)| {
            let all = settings(records, id.kind(), record).into_iter();
            let all = all.filter(|s| s.holds == Hold::Recording);
            all.map(move |s| (id, format!("set.{}", s.id)))
        });
    let (player, setting) = dice.pick(players)?;
    Some(vec![make(id, &slice), Step::set(player, setting, id)])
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
    let kind = dice.pick(kinds())?.kind;
    let (id, record) = dice.pick(records.of(kind))?;
    Some((id, record.clone()))
}

fn change(records: &Records, dice: &mut Dice) -> Option<Vec<Step>> {
    let (id, record) = any(records, dice)?;
    let fields = id.kind().info().fields;
    let mut info = dice.pick(
        fields
            .iter()
            .filter(|info| !has_its_own_dice(id.kind(), info)),
    )?;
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
    let (mut id, _) = any(records, dice)?;
    // A slice that's in use takes more with it than most things do.
    if dice.one_in(6) {
        let slices = records.of(Kind::Entry).map(|(id, _)| id);
        let slices =
            slices.filter(|id| records.is_slice(*id) && records.naming(*id).next().is_some());
        id = dice.pick(slices).unwrap_or(id);
    }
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
    content_with(records, id, &[], dice)
}

/// The same, with some of it given.
fn content_with(
    records: &Records,
    id: Id,
    given: &[(&str, Value)],
    dice: &mut Dice,
) -> Option<Record> {
    let kind = id.kind();
    let place = dice.whole(0, places(kind).map(|p| p.0).max().unwrap_or(0).into());
    let mut record = Record::default();
    for info in kind.info().fields {
        if has_its_own_dice(kind, info) {
            continue;
        }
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
        let value = match given.iter().find(|(name, _)| *name == info.name) {
            Some((_, value)) => value.clone(),
            None => field_value(records, id, &record, info, dice)?,
        };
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
            // Changing a slice into a line of a list can't make it play itself.
            let slice = dice.pick(slices.filter(|s| *s != id && records.is_slice(*s)));
            let samples = records.of(Kind::Sample).map(|(id, _)| id);
            let slice = slice.filter(|_| dice.one_in(2));
            slice.or_else(|| dice.pick(samples)).map(Value::Id)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeInfo, Nodes, TrackNodes};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn nodes() -> Arc<Nodes> {
        let node = |id, inputs| NodeInfo {
            id,
            inputs,
            gives_sound: true,
            ..NodeInfo::default()
        };
        let mut all: Vec<_> = ["in", "mute", "level", "out", "dirt", "fuzz"]
            .map(|id| node(id, vec!["sound"]))
            .into();
        let setting = |id, holds, start: Value| Setting {
            id,
            shown: None,
            holds,
            scale: crate::Scale::Evenly,
            start: Some(start),
            unit: "",
            fast: false,
            amount: None,
            written: crate::Written::default(),
            amount_written: crate::Written::default(),
        };
        let number = Hold::Number {
            low: 0.0,
            high: 100.0,
        };
        let whole = Hold::Whole { low: 0, high: 127 };
        all.extend(["hum", "buzz"].map(|id| NodeInfo {
            settings: vec![
                setting("pitch", number, 50.0.into()),
                setting("note", whole, 36i64.into()),
                setting("hold", Hold::Switch, false.into()),
            ],
            ..node(id, vec![])
        }));
        all.push(NodeInfo {
            only_sends_on: true,
            ..node("feed", vec!["sound"])
        });
        let track = TrackNodes {
            arrives: "in",
            mute: "mute",
            level: "level",
            leaves: "out",
        };
        Arc::new(Nodes::new(all).with_track(track))
    }

    /// Sessions could go on without one of the actions, or with one that's always refused, and nobody would know.
    #[test]
    fn every_action_is_done_now_and_then_and_not_only_on_the_final_mix() {
        let by = || crate::By::new(&crate::Who::new("p1"), 0, 1);
        let mut small = Song::new(nodes());
        let mut draft = small.draft();
        for _ in 0..2 {
            let track = draft.add_track(AddTrack::default()).unwrap();
            for is in ["hum", "dirt"] {
                let add = AddNode {
                    place: Place::In(track),
                    is: is.into(),
                    name: is.into(),
                    box_name: String::new(),
                    set: vec![],
                };
                let node = draft.add_node(add).unwrap().node;
                if is == "hum" {
                    let point = |at, value: f64| Timed {
                        at: Ticks(at),
                        value: value.into(),
                        line: true,
                    };
                    let of = CurveOf {
                        node,
                        setting: "pitch".into(),
                        clip: None,
                    };
                    let points = vec![point(5, 10.0), point(20, 90.0), point(30, 20.0)];
                    let jump = false;
                    draft.put_points(PutPoints { of, points, jump }).unwrap();
                }
            }
            let clip = draft.new_id(Kind::Clip);
            let time = |at| Value::Time(Ticks(at));
            let fields = [
                ("in", track.into()),
                ("name", "Line".into()),
                ("at", time(0)),
                ("for", time(960)),
                ("loop", time(960)),
                ("from", time(0)),
            ];
            draft.step(Step::make(clip, fields)).unwrap();
            let note = |at, pitch| NewNote {
                at: Ticks(at),
                pitch,
                len: Ticks(5),
                vel: 100,
            };
            let notes = vec![note(0, 36), note(10, 36), note(10, 38)];
            draft.put_notes(clip, notes).unwrap();
        }
        for at in [2, 5] {
            let name = vec![("name", "Verse".into())];
            draft
                .put_mark(Kind::Section, Ticks(at * 960), name)
                .unwrap();
        }
        let steps = draft.done().0;
        small.edit(steps, by()).unwrap();
        let mut done = BTreeMap::<&str, u32>::new();
        // With three tracks a number that divides by 12 always picks the first, so a slip with the dice shows here.
        for seed in 0..6_000 {
            let (mut song, mut dice) = (small.clone(), Dice::new(seed));
            {
                // As `allowed` does it, but every time.
                while !dice.clone().one_in(12) {
                    dice.whole(0, 1);
                }
                let Some((name, steps)) = acted(&mut song, &mut dice) else {
                    continue;
                };
                let in_the_mix = |step: &Step| {
                    let Step::Make { id, fields } = step else {
                        return false;
                    };
                    let mut fields = fields.iter();
                    let main = Value::Id(Id::MAIN);
                    id.kind() == Kind::Node && fields.any(|(f, to)| f == "in" && *to == main)
                };
                let what = match steps.iter().any(in_the_mix) {
                    true => "on the final mix",
                    false => name,
                };
                if let Ok(Some(_)) = song.edit(steps, by()) {
                    *done.entry(what).or_default() += 1;
                }
            }
        }
        for what in [
            "add a track",
            "send a track",
            "add a node",
            "take one out",
            "swap a node",
            "swap an instrument",
            "copy a track",
            "copy a node",
            "move a node",
            "move a track or a row",
            "replace a stretch of a curve",
            "put points on a curve",
            "move points",
            "remove points",
            "replace notes",
            "put notes",
            "move notes",
            "move a row",
            "put a mark",
            "move marks",
            "put a clip",
            "move clips",
            "copy clips",
            "trim a clip",
            "split a clip",
            "double a loop",
            "clear bars",
            "copy bars",
            "hold a switch",
            "put bars in",
            "take bars out",
            "put a sound",
        ] {
            let times = done.get(what).copied().unwrap_or(0);
            assert!(times > 20, "{what}: {done:?}");
        }
    }
}
