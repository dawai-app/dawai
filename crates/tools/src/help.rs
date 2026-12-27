//! The pages of help that `find` gives, one file each in `help/`. The file's name is the page's, with `-` for a space. Its
//! first line says what it's about, the one after `also: ` has more words to find it by, and the page follows an empty
//! line. **A new page needs a line in `FILES`.** A check runs every example: `crates/dawai/tests/edits/help.rs`.

/// Each file's name, and all that's in it.
const FILES: [(&str, &str); 41] = [
    ("about", include_str!("help/about.txt")),
    ("add-bars", include_str!("help/add-bars.txt")),
    ("add-clip", include_str!("help/add-clip.txt")),
    ("add-macro", include_str!("help/add-macro.txt")),
    ("add-node", include_str!("help/add-node.txt")),
    ("add-player", include_str!("help/add-player.txt")),
    ("add-row", include_str!("help/add-row.txt")),
    ("add-section", include_str!("help/add-section.txt")),
    ("add-tempo", include_str!("help/add-tempo.txt")),
    ("add-track", include_str!("help/add-track.txt")),
    ("clear", include_str!("help/clear.txt")),
    ("connect", include_str!("help/connect.txt")),
    ("copy", include_str!("help/copy.txt")),
    ("cue", include_str!("help/cue.txt")),
    ("curve", include_str!("help/curve.txt")),
    ("double", include_str!("help/double.txt")),
    ("drums", include_str!("help/drums.txt")),
    ("edit", include_str!("help/edit.txt")),
    ("fast-modulation", include_str!("help/fast-modulation.txt")),
    ("find", include_str!("help/find.txt")),
    ("hear", include_str!("help/hear.txt")),
    ("keep", include_str!("help/keep.txt")),
    ("look", include_str!("help/look.txt")),
    ("loudness", include_str!("help/loudness.txt")),
    ("private-try", include_str!("help/private-try.txt")),
    ("project", include_str!("help/project.txt")),
    ("rack", include_str!("help/rack.txt")),
    ("ramp", include_str!("help/ramp.txt")),
    ("record", include_str!("help/record.txt")),
    ("remove", include_str!("help/remove.txt")),
    (
        "repeat-some-notes",
        include_str!("help/repeat-some-notes.txt"),
    ),
    ("send", include_str!("help/send.txt")),
    ("set", include_str!("help/set.txt")),
    ("shape", include_str!("help/shape.txt")),
    ("sound-file", include_str!("help/sound-file.txt")),
    ("swap", include_str!("help/swap.txt")),
    ("tempo-live", include_str!("help/tempo-live.txt")),
    ("trigger", include_str!("help/trigger.txt")),
    ("undo", include_str!("help/undo.txt")),
    ("vary-the-notes", include_str!("help/vary-the-notes.txt")),
    ("write-notes", include_str!("help/write-notes.txt")),
];

/// One page of help.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub name: String,
    pub about: &'static str,
    /// More words to find it by, which nobody reads.
    pub also: &'static str,
    pub text: &'static str,
}

/// Something in a page that can be tried.
#[derive(Clone, Debug, PartialEq)]
pub enum Example {
    /// The steps of one `edit`: lines that are right under each other.
    Edit(Vec<String>),
    /// A whole call: a tool's name, and what it's passed.
    Call { tool: &'static str, fields: String },
}

pub fn pages() -> impl Iterator<Item = Page> {
    FILES.into_iter().map(|(file, all)| {
        let (about, rest) = all.split_once('\n').unwrap_or((all, ""));
        let (also, text) = rest.split_once('\n').unwrap_or((rest, ""));
        Page {
            name: file.replace('-', " "),
            about,
            also: also.strip_prefix("also: ").unwrap_or_default(),
            text: text.trim(),
        }
    })
}

impl Page {
    /// Its examples, in order. A line that begins with `{` is a step, and one that begins with a tool's name and ` {` is
    /// a whole call. What stands in the middle of a sentence is neither.
    pub fn examples(&self) -> Vec<Example> {
        let mut examples: Vec<Example> = vec![];
        let mut goes_on = false;
        for line in self.text.lines() {
            let is_step = line.starts_with('{');
            if is_step {
                match examples.last_mut() {
                    Some(Example::Edit(steps)) if goes_on => steps.push(line.into()),
                    _ => examples.push(Example::Edit(vec![line.into()])),
                }
            } else if let Some((tool, fields)) = line.split_once(' ')
                && fields.starts_with('{')
                && let Some((tool, _)) = crate::TOOLS.iter().find(|(name, _)| *name == tool)
            {
                let fields = fields.into();
                examples.push(Example::Call { tool, fields });
            }
            goes_on = is_step;
        }
        examples
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nodes as _;
    use serde_json::{Map, Value};

    #[test]
    fn every_file_and_every_tool_has_a_page() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/help");
        let mut files: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        let listed: Vec<String> = FILES
            .iter()
            .map(|(name, _)| format!("{name}.txt"))
            .collect();
        assert_eq!(files, listed);
        for (tool, _) in crate::TOOLS {
            assert!(pages().any(|page| page.name == tool), "{tool} has no page");
        }
        for page in pages() {
            assert!(
                !page.also.is_empty() && !page.text.is_empty(),
                "{}",
                page.name
            );
        }
    }

    /// Or a node's exact name would bring a page with it each time.
    #[test]
    fn no_page_is_called_what_a_node_is() {
        let made = crate::test_song::Made::new();
        let song = stage::Things::of(made.song().records());
        for page in pages() {
            let found = song.search(&page.name);
            assert!(!found.is_exact, "{}", page.name);
        }
    }

    /// The tools themselves don't mind a field they don't know, but whoever an agent talks to does.
    #[test]
    fn every_call_has_fields_the_tool_takes() {
        for page in pages() {
            for example in page.examples() {
                let Example::Call { tool, fields } = example else {
                    continue;
                };
                let mut read: Map<String, Value> = serde_json::from_str(&fields)
                    .unwrap_or_else(|no| panic!("{}: {fields}: {no}", page.name));
                let checked = crate::words::check(tool, &mut read);
                checked.unwrap_or_else(|no| panic!("{}: {fields}: {no}", page.name));
            }
        }
    }
}
