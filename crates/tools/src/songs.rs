//! Another song in place of the one that's open. These are the rules for it, for agents and for the person alike.
//!
//! It goes to and fro. On the song's thread it only looks and swaps. Listing, reading and copying are done between, on a
//! thread of whoever [`Asks`], so the music and everyone's edits go on. The last turn looks again at everything that may have
//! changed meanwhile, and only then puts the other song in place of this one. Until then, whatever goes wrong, the song that
//! was open stays open as it is.
use crate::{Call, Refusal, Seen};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

mod no;
#[cfg(test)]
mod tests;

pub use no::{Because, Cant, No};
pub(crate) use no::{a_sentence, capital, listed};

/// The most characters in a song's name, and the most bytes. A Mac takes 255 bytes for a file, and this gets an ending.
pub(crate) const LONGEST: usize = 80;
pub(crate) const MOST_BYTES: usize = 200;

/// How often it looks whether the song is saved.
const LOOKS: Duration = Duration::from_millis(20);

/// How long before the answer has to be there it stops copying, or waiting for the disk.
const ENDS: Duration = Duration::from_secs(5);

/// The songs there are. It touches the disk, so never on the song's thread.
pub trait Songs: Send {
    /// By name, which is its folder's. The open one's is its own, which its folder gets once it's closed. Every song that has
    /// been open since dawai started is in it too, wherever it is.
    fn all(&self) -> Result<Vec<Listed>, String>;
    /// `at`: from [`all`](Self::all).
    fn opens(&self, at: &Path) -> Result<Other, Cant>;
    /// An empty one. It's refused if there's anything with that name.
    fn makes(&self, name: &str) -> Result<Other, String>;
    /// A copy of the one that's open. Asks `goes_on` now and then, and leaves nothing behind if that says no.
    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, String>;
}

/// A song in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub at: PathBuf,
    pub is_open: bool,
}

/// A song that's ready to be put in place of the one that's open. Dropping it closes it again.
pub struct Other {
    /// What was wrong with it, in sentences.
    pub notes: Vec<String>,
    /// The newest change it has of the song it's a copy of.
    pub made_after: Option<u64>,
    /// Whoever made it knows what it is.
    pub song: Box<dyn Any + Send>,
}

/// Whether everything that was done is on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    All,
    NotYet,
    /// And why, for as long as it can't.
    Cant(String),
}

/// What's left to do once another song is open. It waits for the disk. Gives what went wrong, in sentences.
pub type Closing = Box<dyn FnOnce() -> Vec<String> + Send>;

/// Whoever wants to know which songs there are, or to have another one open. All of it is about the song that was open when
/// they asked.
pub trait Asks {
    /// Does something on the thread that has the song. Refused if there's another song by then, or if it's too late.
    fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal>;
    /// Refuses once there's nobody to go on for.
    fn goes_on(&self) -> Result<(), Refusal>;
    /// When they have to have their answer.
    fn until(&self) -> Instant;
    /// Whether they may have another song opened now. It's asked first, and again in the turn that does it. Gives who else is
    /// here.
    fn may(call: &Call) -> Result<Vec<String>, Refusal>;
}

/// As a pointer, `may` can go to the song's thread without the asker.
type May = fn(&Call) -> Result<Vec<String>, Refusal>;

/// Which song is to be open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// One from the list, by its name there.
    Open,
    New,
    Copy,
}

/// Another song is open.
#[derive(Debug)]
pub struct Went {
    /// The one that was open.
    pub before: String,
    /// Who else was here.
    pub others: Vec<String>,
    /// What was wrong with the new one, in sentences.
    pub notes: Vec<String>,
    /// The same, with closing the one before.
    pub closing: Vec<String>,
}

