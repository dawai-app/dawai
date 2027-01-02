//! Reading a song's files as a crash or anything else left them. Nothing is written here: what has to be put right is
//! handed to [`Writer`](super::Writer), which does that before anything else.
use super::beside;
use super::disk::Disk;
use super::text::{Line, NotRead, Reader, read_person, read_place, read_record};
use super::write::{Mend, Start, history_starts};
use super::{BESIDE, Because, CantOpen, HISTORY, NUMBERS, Note, PEOPLE, SONG, Trouble, VERSION};
use crate::aside::Numbers;
use crate::{Change, Fact, Id, Nodes, People, Records, Song, Who};
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

/// If nothing says how far the counts were taken, they go on this far after the largest number there is.
const FAR: Numbers = Numbers {
    changes: 1_000_000,
    ids: 1_000_000,
};

pub(super) struct Read {
    pub song: Song,
    pub start: Start,
    /// What whoever opened it should know.
    pub notes: Vec<Note>,
}

const NOT_KEPT: &str = "What was there is removed, because a name you had before could be in it.";
const KEPT: &str = "What was there is kept in the song's folder.";

/// Refused if the song itself can't be read, or is from a newer dawai. If it's only the history, it opens with a note.
/// `renamed`: nothing that can have a person's old name in it is kept.
pub(super) fn read(
    disk: &mut impl Disk,
    nodes: Arc<Nodes>,
    renamed: bool,
) -> Result<Read, CantOpen> {
    let mut file = |name: &str| {
        let read = disk.read(name);
        read.map_err(|e| CantOpen::read(name, &e))
    };
    let none = || CantOpen::new(Because::NoSong, format!("there's no {SONG} in it"));
    let song = file(SONG)?.ok_or_else(none)?;
    let reader = Reader::new(&nodes);
    let (records, last) = read_song(&reader, nodes, &song)?;
    let numbers = file(NUMBERS)?.and_then(|all| read_numbers(&all).ok());
    let people_file = file(PEOPLE)?;
    let people = match people_file.as_deref().map(read_people).transpose() {
        Ok(people) => people,
        Err(NotRead::Newer(why)) => {
            return Err(CantOpen::new(Because::Newer, format!("in {PEOPLE}, {why}")));
        }
        Err(NotRead::Damaged(_)) => None,
    };
    let file = file(HISTORY)?;
    let history = Written::read(&reader, file.as_deref().unwrap_or_default())?;

    let mut found = history.highest(&records);
    found.changes = found.changes.max(last);
    for person in people.iter().flat_map(People::all) {
        // The next number, if it has seen everything.
        let seen = person.not_seen.saturating_sub(1);
        found.changes = found.changes.max(seen).max(person.unknown_up_to);
    }
    let given = match numbers {
        Some(numbers) => numbers.max(found),
        None => found.plus(FAR),
    };
    if !given.plus(FAR).is_within(LAST) {
        return Err(CantOpen::damaged("its numbers have run out".into()));
    }

    let fits = history.fits(records, last)?;
    let (keep, records) = (fits.keep, fits.records);
    let whole = fits.whole;
    let lines = match &history.lines[keep.clone()] {
        [] => 0..0,
        [first, .., last] => first.at.start..last.at.end,
        [only] => only.at.clone(),
    };
    // Whoever wrote what came after the song may have been stopped, or failed, before that was on disk. It can be read,
    // and the system can even say that it's synced, and it's still gone after a power cut. So it's written again.
    let sure = whole && keep.is_empty() || changes_end(&history.lines[keep.clone()]) == Some(last);
    let mend = (!(whole && sure)).then(|| {
        let mut new = history_starts(fits.after);
        new.extend(&file.as_deref().unwrap_or_default()[lines.clone()]);
        let old = file.filter(|_| !whole);
        Mend { old, new, whole }
    });
    // Also whoever did what isn't kept: a new id mustn't be one of theirs.
    let everyone: HashSet<Who> = history.changes().map(|(_, c)| c.by.who.clone()).collect();
    let changes: Vec<Change> = {
        let kept = history.lines.into_iter().skip(keep.start).take(keep.len());
        kept.filter_map(|line| Some(line.read.ok()?.1)).collect()
    };
    let mut notes = fits.lost.notes(fits.after, last, &changes);
    let people_unread = people_file.filter(|_| people.is_none());
    if people_unread.is_some() {
        let kept = if renamed { NOT_KEPT } else { KEPT };
        let says = format!(
            "The list of who worked on this song can't be read, so it's made again from the song's history. {kept}"
        );
        notes.push(Note::new(Trouble::Other, says));
    }
    let people_unread = people_unread.filter(|_| !renamed);
    let mut people = people.unwrap_or_default();
    let mut everyone: Vec<Who> = everyone.into_iter().collect();
    everyone.sort();
    for who in &everyone {
        people.add_unknown(who);
    }
    let beside = beside::read(disk.read(BESIDE));
    notes.extend(beside.note);
    let start = Start {
        records: records.clone(),
        last: changes.last().map_or(last, |c| c.number).max(last),
        in_song: last,
        // After the first line, at least. Anything more is half a line, which is cut off.
        history: lines.end.max(history.starts) as u64,
        mend,
        people,
        people_unread,
        beside: beside.beside,
        beside_unread: beside.unread,
    };
    Ok(Read {
        song: Song::opened(records, fits.after, changes, given),
        start,
        notes,
    })
}

