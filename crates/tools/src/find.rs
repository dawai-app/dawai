//! `find`: looks up what there is, in any words. The search is the stage's, and this is its text. All it says of a node
//! comes from what it says about itself, so a new one turns up by itself. The pages of help are in `help.rs`.
use crate::about::{counted, plain_spaces, slices};
use crate::look::{full, page, values::Reading};
use crate::names::Thing;
use crate::{MOST, Refusal, pages};
use serde_json::{Map, Value};
use song::{Id, Part as TrackPart, Records};
use stage::{About, AboutSetting, AboutTool, Added, Found, Is, Item, Sort, Things};
use std::fmt::Write;

/// The longest name that's repeated back, and how many of them.
const NAME: usize = 40;
const NAMES: usize = 10;

/// The most searches in a call, and characters in one. Everyone waits while it searches.
const SEARCHES: usize = 20;
const LONGEST: usize = 80;

/// The most lines one search gives, and settings that a line says it was found by.
const LINES: usize = 10;
const SETTINGS: usize = 5;
/// And names of what else a node's name was found in.
const ALSO: usize = 5;

/// Every sort of thing there is to find, in the order they're listed: what's above them there, and what one is called.
/// **A new source needs a line here,** and what [`about`] says of one.
const HEADINGS: [(Is, &str, &str); 6] = [
    (Is::Node(Sort::Source), "Sources:", "a source"),
    (Is::Node(Sort::Effect), "Effects:", "an effect"),
    (
        Is::Node(Sort::Control),
        "Controls. Each moves the settings it's connected to:",
        "a control",
    ),
    (
        Is::NoteTool,
        "Note tools. Each changes the notes of a clip:",
        "a note tool",
    ),
    (
        Is::Help,
        "Help. Each page says how something is done, with examples:",
        "help",
    ),
    (Is::Sample, "Samples in this song:", "a sample"),
];

const GIVE_A_NAME: &str = "Give a name to read it in full.";

/// Some of the reply, which is there whole or not at all.
struct Part {
    /// What to ask for to get it.
    ask: String,
    text: String,
}

pub fn find(song: &Records, fields: &Map<String, Value>) -> Result<String, Refusal> {
    let searches = fields.get("for").and_then(Value::as_array);
    let searches = searches.into_iter().flatten().filter_map(Value::as_str);
    let searches: Vec<&str> = searches.map(str::trim).collect();
    if searches.len() > SEARCHES {
        let wrong = format!("That's {} things at once", searches.len());
        return Err(Refusal::new(wrong, format!("Ask for {SEARCHES} at most")));
    }
    if searches.iter().any(|one| one.chars().count() > LONGEST) {
        let wrong = format!("A search can't be longer than {LONGEST} characters");
        return Err(Refusal::new(wrong, "Use a few words"));
    }
    let mut things = Things::of(song);
    let help = pages().map(|page| Item::help(&page.name, page.about, page.also));
    things.all.extend(help);
    let kind = fields.get("kind").and_then(Value::as_str);
    if let Some(kind) = kind {
        things.all.retain(|item| item.is.kind() == kind);
        if things.all.is_empty() {
            return Ok(format!("The song has no {kind}s."));
        }
    }
    let nodes = Found::every_node();
    let tools = Found::every_tool();
    // The one that notes play in, by the name and the id it has.
    let holds = nodes.iter().find(|node| node.holds_nodes);
    let holds = holds.map_or((String::new(), ""), |node| (node.name.to_string(), node.id));
    let mut not_found: Vec<&str> = vec![];
    // In full, each once. A node and a note tool can have one name, and then both are there.
    let mut given: Vec<&Item> = vec![];
    let mut parts: Vec<Part> = vec![];
    let mut last_by_words = None;
    for (n, asked) in searches.iter().enumerate() {
        if asked.is_empty() || searches[..n].contains(asked) {
            continue;
        }
        let found = things.search(asked);
        if found.items.is_empty() {
            not_found.push(asked);
        } else if found.is_exact {
            for item in found.items {
                if given.contains(&item) {
                    continue;
                }
                given.push(item);
                let node = || nodes.iter().find(|node| node.id == item.id);
                let tool = || tools.iter().find(|tool| tool.id == item.id);
                let text = match (item.is, item.record) {
                    (_, Some(id)) => Some(as_look_says(song, id)),
                    (Is::Node(_), _) => node()
                        .map(|node| in_full(song, node, &holds) + &also_found(asked, &found.also)),
                    (Is::NoteTool, _) => tool().map(tool_in_full),
                    (Is::Help, _) => Some(page_in_full(item)),
                    (Is::Sample, None) => None,
                };
                let text = text.unwrap_or_else(|| line(song, item, true));
                let ask = item.id.clone();
                parts.push(Part { ask, text });
            }
        } else {
            let ask = quoted(asked);
            let text = by_words(song, asked, &found.items);
            last_by_words = Some(parts.len());
            parts.push(Part { ask, text });
        }
    }
    let everything = searches.is_empty() || searches.contains(&"");
    // First, so that it's never cut away.
    if everything || !not_found.is_empty() {
        // The others get half of the reply if they need it.
        let others = parts.iter().map(|part| part.text.chars().count() + 1);
        // 100 are for the line that says how many more there are, and what goes between the parts.
        let room = ROOM.saturating_sub(others.sum()).max(ROOM / 2) - 100;
        // Only their names, unless they're what was asked for.
        let pages_in_lines = kind == Some("help") && searches.iter().all(|one| one.is_empty());
        let text = list(song, &things, &not_found, room, pages_in_lines);
        let ask = String::new();
        parts.insert(0, Part { ask, text });
    } else if let Some(last) = last_by_words {
        parts[last].text += GIVE_A_NAME;
        parts[last].text.push('\n');
    }
    Ok(cut(parts))
}