/// Whether a file or a folder may have this name, such as a new song. Everything that makes one asks here.
pub fn check_name(name: &str) -> Result<(), Refusal> {
    let no = |wrong: &str| Err(no::bad_name(wrong));
    if name.trim().is_empty() {
        return Err(No::NoName.for_agents());
    }
    if name.contains(['/', '\\', ':']) {
        return no("A name can't have /, \\ or : in it");
    }
    if name.chars().any(char::is_control) {
        return no("A name is one line of plain text");
    }
    if name.starts_with(['.', ' ']) || name.ends_with(['.', ' ']) {
        return no("A name can't begin or end with a dot or a space");
    }
    if name.chars().count() > LONGEST || name.len() > MOST_BYTES {
        return no(&format!("A name has {LONGEST} characters at most"));
    }
    Ok(())
}

/// Whether a song may be called this, beside others with these names: a new one, a copy, or one that's renamed.
pub fn check_new_name<'a>(name: &str, others: impl IntoIterator<Item = &'a str>) -> Result<(), No> {
    if name.trim().is_empty() {
        return Err(No::NoName);
    }
    check_name(name).map_err(No::Name)?;
    match others.into_iter().any(|one| is_same(one, name)) {
        true => Err(No::Taken(name.into())),
        false => Ok(()),
    }
}

/// The one with this name. Capitals only matter if that tells two apart.
fn named<'a>(all: &'a [Listed], name: &str) -> Result<&'a Listed, No> {
    let exactly = all.iter().filter(|one| one.name == name);
    // In Finder another can have got the name that the open one's folder gets later. That one can still be opened.
    if let Some(one) = exactly.min_by_key(|one| one.is_open) {
        return Ok(one);
    }
    let same: Vec<&Listed> = all.iter().filter(|one| is_same(&one.name, name)).collect();
    match same[..] {
        [one] => Ok(one),
        [] => Err(No::NoSong(name.into())),
        _ => Err(No::Several(
            same.iter().map(|one| one.name.clone()).collect(),
        )),
    }
}

fn is_same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn cant(why: impl Into<Cant>) -> No {
    No::Cant(why.into())
}

/// The songs there are.
pub fn list_songs(asks: &impl Asks) -> Result<Vec<Listed>, No> {
    let songs = asks.turn(|call| call.dawai.songs(false))?.map_err(cant)?;
    songs.all().map_err(cant)
}

/// Has another song open in place of this one, and comes back once the one before is closed. `name`: of the one to open, or of
/// the new one. After a refusal the song that was open still is.
pub fn open_another<A: Asks>(asks: &A, which: Which, name: &str) -> Result<Went, No> {
    if which != Which::Open {
        // Before the disk is asked which others there are.
        check_new_name(name, [])?;
    }

    // First whether it may be done at all, so that nothing is made for nothing.
    let may: May = A::may;
    let songs = asks.turn(move |call| {
        may(call)?;
        call.dawai.songs(which == Which::Copy).map_err(cant)
    })??;
    // What's open then, and where the one to open is.
    let looks = || {
        let all = songs.all().map_err(cant)?;
        let before = all.iter().find(|one| one.is_open);
        let before = before.map_or(String::new(), |one| one.name.clone());
        if which != Which::Open {
            check_new_name(name, all.iter().map(|one| &*one.name))?;
            return Ok((before, PathBuf::new()));
        }
        let one = named(&all, name)?;
        match one.is_open {
            true => Err(No::IsOpen(one.name.clone())),
            false => Ok((before, one.at.clone())),
        }
    };
    // A wrong name is refused before anything is waited for.
    looks()?;
    until_saved(asks)?;
    // The one before this may only have closed now, and then its folder got its name.
    let (before, at) = looks()?;

    let made = match which {
        Which::Open => songs.opens(&at),
        Which::New => songs.makes(name).map_err(Cant::from),
        Which::Copy => {
            let copied = songs.copies(name, &|| has_time(asks).is_ok());
            copied.map_err(Cant::from)
        }
    };
    puts_in_place(asks, which, name, before, made.map_err(cant)?)
}

/// The same for a song that whoever asks finds or makes itself, such as one that isn't in the list. `looks` says whether it can be
/// had, before anything is waited for, and `gets` gives it. `name`: of a new one. `before`: what the open one calls itself.
pub fn open_this<A: Asks>(
    asks: &A,
    which: Which,
    (name, before): (&str, &str),
    looks: impl FnOnce() -> Result<(), No>,
    gets: impl FnOnce() -> Result<Other, No>,
) -> Result<Went, No> {
    let may: May = A::may;
    asks.turn(move |call| may(call).map(drop))??;
    looks()?;
    until_saved(asks)?;
    puts_in_place(asks, which, name, before.into(), gets()?)
}

