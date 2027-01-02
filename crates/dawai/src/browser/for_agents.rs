//! The folders that a person picked, for agents: what `find` lists and looks through, and a sound that an edit uses. They only get
//! names and numbers. **Nothing here begins to read a folder,** tries one again or changes the list: a person does that, in a
//! window. So macOS never asks anything because of an agent.
use super::brings::{Brings, No};
use super::inside::Wanted;
use super::{Browser, LOOKS};
use crate::fresh::Fresh;
use crate::from_window::Passing;
use crate::library::Why;
use link::{Browses, CantRead, Coming, ListedFolder, WantsSounds};
use std::collections::HashMap;
use tools::{AddedFolder, FolderIs, Folders, FoundFile, Imported, NotImported};

impl Folders for Browser {
    fn list(&self) -> Vec<AddedFolder> {
        let all = Browses::folders(self).folders.into_iter();
        // The songs folder is only worth a line for the sounds in it. They have another way to songs.
        let has_sounds = |one: &ListedFolder| one.has.is_some_and(|has| has.sounds > 0);
        let all = all.filter(|one| one.is_picked || has_sounds(one));
        all.map(added).collect()
    }

    fn finds(&self, text: &str, most: usize) -> (Vec<FoundFile>, usize) {
        let wants = WantsSounds {
            text: text.into(),
            ..WantsSounds::default()
        };
        // Without a folder that has to be there, there's always an answer.
        let found = self.looks_for(&wants).unwrap_or_default();
        let picked = self.picked.all_to_browse().into_iter();
        let picked = picked.map(|(number, folder)| (number, folder.name().to_string()));
        let called: HashMap<u64, String> = picked.collect();
        let sounds = found.sounds.into_iter().take(most).map(|one| FoundFile {
            number: one.number,
            name: one.name,
            folder: called.get(&one.folder).cloned().unwrap_or_default(),
            lies_in: one.lies_in.map(|(_, name)| name),
            is_only_online: one.is_only_online,
            length: one.length,
        });
        (sounds.collect(), found.all)
    }
}

pub(super) fn added(one: ListedFolder) -> AddedFolder {
    use link::FolderIs as Is;
    let (is, so_far) = match one.is {
        Is::NotRead => (FolderIs::NotRead, 0),
        Is::Waiting | Is::OthersHang => (FolderIs::Waiting, 0),
        Is::Reading(so_far) => (FolderIs::Reading, so_far),
        Is::Quiet(so_far) => (FolderIs::Quiet, so_far),
        Is::NotAnswering => (FolderIs::NotAnswering, 0),
        Is::Read => (FolderIs::Read, 0),
        Is::Cant(why) => {
            let is = match why {
                CantRead::Gone => FolderIs::Gone,
                CantRead::NotAllowed => FolderIs::NotAllowed,
                CantRead::OnlyOnline => FolderIs::OnlyOnline,
                CantRead::NotAnswering => FolderIs::NotAnswering,
                CantRead::MayNot(_) => FolderIs::Replaced,
                CantRead::Failed => FolderIs::CantBeRead,
            };
            (is, 0)
        }
    };
    let has = one.has.unwrap_or_default();
    AddedFolder {
        name: one.name,
        is,
        sounds: has.sounds.max(so_far),
        are_more: has.only_the_first,
        left_out: has.left_out,
    }
}

impl Browser {
    /// Brings the sound with this number into a song's folder, as a window does. The library's thread reads the original, and this
    /// one writes down what comes of it and then has that read. So it never waits for that disk for longer than the disk may take
    /// to answer. With why it can't comes what the sound is called, if there's one.
    pub(crate) fn brings_in(
        &self,
        number: u64,
        fresh: &Fresh,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<Imported, (Option<String>, NotImported)> {
        let (folder, sound) = self
            .sound_of(number)
            .ok_or((None, NotImported::NotListed))?;
        let name = sound.name();
        let wanted = Wanted::found(folder, &sound);
        let brings = Brings::new(self.me.clone(), number, wanted);
        let mut passing = Passing::new(fresh.clone());
        let went = takes_all(brings, &mut passing, is_wanted);
        let went = went.and_then(|()| passing.read(&name, is_wanted));
        went.map_err(|why| (Some(name), why))
    }
}

/// The original is let go of once this ends.
fn takes_all(
    mut brings: Brings,
    passing: &mut Passing,
    is_wanted: &dyn Fn() -> bool,
) -> Result<(), NotImported> {
    let (mut bytes, mut has) = (0, 0);
    while is_wanted() {
        match brings.goes_on(LOOKS).map_err(not_imported)? {
            Coming::Waits => {}
            Coming::Begins(long) => {
                passing.begins(long)?;
                bytes = long;
            }
            Coming::Piece(piece) => {
                has += piece.len() as u64;
                if has > bytes {
                    return Err(NotImported::Changed);
                }
                passing.piece(&piece)?;
            }
            Coming::End if has < bytes => return Err(NotImported::Changed),
            Coming::End => return Ok(()),
        }
    }
    Err(NotImported::Stopped)
}

fn not_imported(no: No) -> NotImported {
    match no {
        No::NotListed => NotImported::NotListed,
        No::Cant(Why::Gone) => NotImported::Gone,
        No::Cant(Why::NotAllowed) => NotImported::NotAllowed,
        No::Cant(Why::OnlyOnline) => NotImported::OnlyOnline,
        No::Cant(Why::NotAnswering) => NotImported::NotAnswering,
        // That's only for a recording in a song, which agents have no number of.
        No::Cant(Why::Changed) => NotImported::Changed,
        No::Cant(Why::NotSafe | Why::MayNot(_) | Why::Failed) => {
            NotImported::NoAccess("the Mac couldn't open it".into())
        }
    }
}

#[cfg(test)]
mod tests;
