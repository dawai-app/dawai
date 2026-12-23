//! `find`: looks up the nodes and the note tools there are. All it says comes from what they say about themselves, so a
//! new one turns up by itself. Searching by any words, and other things than nodes, are #43.
use crate::{MOST, Refusal};
use serde_json::{Map, Value};
use stage::{About, AboutSetting, AboutTool, Added, Found, Sort};
use std::fmt::Write;

/// The longest name that's repeated back, and how many of them.
const NAME: usize = 40;
const NAMES: usize = 10;

pub fn find(fields: &Map<String, Value>) -> Result<String, Refusal> {
    let names = fields["for"].as_array().into_iter().flatten();
    let names: Vec<&str> = names.filter_map(Value::as_str).collect();
    let all = Found::every_node();
    // The one that notes play in, by the name and the id it has.
    let holds = all.iter().find(|node| node.holds_nodes);
    let holds = holds.map_or((String::new(), ""), |node| (node.name.to_string(), node.id));
    let found = stage::find(&names);
    let tools = Found::every_tool();
    let mut parts: Vec<(&str, String)> = vec![];
    // First, so that it's never cut away.
    if names.is_empty() || !found.not_found.is_empty() {
        parts.push(("[]", list(&found.not_found, &all, &tools)));
    }
    let nodes = found.nodes.iter();
    parts.extend(nodes.map(|node| (node.id, in_full(node, &holds))));
    let tools = found.tools.iter();
    parts.extend(tools.map(|tool| (tool.name.as_str(), tool_in_full(tool))));
    Ok(cut(parts))
}

/// As many as fit, whole, and which don't.
fn cut(parts: Vec<(&str, String)>) -> String {
    // Room for the last line.
    let most = MOST - 500;
    let (mut text, mut left_out) = (String::new(), vec![]);
    for (name, part) in parts {
        let long = text.chars().count() + part.chars().count();
        if left_out.is_empty() && (long < most || text.is_empty()) {
            if !text.is_empty() {
                text.push('\n');
            }
            text += &part;
        } else {
            left_out.push(name);
        }
    }
    if !left_out.is_empty() {
        let _ = write!(text, "\nCut here. Ask again for: {}.", left_out.join(", "));
    }
    text.trim_end().into()
}