/// The last turn, once the other song is ready.
fn puts_in_place<A: Asks>(
    asks: &A,
    which: Which,
    name: &str,
    before: String,
    other: Other,
) -> Result<Went, No> {
    let notes = other.notes.clone();
    let (others, closing) = swap(asks, other, which).map_err(|no| match which {
        Which::Open => no,
        // It isn't taken away again: a whole song never is.
        _ => No::OnlyMade {
            made: name.into(),
            open: before.clone(),
            no: Box::new(no),
        },
    })?;
    Ok(Went {
        before,
        others,
        notes,
        closing: closing(),
    })
}

fn has_time(asks: &impl Asks) -> Result<(), No> {
    asks.goes_on()?;
    match Instant::now() + ENDS < asks.until() {
        true => Ok(()),
        false => Err(No::NotSaved("the disk is too slow".into())),
    }
}

/// Before anything is made. It's looked at again when the other song is ready.
fn until_saved(asks: &impl Asks) -> Result<(), No> {
    loop {
        match asks.turn(|call| call.dawai.saved())? {
            Saved::All => return Ok(()),
            Saved::NotYet => has_time(asks)?,
            Saved::Cant(why) => return Err(No::NotSaved(why)),
        }
        sleep(LOOKS);
    }
}

/// What came of one turn.
enum Turn {
    /// With who else was here.
    Swapped(Vec<String>, Closing),
    /// Something isn't on the disk yet.
    NotYet,
    No(No),
}

/// Everything is looked at and done in one turn, so nobody can change anything between.
///
/// Letting go of the other song waits for the disk, so that's only ever done here, on the asker's thread. A turn takes it out in
/// the moment it swaps, and one that's refused before it even begins hasn't got it.
fn swap<A: Asks>(asks: &A, other: Other, which: Which) -> Result<(Vec<String>, Closing), No> {
    let may: May = A::may;
    let made_after = other.made_after;
    let other = Arc::new(Mutex::new(Some(other)));
    let took = |other: &Mutex<Option<Other>>| {
        let mut other = other.lock().unwrap_or_else(PoisonError::into_inner);
        other.take()
    };
    let went = loop {
        let there = other.clone();
        let went = asks.turn(move |call| {
            let others = match may(call) {
                Ok(others) => others,
                Err(no) => return Turn::No(no.into()),
            };
            match call.dawai.saved() {
                Saved::All => {}
                Saved::NotYet => return Turn::NotYet,
                Saved::Cant(why) => return Turn::No(No::NotSaved(why)),
            }
            let newest = call.dawai.stage().song().since(0).next_back();
            let newest = newest.map_or(0, |change| change.number);
            if made_after.is_some_and(|after| after != newest) {
                return Turn::No(No::Changed);
            }
            // Gone if the asker has given up meanwhile.
            let Some(other) = took(&there) else {
                return Turn::NotYet;
            };
            let closing = call.dawai.opens(other, call.by, call.name);
            // Whoever makes a song has missed nothing in it, so that's noted in the same turn. In a copy or a song that's
            // opened there can be what it hasn't seen.
            if which == Which::New && !call.by.is_person() {
                let seen = Seen::from_now(call.dawai.stage().song());
                call.dawai.keep_seen(call.by, seen);
            }
            Turn::Swapped(others, closing)
        });
        match went {
            Ok(Turn::Swapped(others, closing)) => break Ok((others, closing)),
            Ok(Turn::NotYet) => {}
            Ok(Turn::No(no)) => break Err(no),
            Err(no) => break Err(no.into()),
        }
        if let Err(no) = has_time(asks) {
            break Err(no);
        }
        sleep(LOOKS);
    };
    // Whoever still holds on to a turn that was refused has nothing in it now.
    drop(took(&other));
    went
}
