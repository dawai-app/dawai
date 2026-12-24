//! What `export` does differently for `stems`: which tracks get a file, what each is called, and what's said of them.
use super::export::{file_called, seconds};
use crate::about::in_order;
use crate::hear::is_muted;
use crate::names::Names;
use crate::{Exported, MOST_STEMS, Refusal};
use song::{Id, Kind};
use std::collections::HashSet;

/// How many names a sentence has at most.
const MOST_NAMES: usize = 3;

/// Why there's no stem at all. An export that finds that out at its end says the same.
const ALL_SILENT: &str = "every track that goes to Master is silent";

/// The tracks that can get a file, and what each is called, in the song's order. An error says why there can be none, for
/// this set.
pub fn stems(names: &Names, set: &str) -> Result<Vec<(Id, String)>, Refusal> {
    let tracks: Vec<Id> = tracks(names)
        .filter(|id| can_be_heard(names, *id))
        .collect();
    if tracks.is_empty() {
        return Err(super::export::failed(set, ALL_SILENT));
    }
    if tracks.len() > MOST_STEMS {
        return Err(Refusal::new(
            format!(
                "That would be {} files, and stems can be {MOST_STEMS} at most",
                tracks.len()
            ),
            "Tracks that go into one group come out as one file, so ask the person which ones can share one. Or export \
             the whole mix: {\"do\": \"export\"}",
        ));
    }
    let name = |id: &Id| file_called(names.records.name(*id).unwrap_or_default(), "Track");
    let called = apart(tracks.iter().map(name).collect());
    Ok(tracks.into_iter().zip(called).collect())
}

/// Every track but Master.
fn tracks(names: &Names) -> impl Iterator<Item = Id> {
    let all = in_order(names.records, Kind::Track);
    all.into_iter().filter(|id| *id != Id::MAIN)
}

/// Whether something of it may arrive at Master. One that's muted all through still can, by a cable from before its mute.
fn can_be_heard(names: &Names, track: Id) -> bool {
    let mut to = names.records.goes_to(track).into_iter();
    let is_muted = is_muted(names, track);
    to.any(|(to, after)| to == Id::MAIN && !(is_muted && after))
}

/// No two are the same to a Mac, whatever their capitals. One that's taken gets a number, which never makes it another
/// one's name.
fn apart(names: Vec<String>) -> Vec<String> {
    let theirs: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let mut taken = HashSet::new();
    let each = names.into_iter().map(|name| {
        if taken.insert(name.to_lowercase()) {
            return name;
        }
        let mut number = 2;
        loop {
            let next = format!("{name} {number}");
            let lower = next.to_lowercase();
            if !theirs.contains(&lower) && taken.insert(lower) {
                return next;
            }
            number += 1;
        }
    });
    each.collect()
}

/// What came of them, up to what every export says. `what` is which bars, and `form` how they're written.
pub fn says(made: &Exported, names: &Names, what: &str, form: &str) -> String {
    let name = made.file.file_name().unwrap_or_default().to_string_lossy();
    let long = seconds(made.seconds);
    let (files, together, went) = match made.stems.len() {
        1 => (
            format!("1 file, {long} long"),
            "It's",
            "It never went quiet, so it fades",
        ),
        many => (
            format!("{many} files, each {long} long"),
            "Together they're",
            "They never went quiet, so they fade",
        ),
    };
    let mut said = format!(
        "Exported {name}: {what}, {files}, {form}.\n{}\n{together} what arrives at Master, so without its level, its \
         limiter or anything else on it.",
        made.file.display()
    );
    let without = without_a_file(made, names);
    if !without.is_empty() {
        said += &format!("\n{}", without.join(" "));
    }
    let over = made.stems.iter().filter(|(_, over)| *over > 0);
    let over: Vec<String> = over.map(|(id, _)| names.name(*id)).collect();
    if !over.is_empty() {
        let (were, them) = match over.len() {
            1 => ("was", "it"),
            _ => ("were", "them"),
        };
        said += &format!(
            "\n{} went over 0 dB and {were} cut off there. Export \"as\": \"32-bit float\" to keep {them} whole.",
            some(&over)
        );
    }
    if made.still_sounding {
        said += &format!("\n{went} out 30 s after the last clip.");
    }
    said
}

/// One sentence for each reason why tracks have no file.
fn without_a_file(made: &Exported, names: &Names) -> Vec<String> {
    let mut reasons: Vec<(Why, Vec<String>)> = vec![];
    for track in tracks(names) {
        if made.stems.iter().any(|(id, _)| *id == track) {
            continue;
        }
        let why = why(names, track);
        let name = names.name(track);
        match reasons.iter_mut().find(|(known, _)| *known == why) {
            Some((_, all)) => all.push(name),
            None => reasons.push((why, vec![name])),
        }
    }
    reasons.sort_by(|a, b| a.0.cmp(&b.0));
    let sentence = |(why, tracks): (Why, Vec<String>)| {
        let one = tracks.len() == 1;
        let why = match (why, one) {
            (Why::GoesTo(to), true) => format!("it only goes to {to}"),
            (Why::GoesTo(to), false) => format!("they only go to {to}"),
            (Why::Nowhere, true) => "it goes nowhere".into(),
            (Why::Nowhere, false) => "they go nowhere".into(),
            (Why::Muted, true) => "it's muted".into(),
            (Why::Muted, false) => "they're muted".into(),
            (Why::Silent, true) => "it's silent".into(),
            (Why::Silent, false) => "they're silent".into(),
        };
        format!("No file for {}: {why}.", some(&tracks))
    };
    reasons.into_iter().map(sentence).collect()
}

/// Why a track has no file, in the order they're said.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    /// Other tracks, but not Master.
    GoesTo(String),
    Nowhere,
    Muted,
    Silent,
}

fn why(names: &Names, track: Id) -> Why {
    let mut to: Vec<Id> = vec![];
    for (other, _) in names.records.goes_to(track) {
        if !to.contains(&other) {
            to.push(other);
        }
    }
    if to.is_empty() {
        return Why::Nowhere;
    }
    if !to.contains(&Id::MAIN) {
        let to: Vec<String> = to.into_iter().map(|id| names.name(id)).collect();
        return Why::GoesTo(some(&to));
    }
    match is_muted(names, track) {
        true => Why::Muted,
        false => Why::Silent,
    }
}

/// `Kick`, `Kick and Snare`, `Kick, Snare and Hats`, or `Kick, Snare, Hats and 2 more`.
fn some(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        many if many.len() > MOST_NAMES => {
            let (first, rest) = many.split_at(MOST_NAMES);
            format!("{} and {} more", first.join(", "), rest.len())
        }
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}