/// The last change in these lines.
fn changes_end(lines: &[WrittenLine]) -> Option<u64> {
    let (_, change) = lines.last()?.read.as_ref().ok()?;
    Some(change.number)
}

const LAST: Numbers = Numbers {
    changes: Id::LAST_NUMBER,
    ids: Id::LAST_NUMBER,
};

/// Reads what every file starts with: what it is, and which version of the format it has.
pub(super) fn read_start(line: &[u8], is: &str) -> Result<Line, NotRead> {
    let mut line = Line::read(line)?;
    if line.text("dawai")? != is {
        return Err(NotRead::Damaged(format!("it isn't a {is}")));
    }
    let version = line.number("version")?;
    if version > VERSION {
        let why = "it was saved by a newer dawai. Open it with that one";
        return Err(NotRead::Newer(why.into()));
    }
    Ok(line)
}

/// The records, and the last change that's in them.
pub(super) fn read_song(
    reader: &Reader,
    nodes: Arc<Nodes>,
    all: &[u8],
) -> Result<(Records, u64), CantOpen> {
    let place = |n: usize, why: &str| match n {
        0 => format!("{SONG} can't be read: {why}"),
        n => format!("{SONG} can't be read. Line {}: {why}", n + 1),
    };
    let wrong = |n, why: NotRead| CantOpen::from(why).told(|why| place(n, why));
    let mut lines = all.split(|byte| *byte == b'\n').enumerate();
    let (_, first) = lines.next().expect("there's always one");
    let mut start = match read_start(first, "song") {
        Ok(start) => start,
        Err(NotRead::Newer(why)) => return Err(NotRead::Newer(why).into()),
        Err(damaged) => return Err(wrong(0, damaged)),
    };
    let mut read = || {
        Ok((
            start.number("last")?,
            start.number("records")?,
            start.is_done()?,
        ))
    };
    let (last, count, ()) = read().map_err(|why: NotRead| wrong(0, why))?;
    let mut saved = vec![];
    for (n, line) in lines.filter(|(_, line)| !line.is_empty()) {
        saved.push(read_record(reader, line).map_err(|why| wrong(n, why))?);
    }
    // Records that are missing from the end would leave a song that's valid, but not this one.
    if saved.len() as u64 != count {
        let why = format!("it should have {count} records, and has {}", saved.len());
        return Err(wrong(0, why.into()));
    }
    let records = Records::from_saved(nodes, saved);
    let records = records.map_err(|refusal| wrong(0, refusal.to_string().into()))?;
    Ok((records, last))
}

