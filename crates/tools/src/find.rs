//! `find`: looks up the nodes there are. All it says comes from what the nodes say about themselves, so a new one turns
//! up by itself. Searching by any words, and other things than nodes, are #43.
use crate::{MOST, Refusal};
use serde_json::{Map, Value};
use stage::{About, AboutSetting, Added, Found, Sort};
use std::fmt::Write;

/// The longest name that's repeated back, and how many of them.
const NAME: usize = 40;
const NAMES: usize = 10;

pub fn find(fields: &Map<String, Value>) -> Result<String, Refusal> {
    let names = fields["for"].as_array().into_iter().flatten();
    let names: Vec<&str> = names.filter_map(Value::as_str).collect();
    let all = Found::every_node();
    // The one that notes play in, by the name it has.
    let holds = all
        .iter()
        .find(|node| node.holds_nodes)
        .map_or("", |node| node.name);
    let found = stage::find(&names);
    let nodes = found
        .nodes
        .iter()
        .map(|node| (node.id, in_full(node, holds)));
    let mut parts: Vec<(&str, String)> = nodes.collect();
    if names.is_empty() || !found.not_found.is_empty() {
        parts.push(("[]", list(&found.not_found, &all)));
    }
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

fn in_full(node: &About, holds: &str) -> String {
    let sort = match node.sort {
        Sort::Source => "a source",
        Sort::Effect => "an effect",
        Sort::Control => "a control",
    };
    let mut text = format!("{}, {sort}. {}\n", node.id, node.about);
    match node.added {
        Added::ByAnyone => {}
        Added::WithItsTrack => text += "Every track has one already.\n",
        Added::WithASend => text += "It comes with a send.\n",
    }
    if node.takes_notes && !node.holds_nodes {
        let _ = writeln!(text, "It plays notes, so it goes in a {holds}.");
    }
    if node.runs_once && node.sort == Sort::Effect && node.added == Added::ByAnyone {
        let _ = writeln!(text, "It can't go in a {holds}.");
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

fn line(space: &str, setting: &AboutSetting) -> String {
    let AboutSetting {
        id,
        range,
        start,
        help,
    } = setting;
    format!("{space}{id}: {range}. {start}. {help}\n")
}

/// Every node that can be added, in a line each.
fn list(not_found: &[String], all: &[About]) -> String {
    let mut text = String::new();
    if !not_found.is_empty() {
        let short = |name: &String| format!("{:?}", name.chars().take(NAME).collect::<String>());
        let names: Vec<_> = not_found.iter().take(NAMES).map(short).collect();
        let _ = writeln!(
            text,
            "There's no node called {}. Nodes are all that find knows so far.",
            names.join(" or ")
        );
    }
    text += "Give a name to see its settings.\n";
    // Controls come with `connect` (#102): until then one can't do anything.
    for (sort, title) in [(Sort::Source, "Sources:"), (Sort::Effect, "Effects:")] {
        let mut some = all
            .iter()
            .filter(|node| node.sort == sort && node.added == Added::ByAnyone)
            .peekable();
        if some.peek().is_some() {
            let _ = writeln!(text, "{title}");
        }
        for node in some {
            let _ = writeln!(text, "  {}: {}", node.id, node.about);
        }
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
  cutoff: 20 Hz to 20 kHz. Starts at 1 kHz. Where it starts to act.
  resonance: 0 % to 100 %. Starts at 10 %. How much it rings at the cutoff. At 10 % there's no peak yet.";
        let saw = "saw, a source. A bright, buzzing tone at the pitch of the note.
It plays notes, so it goes in a Notes box.
  tune: -48 st to +48 st. Starts at 0 st. Moves the pitch away from the note.
  level: off to 6 dB. Starts at -6 dB. How loud it is.";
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
        let begins = "There's no node called \"reverb\" or \"delay\". Nodes are all that find knows so far.\n";
        assert_eq!(two, format!("{begins}{list}"));
        assert_eq!(said(&["saw", "reverb"]).matches("Sources:").count(), 1);
        for node in Found::every_node() {
            let listed = list.contains(&format!("\n  {}: ", node.id));
            let can = node.added == Added::ByAnyone && node.sort != Sort::Control;
            assert_eq!(listed, can, "{}", node.id);
        }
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
