//! `find`: looks up what there is, in any words. The search is the stage's, and this is its text. All it says of a node
//! comes from what it says about itself, so a new one turns up by itself. The pages of help are in `help.rs`.
use crate::about::{counted, plain_spaces, slices, track_of};
use crate::edit::{Role, by_in_another_unit, role};
use crate::look::{full, page, values::Reading};
use crate::names::Thing;
use crate::{MOST, Refusal, SavedRacks, pages};
use serde_json::{Map, Value};
use song::saving::{Sound, SoundSort};
use song::{Id, Kind, Part as TrackPart, Record, Records, Song};
use stage::{About, AboutSetting, AboutTool, Added, Found, Is, Item, Sort, Things};
use std::fmt::Write;

pub(crate) mod folders;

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
/// Names that a search's one line has, and characters of names on a line of all there is.
const SHORT: usize = 5;
const NAMES_LONG: usize = 500;

/// Every sort of thing there is to find, in the order they're listed: what's above them there, and what one is called.
/// **A new source needs a line here,** and what [`about`] says of one.
const HEADINGS: [(Is, &str, &str); 8] = [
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
    (
        Is::Sound,
        "Ready-made sounds. Each is a whole track:",
        "a ready-made sound",
    ),
    (
        Is::SavedRack,
        "Saved racks, there for every song:",
        "a saved rack",
    ),
    (Is::Sample, "Samples in this song:", "a sample"),
];

const GIVE_A_NAME: &str = "Give a name to read it in full.";

/// Some of the reply, which is there whole or not at all.
struct Part {
    /// What to ask for to get it.
    ask: String,
    text: String,
    /// One line of it, for when it doesn't fit.
    short: String,
}

/// What's asked for, each without the space around it.
fn searches(fields: &Map<String, Value>) -> Result<Vec<&str>, Refusal> {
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
    Ok(searches)
}

/// `ready` are the sounds that come with dawai.
pub fn find(
    song: &Records,
    ready: &[Sound],
    fields: &Map<String, Value>,
) -> Result<String, Refusal> {
    find_beside(song, ready, &SavedRacks::Nowhere, 0, fields)
}

/// The same with the racks that are saved for every song, where the person has added so many folders of their own. What's in those is in [`folders`].
pub(crate) fn find_beside(
    song: &Records,
    ready: &[Sound],
    racks: &SavedRacks,
    added: usize,
    fields: &Map<String, Value>,
) -> Result<String, Refusal> {
    if folders::are_asked_for(fields) {
        return folders::find(None, fields);
    }
    let searches = searches(fields)?;
    let mut things = Things::of(song);
    let help = pages().map(|page| Item::help(&page.name, page.about, page.also));
    things.all.extend(ready.iter().map(Item::sound));
    things.all.extend(help);
    things.all.extend(racks.items(song.nodes()));
    let kind = fields.get("kind").and_then(Value::as_str);
    let theirs = match kind {
        None => racks.not_there() + &folders::are_there(added),
        Some("sound") => racks.not_there(),
        Some(_) => String::new(),
    };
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
                    (Is::Sound, _) => sound(ready, item).map(|one| sound_in_full(song, one)),
                    (Is::SavedRack, _) => racks.in_full(item, song.nodes()),
                    (Is::Sample, None) => None,
                };
                let short = line(song, ready, item, true);
                let text = text.unwrap_or_else(|| short.clone());
                let ask = item.id.clone();
                let short = short.trim().to_string();
                parts.push(Part { ask, text, short });
            }
        } else {
            let ask = quoted(asked);
            let text = by_words(song, ready, asked, &found.items);
            let short = found_in_short(song, asked, &found.items);
            last_by_words = Some(parts.len());
            parts.push(Part { ask, text, short });
        }
    }
    // Asked for nothing: all there is, a line for each.
    if searches.iter().all(|one| one.is_empty()) {
        // Only their names, unless they're what was asked for.
        let pages_in_lines = kind == Some("help");
        let first = format!("{GIVE_A_NAME}\n");
        let text = list(song, ready, &things, first, ROOM - 100, pages_in_lines) + &theirs;
        return Ok(text.trim_end().into());
    }
    let all_too = searches.contains(&"");
    // Nothing at all was found, so there's room to say what each thing does, which helps to find one.
    if parts.is_empty() && !not_found.is_empty() && !all_too {
        let first = nothing_found(&not_found, "the list below");
        let first = format!("{first} {GIVE_A_NAME}\n");
        let text = list(song, ready, &things, first, ROOM - 100, false) + &theirs;
        return Ok(text.trim_end().into());
    }
    // First, so that it's never cut away.
    let first = match not_found.is_empty() {
        true => String::new(),
        false => nothing_found(&not_found, "the names at the end"),
    };
    let last = match all_too || !not_found.is_empty() {
        true => format!("{theirs}{}", names_of_all(song, &things)),
        false => {
            if let Some(last) = last_by_words {
                parts[last].text += GIVE_A_NAME;
                parts[last].text.push('\n');
                parts[last].text += &theirs;
            }
            String::new()
        }
    };
    Ok(cut(first, parts, last))
}

