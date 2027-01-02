//! Whether someone else changed what an edit changes, and the agent doesn't know. Then the edit is refused, with who did
//! what and the thing as it is now, so that the agent can fit its edit to that without asking anything more.
use super::{Moves, with_reading};
use crate::about::{counted, few, info, title_of};
use crate::look::full::in_full;
use crate::look::notes_changed;
use crate::look::page::fit_in;
use crate::look::values::Reading;
use crate::look::written::{self, ABOUT};
use crate::names::{Numbered, Of, Thing};
use crate::seen::SLICES;
use crate::{Call, Refusal, Seen, Shown};
use song::{Change, Id, Kind, Song, Step};
use std::collections::{BTreeMap, BTreeSet, HashSet};

mod taken_out;

/// A field of a record.
pub type Read = (Id, String);

/// The most changes a refusal lists.
const MOST_CHANGES: usize = 10;
/// The most characters for the things as they are now.
const FOR_THE_THINGS: usize = 5_500;
/// The least of that, after the text about the song.
const FEWEST_FOR_THINGS: usize = 1_500;
/// The most slices named one by one.
const MOST_NUMBERS: usize = 3;
/// The most characters for one change.
const ONE_CHANGE: usize = 150;
/// The most for the notes of all of them.
const FOR_THE_NOTES: usize = 1_800;

/// Asked before an edit's steps are read: an agent that hasn't looked can't get the song's names right, so that's said
/// first.
pub fn has_looked(call: &mut Call) -> Result<(), Refusal> {
    let seen = call.dawai.take_seen(call.by).ok_or_else(not_looked)?;
    call.dawai.keep_seen(call.by, seen);
    Ok(())
}

/// An agent gets its name from a look, or makes the song. So one of which nothing is known was here before, or came with
/// another song.
fn not_looked() -> Refusal {
    Refusal::new(
        "dawai doesn't know what you've seen of this song",
        "Look at what you want to change, then send this again",
    )
}

/// `numbers` are the slices it names by their number: someone may have cut the sample again, and then that's another slice.
/// `moves` are set only because what has them moves along. `reads` aren't written, but the edit hangs on them.
pub fn check(
    call: &mut Call,
    steps: &[Step],
    numbers: &[Numbered],
    moves: &Moves,
    reads: &[Read],
) -> Result<(), Refusal> {
    let mut seen = call.dawai.take_seen(call.by).ok_or_else(not_looked)?;
    let answer = check_with(call, steps, numbers, moves, reads, &mut seen);
    call.dawai.keep_seen(call.by, seen);
    answer
}

/// The reply names every slice of a sample that the edit cut, so whatever others did to them before is known now.
pub fn has_cut(call: &mut Call, samples: &HashSet<Id>) {
    if samples.is_empty() {
        return;
    }
    if let Some(mut seen) = call.dawai.take_seen(call.by) {
        let shown = Shown {
            records: vec![],
            fields: samples.iter().map(|id| (*id, SLICES.into())).collect(),
        };
        seen.has_shown(call.dawai.stage().song(), shown);
        call.dawai.keep_seen(call.by, seen);
    }
}