/// Without room for saying what was cut.
const ROOM: usize = MOST - 500;

/// As many as fit, whole, and which don't.
fn cut(parts: Vec<Part>) -> String {
    let (mut text, mut length, mut left_out) = (String::new(), 0, vec![]);
    for part in parts {
        let long = part.text.chars().count() + 1;
        if left_out.is_empty() && (length + long < ROOM || text.is_empty()) {
            if !text.is_empty() {
                text.push('\n');
            }
            text += &part.text;
            length += long;
        } else {
            left_out.push(part.ask);
        }
    }
    if !left_out.is_empty() {
        // Some of these can be long too.
        let mut length = 0;
        let fits = left_out.iter().take_while(|ask| {
            length += ask.chars().count() + 2;
            length < 400
        });
        let fits = fits.count();
        let names = left_out[..fits].join(", ");
        let _ = write!(text, "\nCut here. Ask again for: {names}");
        if fits < left_out.len() {
            let _ = write!(text, ", and {} more", left_out.len() - fits);
        }
        text.push('.');
    }
    text.trim_end().into()
}

/// The best few, in a line each.
fn by_words(song: &Records, asked: &str, items: &[&Item]) -> String {
    let mut text = format!("Found for {}:\n", quoted(asked));
    for item in items.iter().take(LINES) {
        text += line(song, item, true).trim_end();
        let by = item.found_by(asked);
        if !by.is_empty() {
            let by = &by[..by.len().min(SETTINGS)];
            let _ = write!(text, " Settings: {}.", by.join(", "));
        }
        if is_a_tracks_level(song, &item.id) {
            text += " Every track has its own, such as bass.pan.";
        }
        text.push('\n');
    }
    if items.len() > LINES {
        let more = items.len() - LINES;
        let _ = writeln!(text, "  and {more} more. Use other words to narrow it down");
    }
    text
}

/// `says_what` is whether it says what sort of thing it is, where no heading does.
fn line(song: &Records, item: &Item, says_what: bool) -> String {
    let name = match item.record {
        Some(id) => Reading::of(song).short(id),
        // As an edit has it.
        None if item.is == Is::NoteTool => item.name.clone(),
        None => item.id.clone(),
    };
    let what = match says_what {
        true => format!(", {}", called(item.is)),
        false => String::new(),
    };
    format!("  {name}{what}: {}\n", about(song, item))
}

/// Every track has one, and unlike the others it has from the start, anyone can add more.
fn is_a_tracks_level(song: &Records, node: &str) -> bool {
    song.nodes().part(node) == Some(TrackPart::Level)
}

fn called(is: Is) -> &'static str {
    let found = HEADINGS.iter().find(|(one, ..)| *one == is);
    found.map_or("", |(_, _, called)| called)
}

/// What a line says of it. For a sample, `2 s, 8 slices`.
fn about(song: &Records, item: &Item) -> String {
    let Some(id) = item.record else {
        return item.about.clone();
    };
    let whole = |field| song.value(id, field).and_then(|value| value.whole());
    let seconds = whole("frames").unwrap_or(0) as f64 / whole("rate").unwrap_or(0).max(1) as f64;
    let seconds = crate::about::seconds(seconds);
    match slices(song, id).len() {
        0 => format!("{seconds} s"),
        n => format!("{seconds} s, {}", counted(n, "slice")),
    }
}

fn as_look_says(song: &Records, id: Id) -> String {
    let blocks = full::in_full(&Reading::of(song), Thing { id, part: None }, None);
    let (text, _) = page::fit_in(&blocks.unwrap_or_default(), ROOM);
    plain_spaces(&text) + "\n"
}

fn page_in_full(item: &Item) -> String {
    let page = pages().find(|page| page.name == item.id);
    let text = page.map_or("", |page| page.text);
    format!("{}, help. {}\n\n{text}\n", item.id, item.about)
}