/// `holds` is the name and the id of the node that others go in.
fn in_full(node: &About, (holds, id): &(String, &str)) -> String {
    let sort = match node.sort {
        Sort::Source => "a source",
        Sort::Effect => "an effect",
        Sort::Control => "a control",
    };
    let mut text = format!("{}, {sort}. {}\n", node.id, node.about);
    match node.added {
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
        text += &line("  ", setting);
    }
    if let Some(list) = &node.list {
        let _ = writeln!(
            text,
            "  {}, a list. {} Set the whole list at once. Each entry has:",
            list.id, list.help
        );
        for setting in &list.each {
            text += &line("    ", setting);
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
        let line = line("  ", setting);
        match main == Some(setting.id) {
            true => text += &format!("{} This is the \"amount\".\n", line.trim_end()),
            false => text += &line,
        }
    }
    text
}

fn line(space: &str, setting: &AboutSetting) -> String {
    let AboutSetting {
        id,
        range,
        start,
        help,
        fast,
    } = setting;
    // Anything that moves settings can move the others as well.
    let fast = if *fast { " A sound can move it." } else { "" };
    format!("{space}{id}: {range}. {start}. {help}{fast}\n")
}

fn can_be_added(node: &About) -> bool {
    matches!(node.added, Added::ByAnyone | Added::ToTheSong)
}

/// Every node that can be added and every note tool, in a line each.
fn list(not_found: &[String], all: &[About], tools: &[AboutTool]) -> String {
    let mut text = String::new();
    if !not_found.is_empty() {
        let short = |name: &String| format!("{:?}", name.chars().take(NAME).collect::<String>());
        let mut names: Vec<_> = not_found.iter().take(NAMES).map(short).collect();
        match not_found.len() - names.len() {
            0 => {}
            1 => names.push("1 other".into()),
            more => names.push(format!("{more} others")),
        }
        let _ = writeln!(
            text,
            "There's no node or note tool called {}. Those are all that find knows so far.",
            names.join(" or ")
        );
    }
    text += "Give a name to see its settings.\n";
    for (sort, title) in [
        (Sort::Source, "Sources:"),
        (Sort::Effect, "Effects:"),
        (
            Sort::Control,
            "Controls. Each moves the settings it's connected to:",
        ),
    ] {
        let mut some = all
            .iter()
            .filter(|node| node.sort == sort && can_be_added(node))
            .peekable();
        if some.peek().is_some() {
            let _ = writeln!(text, "{title}");
        }
        for node in some {
            let _ = writeln!(text, "  {}: {}", node.id, node.about);
        }
    }
    if !tools.is_empty() {
        text += "Note tools. Each changes the notes of a clip:\n";
    }
    for tool in tools {
        let _ = writeln!(text, "  {}: {}", tool.name, tool.about);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use nodes as _;
    use serde_json::json;

    fn said(names: &[&str]) -> String {
        let fields = json!({"for": names});
        find(fields.as_object().unwrap()).unwrap()
    }

    #[test]
    fn a_node_by_its_id_or_its_name() {
        let filter = "filter, an effect. Takes away the highs or the lows, and can ring at the edge.
  kind: Low, Band or High. Starts at Low. What it lets through.
  cutoff: 20 Hz to 20 kHz. Starts at 1 kHz. Where it starts to act. A sound can move it.
  resonance: 0 % to 100 %. Starts at 10 %. How much it rings at the cutoff. At 10 % there's no peak yet. A sound can move it.";
        let saw = "saw, a source. A bright, buzzing tone at the pitch of the note.
It plays notes, so it goes in a Notes box (notes).
  tune: -48 st to +48 st. Starts at 0 st. Moves the pitch away from the note. A sound can move it.
  level: off to 6 dB. Starts at -6 dB. How loud it is. A sound can move it.";
        assert_eq!(said(&["filter", "saw"]), format!("{filter}\n\n{saw}"));
        assert_eq!(said(&["SAW", " Saw "]), saw);
        assert_eq!(said(&["Notes box"]), said(&["NOTES"]));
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
            list.starts_with("Give a name to see its settings.\nSources:\n  "),
            "{list}"
        );
        let two = said(&["reverb", "delay"]);
        let begins = "There's no node or note tool called \"reverb\" or \"delay\". Those are all that find knows so far.\n";
        assert_eq!(two, format!("{begins}{list}"));
        assert_eq!(said(&["saw", "reverb"]).matches("Sources:").count(), 1);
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
        let all = Found::every_tool();
        let all: Vec<_> = all
            .iter()
            .map(|t| format!("  {}: {}", t.name, t.about))
            .collect();
        assert_eq!(listed, all.join("\n"));
        assert!(all.contains(&"  transpose: Moves notes up or down.".to_string()));
        // Both kinds at once, the nodes first.
        let both = said(&["transpose", "saw"]);
        assert!(
            both.starts_with("saw, a source. ") && both.ends_with(transpose),
            "{both}"
        );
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
        let everything = said(&ids);
        assert!(everything.chars().count() < MOST);
        // Whatever isn't in it is named.
        let (whole, rest) = everything
            .rsplit_once("Cut here. Ask again for: ")
            .unwrap_or((&everything, ""));
        for node in &all {
            let is_in = whole.contains(node.about);
            let named = rest
                .trim_end_matches('.')
                .split(", ")
                .any(|id| id == node.id);
            assert!(is_in != named, "{}", node.id);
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
        node.takes_notes = false;
        let text = in_full(&node, &holds);
        let says = "\nIt sounds all the time. Inside a Notes box, it sounds with each note.\n";
        assert!(
            text.contains(says) && !text.contains("It plays notes"),
            "{text}"
        );
        // One that never goes in a box doesn't sound with its notes.
        node.runs_once = true;
        let text = in_full(&node, &holds);
        assert!(
            text.contains("\nIt sounds all the time.\nIt can't go in a Notes box.\n"),
            "{text}"
        );
        node.runs_once = false;
        node.sort = Sort::Control;
        let text = in_full(&node, &holds);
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
        let mut names: Vec<_> = all.iter().map(|node| node.id).collect();
        let wrong: Vec<_> = (0..13).map(|n| format!("no{n}")).collect();
        names.extend(wrong.iter().map(String::as_str));
        let text = said(&names);
        assert!(
            text.starts_with("There's no node or note tool called \"no0\" or \"no1\""),
            "{text}"
        );
        assert!(text.contains("\"no9\" or 3 others. Those are"), "{text}");
        assert!(!text.contains("[]"), "{text}");
    }

    #[test]
    fn what_doesnt_fit_is_named() {
        let part = |name| (name, "x".repeat(3_000));
        let text = cut(vec![
            part("one"),
            part("two"),
            part("three"),
            ("four", "short".into()),
        ]);
        assert!(text.ends_with("\nCut here. Ask again for: three, four."));
        assert!(text.chars().count() < MOST);
    }
}