fn read_numbers(all: &[u8]) -> Result<Numbers, NotRead> {
    let mut line = read_start(all, "numbers")?;
    Ok(Numbers {
        changes: line.number("changes")?,
        ids: line.number("ids")?,
    })
}

pub(super) fn read_people(all: &[u8]) -> Result<People, NotRead> {
    let mut start = read_start(all, "people")?;
    let people = start.each("people", read_person)?;
    start.is_done()?;
    let ids: HashSet<_> = people.iter().map(|person| &person.who).collect();
    if ids.len() < people.len() {
        return Err(NotRead::Damaged("someone is in it twice".into()));
    }
    Ok(People::from_saved(people))
}

/// The history as it was found.
struct Written {
    /// The change it starts after, if its first line can be read.
    after: Result<u64, String>,
    /// Where its first line ends.
    starts: usize,
    /// Every whole line after that. Half a line at the end was never finished, so it isn't one of them.
    lines: Vec<WrittenLine>,
}

struct WrittenLine {
    /// Where it is in the file, with the end of the line.
    at: Range<usize>,
    /// The change, and the number of the one before it.
    read: Result<(u64, Change), NotRead>,
    /// The number of the change before it, and its own. Also of one that only a newer dawai can read, if it gives them.
    numbers: Option<(u64, u64)>,
}

impl Written {
    /// Refused only if it's from a newer dawai.
    fn read(reader: &Reader, all: &[u8]) -> Result<Written, CantOpen> {
        let mut at = 0;
        let mut lines = all.split_inclusive(|byte| *byte == b'\n').map(|line| {
            let from = at;
            at += line.len();
            (from..at, line)
        });
        let mut lines = lines.by_ref().filter(|(_, line)| line.ends_with(b"\n"));
        let (starts, first) = lines.next().unwrap_or_default();
        let after = match read_start(first, "history") {
            Err(NotRead::Newer(why)) => return Err(NotRead::Newer(why).into()),
            Err(NotRead::Damaged(why)) => Err(why),
            Ok(mut start) => start.number("after"),
        };
        let lines = lines.map(|(at, line)| {
            let read = reader.change(line);
            let numbers = match &read {
                Ok((after, change)) => Some((*after, change.number)),
                Err(NotRead::Newer(_)) => read_place(line),
                Err(NotRead::Damaged(_)) => None,
            };
            WrittenLine { at, read, numbers }
        });
        Ok(Written {
            after,
            lines: lines.collect(),
            starts: starts.end,
        })
    }

    fn changes(&self) -> impl Iterator<Item = (u64, &Change)> {
        let read = self.lines.iter().filter_map(|line| line.read.as_ref().ok());
        read.map(|(after, change)| (*after, change))
    }

    /// The largest numbers in the song and in anything that can be read.
    fn highest(&self, records: &Records) -> Numbers {
        let facts = self.changes().flat_map(|(_, change)| &change.facts);
        let ids = facts.map(Fact::id).chain(records.iter().map(|(id, _)| id));
        let after = self.after.as_ref().ok().copied();
        let numbers = self
            .changes()
            .map(|(after, change)| after.max(change.number));
        Numbers {
            changes: numbers.chain(after).max().unwrap_or(0),
            ids: ids.map(Id::number).max().unwrap_or(0),
        }
    }