/// What else has the word that was a node's exact name.
fn also_found(asked: &str, items: &[&Item]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let names = items.iter().take(ALSO).map(|item| item.id.as_str());
    let names: Vec<_> = names.collect();
    format!("Also found for {}: {}.\n", quoted(asked), names.join(", "))
}

/// `holds` is the name and the id of the node that others go in.
fn in_full(song: &Records, node: &About, (holds, id): &(String, &str)) -> String {
    let sort = called(Is::Node(node.sort));
    let mut text = format!("{}, {sort}. {}\n", node.id, node.about);
    match node.added {
        Added::ByAnyone if is_a_tracks_level(song, node.id) => {
            text += "Every track has its own, set with bass.level and bass.pan. \
                     Add another only for a part of the track, such as one layer.\n"
        }
        Added::ByAnyone => {}
        Added::WithItsTrack => text += "Every track has one already.\n",
        Added::ToTheSong => {
            let _ = writeln!(
                text,
                "It's for the whole song, not a track. Add it with {{\"add\": \"{}\", \"name\": \"Energy\"}}.",
                node.id
            );
        }
        Added::WithASend => text += "It comes with a send.\n",
    }
    if node.takes_notes && !node.holds_nodes {
        let does = match node.sort {
            Sort::Control => "follows",
            Sort::Source | Sort::Effect => "plays",
        };
        let _ = writeln!(text, "It {does} notes, so it goes in a {holds} ({id}).");
    }
    if node.sort == Sort::Source && !node.takes_notes && !node.holds_nodes {
        text += "It sounds all the time.";
        if !node.runs_once {
            let _ = write!(text, " Inside a {holds}, it sounds with each note.");
        }
        text.push('\n');
    }
    if (node.runs_once || node.holds_nodes) && node.added == Added::ByAnyone {
        let another = if node.holds_nodes { "another" } else { "a" };
        let _ = writeln!(text, "It can't go in {another} {holds}.");
    }
    if node.has_trigger {
        let _ = writeln!(
            text,
            "Its trigger can be the sound of any track: {{\"connect\": \"drums\", \"to\": \"bass/{}.trigger\"}}.",
            node.id
        );
    }
    for setting in &node.settings {
        text += &setting_line("  ", setting);
    }
    if let Some(list) = &node.list {
        let _ = writeln!(
            text,
            "  {}, a list. {} Set the whole list at once. Each entry has:",
            list.id, list.help
        );
        for setting in &list.each {
            text += &setting_line("    ", setting);
        }
    }
    text
}

/// A note tool, with an edit that uses it. The one setting that `amount` sets says so.
fn tool_in_full(tool: &AboutTool) -> String {
    let mut text = format!("{}, a note tool. {}\n", tool.name, tool.about);
    let mut example = format!("{{\"shape\": \"bass/Line\", \"with\": \"{}\"", tool.name);
    if let Some((_, amount)) = &tool.amount {
        let _ = write!(example, ", \"amount\": \"{amount}\"");
    }
    let _ = writeln!(text, "Use it in an edit: {example}}}");
    let main = tool.amount.as_ref().map(|(id, _)| *id);
    for setting in &tool.settings {
        let line = setting_line("  ", setting);
        match main == Some(setting.id) {
            true => text += &format!("{} This is the \"amount\".\n", line.trim_end()),
            false => text += &line,
        }
    }
    text
}

fn setting_line(space: &str, setting: &AboutSetting) -> String {
    let AboutSetting {
        id,
        range,
        start,
        help,
        fast,
        ..
    } = setting;
    // Anything that moves settings can move the others as well.
    let fast = if *fast { " A sound can move it." } else { "" };
    format!("{space}{id}: {range}. {start}. {help}{fast}\n")
}

/// Everything that can be used, in this many characters: a line each, but the pages of help have only their names, on one
/// line, unless `pages_in_lines`.
fn list(
    song: &Records,
    things: &Things,
    not_found: &[&str],
    room: usize,
    pages_in_lines: bool,
) -> String {
    let mut text = String::new();
    if !not_found.is_empty() {
        let mut names: Vec<_> = not_found.iter().take(NAMES).map(|n| quoted(n)).collect();
        match not_found.len() - names.len() {
            0 => {}
            1 => names.push("1 other".into()),
            more => names.push(format!("{more} others")),
        }
        let names = names.join(" or ");
        let them = if not_found.len() == 1 { "it" } else { "them" };
        let _ = write!(
            text,
            "Nothing found for {names}. This is all there is. If you do without {them}, tell the person that dawai \
             doesn't have {them}. "
        );
    }
    let _ = writeln!(text, "{GIVE_A_NAME}");
    let mut length = text.chars().count();
    for (is, heading, _) in HEADINGS {
        let some = things.all.iter();
        let some: Vec<_> = some
            .filter(|item| item.is == is && !item.is_hidden)
            .collect();
        if some.is_empty() {
            continue;
        }
        let _ = writeln!(text, "{heading}");
        length += heading.chars().count() + 1;
        let lines: Vec<String> = match is == Is::Help && !pages_in_lines {
            true => {
                let names: Vec<_> = some.iter().map(|item| item.id.as_str()).collect();
                vec![format!("  {}\n", names.join(", "))]
            }
            false => some.iter().map(|item| line(song, item, false)).collect(),
        };
        for (n, line) in lines.iter().enumerate() {
            length += line.chars().count();
            if length > room {
                let more = some.len() - n;
                let _ = writeln!(text, "  and {more} more. Search for one by its name");
                break;
            }
            text += line;
        }
    }
    text
}

