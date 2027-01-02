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

mod known_as;
mod no;
#[cfg(test)]
mod tests;

pub(crate) use known_as::missing_lines;
use known_as::named;
pub use known_as::{KnownAs, Listed, Missing, as_listed};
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
    /// The same, and the folders that can have more songs than it says.
    fn all_and_missing(&self) -> Result<(Vec<Listed>, Vec<Missing>), String> {
        Ok((self.all()?, vec![]))
    }
    /// `at`: from [`all`](Self::all).
    fn opens(&self, at: &Path) -> Result<Other, No>;
    /// Whether a new one could be called this at all. No disk is asked.
    fn may_be_called(&self, name: &str) -> Result<(), No> {
        check_new_name(name, [])
    }
    /// Whether a new one can have this name beside the others. Gives what it's called in the list then.
    fn may_make(&self, name: &str, all: &[Listed]) -> Result<String, No> {
        check_new_name(name, all.iter().map(|one| &*one.name))?;
        Ok(name.into())
    }
    /// An empty one. It's refused if there's anything with that name.
    fn makes(&self, name: &str) -> Result<Other, No>;
    /// A copy of the one that's open. Asks `goes_on` now and then, and leaves nothing behind if that says no.
    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, No>;
    /// "Save as": the open one goes on under this name with everything it has, and nobody is sent away. Asks `goes_on` now and then, and
    /// if that says no the song stays where it was. Gives what couldn't be brought along, by name.
    fn saves_as(&self, _name: &str, _goes_on: &dyn Fn() -> bool) -> Result<Vec<String>, No> {
        Err(cant(
            "this dawai can't save a song under another name".to_string(),
        ))
    }
    /// Gives a closed song this name. Gives what it's called in the list then.
    fn renames(&self, _one: &Listed, _to: &str) -> Result<String, No> {
        Err(cant("this dawai can't rename other songs".to_string()))
    }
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
    /// The songs there are for them. An error says why this one is the only one.
    fn songs(call: &Call, copies: bool) -> Result<Box<dyn Songs>, String> {
        call.dawai.songs(copies)
    }
}

/// As a pointer, `may` can go to the song's thread without the asker.
type May = fn(&Call) -> Result<Vec<String>, Refusal>;
type Gives = fn(&Call, bool) -> Result<Box<dyn Songs>, String>;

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
    /// What the one that's open now is called in the list.
    pub now: String,
    /// Others that the name could have meant.
    pub also: Vec<String>,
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

/// Whether these names only differ by their capitals.
pub fn is_same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn cant(why: impl Into<Cant>) -> No {
    No::Cant(why.into())
}

/// The songs there are.
pub fn list_songs(asks: &impl Asks) -> Result<Vec<Listed>, No> {
    all_songs(asks).map(|(all, _)| all)
}

/// The same, and the folders that can have more songs than it says.
pub(crate) fn all_songs<A: Asks>(asks: &A) -> Result<(Vec<Listed>, Vec<Missing>), No> {
    let gives: Gives = A::songs;
    let songs = asks.turn(move |call| gives(call, false))?.map_err(cant)?;
    songs.all_and_missing().map_err(cant)
}

/// Gives a closed song another name. Gives what it was called in the list, and what it's called now. `name`: of the one that's meant.
/// Nobody hears anything of it, so it may be done whoever is here.
pub(crate) fn rename_song<A: Asks>(asks: &A, name: &str, to: &str) -> Result<(String, String), No> {
    // Before any disk is asked. With a folder in it it's refused too: no song goes to another folder.
    check_new_name(to, [])?;
    let gives: Gives = A::songs;
    let songs = asks.turn(move |call| gives(call, false))?.map_err(cant)?;
    let (all, missing) = songs.all_and_missing().map_err(cant)?;
    let (one, others) = named(&all, name, &missing)?;
    if !others.is_empty() {
        // Nobody would notice that it was the wrong one.
        let all = [one].into_iter().chain(others);
        return Err(No::Several(all.map(Listed::told_apart).collect()));
    }
    if one.is_open {
        let fix = serde_json::json!({"steps": [{"set": {"song.name": to}}]});
        let refusal = Refusal::new(
            format!("{:?} is the song that's open now", one.name),
            format!("Rename it with `edit`: {fix}"),
        );
        return Err(No::Theirs(refusal));
    }
    let now = songs.renames(one, to)?;
    Ok((one.name.clone(), now))
}

/// Has another song open in place of this one, and comes back once the one before is closed. `name`: of the one to open, or of
/// the new one. After a refusal the song that was open still is.
pub fn open_another<A: Asks>(asks: &A, which: Which, name: &str) -> Result<Went, No> {
    // First whether it may be done at all, so that nothing is made for nothing.
    let (may, gives): (May, Gives) = (A::may, A::songs);
    let songs = asks.turn(move |call| {
        may(call)?;
        gives(call, which == Which::Copy).map_err(cant)
    })??;
    if which != Which::Open {
        // Before the disk is asked which others there are.
        songs.may_be_called(name)?;
    }
    // What's open then, and which one is to be open and where that is.
    let looks = || {
        let (all, missing) = songs.all_and_missing().map_err(cant)?;
        let before = all.iter().find(|one| one.is_open);
        let before = before.map_or(String::new(), |one| one.name.clone());
        if which != Which::Open {
            let now = songs.may_make(name, &all)?;
            return Ok((before, now, vec![], PathBuf::new()));
        }
        let (one, others) = named(&all, name, &missing)?;
        if one.is_open {
            // Whoever named the open one perhaps meant another.
            let is_clear = others.is_empty();
            let all = [one].into_iter().chain(others);
            return Err(match is_clear {
                true => No::IsOpen(one.name.clone()),
                false => No::Several(all.map(Listed::told_apart).collect()),
            });
        }
        let others = others.into_iter().map(|one| one.name.clone());
        Ok((before, one.name.clone(), others.collect(), one.at.clone()))
    };
    // A wrong name is refused before anything is waited for.
    looks()?;
    until_saved(asks)?;
    // The one before this may only have closed now, and then its folder got its name.
    let (before, now, also, at) = looks()?;

    let made = match which {
        Which::Open => songs.opens(&at),
        Which::New => songs.makes(name),
        Which::Copy => songs.copies(name, &|| has_time(asks).is_ok()),
    };
    let went = puts_in_place(asks, which, &now, before, made?)?;
    Ok(Went { also, ..went })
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

/// The song that's open goes on under another name.
#[derive(Debug)]
pub(crate) struct WentAs {
    /// What it's called in the list now.
    pub now: String,
    /// What it was called, as the one that stayed behind still is.
    pub before: String,
    /// What couldn't be brought along, by name.
    pub left_out: Vec<String>,
}

/// "Save as", which works in every state that the song can be in. `may`: whether whoever asks may do that now.
pub(crate) fn save_as<A: Asks>(
    asks: &A,
    name: &str,
    may: fn(&Call) -> Result<(), Refusal>,
) -> Result<WentAs, No> {
    let gives: Gives = A::songs;
    let songs = asks.turn(move |call| {
        may(call)?;
        gives(call, false).map_err(cant)
    })??;
    songs.may_be_called(name)?;
    let all = songs.all().map_err(cant)?;
    let before = all.iter().find(|one| one.is_open);
    let before = before.map_or(String::new(), |one| one.name.clone());
    let now = songs.may_make(name, &all)?;
    has_time(asks)?;
    let left_out = songs.saves_as(name, &|| has_time(asks).is_ok())?;
    Ok(WentAs {
        now,
        before,
        left_out,
    })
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
        now: name.into(),
        also: vec![],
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
