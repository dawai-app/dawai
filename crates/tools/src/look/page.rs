//! A reply that never gets too long. It's cut at a whole item, and then says what's missing and which call shows it.
use super::MOST;
use crate::about::counted;
use crate::places::Note;
use crate::seen::Shown;
use song::Id;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use time::Ticks;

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
    /// The bars it was asked for with, if it was. They count what this thing counts.
    pub bars: Option<String>,
    /// For a clip with notes: what another one in the same reply can have the same as it.
    pub clip: Option<Clip>,
}

/// What two clips with the same notes agree on, and what one of them says of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// All of them, also those outside the bars asked for.
    pub notes: Vec<Note>,
    pub round: Ticks,
    pub signature: String,
    /// The name it's pointed to by, with its id.
    pub with_id: String,
    /// The first line without what says how many notes there are.
    pub before: String,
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

/// Notes stand in a reply once. A later clip with the same ones says whose it has, and shows its own as read. That's
/// true also of a cut reply: it ends at the first thing that doesn't fit, and this line stands after all those notes.
pub fn once(blocks: &mut [Block]) {
    // By all that has to be the same. The lines have the names the track gives the notes.
    let mut first: HashMap<_, String> = HashMap::new();
    for block in blocks {
        let Some(clip) = &block.clip else {
            continue;
        };
        if block.lines.is_empty() {
            continue;
        }
        let texts: Vec<String> = block.lines.iter().map(|line| line.text.clone()).collect();
        let key = (
            clip.notes.clone(),
            clip.round,
            clip.signature.clone(),
            block.bars.clone(),
            texts,
        );
        match first.entry(key) {
            Entry::Vacant(new) => {
                new.insert(clip.with_id.clone());
            }
            Entry::Occupied(had) => {
                let all = counted(clip.notes.len(), "note");
                let mut head = format!(
                    "{}. It has the same {all} as {} above",
                    clip.before,
                    had.get()
                );
                if let Some(bars) = &block.bars {
                    let some = block.lines.len();
                    head.push_str(&format!(", {some} of them in bars {bars}"));
                }
                block.head = head;
                let lines = std::mem::take(&mut block.lines);
                block
                    .shows
                    .extend(lines.into_iter().flat_map(|line| line.shows));
            }
        }
    }
}

/// What fits in so many characters, and what that shows. `most` has to leave room for a few names.
pub fn fit_in(blocks: &[Block], most: usize) -> (String, Shown) {
    let whole = write(blocks, most);
    if whole.missing.is_empty() {
        return (whole.text, whole.shows);
    }
    let mut room = most - FOR_THE_REST;
    loop {
        let cut = write(blocks, room);
        let mut text = cut.text;
        text.push_str("\n\nCut here, because this is too long for one reply. ");
        text.push_str(&cut.missing);
        let over = text.chars().count().saturating_sub(most);
        // Saying what's missing takes more than usual if the names in it are very long.
        if over == 0 || room <= over {
            return (text, cut.shows);
        }
        room -= over;
    }
}

/// As much of a text as fits, up to the end of a line or of something in a list.
fn cut_at(text: &str, most: usize) -> &str {
    let end = text.char_indices().nth(most).map_or(text.len(), |(n, _)| n);
    let fits = &text[..end];
    let line = fits.rfind('\n').filter(|line| *line > end / 2);
    &fits[..line.or_else(|| fits.rfind(", ")).unwrap_or(end)]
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
            // Asking for it by itself shows more of what isn't first. For what is, that would be this reply again.
            missing = match n {
                0 => {
                    add(cut_at(&block.head, most), &[], "");
                    let what = format!("the rest of {}, which look can't show yet", block.name);
                    the_rest(vec![what], &blocks[1..])
                }
                _ => the_rest(vec![], &blocks[n..]),
            };
            break;
        }
        fields.extend(block.shows_field.clone());
        let lines = &block.lines;
        let left = lines
            .iter()
            .position(|line| !add(&line.text, &line.shows, "\n"));
        if let Some(left) = left {
            missing = the_rest(lines_left(block, left, n == 0), &blocks[n + 1..]);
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

/// `12 more notes of Bass@17, with look {"at": ["Bass@17"], "bars": "5-8"}`, for the lines of a thing that didn't fit.
fn lines_left(block: &Block, left: usize, is_first: bool) -> Vec<String> {
    let lines = &block.lines[left..];
    let noun = format!("more {}", block.noun.unwrap_or("line"));
    let what = |n| format!("{} of {}", counted(n, &noun), block.name);
    let from_bar = |lines: &[Line], bar: i64| {
        let last = block.last_bar.max(bar);
        let bars = Some(format!("{bar}-{last}"));
        let names = [block.name.as_str()].into_iter();
        format!("{}, with {}", what(lines.len()), call(names, bars, 1))
    };
    match &lines[0].rest {
        Rest::FromBar(bar) => {
            // From the bar this reply began at, the same would come again.
            if !is_first || block.lines[0].rest != lines[0].rest {
                return vec![from_bar(lines, *bar)];
            }
            let same = lines.iter().take_while(|line| line.rest == lines[0].rest);
            let (same, later) = lines.split_at(same.count());
            let what = what(same.len());
            let mut parts = vec![format!("{what} in bar {bar}, which look can't show yet")];
            if let Some(Rest::FromBar(bar)) = later.first().map(|line| &line.rest) {
                parts.push(from_bar(later, *bar));
            }
            parts
        }
        Rest::Lost => vec![format!("{}, which look can't show yet", what(lines.len()))],
        Rest::Named(_) => {
            let names = lines.iter().filter_map(|line| match &line.rest {
                Rest::Named(name) => Some(name.as_str()),
                _ => None,
            });
            vec![format!(
                "{}, with {}",
                what(lines.len()),
                call(names, None, 2)
            )]
        }
    }
}

/// `Still to read: 12 more notes of Bass@17, with look {...}; and 2 more things, with look {"at": ["Drums", "Pads"]}.`
fn the_rest(mut parts: Vec<String>, blocks: &[Block]) -> String {
    // One call has the same bars for everything in it.
    let mut left: Vec<&Block> = blocks.iter().collect();
    while let Some(first) = left.first().copied() {
        let (same, others): (Vec<_>, Vec<_>) =
            left.into_iter().partition(|block| block.bars == first.bars);
        let what = counted(same.len(), "more thing");
        let names = same.iter().map(|block| block.name.as_str());
        let call = call(names, first.bars.clone(), 2);
        parts.push(format!("{what}, with {call}"));
        left = others;
    }
    format!("Still to read: {}.", parts.join("; and "))
}

/// `look {"at": ["Bass", "Drums"]}`, and how many more there are if that would be too long or too many. `calls` is how many of
/// these there can be in a reply.
fn call<'a>(names: impl Iterator<Item = &'a str>, bars: Option<String>, calls: usize) -> String {
    let names: Vec<String> = names.map(quoted).collect();
    let mut length = 0;
    // `look` refuses more than MOST of them.
    let fits = names.iter().take(MOST).take_while(|name| {
        length += name.chars().count() + 2;
        length <= MOST_NAMES / calls
    });
    let some = fits.count().max(1);
    let more = match names.len() - some {
        0 => String::new(),
        more => format!(" and then the {more} after those"),
    };
    let bars = bars.map_or(String::new(), |bars| {
        format!(", \"bars\": {}", quoted(&bars))
    });
    format!(
        "look {{\"at\": [{}]{bars}}}{more}",
        names[..some].join(", ")
    )
}

/// As JSON has it. A name in a call is on one line, so this is all it takes.
pub fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}
