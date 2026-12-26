//! What an agent has waiting to land, for a `look` that waits: it's over too when one of these lands. `Seen` remembers them,
//! so that one that landed before the `look` came is told too, and only once.
use crate::about::listed;
use crate::heard::place_words;
use crate::{Call, Seen};
use song::Who;
use stage::{Act, Place, Stage, Waiting};
use std::collections::BTreeSet;

pub(crate) type Landings = BTreeSet<u64>;

/// The numbers of the agent's own edits and cues that wait. Not a cue with a ramp: the agent waits for that to arrive. Nor an edit
/// that was undone and has nothing left to do: nobody hears it when it lands.
pub(crate) fn under_way(stage: &Stage, me: &Who) -> Landings {
    let mine = stage.waiting().into_iter().filter(|one| one.who == *me);
    let has_ramp = |acts: &[Act]| {
        acts.iter()
            .any(|act| matches!(act, Act::Ramp { .. } | Act::RampTempo { .. }))
    };
    let is_over =
        |one: &Waiting| one.undone_by.is_some() && !one.is_cue && stage.is_settled(one.number);
    mine.filter(|one| !has_ramp(&one.acts) && !is_over(one))
        .map(|one| one.number)
        .collect()
}

/// Whether this edit or cue has landed, as far as the log still knows.
pub(crate) fn has_landed(stage: &Stage, number: u64) -> bool {
    let mut noted = stage.log_since(number).filter_map(|entry| entry.noted);
    noted.any(|noted| {
        let mut edits = noted.landed.iter().flat_map(|together| &together.edits);
        edits.any(|one| *one == number) || noted.cues.contains(&number)
    })
}

/// Does what `edit`, `undo` or `cue` does, and remembers what waits once it's done. What the call itself takes off the list
/// is forgotten: the agent did that, and an edit that's undone before it's heard counts as landed in the log.
pub(crate) fn around<T>(call: &mut Call, does: impl FnOnce(&mut Call) -> T) -> T {
    let before = under_way(call.dawai.stage(), call.by);
    let done = does(call);
    let now = under_way(call.dawai.stage(), call.by);
    if before.is_empty() && now.is_empty() {
        return done;
    }
    if let Some(mut seen) = call.dawai.take_seen(call.by) {
        seen.waiting
            .retain(|one| !before.contains(one) || now.contains(one));
        seen.waiting.extend(now);
        call.dawai.keep_seen(call.by, seen);
    }
    done
}

/// Every `look` forgets the ones that don't wait any more, so that each is told once.
pub(crate) fn forget(seen: &mut Seen, stage: &Stage, me: &Who) {
    let now = under_way(stage, me);
    seen.waiting.retain(|one| now.contains(one));
}

/// What became of those that landed, or were taken out, before this `look` came.
pub(crate) fn before_looking(call: &mut Call) -> Option<String> {
    let seen = call.dawai.take_seen(call.by)?;
    let waiting = seen.waiting.clone();
    call.dawai.keep_seen(call.by, seen);
    let stage = call.dawai.stage();
    let now = under_way(stage, call.by);
    gone(stage, &(&waiting - &now), " already")
}

/// The same for those that waited when the `look` began, and what waits now.
pub(crate) fn ended(call: &Call, before: &Landings) -> (Option<String>, Landings) {
    let stage = call.dawai.stage();
    let now = under_way(stage, call.by);
    (gone(stage, &(before - &now), ""), now)
}

/// `your #41 and #42 landed at bar 9`. `already` goes after the last of those that landed.
fn gone(stage: &Stage, numbers: &Landings, already: &str) -> Option<String> {
    let first = *numbers.first()?;
    let mut left = numbers.clone();
    // Where they landed, in the order they did, and those at one place together.
    let mut landed: Vec<(Option<Place>, Option<String>, Vec<u64>)> = vec![];
    let mut taken_out = vec![];
    let undoes = |by: &u64, number: u64| {
        let change = stage.song().change(*by);
        change.is_some_and(|change| change.undoes.contains(&number))
    };
    let mut have_landed: BTreeSet<u64> = BTreeSet::new();
    for noted in stage.log_since(first).filter_map(|entry| entry.noted) {
        let edits = noted.landed.iter().flat_map(|together| &together.edits);
        have_landed.extend(edits.clone());
        // Nobody ever heard one that landed with its undo, or after it.
        let undone = |number: &u64| {
            let undo = stage.song().undone_by(*number);
            undo.is_some_and(|undo| have_landed.contains(&undo))
        };
        let out = edits.clone().filter(|number| undone(number));
        taken_out.extend(out.filter(|number| left.remove(number)));
        for number in edits.chain(&noted.cues) {
            if left.remove(number) {
                let at = place_words(stage, noted.at);
                match landed.iter_mut().find(|one| one.1.as_ref() == Some(&at)) {
                    Some(one) => one.2.push(*number),
                    None => landed.push((Some(noted.at), Some(at), vec![*number])),
                }
            }
        }
        let out = noted.took_out.iter().filter(|number| left.remove(number));
        taken_out.extend(out.copied());
    }
    // One that was cancelled never landed.
    let out: Landings = { left.iter().copied() }
        .filter(|number| {
            stage
                .song()
                .since(*number)
                .any(|by| undoes(&by.number, *number))
        })
        .collect();
    left.retain(|number| !out.contains(number));
    taken_out.extend(out);
    // The log doesn't have the place any more.
    if !left.is_empty() {
        landed.push((None, None, left.into_iter().collect()));
    }
    let mut said: Vec<String> = landed
        .into_iter()
        .map(|(_, at, numbers)| {
            let at = at.map_or(String::new(), |at| format!(" at {at}"));
            format!("your {} landed{at}", named(numbers))
        })
        .collect();
    if let Some(last) = said.last_mut() {
        *last += already;
    }
    if !taken_out.is_empty() {
        let (was, it) = match taken_out.len() {
            1 => ("was", "it"),
            _ => ("were", "they"),
        };
        let which = named(taken_out);
        said.push(format!("your {which} {was} taken out before {it} landed"));
    }
    Some(said.join(" and "))
}

/// `#41`, `#41 and #42`, `#41, #42 and #43`.
fn named(mut numbers: Vec<u64>) -> String {
    numbers.sort_unstable();
    let all: Vec<String> = numbers.iter().map(|number| format!("#{number}")).collect();
    match &all[..] {
        [one] => one.clone(),
        [one, other] => format!("{one} and {other}"),
        all => listed(all),
    }
}
