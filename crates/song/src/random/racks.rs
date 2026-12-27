//! Racks, for sessions that want them. They have a function of their own, so all others stay as they were.
use super::{Dice, content_with, make};
use crate::lookup::{is_own, node};
use crate::{CopyRack, Id, Kind, Place, Record, Records, Refusal, Song, SongDraft, Step};

/// Something done to a rack or with one. Each thing in it is right by itself, but it may not fit with the rest of the song, as
/// with [`proposed`](super::proposed). Nothing if what was drawn can't be done here.
pub fn racks(song: &mut Song, dice: &mut Dice) -> Option<(&'static str, Vec<Step>)> {
    let mut draft = song.draft();
    let what = dice.whole(1, 27);
    let records = draft.records();
    let rack = dice.pick(records.of(Kind::Rack)).map(|(id, _)| id);
    let track = dice.pick(records.of(Kind::Track))?.0;
    let inside: Vec<Id> = { rack.into_iter() }
        .flat_map(|rack| records.naming_of(rack, Kind::Node))
        .collect();
    let any_node = dice.pick(records.of(Kind::Node)).map(|(id, _)| id);
    let (name, done) = match (what, rack) {
        (1..=4, _) => {
            let on_it = records.naming_of(track, Kind::Node);
            let on_it = on_it.filter(|id| !is_own(records, *id));
            let on_it: Vec<Id> = on_it.collect();
            let many = dice.whole(1, 4);
            let some: Vec<Id> = { (0..many).filter_map(|_| dice.pick(on_it.clone())) }.collect();
            ("group", draft.group(&some, "Growl").map(drop))
        }
        (5, Some(rack)) => ("ungroup", draft.ungroup(rack)),
        (6, Some(rack)) => ("take out a rack", draft.take_out_rack(rack)),
        (7 | 8, Some(rack)) => {
            let done = add_macro(&mut draft, rack, dice);
            ("add a macro", done)
        }
        // Mostly on its own track, and sometimes one that can't be in a rack at all.
        (9 | 10, Some(rack)) => {
            let on = records.get(rack).and_then(Record::owner)?;
            let near = dice.pick(records.naming_of(on, Kind::Node));
            let node = near.filter(|_| !dice.one_in(3)).or(any_node)?;
            ("put into a rack", draft.step(Step::set(node, "rack", rack)))
        }
        (11, _) => {
            let node = dice.pick(inside)?;
            let out = draft.leave_the_rack(node);
            ("take out of a rack", out)
        }
        (12, _) => {
            let node = dice.pick(inside).filter(|_| !dice.one_in(4)).or(any_node)?;
            let step = match records.value(node, "pinned") {
                Some(_) => Step::clear(node, "pinned"),
                None => Step::set(node, "pinned", true),
            };
            ("pin", draft.step(step))
        }
        (13 | 14, _) => {
            let macros = inside.iter().copied();
            let knob = dice.pick(macros.filter(|id| is_macro(records, *id)))?;
            // Mostly to something in there.
            let to = dice.pick(inside).filter(|_| !dice.one_in(4));
            let cable = connected(&mut draft, knob, to, dice)?;
            ("connect a rack's macro", draft.step(cable))
        }
        (15 | 16, Some(rack)) => {
            let place = place(records, track, any_node, dice);
            ("move a rack", draft.move_rack(rack, place))
        }
        // Or copies of copies would make a long session longer and longer.
        (17, Some(rack)) if records.len() < 3_000 => {
            let place = match dice.one_in(2) {
                true => Place::After(rack),
                false => place(records, track, any_node, dice),
            };
            let name = "Growl 2".into();
            let copy = CopyRack { rack, place, name };
            ("copy a rack", draft.copy_rack(copy).map(drop))
        }
        (18 | 19, Some(rack)) => {
            let on = records.get(rack).and_then(Record::owner)?;
            let near = dice.pick(records.naming_of(on, Kind::Node));
            let node = near.filter(|_| !dice.one_in(3)).or(any_node)?;
            let done = draft.move_node(node, Place::In(rack));
            ("move into a rack", done)
        }
        (20 | 21, _) => {
            let after = dice.pick(inside.clone())?;
            let node = dice.pick(inside).filter(|_| dice.one_in(2)).or(any_node)?;
            let done = draft.move_node(node, Place::After(after));
            ("move after one in a rack", done)
        }
        (22..=24, Some(rack)) => {
            let is_off = records.value(rack, "on").is_some();
            ("switch a rack", draft.switch_rack(rack, is_off))
        }
        // Mostly past something on its track, which is wrong if it's off.
        (25..=27, Some(rack)) => {
            let on = records.get(rack).and_then(Record::owner)?;
            let passes = |id: &Id| node(records, *id).is_some_and(|info| info.takes_sound());
            let sounds = |id: &Id| node(records, *id).is_some_and(|info| info.gives_sound);
            let on_it = || records.naming_of(on, Kind::Node);
            let from = dice.pick(on_it().filter(sounds))?;
            let to = dice.pick(on_it().filter(passes).filter(|id| *id != from))?;
            let into = *node(records, to)?.inputs.first()?;
            let cable = draft.new_id(Kind::Cable);
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            (
                "connect sound beside a rack",
                draft.step(Step::make(cable, ends)),
            )
        }
        _ => return None,
    };
    done.ok().map(|()| (name, draft.done().0))
}

fn place(records: &Records, track: Id, node: Option<Id>, dice: &mut Dice) -> Place {
    let rack = dice.pick(records.of(Kind::Rack)).map(|(id, _)| id);
    let after = match dice.whole(1, 3) {
        1 => None,
        2 => rack,
        _ => node,
    };
    after.map_or(Place::In(track), Place::After)
}

fn is_macro(records: &Records, id: Id) -> bool {
    node(records, id).is_some_and(|info| info.knob.is_some())
}

/// Mostly connected to something in there.
fn add_macro(draft: &mut SongDraft, rack: Id, dice: &mut Dice) -> Result<(), Refusal> {
    let to = dice.pick(draft.records().naming_of(rack, Kind::Node));
    let knob = draft.add_macro(rack, "Knob")?;
    if let Some(to) = to.filter(|_| !dice.one_in(4))
        && let Some(cable) = connected(draft, knob, Some(to), dice)
    {
        draft.step(cable)?;
    }
    Ok(())
}

/// A cable from this to one of its settings, or to anything's.
fn connected(draft: &mut SongDraft, from: Id, to: Option<Id>, dice: &mut Dice) -> Option<Step> {
    let records = draft.records();
    let moved = |id: &Id| {
        let info = node(records, *id);
        *id != from && info.is_some_and(|info| info.settings.iter().any(|s| s.amount.is_some()))
    };
    let to = match to {
        Some(to) => Some(to).filter(moved)?,
        None => dice.pick(records.of(Kind::Node).map(|(id, _)| id).filter(moved))?,
    };
    let settings = node(records, to)?.settings.iter();
    let setting = dice.pick(settings.filter(|s| s.amount.is_some()))?.id;
    let id = draft.new_id(Kind::Cable);
    let given = [
        ("from", from.into()),
        ("to", to.into()),
        ("into", setting.into()),
    ];
    Some(make(id, &content_with(draft.records(), id, &given, dice)?))
}