/// What was asked for, on one line and not too long.
fn quoted(asked: &str) -> String {
    format!("{:?}", asked.chars().take(NAME).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::Made;
    use nodes as _;
    use serde_json::json;
    use song::{Kind, Step};

    fn can_be_added(node: &About) -> bool {
        matches!(node.added, Added::ByAnyone | Added::ToTheSong)
    }

    /// In a song with no samples.
    fn said(names: &[&str]) -> String {
        in_song(Made::new().song().records(), json!({"for": names}))
    }

    fn in_song(song: &Records, fields: Value) -> String {
        let text = find(song, fields.as_object().unwrap()).unwrap();
        assert!(text.chars().count() < MOST, "{text}");
        text
    }

    fn fields(name: &str, frames: i64) -> [(&'static str, song::Value); 5] {
        [
            ("name", name.into()),
            ("file", "b.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", frames.into()),
            ("channels", 2i64.into()),
        ]
    }

    fn sample(made: &mut Made, name: &str, frames: i64, slices: i64) -> Id {
        let id = made.make(Kind::Sample, fields(name, frames));
        for n in 0..slices {
            let fields = [
                ("in", id.into()),
                ("list", "slices".into()),
                ("set.at", (n * 100).into()),
            ];
            made.make(Kind::Entry, fields);
        }
        id
    }

    #[test]
    fn a_node_by_its_id_or_its_name() {
        let filter = "filter, an effect. Takes away the highs, so a sound gets darker, warmer or muffled, or the lows, so it gets thinner. It can ring at the edge.
  kind: Low, Band or High. Starts at Low. What it lets through. Low is a lowpass, High a highpass, Band a bandpass.
  cutoff: 20 Hz to 20 kHz. Starts at 1 kHz. Where it starts to act. A sound can move it.
  resonance: 0 % to 100 %. Starts at 10 %. How much it rings at the cutoff. At 10 % there's no peak yet. A sound can move it.";
        let saw = "saw, a source. A bright, buzzing tone at the pitch of the note. With several copies it's thick and wide.
It plays notes, so it goes in a Notes box (notes).
  tune: -48 st to +48 st. Starts at 0 st. Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents. A sound can move it.
  level: off to 6 dB. Starts at -6 dB. How loud it is. A sound can move it.
  copies: 1 to 7. Starts at 1. How many saws play at once, slightly apart, for a thicker sound. It's also called unison, or a supersaw. Together they're about as loud as one.
  detune: 0 st to +1 st. Starts at +0.2 st. How far apart the copies are in pitch: the outermost are this far below and above the note. It needs 2 copies or more.
  spread: 0 % to 100 %. Starts at 70 %. How far the copies go to the left and right. At 0 % they're all in the middle. It needs 2 copies or more. With just 2, the further apart they go, the less they wobble against each other.";
        let also = "Also found for \"filter\": follow.";
        assert_eq!(
            said(&["filter", "saw"]),
            format!("{filter}\n{also}\n\n{saw}")
        );
        assert_eq!(said(&["SAW", " Saw "]), saw);
        // The line after it says what was asked.
        let node = |asked| {
            said(&[asked])
                .split_once("\nAlso found")
                .unwrap()
                .0
                .to_string()
        };
        assert_eq!(node("Notes box"), node("NOTES"));
        assert!(said(&["notes"]).starts_with("notes, a source. "));
        let sampler = said(&["sampler"]);
        assert!(
            sampler.contains("\n  samples, a list. Which recording"),
            "{sampler}"
        );
        assert!(
            sampler.contains("\n    follow: on or off. Starts on. Whether"),
            "{sampler}"
        );
    }

    #[test]
    fn whats_not_there_gives_one_list_of_what_is() {
        let list = said(&[]);
        assert!(
            list.starts_with("Give a name to read it in full.\nSources:\n  "),
            "{list}"
        );
        let two = said(&["trombone", "xylophone"]);
        let begins = "Nothing found for \"trombone\" or \"xylophone\". This is all there is. If you do without them, \
                      tell the person that dawai doesn't have them. ";
        assert_eq!(two, format!("{begins}{list}"));
        assert_eq!(said(&["", "  "]), list);
        assert_eq!(in_song(Made::new().song().records(), json!({})), list);
        assert_eq!(said(&["saw", "trombone"]).matches("Sources:").count(), 1);
        for node in Found::every_node() {
            let listed = list.contains(&format!("\n  {}: ", node.id));
            assert_eq!(listed, can_be_added(&node), "{}", node.id);
        }
    }

    #[test]
    fn a_note_tool_says_how_an_edit_uses_it() {
        let transpose = "transpose, a note tool. Moves notes up or down.
Use it in an edit: {\"shape\": \"bass/Line\", \"with\": \"transpose\", \"amount\": \"+12 st\"}
  semitones: -48 st to +48 st. Starts at 0 st. How far. This is the \"amount\".";
        assert_eq!(said(&["Transpose"]), transpose);
        // Without a main setting there's no amount to say.
        let octave = "octave up, a note tool. Moves notes up by an octave.
Use it in an edit: {\"shape\": \"bass/Line\", \"with\": \"octave up\"}";
        assert_eq!(said(&["octave_up", "Octave Up"]), octave);
        let list = said(&[]);
        let (_, listed) = list
            .split_once("\nNote tools. Each changes the notes of a clip:\n")
            .unwrap();
        // The pages of help come after them.
        let (listed, _) = listed.split_once("\nHelp. ").unwrap();
        let all = Found::every_tool();
        let all: Vec<_> = all
            .iter()
            .map(|t| format!("  {}: {}", t.name, t.about))
            .collect();
        assert_eq!(listed, all.join("\n"));
        assert!(all.contains(&"  transpose: Moves notes up or down.".to_string()));
        let tools = in_song(Made::new().song().records(), json!({"kind": "note tool"}));
        assert!(tools.ends_with(listed) && !tools.contains("Sources:"));
        // By what it does, as everything else.
        let found = said(&["something to move notes up"]);
        let line = "\n  octave up, a note tool: Moves notes up by an octave.\n";
        assert!(found.contains(line), "{found}");
        let found = said(&["semitones"]);
        assert!(found.contains("  transpose, a note tool: "), "{found}");
    }

    #[test]
    fn what_nobody_adds_to_a_track_says_why() {
        let list = said(&[]);
        for (id, why) in [
            ("in", "Every track has one already.\n"),
            ("mute", "Every track has one already.\n"),
            ("out", "Every track has one already.\n"),
        ] {
            assert!(!list.contains(&format!("\n  {id}: ")), "{list}");
            let text = said(&[id]);
            // Right after what it is.
            let after = text.split_once('\n').map(|(_, after)| format!("{after}\n"));
            assert!(after.is_some_and(|after| after.starts_with(why)), "{text}");
        }
        assert!(list.contains("\n  level: "), "{list}");
        // A macro isn't added to a track either, but an agent can add one.
        let says = "It's for the whole song, not a track. Add it with {\"add\": \"macro\", \"name\": \"Energy\"}.\n";
        assert!(said(&["macro"]).contains(says));
    }

    #[test]
    fn every_node_has_a_reply_and_a_long_one_is_cut_at_a_whole_node() {
        let all = Found::every_node();
        let ids: Vec<_> = all.iter().map(|node| node.id).collect();
        for node in &all {
            let text = said(&[node.id]);
            assert!(
                text.starts_with(node.id) && text.contains(node.about),
                "{text}"
            );
            assert!(
                node.settings
                    .iter()
                    .all(|s| text.contains(&format!("\n  {}: ", s.id))),
                "{text}"
            );
            assert!(!text.contains("Cut here") && text.chars().count() < MOST);
        }
        assert!(said(&["in"]).contains("Every track has one already."));
        for some in ids.chunks(SEARCHES) {
            let together = said(some);
            // Whatever isn't in it is named.
            let (whole, rest) = together
                .rsplit_once("Cut here. Ask again for: ")
                .unwrap_or((&together, ""));
            for node in all.iter().filter(|node| some.contains(&node.id)) {
                let is_in = whole.contains(node.about);
                let named = rest
                    .trim_end_matches('.')
                    .split(", ")
                    .any(|id| id == node.id);
                assert!(is_in != named, "{}", node.id);
            }
        }
    }

    #[test]
    fn where_a_node_goes_and_what_works_it() {
        let in_a_box = "Inside a Notes box, it sounds with each note.";
        for (id, says) in [
            ("noise", format!("\nIt sounds all the time. {in_a_box}\n")),
            (
                "envelope",
                "\nIt follows notes, so it goes in a Notes box (notes).\n".into(),
            ),
            ("limiter", "\nIt can't go in a Notes box.\n".into()),
            ("notes", "\nIt can't go in another Notes box.\n".into()),
            (
                "compressor",
                "\nIts trigger can be the sound of any track: {\"connect\": \"drums\", \"to\": \"bass/compressor.trigger\"}.\n"
                    .into(),
            ),
        ] {
            let text = said(&[id]);
            assert!(text.contains(&says), "{text}");
        }
        for id in ["filter", "lfo", "saw"] {
            let text = said(&[id]);
            assert!(
                !text.contains("Its trigger") && !text.contains("can't go in"),
                "{text}"
            );
        }
    }

    /// With made-up ones, because not every sort is there yet.
    #[test]
    fn a_source_without_notes_and_a_control_say_so() {
        let mut node = Found::every_node()
            .into_iter()
            .find(|node| node.id == "saw")
            .unwrap();
        let holds = ("Notes box".to_string(), "notes");
        let made = Made::new();
        node.takes_notes = false;
        let text = in_full(made.song().records(), &node, &holds);
        let says = "\nIt sounds all the time. Inside a Notes box, it sounds with each note.\n";
        assert!(
            text.contains(says) && !text.contains("It plays notes"),
            "{text}"
        );
        // One that never goes in a box doesn't sound with its notes.
        node.runs_once = true;
        let text = in_full(made.song().records(), &node, &holds);
        assert!(
            text.contains("\nIt sounds all the time.\nIt can't go in a Notes box.\n"),
            "{text}"
        );
        node.runs_once = false;
        node.sort = Sort::Control;
        let text = in_full(made.song().records(), &node, &holds);
        assert!(
            text.starts_with("saw, a control. ")
                && !text.contains("all the time")
                && !text.contains("notes, so"),
            "{text}"
        );
    }

    #[test]
    fn what_wasnt_found_is_never_cut_away() {
        let all = Found::every_node();
        let ids = all.iter().map(|node| node.id);
        let mut names: Vec<_> = ids.take(SEARCHES - 13).collect();
        let wrong: Vec<_> = (0..13).map(|n| format!("no{n}")).collect();
        names.extend(wrong.iter().map(String::as_str));
        let text = said(&names);
        assert!(
            text.starts_with("Nothing found for \"no0\" or \"no1\""),
            "{text}"
        );
        assert!(
            text.contains(
                "\"no9\" or 3 others. This is all there is. If you do without them, tell the person that dawai doesn't \
                 have them. "
            ),
            "{text}"
        );
        assert!(!text.contains("[]"), "{text}");
    }

    #[test]
    fn what_doesnt_fit_is_named() {
        let part = |ask: &str, long| Part {
            ask: ask.into(),
            text: "x".repeat(long),
        };
        let text = cut(vec![
            part("one", 3_000),
            part("two", 3_000),
            part("three", 3_000),
            part("four", 5),
        ]);
        assert!(text.ends_with("\nCut here. Ask again for: three, four."));
        let text = cut((0..500).map(|_| part("a12", ROOM / 2)).collect());
        assert!(text.ends_with("a12, a12, and 420 more."), "{text}");
        assert!(text.chars().count() < MOST);
    }

    #[test]
    fn any_words_find_nodes_and_an_exact_name_gives_only_that() {
        let vibrato = "Found for \"vibrato\":
  free_lfo, a control: Moves a setting at a speed of its own, for vibrato, tremolo and drifting. To move in time with the song, use LFO. In a Notes box it starts again with each note. On a track it goes on, the same for every note.
";
        let give = GIVE_A_NAME;
        assert_eq!(said(&["vibrato"]), format!("{vibrato}{give}"));
        let saw = said(&["saw"]);
        assert_eq!(
            said(&["vibrato", "saw", "vibrato"]),
            format!("{vibrato}{give}\n\n{saw}")
        );
        // Said once, after the last.
        let two = said(&["vibrato", "saw", "hiss"]);
        assert!(two.starts_with(&format!("{vibrato}\n{saw}")), "{two}");
        assert!(two.ends_with(&format!("\n{give}")) && two.matches(give).count() == 1);
        // The others are still answered when one finds nothing.
        let two = said(&["trombone", "vibrato"]);
        assert!(two.starts_with("Nothing found for \"trombone\". "), "{two}");
        assert!(two.ends_with(vibrato.trim_end()), "{two}");
    }

    /// An agent asked for it, and was told that there's no such node.
    #[test]
    fn a_settings_name_finds_the_node_that_has_it() {
        let level = "  level, an effect: Sets the volume: how loud the sound is, and where it is in stereo, between left and right.";
        let own = " Every track has its own, such as bass.pan.\n";
        let text = said(&["pan"]);
        assert!(text.starts_with("Found for \"pan\":\n"), "{text}");
        assert!(
            text.contains(&format!("\n{level} Settings: pan.{own}")),
            "{text}"
        );
        // One of the waves it can have.
        let text = said(&["square"]);
        assert!(text.contains("\n  tone, a source: "), "{text}");
        assert!(
            text.contains(" the same for every note. Settings: shape.\n"),
            "{text}"
        );
        // Its own line has this word, so there's nothing to explain.
        let text = said(&["loud"]);
        assert!(text.contains(&format!("\n{level}{own}")), "{text}");
        let text = said(&["level"]);
        let says = "\nEvery track has its own, set with bass.level and bass.pan. Add another only for a part of the track, such as one layer.\n  level: ";
        assert!(text.contains(says) && text.contains("\n  pan: "), "{text}");
        assert!(!said(&["filter"]).contains("Every track has"));
    }

    #[test]
    fn words_people_use_find_the_node_that_does_it() {
        for (words, ids) in [
            (&["lowpass", "highpass", "bandpass"][..], &["filter"][..]),
            (&["detune", "cents"], &["saw", "tone", "sampler"]),
            (&["volume", "stereo"], &["level"]),
            (&["granular"], &["grains"]),
        ] {
            for word in words {
                let text = said(&[word]);
                for id in ids {
                    assert!(text.contains(&format!("\n  {id}, ")), "{word}: {text}");
                }
            }
        }
    }

    /// Whatever it says about itself has to be a way to it.
    #[test]
    fn every_node_is_found_by_its_name_and_its_first_word() {
        let song = Made::new();
        let things = Things::of(song.song().records());
        for node in Found::every_node() {
            for name in [node.id, node.name] {
                let found = things.search(name);
                assert!(found.is_exact && found.items.len() == 1, "{name}");
                assert_eq!(found.items[0].id, node.id);
            }
            if !can_be_added(&node) {
                continue;
            }
            let mut words = node.about.split_whitespace();
            let is_small = |word: &str| ["a", "an", "the", "for", "in"].contains(&word);
            let first = words.find(|word| !is_small(&word.to_lowercase()));
            let found = things.search(first.unwrap());
            assert!(
                found.items.iter().any(|item| item.id == node.id),
                "{}",
                node.id
            );
        }
    }

    #[test]
    fn the_songs_samples_are_found_too() {
        let mut made = Made::new();
        let none = "The song has no samples.";
        assert_eq!(
            in_song(made.song().records(), json!({"kind": "sample"})),
            none
        );
        let zzz = json!({"kind": "sample", "for": ["zzz"]});
        assert_eq!(in_song(made.song().records(), zzz), none);
        let empty = in_song(made.song().records(), json!({}));
        assert!(!empty.contains("Samples"), "{empty}");

        let old = sample(&mut made, "Old break", 96_000, 8);
        let one = sample(&mut made, "Snap", 12_000, 1);
        let other = sample(&mut made, "Snap", 480_000, 0);
        let samples = format!(
            "Samples in this song:\n  Old break ({old}): 2 s, 8 slices\n  Snap ({one}): 0.25 s, 1 slice\n  Snap ({other}): 10 s"
        );
        let song = made.song().records();
        assert_eq!(in_song(song, json!({})), format!("{empty}\n{samples}"));
        assert_eq!(
            in_song(song, json!({"kind": "sample"})),
            format!("{GIVE_A_NAME}\n{samples}")
        );
        let nodes = in_song(song, json!({"kind": "node"}));
        let tools = in_song(song, json!({"kind": "note tool"}));
        let tools = tools.strip_prefix(GIVE_A_NAME).unwrap();
        let without_help = empty.split_once("\nHelp. ").unwrap().0;
        assert_eq!(format!("{nodes}{tools}"), without_help);
        let breaks = in_song(song, json!({"for": ["breaks"]}));
        let says = format!(
            "Found for \"breaks\":\n  Old break ({old}), a sample: 2 s, 8 slices\n{GIVE_A_NAME}"
        );
        assert_eq!(breaks, says);
        let only_nodes = in_song(song, json!({"for": ["breaks"], "kind": "node"}));
        assert!(only_nodes.starts_with("Nothing found for \"breaks\"."));

        // By its name or its id, as `look` has it. A name that two have gives both.
        let whole = in_song(song, json!({"for": ["old break"]}));
        let says =
            format!("Old break ({old}), a sample: 2.000 s, 48000 Hz, 2 channels\n  slice 1 (");
        assert!(whole.starts_with(&says), "{whole}");
        assert_eq!(in_song(song, json!({"for": [old.to_string()]})), whole);
        let both = in_song(song, json!({"for": ["snap"]}));
        for id in [one, other] {
            assert!(
                both.contains(&format!("Snap ({id}), a sample: 0.250 s, "))
                    || both.contains(&format!("Snap ({id}), a sample: 10.000 s, ")),
                "{both}"
            );
        }
    }

    #[test]
    fn many_samples_are_cut_at_a_whole_one() {
        let mut made = Made::new();
        // In one edit, because the stage takes long over hundreds of them that wait for a recording.
        let steps = made.stage.make_steps(|song| {
            let one = |n| {
                Step::make(
                    song.new_id(Kind::Sample),
                    fields(&format!("Rain {n}"), 48_000),
                )
            };
            (0..400).map(one).collect()
        });
        made.edit(steps, "Robin");
        let song = made.song().records();
        let found = in_song(song, json!({"for": ["rain"]}));
        assert_eq!(found.matches(", a sample: 1 s\n").count(), 10);
        let ends =
            "\n  and 390 more. Use other words to narrow it down\nGive a name to read it in full.";
        assert!(found.ends_with(ends), "{found}");
        // What's asked for besides the list is still there.
        for fields in [json!({}), json!({"for": ["", "saw"]})] {
            let text = in_song(song, fields.clone());
            let more = text.split_once("\n  and ").unwrap().1;
            let (more, after) = more
                .split_once(" more. Search for one by its name")
                .unwrap();
            let shown = text.lines().filter(|line| line.ends_with("): 1 s")).count();
            assert_eq!(shown + more.parse::<usize>().unwrap(), 400);
            let has_saw = after.starts_with("\n\nsaw, a source. ");
            assert_eq!(has_saw, fields["for"].is_array(), "{after}");
        }
    }

    #[test]
    fn too_much_at_once_is_refused() {
        let refused = |names: Vec<String>| {
            let fields = json!({"for": names});
            let made = Made::new();
            find(made.song().records(), fields.as_object().unwrap()).map_err(|no| no.to_string())
        };
        assert!(refused(vec!["saw".into(); SEARCHES]).is_ok());
        assert_eq!(
            refused(vec!["saw".into(); SEARCHES + 1]).unwrap_err(),
            format!(
                "That's {} things at once. Ask for {SEARCHES} at most.",
                SEARCHES + 1
            )
        );
        assert!(refused(vec!["é".repeat(LONGEST)]).is_ok());
        assert_eq!(
            refused(vec!["é".repeat(LONGEST + 1)]).unwrap_err(),
            "A search can't be longer than 80 characters. Use a few words."
        );
    }

    #[test]
    fn every_question_finds_its_page_among_the_first_three() {
        for (asked, page) in [
            ("how do I sidechain the bass to the kick", "trigger"),
            ("how do I automate a filter", "curve"),
            ("how do I fade a track in", "curve"),
            ("undo an older edit", "undo"),
            ("why is my track silent", "hear"),
            ("how do I change the tempo", "set"),
            ("put several tracks through one effect", "send"),
            ("move a clip", "set"),
            ("try another sound on this track", "swap"),
            ("how do I write chords", "write notes"),
        ] {
            let text = said(&[asked]);
            let mut first = text.lines().skip(1).take(3);
            let begins = format!("  {page}, help: ");
            assert!(
                first.any(|line| line.starts_with(&begins)),
                "{asked}: {text}"
            );
        }
    }

    #[test]
    fn a_page_by_its_name_or_in_the_list() {
        let trigger = said(&["trigger"]);
        let begins = "trigger, help. Let one sound turn another down, such as a kick and a bass\n\n{\"add\": ";
        assert!(trigger.starts_with(begins), "{trigger}");
        // Those words are only for finding it, and nothing comes after a page.
        assert!(
            !trigger.contains("also: ") && !trigger.contains("Also found"),
            "{trigger}"
        );
        assert!(said(&["Write Notes"]).starts_with("write notes, help. "));
        let song = Made::new();
        let song = song.song().records();
        let all = said(&[]);
        assert!(all.contains("\n  add clip, add macro, add node, "), "{all}");
        let pages = in_song(song, json!({"kind": "help"}));
        assert!(
            pages.contains("\n  trigger: Let one sound turn another down"),
            "{pages}"
        );
        assert!(!pages.contains("Sources:"), "{pages}");
    }

    #[test]
    fn after_a_nodes_exact_name_comes_what_else_has_the_word() {
        let last = |asked: &str| said(&[asked]).lines().last().unwrap().to_string();
        assert_eq!(last("kick"), "Also found for \"kick\": trigger.");
        let notes = last("notes");
        assert!(notes.starts_with("Also found for \"notes\": "), "{notes}");
        assert!(notes.contains("write notes"), "{notes}");
        assert_eq!(notes.matches(", ").count(), ALSO - 1, "{notes}");
        // A node, and one of the small words too. A word only another node's setting has. A page.
        for asked in ["in", "cutoff", "n12", "undo"] {
            assert!(!said(&[asked]).contains("Also found"), "{asked}");
        }
    }

    #[test]
    fn portamento_finds_the_notes_box() {
        let text = said(&["portamento"]);
        assert!(text.contains("\n  notes, a source: "), "{text}");
    }

    /// Or an agent couldn't ask for them, or would find them under no heading.
    #[test]
    fn every_kind_can_be_asked_for() {
        let mut kinds: Vec<_> = HEADINGS.iter().map(|(is, ..)| is.kind()).collect();
        kinds.dedup();
        let tools = crate::words::tools().as_array().unwrap();
        let find = tools.iter().find(|tool| tool["name"] == "find").unwrap();
        let kind = &find["inputSchema"]["properties"]["kind"];
        assert_eq!(kind["enum"], json!(kinds));
    }
}