fn check_with(
    call: &Call,
    steps: &[Step],
    numbers: &[Numbered],
    moves: &Moves,
    reads: &[Read],
    seen: &mut Seen,
) -> Result<(), Refusal> {
    let song = call.dawai.stage().song();
    let mut all: Vec<((Id, String), &Change)> = vec![];
    for step in steps {
        match step {
            // Below, all at once.
            Step::Make { .. } => {}
            Step::Set { id, field, to } => {
                // Where it is, or nothing that changes at all, of what only moves.
                if moves.contains(&(*id, field.to_string()))
                    && (field == "at" || song.records().value(*id, field) == *to)
                {
                    continue;
                }
                let change = seen.unseen(song, call.by, *id, field);
                all.extend(change.map(|change| ((*id, field.to_string()), change)));
            }
            Step::Remove(id) => all.extend(seen.all_unseen_in(song, call.by, *id)),
        }
    }
    for (id, field) in reads {
        let change = seen.unseen(song, call.by, *id, field);
        all.extend(change.map(|change| ((*id, field.clone()), change)));
    }
    // Where a place in a sample is hangs on these. In old beats a cut would land somewhere else, and nobody would know.
    for sample in samples_cut(song, steps) {
        for field in ["beats", "rate", "frames"] {
            let change = seen.unseen(song, call.by, sample, field);
            all.extend(change.map(|change| ((sample, field.to_string()), change)));
        }
    }
    // What it makes brings nothing back, unless someone took that very note or point away.
    let taken_out = taken_out::find(song, call.by, seen, steps);
    let gone = taken_out.iter();
    all.extend(gone.map(|one| ((one.gone, String::new()), one.change)));
    let replaces = who(call, all.iter().map(|(_, change)| *change));
    let mut others: Vec<Numbered> = vec![];
    for one in numbers {
        let changes = seen.renumbered(song, call.by, *one);
        if !changes.is_empty() && !others.contains(one) {
            others.push(*one);
            let changes = changes.into_iter();
            all.extend(changes.map(|change| ((one.sample, SLICES.into()), change)));
        }
    }
    if all.is_empty() {
        return Ok(());
    }
    let changes: BTreeMap<u64, &Change> = all
        .iter()
        .map(|(_, change)| (change.number, *change))
        .collect();
    // The newest say most about how it is now.
    let listed = changes.values().rev().take(MOST_CHANGES);
    let oldest = listed.clone().last().map_or(0, |change| change.number);
    let heads = listed.clone().map(|change| {
        let title = title_of(song, change);
        let title: String = title.chars().take(ONE_CHANGE).collect();
        let who = call.name_of(&change.by.who);
        format!("  #{} {who}: {title}", change.number)
    });
    let heads: Vec<String> = heads.collect();

    // It goes first and whole, or the agent would write over words it never read.
    let is_about = |(id, field): &(Id, String)| *id == Id::SONG && field == ABOUT;
    let about = all.iter().any(|(field, _)| is_about(field));
    let about = about.then(|| written::now(song, &|who| call.name_of(who)));
    let about = about.flatten().map(|about| about + "\n\n");
    let for_things = FOR_THE_THINGS
        .saturating_sub(about.as_ref().map_or(0, |about| about.chars().count()))
        .max(FEWEST_FOR_THINGS);
    let (lines, (things, shown)) = with_reading(call, |reading| {
        let mut lines = vec![];
        let mut for_notes = FOR_THE_NOTES;
        for (head, change) in heads.into_iter().zip(listed) {
            lines.push(head);
            let notes = notes_changed::lines(song, &reading.names, change);
            let points = taken_out::points(reading, &taken_out, change);
            for notes in notes.into_iter().chain(points) {
                let length = notes.chars().count();
                if length <= for_notes {
                    for_notes -= length;
                    lines.push(format!("    {notes}"));
                }
            }
        }
        if changes.len() > MOST_CHANGES {
            let more = counted(changes.len() - MOST_CHANGES, "older change");
            lines.push(format!("  and {more}"));
        }
        let mut things: Vec<Thing> = vec![];
        // What's gone can't be shown, so what it was in is.
        let holders = taken_out.iter().map(|one| (one.holder, ""));
        let shown = all.iter().map(|((id, field), _)| (*id, field.as_str()));
        for (id, field) in shown.chain(holders) {
            let thing = what_to_show(reading, id, field);
            things.extend(thing.filter(|thing| !things.contains(thing)));
        }
        let blocks = things
            .iter()
            .filter_map(|thing| in_full(reading, *thing, None).ok());
        let blocks: Vec<_> = blocks.flatten().collect();
        (lines, fit_in(&blocks, for_things))
    });
    let another = (!others.is_empty()).then(|| with_reading(call, |r| means_another(r, &others)));
    let replaces = replaces.map(|whose| {
        format!(
            "Fit your edit to that and send it again. Sending the same edit again replaces {whose}"
        )
    });
    let fix: Vec<String> = another.into_iter().chain(replaces).collect();
    seen.has_shown(song, shown);
    if about.is_some() {
        seen.has_read(song);
    }
    let about = about.unwrap_or_default();
    // What the list names is known now too, even if the thing itself is too long to be shown whole.
    let told = all
        .into_iter()
        .filter(|(_, change)| change.number >= oldest);
    seen.has_shown(
        song,
        Shown {
            records: vec![],
            fields: told.map(|(field, _)| field).collect(),
        },
    );
    Err(Refusal::new(
        format!(
            "Someone else changed this, and you hadn't seen it yet:\n{}\nHow it is now:\n{about}{things}",
            lines.join("\n")
        ),
        fix.join(". "),
    ))
}

