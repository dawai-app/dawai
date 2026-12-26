//! Changing the notes of a clip by writing them down. A note with the same start and pitch is the same note, so it keeps
//! its id, and whoever changed another one isn't in the way. A line of a grid, such as `kick |x...x...|`, is read into the
//! same notes, so nothing after here knows how they were written.
use crate::Refusal;
use crate::about::{counted, few};
use crate::places::{Bars, Note, Rows};
use song::{Id, Kind, Records};
use std::collections::{BTreeMap, HashSet};
use time::{TICKS_PER_QUARTER, Ticks};

mod grid;

/// How many stretches of a grid that aren't in sixteenths a reply names.
const MOST_UNEVEN: usize = 3;

/// How notes are written, for a refusal.
const HOW: &str = "Write one note a line, such as 2|3.5 Ab1 .5 v96";

/// What has to change for a clip's notes to be as they were written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    pub had: usize,
    pub gone: Vec<Id>,
    /// Same start and pitch, but another length or velocity: what it was, and what it will be.
    pub changed: Vec<(Id, Note, Note)>,
    pub new: Vec<Note>,
}

/// What an agent asks of the notes in a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// These, and no others.
    Are,
    Also,
    Without,
}

/// By start and pitch, which is what makes a note the same one.
type ByPlace = BTreeMap<(Ticks, i64), (Id, Note)>;

/// Where one line of text starts and which pitch it has, and the whole note if all of it is there.
struct Written {
    at: Ticks,
    pitch: i64,
    note: Option<Note>,
    line: String,
}

/// Each note a line gives, and each hit of a grid, none of them twice. A grid's first bar is the bar `first`.
fn read(
    text: &str,
    how: How,
    bars: &Bars,
    rows: &Rows,
    first: i64,
) -> Result<Vec<Written>, Refusal> {
    let mut all: Vec<Written> = vec![];
    let mut places = HashSet::new();
    // The rows that have had their line of a grid.
    let mut in_a_grid = HashSet::new();
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    for line in lines {
        let new = match grid::is_one(line) {
            true => grid::read(line, bars, rows, first, &mut in_a_grid)?,
            false => vec![read_line(line, how, bars, rows)?],
        };
        for one in new {
            if !places.insert((one.at, one.pitch)) {
                let line = one.line;
                let wrong = format!(
                    "\"{line}\": there's already a note with that start and pitch, and a clip can only have one"
                );
                let fix = "Write it once, with the longer length. If both should be heard, put one part on another track";
                return Err(Refusal::new(wrong, fix));
            }
            all.push(one);
        }
    }
    Ok(all)
}

fn read_line(line: &str, how: How, bars: &Bars, rows: &Rows) -> Result<Written, Refusal> {
    let whole = Note::read(line, bars, rows);
    // To take one out, its start and pitch are enough. As a whole note it only needs a length.
    let short = || Note::read(&format!("{line} 1"), bars, rows).ok();
    let (Note { at, pitch, .. }, note) = match (whole, how) {
        (Ok(note), _) => (note, Some(note)),
        (Err(no), How::Without) => (short().ok_or(no)?, None),
        (Err(no), _) => return Err(no),
    };
    Ok(Written {
        at,
        pitch,
        note,
        line: line.into(),
    })
}

/// What a reply says of a grid whose bars don't all have a step for each sixteenth: a miscounted line would otherwise be
/// off the beat without a word. One line for them all. `text` is one that has been read, with `first` as its first bar.
pub fn uneven(text: &str, bars: &Bars, first: i64) -> Option<String> {
    // Every bar of a clip is as long as its first.
    let long = bars.start_of(2)?.0 - bars.start_of(1)?.0;
    let usual = long / (TICKS_PER_QUARTER / 4);
    // A row, how many steps, and the bars in a row that have that many.
    let mut odd: Vec<(&str, i64, i64, i64)> = vec![];
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| grid::is_one(line))
    {
        let mut parts = line.split('|').map(str::trim);
        let row = parts.next().unwrap_or_default();
        let each = parts.filter(|bar| !bar.is_empty());
        for (bar, steps) in (first..).zip(each.map(|bar| bar.chars().count() as i64)) {
            if steps == usual {
                continue;
            }
            match odd.last_mut() {
                Some((of, many, _, last)) if (*of, *many, *last + 1) == (row, steps, bar) => {
                    *last = bar
                }
                _ => odd.push((row, steps, bar, bar)),
            }
        }
    }
    let mut said: Vec<String> = odd
        .iter()
        .take(MOST_UNEVEN)
        .map(|&(row, steps, from, to)| {
            let steps = counted(steps as usize, "step");
            let bars = match from == to {
                true => format!("bar {from}"),
                false => format!("bars {from}-{to}"),
            };
            format!("{row} has {steps} in {bars}")
        })
        .collect();
    if odd.len() > MOST_UNEVEN {
        said.push(format!("{} more", odd.len() - MOST_UNEVEN));
    }
    let said = few(&said);
    (!odd.is_empty()).then(|| format!("{said}, spread evenly. Sixteenths are {usual}"))
}

