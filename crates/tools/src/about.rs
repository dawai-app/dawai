//! Small questions about what's in a song, that several tools ask.
use crate::look::values::Reading;
use crate::names::{Names, Of};
use crate::places::plain;
use song::{Change, FromTo, Id, Kind, NodeInfo, NoteNames, Record, Records, Song};
use stage::Found;
use std::sync::LazyLock;
use time::Ticks;

/// How many names a list has before it says how many more there are.
pub const MOST_LISTED: usize = 20;

/// The same for a refusal, which is read at a moment when little else matters.
const MOST_IN_A_REFUSAL: usize = 10;

/// This near a note it's that note, in cents.
pub const IN_TUNE: f64 = 3.0;

/// `F1` for 43.6535 Hz. Nothing if it's between two notes, or not one that a clip can have.
pub fn note_at(hz: f64, notes: NoteNames) -> Option<String> {
    let pitch = 69.0 + 12.0 * (hz / 440.0).log2();
    let note = pitch.round();
    let is_near = (pitch - note).abs() * 100.0 <= IN_TUNE;
    (is_near && (0.0..=127.0).contains(&note)).then(|| notes.write(note as i64))
}

/// Its name on one line, even one that can't be looked up by it.
pub fn shown_name(records: &Records, id: Id) -> String {
    shown_text(records.name(id).unwrap_or_default(), id)
}

/// The same with a name that's known already, such as of something that's gone.
pub fn shown_text(name: &str, id: Id) -> String {
    let name = name.replace(|c: char| c.is_control(), " ");
    match name.trim() {
        "" => format!("(a {} with no name)", id.kind()),
        name => name.to_string(),
    }
}

/// A file's name, or anything else that was written outside dawai, wherever an agent reads it. It's on one line, without
/// what isn't printed, and not too long. Otherwise it could pass for lines of dawai's own.
pub fn from_outside(text: &str) -> String {
    // Marks that turn the direction of text, join letters or take no room at all.
    let is_unseen = |c: char| match c {
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}' => true,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => true,
        '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}' => true,
        _ => false,
    };
    let seen = text.chars().filter(|c| !is_unseen(*c));
    let spaced: String = seen.map(|c| if c.is_control() { ' ' } else { c }).collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let text: String = words.join(" ").chars().take(200).collect();
    text.trim_end().into()
}

/// `2`, `0.25`: a length in seconds, to a thousandth.
pub fn seconds(long: f64) -> String {
    let long = format!("{long:.3}");
    long.trim_end_matches('0').trim_end_matches('.').into()
}

/// What a node of this sort is called in the window, and in `find`, such as `Free LFO` or `Notes box`.
pub fn kind_name(info: &NodeInfo) -> String {
    // They're the same as long as the program runs, and a long `look` asks for hundreds.
    static ALL: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
        let all = Found::every_node().into_iter();
        all.map(|node| (node.id, node.name)).collect()
    });
    let found = ALL.iter().find(|(id, _)| *id == info.id);
    found.map_or_else(
        || capital(&info.id.replace('_', " ")),
        |(_, name)| name.to_string(),
    )
}

pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// What a change is called wherever an agent reads it.
pub fn title_of(song: &Song, change: &Change) -> String {
    match &change.by.title {
        Some(own) => own.clone(),
        None => dawais_title(song, change),
    }
}

/// The same in dawai's own words, even if whoever made it had some. An undo has the number of what it undid: the song leaves
/// that out, because people read its words too, and an agent can't bring anything back without it.
pub fn dawais_title(song: &Song, change: &Change) -> String {
    let Some(undid) = song.undid(change).filter(|undid| !undid.words.is_empty()) else {
        return change.title.clone();
    };
    let did = if undid.is_back {
        "brought back"
    } else {
        "undid"
    };
    let words = undid.words;
    match undid.changes[..] {
        [one] => format!("{did} #{one}: {words}"),
        // Others can have changed something in between, so it isn't "from the first to the last".
        [first, .., last] => {
            let all = undid.changes.len();
            format!("{did} {all} changes, the first #{first} and the last #{last}: {words}")
        }
        [] => change.title.clone(),
    }
}

