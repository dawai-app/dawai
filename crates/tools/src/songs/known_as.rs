//! What a song is called in the list, and which one is meant by a name.
//!
//! An agent knows a song in the songs folder as `Rain`, and any other as `Album/Rain`. Two that would be called the same get
//! their number: `Album/Rain (song 12)`. Whatever it reads here it can pass back as it stands. It's never told a path.
use super::{No, is_same, listed};
use crate::about::{from_outside, shortened};
use crate::find::folders::{FolderIs, in_quotes, whats_wrong};
use std::path::PathBuf;

/// The most characters of a song's or a folder's name.
const NAME: usize = 80;
/// How many folders are named that nobody has read, and how many that can't be.
const NAMED: usize = 3;

/// A song in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub at: PathBuf,
    pub is_open: bool,
    /// Only in an agent's list.
    pub known_as: Option<KnownAs>,
}

/// What an agent can call a song by, beside its name in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownAs {
    /// Good until dawai stops.
    pub number: u64,
    /// Without its folder.
    pub alone: String,
    /// What the folder is called that it's in, also if its name in the list leaves that out.
    pub folder: String,
    /// It's one of the last that were open.
    pub is_recent: bool,
}

/// A folder that can have songs that aren't in the list, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub folder: String,
    pub is: FolderIs,
    /// dawai looks in it itself whenever it lists the songs, so nobody has to press anything in the browser.
    pub is_looked_in: bool,
}

impl Listed {
    /// Its name with its number, if nothing else tells it from those in folders.
    pub(super) fn told_apart(&self) -> String {
        match &self.known_as {
            Some(known) if known.alone == self.name => known.numbered(),
            _ => self.name.clone(),
        }
    }
}

impl KnownAs {
    fn numbered(&self) -> String {
        format!("{} (song {})", self.alone, self.number)
    }

    fn with_folder(&self, name: &str) -> String {
        format!("{}/{name}", self.folder)
    }
}

/// What a song's or a folder's name is in the list: text from outside, so it's one line and not too long.
pub fn as_listed(name: &str) -> String {
    match shortened(&from_outside(name), NAME) {
        nothing if nothing.is_empty() => "Untitled".into(),
        name => name,
    }
}

/// The one with this name, and others that it could mean too. Capitals only matter if that tells two apart.
pub(super) fn named<'a>(
    all: &'a [Listed],
    name: &str,
    missing: &[Missing],
) -> Result<(&'a Listed, Vec<&'a Listed>), No> {
    let known = |one: &Listed, called: fn(&KnownAs) -> String| one.known_as.as_ref().map(called);
    // The first that fits anything counts.
    let ways: [&dyn Fn(&Listed) -> Option<String>; 5] = [
        &|one| Some(one.name.clone()),
        &|one| known(one, KnownAs::numbered),
        &|one| known(one, |one| one.with_folder(&one.numbered())),
        &|one| known(one, |one| one.with_folder(&one.alone)),
        &|one| known(one, |one| one.alone.clone()),
    ];
    for (nth, way) in ways.iter().enumerate() {
        let called: Vec<(&Listed, String)> = all
            .iter()
            .filter_map(|one| Some((one, way(one)?)))
            .filter(|(_, called)| is_same(called, name))
            .collect();
        let exactly = called.iter().filter(|(_, called)| called == name);
        let exactly: Vec<&Listed> = exactly.map(|(one, _)| *one).collect();
        let one = match (&exactly[..], &called[..]) {
            (_, []) => continue,
            ([one], _) | ([], [(one, _)]) => *one,
            // In Finder another can have got the name that the open one's folder gets later. That one can still be opened.
            ([one, other], _) if nth == 0 && one.is_open != other.is_open => {
                if one.is_open {
                    *other
                } else {
                    *one
                }
            }
            _ => {
                let names = called.iter().map(|(one, _)| one.name.clone());
                return Err(No::Several(names.collect()));
            }
        };
        let others = all.iter().filter(|other| {
            let known = other.known_as.as_ref();
            !std::ptr::eq(*other, one) && known.is_some_and(|known| is_same(&known.alone, name))
        });
        return Ok((one, others.collect()));
    }
    // Typed as it is in Finder, with what the list leaves out.
    let cleaned = from_outside(name);
    match all.iter().any(|one| one.known_as.is_some()) && cleaned != name {
        true => named(all, &cleaned, missing).map_err(|no| match no {
            No::NoSong(_, missing) => No::NoSong(name.into(), missing),
            no => no,
        }),
        false => Err(No::NoSong(name.into(), missing.into())),
    }
}

/// What may be missing in the list, and what the person can do about it, in sentences without their last full stop.
pub(crate) fn missing_lines(all: &[Missing]) -> Vec<String> {
    let (not_read, others): (Vec<&Missing>, Vec<&Missing>) =
        all.iter().partition(|one| one.is == FolderIs::NotRead);
    let mut lines = vec![];
    if !not_read.is_empty() {
        let mut names: Vec<String> = not_read
            .iter()
            .take(NAMED)
            .map(|one| in_quotes(&one.folder))
            .collect();
        if not_read.len() > NAMED {
            names.push(format!("{} more", not_read.len() - NAMED));
        }
        let ((folders, are), them) = match not_read.len() {
            1 => (("folder", "isn't"), "it"),
            _ => (("folders", "aren't"), "them"),
        };
        lines.push(format!(
            "The {folders} {} {are} read yet, so songs in {them} may be missing. Only the person can have {them} read: by opening {them} \
             under Folders in the browser of dawai's window",
            listed(&names)
        ));
    }
    for one in others.iter().take(NAMED) {
        let by_itself = match one.is {
            _ if !one.is_looked_in => None,
            FolderIs::Gone => Some("it isn't there now"),
            FolderIs::NotAnswering => Some("its disk isn't answering"),
            FolderIs::NotAllowed => Some(
                "the Mac doesn't let dawai read it. The person can allow it in System Settings, under Privacy & Security, \
                 Files & Folders",
            ),
            _ => Some("it couldn't be read"),
        };
        let how = by_itself.map(String::from).or_else(|| whats_wrong(one.is));
        let how = how.unwrap_or_else(|| match one.is {
            FolderIs::Quiet => "it's being read. The Mac may be asking the person something".into(),
            _ => "it's being read".into(),
        });
        let name = in_quotes(&one.folder);
        lines.push(format!("Songs in {name} may be missing: {how}"));
    }
    if others.len() > NAMED {
        let more = others.len() - NAMED;
        lines.push(format!("Songs in {more} more folders may be missing too"));
    }
    lines
}