/// The notes of a clip that isn't there yet.
pub fn of_new(text: &str, bars: &Bars, rows: &Rows) -> Result<Vec<Note>, Refusal> {
    let all = read(text, How::Are, bars, rows, 1)?;
    Ok(all.into_iter().filter_map(|one| one.note).collect())
}

/// `only` is the stretch of the clip it's about, and how that was written.
pub fn compare(
    records: &Records,
    clip: Id,
    text: &str,
    how: How,
    only: Option<((Ticks, Ticks), &str)>,
    rows: &Rows,
    name: &str,
) -> Result<Diff, Refusal> {
    let bars = Bars::of_clip(records, clip);
    let first = only.map_or(1, |((from, _), _)| bars.bar(from));
    let written = read(text, how, &bars, rows, first)?;
    let notes = records.naming_of(clip, Kind::Note);
    let notes = notes.filter_map(|id| {
        let note = Note::from(records.get(id)?)?;
        Some(((note.at, note.pitch), (id, note)))
    });
    let is: ByPlace = notes.collect();
    let is_in = |at: Ticks| only.is_none_or(|((from, to), _)| (from..to).contains(&at));
    if let Some(one) = written.iter().find(|one| !is_in(one.at)) {
        let bars = only.map_or("", |(_, bars)| bars);
        return Err(Refusal::new(
            format!("\"{}\" isn't in bars {bars}", one.line),
            "Bars count from the clip's start. Change `bars`, or leave it out for the whole clip",
        ));
    }
    let mut diff = Diff {
        had: is.len(),
        ..Diff::default()
    };
    for one in &written {
        let there = is.get(&(one.at, one.pitch));
        match (how, one.note, there) {
            (How::Without, _, Some((id, _))) => diff.gone.push(*id),
            (How::Without, _, None) => {
                return Err(Refusal::new(
                    format!("There's no note \"{}\" in {name}", one.line),
                    format!("Leave it out. {{\"at\": [\"{name}\"]}} in `look` shows its notes"),
                ));
            }
            (_, Some(note), Some((id, was))) if note != *was => {
                diff.changed.push((*id, *was, note))
            }
            (_, Some(note), None) => diff.new.push(note),
            _ => {}
        }
    }
    if how == How::Are {
        let places: HashSet<(Ticks, i64)> = written.iter().map(|one| (one.at, one.pitch)).collect();
        let gone = is.iter().filter(|((at, _), _)| is_in(*at));
        let gone = gone.filter(|(place, _)| !places.contains(place));
        diff.gone.extend(gone.map(|(_, (id, _))| *id));
    }
    Ok(diff)
}

impl Diff {
    pub fn is_nothing(&self) -> bool {
        self.gone.is_empty() && self.changed.is_empty() && self.new.is_empty()
    }

    /// `3 notes → 5, with 3 added, 1 taken out and 1 changed`
    pub fn written(&self) -> String {
        let has = self.had + self.new.len() - self.gone.len();
        let parts = [
            (self.new.len(), "added"),
            (self.gone.len(), "taken out"),
            (self.changed.len(), "changed"),
        ];
        let parts = parts.iter().filter(|(n, _)| *n > 0);
        let parts: Vec<String> = parts.map(|(n, what)| format!("{n} {what}")).collect();
        let had = counted(self.had, "note");
        format!("{had} → {has}, with {}", crate::about::few(&parts))
    }
}
