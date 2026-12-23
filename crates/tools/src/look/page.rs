//! A reply that never gets too long. It's cut at a whole item, and then says what's missing and which call shows it.
use crate::about::counted;
use crate::seen::Shown;
use song::Id;

/// The most characters in a reply.
pub const LONGEST: usize = 8_000;
/// Kept free for saying what's missing.
const FOR_THE_REST: usize = 1_300;
/// How long the list of names in that can get.
const MOST_NAMES: usize = 900;

/// One thing in full: a line about it, and then a line for each thing in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    /// What `at` calls it.
    pub name: String,
    pub head: String,
    /// The records its first line shows in full.
    pub shows: Vec<Id>,
    /// Or only this field of a record.
    pub shows_field: Option<(Id, String)>,
    pub lines: Vec<Line>,
    /// What a line is, such as a note.
    pub noun: Option<&'static str>,
    /// The number of its last bar, for asking for the rest of it.
    pub last_bar: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub shows: Vec<Id>,
    pub rest: Rest,
}

/// How to ask for a line that didn't fit.
#[derive(Clone, Debug, PartialEq)]
pub enum Rest {
    /// The same thing, from this bar on.
    FromBar(i64),
    /// By a name of its own.
    Named(String),
    /// There's no way to.
    Lost,
}

/// What fits, and what that shows.
pub fn fit(blocks: &[Block]) -> (String, Shown) {
    fit_in(blocks, LONGEST)
}

/// The same in a reply that has something else in it too. `most` has to leave room for a few names.
pub fn fit_in(blocks: &[Block], most: usize) -> (String, Shown) {
    let whole = write(blocks, most);
    if whole.missing.is_empty() {
        return (whole.text, whole.shows);
    }
    let cut = write(blocks, most - FOR_THE_REST);
    let mut text = cut.text;
    text.push_str("\n\nCut here, because this is too long for one reply. ");
    text.push_str(&cut.missing);
    (text, cut.shows)
}

struct Written {
    text: String,
    shows: Shown,
    /// Nothing if all of it fits.
    missing: String,
}

fn write(blocks: &[Block], most: usize) -> Written {
    let mut text = String::new();
    let mut shows = Shown::default();
    let mut length = 0;
    let mut add = |line: &str, ids: &[Id], between: &str| {
        let more = between.chars().count() + line.chars().count();
        let fits = length + more <= most;
        if fits {
            length += more;
            text.push_str(between);
            text.push_str(line);
            shows.records.extend(ids);
        }
        fits
    };
    let mut missing = String::new();
    let mut fields = vec![];
    for (n, block) in blocks.iter().enumerate() {
        let between = match n {
            0 => "",
            // What has lines of its own stands apart.
            _ if block.lines.is_empty() && blocks[n - 1].lines.is_empty() => "\n",
            _ => "\n\n",
        };
        if !add(&block.head, &block.shows, between) {
            missing = the_rest(None, &blocks[n..]);
            break;
        }
        fields.extend(block.shows_field.clone());
        let lines = &block.lines;
        let left = lines
            .iter()
            .position(|line| !add(&line.text, &line.shows, "\n"));
        if let Some(left) = left {
            missing = the_rest(Some((block, left)), &blocks[n + 1..]);
            break;
        }
    }
    shows.fields = fields;
    Written {
        text,
        shows,
        missing,
    }
}

/// `Still to read: 12 more notes of Bass@17 with look {"at": ["Bass@17"], "bars": "5-8"}.`
fn the_rest(cut: Option<(&Block, usize)>, blocks: &[Block]) -> String {
    let mut parts = vec![];
    if let Some((block, left)) = cut {
        let lines = &block.lines[left..];
        let what = format!(
            "{} of {}",
            counted(
                lines.len(),
                &format!("more {}", block.noun.unwrap_or("line"))
            ),
            block.name
        );
        parts.push(match &lines[0].rest {
            Rest::FromBar(bar) => {
                let name = quoted(&block.name);
                let last = block.last_bar.max(*bar);
                format!("{what}, with look {{\"at\": [{name}], \"bars\": \"{bar}-{last}\"}}")
            }
            Rest::Lost => format!("{what}, which look can't show yet"),
            Rest::Named(_) => {
                let names = lines.iter().filter_map(|line| match &line.rest {
                    Rest::Named(name) => Some(name.as_str()),
                    _ => None,
                });
                format!("{what}, with {}", call(names))
            }
        });
    }
    if !blocks.is_empty() {
        let what = counted(blocks.len(), "more thing");
        let names = blocks.iter().map(|block| block.name.as_str());
        parts.push(format!("{what}, with {}", call(names)));
    }
    format!("Still to read: {}.", parts.join("; and "))
}

/// `look {"at": ["Bass", "Drums"]}`, and how many more there are if that would be too long itself.
fn call<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<String> = names.map(quoted).collect();
    let mut length = 0;
    let fits = names.iter().take_while(|name| {
        length += name.chars().count() + 2;
        length <= MOST_NAMES
    });
    let some = fits.count().max(1);
    let more = match names.len() - some {
        0 => String::new(),
        more => format!(" and then the {more} after those"),
    };
    format!("look {{\"at\": [{}]}}{more}", names[..some].join(", "))
}

/// As JSON has it. A name in a call is on one line, so this is all it takes.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}