/// These lines of a change, with a setting called what `edit` takes: `Bass/Filter.cutoff: 400 Hz → 900 Hz`. The song's own
/// words are for people: `Bass Cutoff`. Lines that say anything else stay as they are, and so do those about something that's
/// gone.
pub fn in_names_edit_takes(names: &Names, change: &Change, lines: Vec<String>) -> Vec<String> {
    let all = song::from_to_lines(names.records, change);
    let ends_in = |line: &str, values: &str| line.ends_with(&format!(": {values}"));
    let renamed = lines.iter().enumerate().map(|(n, line)| {
        let values = &all.iter().find(|one| ends_in(line, &one.values))?.values;
        // Several can have the same values. They come in the same order, but only if none is missing is it clear which is which.
        let same: Vec<&FromTo> = all.iter().filter(|one| one.values == *values).collect();
        let is_same = |line: &&String| ends_in(line, values);
        if lines.iter().filter(is_same).count() != same.len() {
            return None;
        }
        let one = same[lines[..n].iter().filter(is_same).count()];
        let part = match one.name {
            _ if one.id.kind() == Kind::Cable => return None,
            name if one.is_setting => Of::Setting(name),
            "top" | "bottom" => Of::Signature,
            name => Of::Field(name),
        };
        Some(format!("{}: {values}", names.part_of(one.id, part)))
    });
    let renamed: Vec<Option<String>> = renamed.collect();
    let both = renamed.into_iter().zip(lines);
    both.map(|(new, old)| new.unwrap_or(old)).collect()
}

/// dawai's own words keep a value and its unit on one line with a special space. An agent gets an ordinary one, as it
/// writes them.
pub fn plain_spaces(text: &str) -> String {
    text.replace(['\u{a0}', '\u{202f}'], " ")
}

/// What a node is.
pub fn info(records: &Records, id: Id) -> Option<&NodeInfo> {
    let node = records.get(id).filter(|_| id.kind() == Kind::Node)?;
    records.nodes().get(node.get("is")?.text()?)
}

/// The track something is on, however deep it is. Nothing for what's in the song itself.
pub fn track_of(records: &Records, id: Id) -> Option<Id> {
    let mut at = id;
    while at.kind() != Kind::Track {
        at = records.get(at)?.owner()?;
    }
    Some(at)
}

pub fn time_in(records: &Records, id: Id, field: &str) -> Option<Ticks> {
    records.get(id)?.get(field)?.time()
}

/// Everything of a kind that's directly in something.
pub fn inside(records: &Records, holder: Id, kind: Kind) -> impl Iterator<Item = Id> {
    let all = records.naming_of(holder, kind);
    all.filter(move |id| records.get(*id).and_then(Record::owner) == Some(holder))
}

/// A track's clips on the timeline, in the order they play.
pub fn timeline(records: &Records, track: Id) -> Vec<Id> {
    let at = |id: &Id| time_in(records, *id, "at");
    let mut clips: Vec<Id> = inside(records, track, Kind::Clip).collect();
    clips.retain(|id| at(id).is_some());
    clips.sort_by_key(at);
    clips
}

/// A sample's slices, in the order they are in it.
pub fn slices(records: &Records, sample: Id) -> Vec<Id> {
    let mut slices: Vec<Id> = inside(records, sample, Kind::Entry).collect();
    slices.sort_by_key(|id| records.value(*id, "set.at").and_then(|at| at.whole()));
    slices
}

