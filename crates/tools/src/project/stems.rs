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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::Made;
    use song::{Part, Record, Step, Value};
    use std::path::PathBuf;

    fn muted(made: &mut Made, track: Id) {
        let mute = made.own(track, Part::Mute);
        made.set(mute, "set.mute", true, "Robin");
    }

    /// The cable that a new track has.
    fn to_master(made: &Made, track: Id) -> Id {
        let records = made.song().records();
        let mut all = records.of(Kind::Cable);
        let is_its = |cable: &Record| cable.get("from").and_then(Value::id) == Some(track);
        all.find(|(_, cable)| is_its(cable)).unwrap().0
    }

    #[test]
    fn every_track_has_a_name_of_its_own_in_the_folder() {
        let mut made = Made::new();
        let names = ["Bass", "bass", "Bass 2", "../Bass", "..."];
        for (order, name) in names.iter().enumerate() {
            made.track(name, order as f64);
        }
        let names = Names::new(made.song().records());
        let called = stems(&names, "Set")
            .unwrap()
            .into_iter()
            .map(|(_, name)| name);
        let called: Vec<String> = called.collect();
        assert_eq!(called, ["Bass", "bass 3", "Bass 2", "-Bass", "Track"]);
    }

    #[test]
    fn sixty_four_at_most_without_those_that_are_muted() {
        let mut made = Made::new();
        let tracks: Vec<Id> = (0..65)
            .map(|n| made.track(&format!("T{n}"), n.into()))
            .collect();
        let how_many = |made: &Made| {
            let names = Names::new(made.song().records());
            stems(&names, "Set").map(|all| all.len())
        };
        assert_eq!(
            how_many(&made).unwrap_err().to_string(),
            "That would be 65 files, and stems can be 64 at most. Tracks that go into one group come out as one file, so \
             ask the person which ones can share one. Or export the whole mix: {\"do\": \"export\"}."
        );
        muted(&mut made, tracks[7]);
        assert_eq!(how_many(&made), Ok(64));
        // From before its mute it's heard all the same.
        made.set(to_master(&made, tracks[7]), "tap", "raw", "Robin");
        assert!(how_many(&made).is_err());
    }

    #[test]
    fn with_everything_muted_there_is_nothing_to_make() {
        let mut made = Made::new();
        let bass = made.track("Bass", 1.0);
        muted(&mut made, bass);
        let names = Names::new(made.song().records());
        assert_eq!(
            stems(&names, "Night Drive stems").unwrap_err().wrong,
            "Night Drive stems couldn't be exported: every track that goes to Master is silent. Nothing of it is left"
        );
    }

    #[test]
    fn the_reply_says_which_have_no_file_and_why() {
        let mut made = Made::new();
        let all = [
            "Drums", "Kick", "Snare", "Hats", "Bass", "Lead", "Pads", "Idea",
        ];
        let mut next = 0.0;
        let tracks = all.map(|name| {
            next += 1.0;
            made.track(name, next)
        });
        let [drums, kick, snare, hats, bass, lead, _pads, idea] = tracks;
        for track in [kick, snare] {
            made.set(to_master(&made, track), "to", drums, "Robin");
        }
        muted(&mut made, hats);
        let gone = to_master(&made, idea);
        made.edit(vec![Step::Remove(gone)], "Robin");
        let names = Names::new(made.song().records());
        let mut done = Exported {
            file: PathBuf::from("/Songs/Exports/Night Drive stems"),
            stems: vec![(drums, 0), (bass, 3), (lead, 1)],
            seconds: 65.4,
            over: 4,
            silent: vec![],
            still_sounding: false,
            off: vec![],
        };
        assert_eq!(
            says(&done, &names, "bars 17-24", "24-bit 48 kHz"),
            "Exported Night Drive stems: bars 17-24, 3 files, each 1:05 long, 24-bit 48 kHz.\n\
             /Songs/Exports/Night Drive stems\n\
             Together they're what arrives at Master, so without its level, its limiter or anything else on it.\n\
             No file for Kick and Snare: they only go to Drums. No file for Idea: it goes nowhere. \
             No file for Hats: it's muted. No file for Pads: it's silent.\n\
             Bass and Lead went over 0 dB and were cut off there. \
             Export \"as\": \"32-bit float\" to keep them whole."
        );
        done.still_sounding = true;
        let said = says(&done, &names, "all of the song", "24-bit 48 kHz");
        assert!(
            said.ends_with("\nThey never went quiet, so they fade out 30 s after the last clip."),
            "{said}"
        );
        let many = ["A", "B", "C", "D", "E"].map(String::from);
        assert_eq!(some(&many), "A, B, C and 2 more");
    }
}
