//! Whether someone else changed what an edit changes, and the agent doesn't know. Then the edit is refused, with who did
//! what and the thing as it is now, so that the agent can fit its edit to that without asking anything more.
use super::with_reading;
use crate::about::{counted, info, title_of};
use crate::look::full::in_full;
use crate::look::page::fit_in;
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::{Call, Refusal, Seen, Shown};
use song::{Change, Id, Kind, Song, Step};
use std::collections::{BTreeMap, BTreeSet};

/// The most changes a refusal lists.
const MOST_CHANGES: usize = 10;
/// The most characters for the things as they are now.
const FOR_THE_THINGS: usize = 5_500;
/// The most characters for one change.
const ONE_CHANGE: usize = 150;

pub fn check(call: &mut Call, steps: &[Step]) -> Result<(), Refusal> {
    // An agent gets its name from a look. So one that hasn't looked was here before dawai was started again.
    let mut seen = call.dawai.take_seen(call.by).ok_or_else(|| {
        Refusal::new(
            "dawai has been started again, and no longer knows what you have seen",
            "Look at what you want to change, then send this again",
        )
    })?;
    let answer = check_with(call, steps, &mut seen);
    call.dawai.keep_seen(call.by, seen);
    answer
}

fn check_with(call: &Call, steps: &[Step], seen: &mut Seen) -> Result<(), Refusal> {
    let song = call.dawai.stage().song();
    let mut all: Vec<((Id, String), &Change)> = vec![];
    for step in steps {
        match step {
            Step::Make { .. } => {}
            Step::Set { id, field, .. } => {
                let change = seen.unseen(song, call.by, *id, field);
                all.extend(change.map(|change| ((*id, field.to_string()), change)));
            }
            Step::Remove(id) => all.extend(seen.all_unseen_in(song, call.by, *id)),
        }
    }
    // Where a place in a sample is hangs on these. In old beats a cut would land somewhere else, and nobody would know.
    for sample in samples_cut(song, steps) {
        for field in ["beats", "rate", "frames"] {
            let change = seen.unseen(song, call.by, sample, field);
            all.extend(change.map(|change| ((sample, field.to_string()), change)));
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
    let mut lines: Vec<String> = listed
        .clone()
        .map(|change| {
            let title = title_of(song, change);
            let title: String = title.chars().take(ONE_CHANGE).collect();
            let who = call.name_of(&change.by.who);
            format!("  #{} {who}: {title}", change.number)
        })
        .collect();
    let oldest = listed.last().map_or(0, |change| change.number);
    if changes.len() > MOST_CHANGES {
        let more = counted(changes.len() - MOST_CHANGES, "older change");
        lines.push(format!("  and {more}"));
    }

    let (things, shown) = with_reading(call, |reading| {
        let mut things: Vec<Thing> = vec![];
        for ((id, field), _) in &all {
            let thing = what_to_show(reading, *id, field);
            things.extend(thing.filter(|thing| !things.contains(thing)));
        }
        let blocks = things
            .iter()
            .filter_map(|thing| in_full(reading, *thing, None).ok());
        let blocks: Vec<_> = blocks.flatten().collect();
        fit_in(&blocks, FOR_THE_THINGS)
    });
    let mut names: Vec<String> = vec![];
    for change in changes.values() {
        let name = call.name_of(&change.by.who);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let who = match &names[..] {
        [one] => format!("{one}'s work"),
        _ => "their work".into(),
    };
    seen.has_shown(song, shown);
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
            "Someone else changed this, and you hadn't seen it yet:\n{}\nHow it is now:\n{things}",
            lines.join("\n")
        ),
        format!(
            "Fit your edit to that and send it again. Sending the same edit again replaces {who}"
        ),
    ))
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