/// Without room for saying what was cut.
const ROOM: usize = MOST - 500;

/// What comes first, then each answer: whole if there's room for it beside a line for every other, or else in that line.
/// Then what comes last, and which were cut short.
fn cut(first: String, parts: Vec<Part>, last: String) -> String {
    let long = |text: &str| text.chars().count() + 1;
    let alone = parts.len() == 1 && first.is_empty() && last.is_empty();
    let shorts = parts.iter().map(|part| long(&part.short));
    let mut used = long(&first) + long(&last) + shorts.sum::<usize>();
    let (mut all, mut cut_short) = (vec![first], vec![]);
    for part in parts {
        let more = long(&part.text).saturating_sub(long(&part.short));
        if used + more <= ROOM || alone {
            used += more;
            all.push(part.text);
        } else {
            all.push(part.short);
            cut_short.push(part.ask);
        }
    }
    all.push(last);
    all.retain(|one| !one.is_empty());
    let mut text = all.join("\n").trim_end().to_string();
    if !cut_short.is_empty() {
        // Some of these can be long too.
        let mut length = 0;
        let fits = cut_short.iter().take_while(|ask| {
            length += ask.chars().count() + 2;
            length < 400
        });
        let fits = fits.count();
        let names = cut_short[..fits].join(", ");
        let _ = write!(text, "\nCut short: {names}");
        if fits < cut_short.len() {
            let _ = write!(text, ", and {} more", cut_short.len() - fits);
        }
        text += ". Ask for those again, a few at a time.";
    }
    text
}

/// What a search by words found, in one line.
fn found_in_short(song: &Records, asked: &str, items: &[&Item]) -> String {
    let names = items.iter().take(SHORT).map(|item| name_of(song, item));
    let mut names: Vec<String> = names.collect();
    let more = items.len() - names.len();
    let names = match more {
        0 => {
            let last = names.pop().unwrap_or_default();
            match names.is_empty() {
                true => last,
                false => format!("{} and {last}", names.join(", ")),
            }
        }
        more => format!("{} and {more} more", names.join(", ")),
    };
    format!("Found for {}: {names}.", quoted(asked))
}

fn nothing_found(not_found: &[&str], where_to_look: &str) -> String {
    let mut names: Vec<_> = not_found.iter().take(NAMES).map(|n| quoted(n)).collect();
    match not_found.len() - names.len() {
        0 => {}
        1 => names.push("1 other".into()),
        more => names.push(format!("{more} others")),
    }
    let names = names.join(" or ");
    let them = if not_found.len() == 1 { "it" } else { "them" };
    format!(
        "Nothing found for {names}. Try plainer words, or look through {where_to_look}. If you do without {them}, \
         tell the person you didn't find {them}."
    )
}