    /// Finds where the song is in the history. From there it does what came later, and goes back through what came
    /// before for as long as that fits. So what's kept is known to belong to this song, with nothing missing.
    ///
    /// Refused if what came later has something only a newer dawai knows. Otherwise the song would open without it, and
    /// go on as if it had never been there. If the song has it already, only undoing it is lost.
    fn fits(&self, mut records: Records, last: u64) -> Result<Fits, CantOpen> {
        let read = |n: usize| self.lines.get(n)?.read.as_ref().ok();
        let count = self.lines.len();
        // Right after the last change that's in the song, or right before the first that isn't.
        let numbers = |n: usize| self.lines[n].numbers;
        let is_last = (0..count).find(|n| numbers(*n).is_some_and(|(_, number)| number == last));
        let is_next = || (0..count).find(|n| numbers(*n).is_some_and(|(after, _)| after == last));
        let first = || (self.after == Ok(last)).then_some(0);
        let place = is_last.map(|n| n + 1).or_else(is_next).or_else(first);
        // Without a place, only a line's own number can say that the song has it.
        let has = |n: usize| match place {
            Some(place) => n < place,
            None => numbers(n).is_some_and(|(_, number)| number <= last),
        };
        for (n, line) in self.lines.iter().enumerate() {
            if let Err(NotRead::Newer(why)) = &line.read
                && !has(n)
            {
                let why = format!("in {HISTORY}, {why}");
                return Err(CantOpen::new(Because::Newer, why));
            }
        }
        let Some(place) = place else {
            return Ok(Fits {
                records,
                keep: 0..0,
                after: last,
                whole: false,
                lost: Lost::All,
            });
        };

        let mut earlier = records.clone();
        let (mut from, mut before) = (place, last);
        while let Some((after, change)) = from.checked_sub(1).and_then(read)
            && change.number == before
            && *after < before
            && earlier.go_back(&change.facts).is_ok()
        {
            (from, before) = (from - 1, *after);
        }
        let (mut to, mut newest) = (place, last);
        while let Some((after, change)) = read(to)
            && *after == newest
            && change.number > newest
            && records.apply_again(change.facts.clone()).is_ok()
        {
            (to, newest) = (to + 1, change.number);
        }
        let older = from > 0 || self.after.as_ref().is_ok_and(|after| *after != before);
        let newer = to < count;
        Ok(Fits {
            records,
            keep: from..to,
            after: before,
            // Losing only its first line loses nothing, but it has to have one.
            whole: !older && !newer && self.after.is_ok(),
            lost: Lost::Some {
                older,
                newer,
                newest,
            },
        })
    }
}

/// How much of the history belongs to the song.
struct Fits {
    /// The song with every change that came after it was saved.
    records: Records,
    /// Which lines can be kept.
    keep: Range<usize>,
    /// The change before the first of those.
    after: u64,
    /// Whether that's all of them.
    whole: bool,
    lost: Lost,
}

enum Lost {
    All,
    Some {
        older: bool,
        newer: bool,
        newest: u64,
    },
}

impl Lost {
    /// `after`: the change before the first that's kept. `last`: the last one that's in the song's own file. `kept`: every change
    /// that was kept.
    fn notes(&self, after: u64, last: u64, kept: &[Change]) -> Vec<Note> {
        match *self {
            Lost::All => vec![Note::new(
                Trouble::HistoryLost,
                format!(
                    "The song's history can't be read, so nothing that was done before can be undone. The song is as it was saved after change {last}: anything from the minute after that is missing. {KEPT}"
                ),
            )],
            Lost::Some {
                older,
                newer,
                newest,
            } => {
                let older = older.then(|| {
                    let says = format!("The oldest part of the song's history can't be read, so change {after} and what came before it can't be undone. The song itself is whole. {KEPT}");
                    Note::new(Trouble::OldestLost, says)
                });
                let newer = newer.then(|| {
                    let says = format!("The end of the song's history can't be read, so what was done after change {newest} is missing. {KEPT}");
                    let there = kept.last().filter(|change| change.number == newest);
                    // What dawai made itself, such as a song's first name, has no date.
                    let after = there.map(|change| change.by.date).filter(|date| *date > 0);
                    Note::new(Trouble::EndLost { after }, says)
                });
                older.into_iter().chain(newer).collect()
            }
        }
    }
}