/// For a sample that nothing plays, how to play it. `None` if something does, or if it's cut into slices: those have words of
/// their own.
pub fn nothing_plays(reading: &Reading, sample: Id) -> Option<String> {
    let records = reading.song;
    let mut by = [Kind::Entry, Kind::Node].into_iter();
    if by.any(|kind| records.naming_of(sample, kind).next().is_some()) {
        return None;
    }
    let mut tracks = in_order(records, Kind::Track).into_iter();
    let track = tracks.find(|id| *id != Id::MAIN);
    let to = track.map_or("bass".into(), |id| plain(&reading.names.name(id)));
    let root = records.value(sample, "root").and_then(|root| root.number());
    let root = reading
        .names
        .notes
        .write(root.map_or(60, |root| root.round() as i64));
    let name = plain(&reading.names.name(sample));
    Some(format!(
        "Nothing plays it yet. A sampler does: {{\"add\": \"node\", \"is\": \"sampler\", \"to\": \"{to}\", \"set\": \
         {{\"samples\": [{{\"sample\": \"{name}\"}}]}}}}. On {root} it sounds as it was recorded"
    ))
}

/// The lines of one of a node's lists, in their order.
pub fn entries(records: &Records, node: Id, list: &str) -> Vec<Id> {
    let field = |id: Id, field| records.get(id)?.get(field);
    let mut entries: Vec<Id> = inside(records, node, Kind::Entry).collect();
    entries.retain(|id| field(*id, "list").and_then(|l| l.text()) == Some(list));
    let order = |id: &Id| field(*id, "order").and_then(|o| o.number()).unwrap_or(0.0);
    entries.sort_by(|a, b| order(a).total_cmp(&order(b)).then(a.cmp(b)));
    entries
}

/// Tracks or rows, in the order the window has them. The final mix comes last.
pub fn in_order(records: &Records, kind: Kind) -> Vec<Id> {
    let mut all: Vec<(Id, f64)> = records
        .of(kind)
        .map(|(id, record)| {
            let order = record.get("order").and_then(|order| order.number());
            (id, order.unwrap_or(0.0))
        })
        .collect();
    let last = |id: Id| id == Id::MAIN;
    all.sort_by(|a, b| {
        let by_order = a.1.total_cmp(&b.1).then(a.0.cmp(&b.0));
        last(a.0).cmp(&last(b.0)).then(by_order)
    });
    all.into_iter().map(|(id, _)| id).collect()
}

/// `Bass, Pads and Master`, or the first ten and `then 14 more`: for the names a refusal gives.
pub fn few(names: &[String]) -> String {
    match names {
        [] => "nothing".into(),
        [one] => one.clone(),
        some if some.len() > MOST_IN_A_REFUSAL => {
            let (first, rest) = some.split_at(MOST_IN_A_REFUSAL);
            format!("{}, then {} more", first.join(", "), rest.len())
        }
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// `Bass, Drums, Hats and 3 more`, or `nothing`.
pub fn listed(names: &[String]) -> String {
    match names.len() {
        0 => "nothing".into(),
        n if n > MOST_LISTED => {
            let some = names[..MOST_LISTED].join(", ");
            format!("{some} and {} more", n - MOST_LISTED)
        }
        _ => names.join(", "),
    }
}

/// Cut to this many characters, with `…` in place of what's left out.
pub fn shortened(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        None => text.to_string(),
        Some(_) => text.chars().take(most - 1).chain(['…']).collect(),
    }
}

/// `1 clip` or `3 clips`.
pub fn counted(n: usize, noun: &str) -> String {
    let many = if n == 1 { "" } else { "s" };
    format!("{n} {noun}{many}")
}

/// What to do about a setting that a node doesn't have, given all it does have.
pub(crate) fn no_such_setting(node: &str, written: &str, has: String) -> String {
    let meant = stage::meant(node, written);
    let meant = match meant.split_last() {
        None => return has,
        Some((one, [])) => one.clone(),
        Some((last, others)) => format!("{} or {last}", others.join(", ")),
    };
    format!("Perhaps you mean {meant}. {has}")
}