/// All there is by name, a line for each heading.
fn names_of_all(song: &Records, things: &Things) -> String {
    let mut text = "All there is, by name. `find` without `for` says what each does.\n".to_string();
    for (is, heading, _) in HEADINGS {
        let some = things.all.iter();
        let some: Vec<_> = some
            .filter(|item| item.is == is && !item.is_hidden)
            .collect();
        if some.is_empty() {
            continue;
        }
        let short = heading.split(['.', ':']).next().unwrap_or(heading);
        let mut line = format!("{short}: ");
        let mut length = 0;
        for (n, item) in some.iter().enumerate() {
            let name = name_of(song, item);
            length += name.chars().count() + 2;
            if length > NAMES_LONG && n > 0 {
                let _ = write!(line, " and {} more", some.len() - n);
                break;
            }
            if n > 0 {
                line += ", ";
            }
            line += &name;
        }
        let _ = writeln!(text, "{line}");
    }
    text + GIVE_A_NAME
}

/// The best few, in a line each.
fn by_words(song: &Records, ready: &[Sound], asked: &str, items: &[&Item]) -> String {
    let mut text = format!("Found for {}:\n", quoted(asked));
    for item in items.iter().take(LINES) {
        text += line(song, ready, item, true).trim_end();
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

/// What to ask for it by.
fn name_of(song: &Records, item: &Item) -> String {
    match item.record {
        Some(id) => Reading::of(song).short(id),
        // As an edit has it.
        None if matches!(item.is, Is::NoteTool | Is::Sound) => item.name.clone(),
        None if item.is == Is::SavedRack => crate::saved::called(&item.name),
        None => item.id.clone(),
    }
}

/// `says_what` is whether it says what sort of thing it is, where no heading does. A sound always says whether it's a drum
/// or an instrument.
fn line(song: &Records, ready: &[Sound], item: &Item, says_what: bool) -> String {
    let name = name_of(song, item);
    if let Some(one) = sound(ready, item) {
        let (alone, track) = on_a_track(song, one);
        let kinds = made_of(&alone, track);
        return format!(
            "  {name}, {}: {} Made of {}, all yours to change\n",
            sort_of(one),
            one.about,
            and(&kinds)
        );
    }
    let what = match says_what {
        true => format!(", {}", called(item.is)),
        false => String::new(),
    };
    format!("  {name}{what}: {}\n", about(song, item))
}

/// The sound that this is about.
fn sound<'a>(ready: &'a [Sound], item: &Item) -> Option<&'a Sound> {
    let found = ready.iter().find(|one| one.id == item.id);
    found.filter(|_| item.is == Is::Sound)
}

fn sort_of(sound: &Sound) -> &'static str {
    match sound.sort {
        SoundSort::Instrument => "an instrument",
        SoundSort::Drum => "a drum",
    }
}

/// A song with one new track that has the sound on it, and that track, for reading what it's made of.
fn on_a_track(song: &Records, sound: &Sound) -> (Records, Id) {
    let mut alone = Song::new(song.nodes().clone());
    let mut draft = alone.draft();
    let track = draft.add_track(song::AddTrack {
        name: sound.name.clone(),
        ..Default::default()
    });
    let track = track.expect("a new song takes a track");
    // A new song has taken it already, when it was read.
    let _ = draft.put_sound(sound, track);
    (draft.records().clone(), track)
}

/// The nodes that a sound brought: on that track, in its boxes too, and not the track's own.
fn brought(records: &Records, track: Id) -> impl Iterator<Item = Id> {
    let all = records.of(Kind::Node).map(|(id, _)| id);
    all.filter(move |id| {
        let is_own = records
            .get(*id)
            .is_some_and(|node| node.get("own").is_some());
        !is_own && track_of(records, *id) == Some(track)
    })
}

/// Each kind of node in it once, by the id that `find` takes: sources, then effects, then controls. The boxes that
/// hold them aren't said.
fn made_of(records: &Records, track: Id) -> Vec<&str> {
    let kinds = brought(records, track).filter_map(|id| crate::about::info(records, id));
    let mut kinds: Vec<_> = kinds.filter(|info| !info.holds_nodes).collect();
    kinds.sort_by_key(|info| match role(info) {
        Role::Source => 0,
        Role::Effect => 1,
        Role::Control => 2,
    });
    let mut said: Vec<&str> = vec![];
    for info in kinds {
        if !said.contains(&info.id) {
            said.push(info.id);
        }
    }
    said
}

