//! Lines for History that are no change to the song, such as that an agent saved a rack to the browser. They're kept in
//! `beside.jsonl`, next to the song's own log: a dawai that doesn't know them would refuse a song that had one in there.
//!
//! ```text
//! {"dawai":"beside","version":1}
//! {"after":412,"date":1798453200000,"who":"a7","name":"Moss","saved_rack":"Growl 2"}
//! {"after":431,"date":1798453260000,"who":"p3","opened_version":2,"change":431}
//! ```
//!
//! Whatever is in the file, the song opens. "Saving" in plan/song-format.md has the rules.
use super::read::read_start;
use super::text::{Line, NotRead, as_text};
use super::{BESIDE, Note, Trouble, VERSION};
use crate::Who;
use serde_json::Value as Json;
use std::io;

/// So many lines stay. The oldest go first.
const MOST: usize = 200;

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BesideLine {
    /// The newest change of the song by then, so it has its place between those.
    pub after: u64,
    /// In milliseconds since the start of 1970.
    pub date: i64,
    pub who: Who,
    /// What the agent was called then, in case the song's people haven't got them. Never there for a person: whoever changes
    /// their name may not want the old one passed on.
    pub name: Option<String>,
    pub did: Did,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Did {
    /// Saved a rack to the browser, which called it this.
    SavedRack(String),
    /// Opened this version, with this change. The change has a line in History itself, so this is only for telling which version
    /// the song is on.
    OpenedVersion { version: u64, change: u64 },
}

/// All of a song's. It's saved with the song, by [`Saver::save_beside`](super::Saver::save_beside).
#[derive(Clone, Debug, Default)]
pub struct Beside {
    all: Vec<Kept>,
    /// One higher with each line.
    last: u64,
    /// One more each time a line is added.
    edition: u64,
    /// The file can't be read, or only by a newer dawai, so nothing is written to it.
    left_alone: bool,
}

#[derive(Clone, Debug)]
struct Kept {
    id: u64,
    /// As it is in the file, so one that a newer dawai wrote stays as it was.
    written: String,
    /// Nothing, if this dawai doesn't know that kind of line.
    line: Option<BesideLine>,
}

impl Beside {
    /// Those that this dawai knows, oldest first. The number tells them apart while the song is open, and goes up.
    pub fn lines(&self) -> impl Iterator<Item = (u64, &BesideLine)> {
        let all = self.all.iter();
        all.filter_map(|kept| Some((kept.id, kept.line.as_ref()?)))
    }

    /// Each change that opened a version, with that version.
    pub fn opened_versions(&self) -> impl Iterator<Item = (u64, u64)> {
        self.lines().filter_map(|(_, line)| match line.did {
            Did::OpenedVersion { version, change } => Some((change, version)),
            Did::SavedRack(_) => None,
        })
    }

    /// Puts one at the end.
    pub fn add(&mut self, mut line: BesideLine) {
        line.name = line.name.filter(|_| line.who.is_agent());
        // If the song's history was lost, its newest change can be older than what's here.
        let before = self.lines().last().map_or(0, |(_, line)| line.after);
        line.after = line.after.max(before);
        self.keep(line.written(), Some(line));
        self.edition += 1;
    }

    /// Goes up with every new line, so whoever has seen them can tell.
    pub fn edition(&self) -> u64 {
        self.edition
    }

    pub(super) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub(super) fn is_left_alone(&self) -> bool {
        self.left_alone
    }

    fn keep(&mut self, written: String, line: Option<BesideLine>) {
        self.last += 1;
        let id = self.last;
        self.all.push(Kept { id, written, line });
        if self.all.len() > MOST {
            self.all.remove(0);
        }
    }

    /// The whole file.
    pub(super) fn written(&self) -> String {
        let first = format!("{{\"dawai\":\"beside\",\"version\":{VERSION}}}\n");
        let lines = self.all.iter().flat_map(|kept| [&*kept.written, "\n"]);
        std::iter::once(&*first).chain(lines).collect()
    }

    fn read(all: &str) -> Result<Beside, NotRead> {
        let mut lines = all.split('\n');
        read_start(lines.next().unwrap_or_default().as_bytes(), "beside")?.is_done()?;
        if !all.ends_with('\n') {
            return Err("its end is missing".to_string().into());
        }
        let mut beside = Beside::default();
        for written in lines.filter(|line| !line.is_empty()) {
            let line = Line::read(written.as_bytes())?;
            // It may be a newer dawai's, which only that one can judge.
            beside.keep(written.into(), BesideLine::read(line).ok());
        }
        Ok(beside)
    }

    fn left_alone() -> Beside {
        Beside {
            left_alone: true,
            ..Beside::default()
        }
    }
}

impl BesideLine {
    fn written(&self) -> String {
        let text = |text: &str| Json::from(text).to_string();
        let name = self.name.as_ref();
        let name = name.map(|name| format!(",\"name\":{}", text(name)));
        let did = match &self.did {
            Did::SavedRack(rack) => format!("\"saved_rack\":{}", text(rack)),
            Did::OpenedVersion { version, change } => {
                format!("\"opened_version\":{version},\"change\":{change}")
            }
        };
        format!(
            "{{\"after\":{},\"date\":{},\"who\":{}{},{did}}}",
            self.after,
            self.date,
            text(self.who.id()),
            name.unwrap_or_default(),
        )
    }

    fn read(mut line: Line) -> Result<BesideLine, NotRead> {
        let did = match line.may_have("opened_version") {
            Some(version) => Did::OpenedVersion {
                version: { version.as_u64() }
                    .ok_or_else(|| format!("there's no version {version}"))?,
                change: line.number("change")?,
            },
            None => Did::SavedRack(line.text("saved_rack")?),
        };
        let who = Who::new(&line.text("who")?);
        let name = line.may_have("name").map(as_text).transpose()?;
        let read = BesideLine {
            after: line.number("after")?,
            date: line.whole("date")?,
            name: name.filter(|_| who.is_agent()),
            who,
            did,
        };
        line.is_done()?;
        Ok(read)
    }
}

/// What was found of them when the song was opened.
#[derive(Default)]
pub(super) struct Found {
    pub beside: Beside,
    /// What was there and couldn't be read, to be kept beside the new one.
    pub unread: Option<Vec<u8>>,
    pub note: Option<Note>,
}

/// Never refused: the song is whole without them.
pub(super) fn read(file: io::Result<Option<Vec<u8>>>) -> Found {
    let note = |says: String| Some(Note::new(Trouble::Other, says));
    let all = match file {
        Ok(Some(all)) => all,
        Ok(None) => return Found::default(),
        Err(e) => {
            return Found {
                beside: Beside::left_alone(),
                unread: None,
                note: note(format!(
                    "{BESIDE} couldn't be read ({e}), so its lines are missing from the song's history. The song is whole, and the file is left as it is."
                )),
            };
        }
    };
    let read = std::str::from_utf8(&all).map_err(|e| NotRead::Damaged(e.to_string()));
    match read.and_then(Beside::read) {
        Ok(beside) => Found {
            beside,
            ..Found::default()
        },
        Err(NotRead::Newer(_)) => Found {
            beside: Beside::left_alone(),
            ..Found::default()
        },
        Err(NotRead::Damaged(why)) => Found {
            beside: Beside::default(),
            unread: Some(all),
            note: note(format!(
                "{BESIDE} can't be read ({why}), so its lines are missing from the song's history. The song is whole. What was there is kept in the song's folder."
            )),
        },
    }
}