/// `Robin's work`, if there's any.
fn who<'a>(call: &Call, changes: impl Iterator<Item = &'a Change>) -> Option<String> {
    let mut names: Vec<String> = vec![];
    for change in changes {
        let name = call.name_of(&change.by.who);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match &names[..] {
        [] => None,
        [one] => Some(format!("{one}'s work")),
        _ => Some("their work".into()),
    }
}

/// For numbers that each mean another slice now.
fn means_another(reading: &Reading, all: &[Numbered]) -> String {
    let mut samples: Vec<String> = vec![];
    let mut names: Vec<String> = vec![];
    for one in all {
        let sample = reading.names.name(one.sample);
        names.push(format!("{sample}/{}", one.number));
        if !samples.contains(&sample) {
            samples.push(sample);
        }
    }
    let saw = format!("when you last saw {}", few(&samples));
    if let [one] = &names[..] {
        return format!(
            "{one} doesn't mean what it did {saw}. Take the number or id you mean from the list above and send your edit \
             again. The same edit again uses {one} as it is now"
        );
    }
    let which = match names.len() > MOST_NUMBERS {
        true => {
            let (some, more) = names.split_at(MOST_NUMBERS);
            format!("{} and {} more", some.join(", "), more.len())
        }
        false => few(&names),
    };
    format!(
        "{which} don't mean what they did {saw}. Take the numbers or ids you mean from the list above and send your edit \
         again. The same edit again uses them as they are now"
    )
}

/// The samples that lose or get slices.
fn samples_cut(song: &Song, steps: &[Step]) -> BTreeSet<Id> {
    let samples = steps.iter().filter_map(|step| match step {
        Step::Make { id, fields } if id.kind() == Kind::Entry => {
            let of = fields.iter().find(|(name, _)| name == "in");
            of.and_then(|(_, of)| of.id())
        }
        Step::Remove(id) if song.records().is_slice(*id) => song.records().get(*id)?.owner(),
        _ => None,
    });
    samples.filter(|of| of.kind() == Kind::Sample).collect()
}

/// The smallest thing that shows this field, if it's still there. A note says little without the rest of its clip.
fn what_to_show(reading: &Reading, id: Id, field: &str) -> Option<Thing> {
    let owner = reading.song.get(id)?.owner();
    let whole = |id| Some(Thing { id, part: None });
    let setting = field
        .strip_prefix("set.")
        .filter(|_| id.kind() == Kind::Node);
    match (id.kind(), setting, owner) {
        (_, Some(name), _) => {
            let setting = info(reading.song, id)?.setting(name)?;
            let part = Some(Of::Setting(setting.id));
            Some(Thing { id, part })
        }
        (Kind::Note | Kind::Point | Kind::Entry, _, Some(owner)) => whole(owner),
        // A cable has no name. What it starts at shows where it goes.
        (Kind::Cable, ..) => {
            let from = reading.song.value(id, "from").and_then(|from| from.id());
            whole(from.unwrap_or(id))
        }
        _ => whole(id),
    }
}