/// `noise, filter and envelope`.
fn and(all: &[&str]) -> String {
    match all {
        [] => "nothing".into(),
        [one] => (*one).into(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// What it is, how to add it, and what's on the track it makes.
fn sound_in_full(song: &Records, sound: &Sound) -> String {
    let (records, track) = on_a_track(song, sound);
    let mut text = format!(
        "{}, {}. {}\nAdd it with {}, all yours to change. On the track:\n",
        sound.name,
        sort_of(sound),
        sound.about,
        step_for(sound)
    );
    let mut holders: Vec<Id> = brought(&records, track)
        .filter(|id| crate::about::info(&records, *id).is_some_and(|info| info.holds_nodes))
        .collect();
    holders.sort();
    let called = |id: Id| {
        let kind = crate::about::info(&records, id).map_or("", |info| info.id);
        format!("{} ({kind})", records.name(id).unwrap_or_default())
    };
    let outside = brought(&records, track).filter(|id| {
        let owner = records.get(*id).and_then(Record::owner);
        !holders.contains(id) && !owner.is_some_and(|owner| holders.contains(&owner))
    });
    let outside: Vec<String> = outside.map(called).collect();
    for holder in &holders {
        let held = brought(&records, track)
            .filter(|id| records.get(*id).and_then(Record::owner) == Some(*holder));
        let held: Vec<String> = held.map(called).collect();
        let _ = writeln!(text, "  {}, holding {}", called(*holder), held.join(", "));
    }
    if !outside.is_empty() {
        let _ = writeln!(text, "  {}", outside.join(", "));
    }
    text
}

fn step_for(sound: &Sound) -> String {
    format!(
        "{{\"add\": \"track\", \"sound\": {}}}",
        Value::from(sound.name.as_str())
    )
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
    let in_song = song.nodes().get(node.id);
    for setting in &node.settings {
        let line = setting_line("  ", setting);
        let by = in_song.and_then(|node| node.setting(setting.id));
        let by = by.and_then(by_in_another_unit);
        match by {
            Some(by) => text += &format!("{} \"by\": \"{by}\".\n", line.trim_end()),
            None => text += &line,
        }
    }
    if let Some(list) = &node.list {
        let one = match list.each.iter().any(|setting| setting.id == "pan") {
            true => "\"i12.pan\": \"-20\"",
            false => "\"i12.note\": \"D2\"",
        };
        let _ = writeln!(
            text,
            "  {}, a list. {} Set the whole list at once. To change only some of it, set an entry's own values by the id \
             `look` shows: {{\"set\": {{{one}}}}}. Each entry has:",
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
        shown,
        range,
        start,
        help,
        fast,
        ..
    } = setting;
    // Anything that moves settings can move the others as well.
    let fast = if *fast { " A sound can move it." } else { "" };
    let shown = shown.map_or(String::new(), |name| format!(" (\"{name}\" in the window)"));
    format!("{space}{id}{shown}: {range}. {start}. {help}{fast}\n")
}

/// Everything that can be used, after `first` and in this many characters: a line each, but the pages of help have only
/// their names, on one line, unless `pages_in_lines`.
fn list(
    song: &Records,
    ready: &[Sound],
    things: &Things,
    first: String,
    room: usize,
    pages_in_lines: bool,
) -> String {
    let mut text = first;
    let mut length = text.chars().count();
    for (is, heading, _) in HEADINGS {
        let some = things.all.iter();
        let some: Vec<_> = some
            .filter(|item| item.is == is && !item.is_hidden)
            .collect();
        if some.is_empty() {
            continue;
        }
        let mut heading = heading.to_string();
        // With one of them in the example.
        if is == Is::Sound
            && let Some(one) = some.first().and_then(|item| sound(ready, item))
        {
            let _ = write!(heading, " {}", step_for(one));
        }
        let _ = writeln!(text, "{heading}");
        length += heading.chars().count() + 1;
        let lines: Vec<String> = match is == Is::Help && !pages_in_lines {
            true => {
                let names: Vec<_> = some.iter().map(|item| item.id.as_str()).collect();
                vec![format!("  {}\n", names.join(", "))]
            }
            false => some
                .iter()
                .map(|item| line(song, ready, item, false))
                .collect(),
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
        let text = find(song, &[], fields.as_object().unwrap()).unwrap();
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
  cutoff: 20 Hz to 20 kHz. Starts at 1 kHz. Where it starts to act. A sound can move it. \"by\": \"+12 st\".
  resonance: 0 % to 100 %. Starts at 10 %. How much it rings at the cutoff. At 10 % there's no peak yet. A sound can move it.";
        let saw = "saw, a source. A bright, buzzing tone at the pitch of the note. With several voices it's thick and wide.
It plays notes, so it goes in a Notes box (notes).
  tune: -48 st to +48 st. Starts at 0 st. Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents. A sound can move it.
  level: off to 6 dB. Starts at -6 dB. How loud it is. A sound can move it.
  copies (\"Voices\" in the window): 1 to 7. Starts at 1. How many saws play at once, slightly apart, for a thicker sound. It's also called unison, or a supersaw. Together they're about as loud as one.
  detune: 0 st to +1 st. Starts at +0.2 st. How far apart the voices are in pitch: the outermost are this far below and above the note. It needs 2 voices or more.
  spread: 0 % to 100 %. Starts at 70 %. How far the voices go to the left and right. At 0 % they're all in the middle. It needs 2 voices or more. With just 2, the further apart they go, the less they wobble against each other.";
        // Any node's description may have these words, so what else was found is looked at by itself.
        let without_also = |asked: &[&str]| -> String {
            let text = said(asked);
            let lines = text.split_inclusive('\n');
            lines
                .filter(|line| !line.starts_with("Also found"))
                .collect()
        };
        assert_eq!(
            without_also(&["filter", "saw"]),
            format!("{filter}\n\n{saw}")
        );
        let after = format!("{filter}\nAlso found for \"filter\": ");
        assert!(said(&["filter"]).starts_with(&after));
        assert_eq!(without_also(&["SAW", " Saw "]), saw);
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
            sampler.contains("\n  samples, a list. Which sample"),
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
        let begins = "Nothing found for \"trombone\" or \"xylophone\". Try plainer words, or look through the list below. \
                      If you do without them, tell the person you didn't find them. ";
        assert_eq!(two, format!("{begins}{list}"));
        assert_eq!(said(&["", "  "]), list);
        assert_eq!(in_song(Made::new().song().records(), json!({})), list);
        // Next to something that was found, there are only names.
        let some = said(&["trombone", "filter"]);
        let begins = "Nothing found for \"trombone\". Try plainer words, or look through the names at the end. If you do \
                      without it, tell the person you didn't find it.\nfilter, an effect. ";
        assert!(some.starts_with(begins), "{some}");
        let (_, names) = some
            .split_once("\n\nAll there is, by name. `find` without `for` says what each does.\n")
            .unwrap();
        assert!(names.starts_with("Sources: fm, "), "{names}");
        assert!(names.ends_with(&format!("\n{GIVE_A_NAME}")), "{names}");
        assert!(
            ["Effects: ", "Controls: ", "Note tools: ", "Help: "]
                .iter()
                .all(|one| names.contains(&format!("\n{one}"))),
            "{names}"
        );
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

    /// Words that aren't in its name or its first line. One that only ends like it, such as "ungroup", doesn't count.
    #[test]
    fn the_page_about_racks_is_found_by_other_words() {
        for asked in ["group", "saved"] {
            let found = said(&[asked]);
            assert!(found.contains("rack, help"), "{asked}: {found}");
        }
    }

    #[test]
    fn whoever_wants_to_keep_the_song_as_it_is_finds_project() {
        let said = said(&["keep this as it is before I change a lot"]);
        let first: Vec<&str> = said.lines().skip(1).take(3).collect();
        let is_it = |line: &&str| line.starts_with("  project, help:");
        assert!(first.iter().any(is_it), "{said}");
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
            for one in &node.settings {
                let begins = match one.shown {
                    Some(name) => format!("\n  {} (\"{name}\" in the window): ", one.id),
                    None => format!("\n  {}: ", one.id),
                };
                assert!(text.contains(&begins), "{text}");
            }
            assert!(!text.contains("Cut here") && text.chars().count() < MOST);
        }
        assert!(said(&["in"]).contains("Every track has one already."));
        for some in ids.chunks(SEARCHES) {
            let together = said(some);
            // Whatever isn't whole in it has its line, and is named at the end.
            let (whole, rest) = together
                .rsplit_once("\nCut short: ")
                .unwrap_or((&together, ""));
            let rest = rest
                .strip_suffix(". Ask for those again, a few at a time.")
                .unwrap_or(rest);
            for node in all.iter().filter(|node| some.contains(&node.id)) {
                let is_in = whole.contains(node.about);
                let named = rest.split(", ").any(|id| id == node.id);
                assert!(
                    whole.contains(&format!("{}, ", node.id)),
                    "{}: {together}",
                    node.id
                );
                // A line in short says what it does too.
                assert!(is_in && (named || whole.contains(node.id)), "{}", node.id);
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
                "\"no9\" or 3 others. Try plainer words, or look through the names at the end. If you do without them, \
                 tell the person you didn't find them."
            ),
            "{text}"
        );
        assert!(!text.contains("[]"), "{text}");
    }

    #[test]
    fn what_doesnt_fit_has_a_line_and_is_named() {
        let part = |ask: &str, long| Part {
            ask: ask.into(),
            text: "x".repeat(long),
            short: format!("{ask} in short."),
        };
        let parts = vec![
            part("one", 3_000),
            part("two", 3_000),
            part("three", 3_000),
            part("four", 5),
        ];
        let text = cut(String::new(), parts, "Last.".into());
        // What comes later and fits is whole.
        let ends = "\nthree in short.\nxxxxx\nLast.\nCut short: three. Ask for those again, a few at a time.";
        assert!(text.ends_with(ends), "{text}");
        let many = (0..20).map(|_| part("a12", ROOM / 2)).collect();
        let text = cut(String::new(), many, String::new());
        assert_eq!(text.matches("a12 in short.").count(), 19);
        assert!(text.chars().count() < MOST);
    }

    /// An agent asked for these, and most got no answer.
    #[test]
    fn every_word_gets_at_least_a_line() {
        let asked = [
            "bubbling water",
            "random pitch",
            "random",
            "sine tone",
            "filter",
            "reverb",
            "envelope",
            "lfo",
            "noise",
        ];
        let text = said(&asked);
        let (body, cut_short) = text.split_once("\nCut short: ").unwrap_or((&text, ""));
        let things = Made::new();
        let things = Things::of(things.song().records());
        for word in &asked[1..] {
            let found = things.search(word);
            let has_line = match found.items.first() {
                None => body.contains(&format!("{word:?}")),
                Some(item) if found.is_exact => body.contains(&format!("{}, ", item.id)),
                Some(_) => body.contains(&format!("Found for {word:?}")),
            };
            assert!(has_line, "{word}: {text}");
        }
        // What's named at the end is what isn't there whole.
        for node in Found::every_node() {
            if asked.contains(&node.id) {
                let is_whole =
                    body.contains(&format!("{}, {}. ", node.id, called(Is::Node(node.sort))));
                let named = cut_short.split([',', '.']).any(|one| one.trim() == node.id);
                assert!(is_whole != named, "{}: {text}", node.id);
            }
        }
    }

    #[test]
    fn twenty_long_answers_among_hundreds_of_samples_all_get_a_line() {
        let mut made = Made::new();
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
        let all = Found::every_node();
        let ids = all
            .iter()
            .filter(|node| can_be_added(node))
            .map(|node| node.id);
        let mut names: Vec<_> = ids.take(SEARCHES - 1).collect();
        names.push("trombone");
        let text = in_song(made.song().records(), json!({"for": names}));
        assert!(
            text.starts_with("Nothing found for \"trombone\". "),
            "{text}"
        );
        for name in &names[..names.len() - 1] {
            assert!(text.contains(&format!("\n{name}, ")), "{name}: {text}");
        }
        assert!(
            text.contains(" and ") && text.contains("\nSamples in this song: Rain 0"),
            "{text}"
        );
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
        // What there is comes after it, for the one that wasn't found.
        let then = format!("{vibrato}\nAll there is, by name. ");
        assert!(two.contains(&then), "{two}");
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
            (&["recording"], &["sampler", "grains"]),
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
            "Found for \"breaks\":\n  Old break ({old}), a sample: 2 s, 8 slices\n  record, help: Record bars of the song or a row of the grid, cut the recording into slices, and play them\n  sound file, help: Bring a sound file from the Mac into the song, to play it or chop it\n{GIVE_A_NAME}"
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
        let text = in_song(song, json!({}));
        let more = text.split_once("\n  and ").unwrap().1;
        let (more, _) = more
            .split_once(" more. Search for one by its name")
            .unwrap();
        let shown = text.lines().filter(|line| line.ends_with("): 1 s")).count();
        assert_eq!(shown + more.parse::<usize>().unwrap(), 400);
        // What's asked for besides the list comes first, and the list has names only.
        let text = in_song(song, json!({"for": ["", "saw"]}));
        assert!(text.starts_with("saw, a source. "), "{text}");
        let (_, samples) = text.split_once("\nSamples in this song: ").unwrap();
        let (line, _) = samples.split_once('\n').unwrap();
        let (shown, more) = line.split_once(" and ").unwrap();
        let more = more.strip_suffix(" more").unwrap();
        assert_eq!(
            shown.split(", ").count() + more.parse::<usize>().unwrap(),
            400
        );
    }

    #[test]
    fn too_much_at_once_is_refused() {
        let refused = |names: Vec<String>| {
            let fields = json!({"for": names});
            let made = Made::new();
            find(made.song().records(), &[], fields.as_object().unwrap())
                .map_err(|no| no.to_string())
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
            ("pitch bend", "curve"),
            ("how do I automate a filter", "curve"),
            ("how do I fade a track in", "curve"),
            ("undo an older edit", "undo"),
            ("why is my track silent", "hear"),
            ("how do I change the tempo", "set"),
            ("slow down", "tempo live"),
            ("speed up", "tempo live"),
            ("faster", "tempo live"),
            ("bpm", "tempo live"),
            ("slow down over four bars", "add tempo"),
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
        assert!(
            all.contains("\n  about, add bars, add clip, add macro, add node, "),
            "{all}"
        );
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
        // Other nodes' descriptions may say "kick" too. Only a full line can have left the page out.
        let kick = last("kick");
        let names = kick.strip_prefix("Also found for \"kick\": ").unwrap();
        let names: Vec<_> = names.trim_end_matches('.').split(", ").collect();
        assert!(names.contains(&"trigger") || names.len() == ALSO, "{kick}");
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
        // Not in the song, and never in the list of all there is.
        kinds.push(folders::KIND);
        let tools = crate::words::tools().as_array().unwrap();
        let find = tools.iter().find(|tool| tool["name"] == "find").unwrap();
        let kind = &find["inputSchema"]["properties"]["kind"];
        assert_eq!(kind["enum"], json!(kinds));
    }

    #[test]
    fn ready_made_sounds_are_listed_found_and_read_whole() {
        let ready = [crate::test_song::ready("Thud")];
        let made = Made::new();
        let ask = |fields: Value| {
            find(made.song().records(), &ready, fields.as_object().unwrap()).unwrap()
        };
        let line = "Thud, a drum: A low hit. Made of saw and filter, all yours to change";
        let heading =
            "Ready-made sounds. Each is a whole track: {\"add\": \"track\", \"sound\": \"Thud\"}";
        for all in [ask(json!({})), ask(json!({"kind": "sound"}))] {
            assert!(all.contains(&format!("{heading}\n  {line}")), "{all}");
        }
        let by_words = ask(json!({"for": ["boom"]}));
        assert!(by_words.contains(line), "{by_words}");
        let full = ask(json!({"for": ["thud"]}));
        assert_eq!(
            full,
            "Thud, a drum. A low hit.\nAdd it with {\"add\": \"track\", \"sound\": \"Thud\"}, all yours to change. On the track:\n  \
             Thud (notes), holding Skin (saw), Low (filter)"
        );
    }
}
