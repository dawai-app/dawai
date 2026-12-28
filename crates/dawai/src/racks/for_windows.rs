//! The saved racks for a person's window: the list it's told, what it wants done to them, and one on its way into the song.
use super::*;
use crate::bring_in::bring_in;
use crate::fresh::Fresh;
use crate::from_window::{Came, CameIn, refused};
use crate::open_song::ToCompare;
use link::{BringsRack, BroughtRack, Cant, CantUse, NotTaken, OfRacks, SongsWent};
use std::sync::atomic::Ordering;
use tools::{Imported, NotImported};

const TRY_AGAIN: &str = "Look whether the disk has room, and then try again";

/// As it's said of a rack in a song.
const BY_ITS_NAME: &str = "It's text of up to 200 characters, on one line";

/// The row of one that has just been read or saved.
pub(super) fn row(
    number: u64,
    name: &str,
    by: Option<&str>,
    rack: &Result<Arc<SavedRack>, Wrong>,
    nodes: &Nodes,
) -> Arc<link::SavedRow> {
    let has = match rack {
        Ok(rack) => {
            let (sort, holds) = rack.about(nodes);
            Ok((sort, holds.into_iter().map(String::from).collect()))
        }
        Err(Wrong::Newer(_)) => Err(CantUse::Newer),
        Err(Wrong::Damaged(_)) => Err(CantUse::Unreadable),
    };
    Arc::new(link::SavedRow {
        number,
        name: name.into(),
        by: by.map(String::from),
        has,
    })
}

impl Racks {
    /// The list, if it isn't the one that was `known`, and by what it's known from now on. That's never 0. It doesn't wait for
    /// the disk.
    pub(crate) fn now(&self, known: u64) -> Option<(u64, link::RacksNow)> {
        let list = self.0.list();
        let now = list.changes + 1;
        if now == known {
            return None;
        }
        let racks = match &list.went {
            None => link::RacksNow::Reading,
            Some(Err(why)) => link::RacksNow::Cant(why.clone()),
            Some(Ok(())) => {
                link::RacksNow::Read(list.here.values().map(|one| one.row.clone()).collect())
            }
        };
        Some((now, racks))
    }

    fn find(&self, number: u64) -> Option<Saved> {
        self.0.list().here.get(&number).cloned()
    }

    /// What a window wants done, begun on the song's thread. What it gives is for another one, because it waits for the disk.
    pub(crate) fn does(
        &self,
        wants: OfRacks,
        save: impl FnOnce(Id) -> Result<RackToSave, Refusal>,
    ) -> Box<dyn FnOnce() -> SongsWent + Send> {
        let racks = self.clone();
        let no = |wrong: String, fix: &str| SongsWent::NotDone {
            wrong,
            fix: fix.into(),
        };
        match wants {
            OfRacks::Save(rack) => {
                let to_save = save(rack);
                Box::new(move || {
                    let to_save = match to_save {
                        Ok(to_save) => to_save,
                        Err(Refusal { wrong, fix, .. }) => return no(wrong, &fix),
                    };
                    match racks.save_or_say(to_save) {
                        Ok(went) => SongsWent::Saved(link::RackSaved {
                            number: went.number,
                            name: went.name,
                            beside: went.beside,
                            without: went.without,
                        }),
                        Err(tools::Refusal { wrong, fix }) => no(wrong, &fix),
                    }
                })
            }
            OfRacks::Remove(number) => Box::new(move || match racks.remove(number) {
                Ok(()) => SongsWent::Done,
                Err(why) if why == GONE => no(
                    "This rack isn't in the browser any more".into(),
                    "Choose another one",
                ),
                Err(why) => no(format!("This rack can't be removed: {why}"), TRY_AGAIN),
            }),
            OfRacks::BringBack(number) => Box::new(move || match racks.bring_back(number) {
                Ok(()) => SongsWent::Done,
                Err(why) if why == NOT_BACK => no(
                    "This rack can't be brought back any more".into(),
                    "Save it again from a song that has it",
                ),
                Err(why) => no(format!("This rack can't be brought back: {why}"), TRY_AGAIN),
            }),
            OfRacks::Rename(number, name) => Box::new(move || match racks.rename(number, &name) {
                Ok(()) => SongsWent::Done,
                Err(NotDone::Taken(beside, its)) => SongsWent::NotRenamed {
                    wrong: format!("“{its}” is taken already"),
                    fix: "Choose another name".into(),
                    beside: Some(beside),
                },
                Err(NotDone::BadName) => SongsWent::NotRenamed {
                    wrong: "A rack can't have this name".into(),
                    fix: BY_ITS_NAME.into(),
                    beside: None,
                },
                Err(why) => not_done(why, "renamed"),
            }),
            OfRacks::Replace { new, old } => Box::new(move || match racks.replace(new, old) {
                Ok(()) => SongsWent::Done,
                Err(why) => not_done(why, "replaced"),
            }),
        }
    }

    /// [Saves](Self::save) one. If that fails, this is what whoever asked is told, a person or an agent.
    pub(super) fn save_or_say(&self, to_save: RackToSave) -> Result<IsSaved, tools::Refusal> {
        let name = to_save.rack.name.clone();
        let went = self.save(to_save);
        went.map_err(|why| {
            tools::Refusal::new(format!("{name} isn't saved: {why}"), what_helps(&why))
        })
    }

    /// Gets one ready to come into a song. It's quick.
    pub(crate) fn comes(&self, number: u64) -> Result<Comes, NotTaken> {
        if self.0.list().went.is_none() {
            let wrong = "Your saved racks haven't been read yet";
            let fix = "Wait a moment, and then try again";
            return Err(NotTaken::new(Cant::Busy, wrong, fix));
        }
        let saved = self.find(number).ok_or_else(gone)?;
        let rack = saved.rack.map_err(cant_use)?;
        Ok(Comes {
            number,
            rack,
            at: self.0.folder(number),
            fresh: None,
            compares: None,
            came: Arc::default(),
        })
    }
}

fn not_done(why: NotDone, done: &str) -> SongsWent {
    let (wrong, fix) = match why {
        NotDone::Gone => {
            let no = gone();
            (no.wrong, no.fix)
        }
        NotDone::CantUse(wrong) => {
            let no = cant_use(wrong);
            (no.wrong, no.fix)
        }
        NotDone::Couldnt(why) => (
            format!("This rack can't be {done}: {why}"),
            TRY_AGAIN.into(),
        ),
        // Only for a name that somebody typed.
        NotDone::Taken(..) | NotDone::BadName => {
            (format!("This rack can't be {done}"), BY_ITS_NAME.into())
        }
    };
    SongsWent::NotDone { wrong, fix }
}

fn cant_use(wrong: Wrong) -> NotTaken {
    match wrong {
        Wrong::Newer(_) => {
            let wrong = "This rack was saved by a newer dawai";
            NotTaken::new(Cant::Unsupported, wrong, "Update dawai to use it")
        }
        Wrong::Damaged(_) => damaged("This rack's file is damaged"),
    }
}

fn what_helps(why: &NotSaved) -> &'static str {
    match why {
        NotSaved::Missing(_) | NotSaved::Changed(_) => {
            "Put the file back, or take the sample out of the rack"
        }
        NotSaved::TooMany(_) => "Save a smaller one",
        NotSaved::NoRoom => "Make room on the disk, and then try again",
        NotSaved::Couldnt(_) => TRY_AGAIN,
    }
}

fn gone() -> NotTaken {
    let wrong = "This rack isn't in the browser any more";
    NotTaken::new(Cant::Gone, wrong, "Choose another one")
}

fn damaged(wrong: impl Into<String>) -> NotTaken {
    let fix = "Choose another one, or save it again from a song that has it";
    NotTaken::new(Cant::Damaged, wrong, fix)
}

/// Copies the recordings of one rack into the song, on the thread of its connection.
pub(crate) struct Comes {
    pub number: u64,
    pub rack: Arc<SavedRack>,
    /// Its own folder.
    at: PathBuf,
    /// Where its recordings go. Without any it needs none.
    pub fresh: Option<Fresh>,
    /// If it's to take the place of a track's sound.
    pub compares: Option<ToCompare>,
    pub came: Arc<Came>,
}

impl Comes {
    pub fn has_files(&self) -> bool {
        files(&self.rack).next().is_some()
    }
}

impl BringsRack for Comes {
    fn brings(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken> {
        let goes_on = || !self.came.is_over.load(Ordering::Relaxed) && is_wanted();
        let mut all = vec![];
        if let Some(fresh) = &self.fresh {
            // Each once, also if several samples have it.
            for (file, name) in self.files() {
                all.push(self.one(file, name, fresh, &goes_on)?);
            }
        }
        let compares = self.compares.take();
        let instead = compares
            .map(|one| one.compares(&all, &goes_on))
            .transpose()?;
        // It may have stopped halfway.
        if !goes_on() {
            return Err(refused(&self.rack.name, NotImported::Stopped));
        }
        let rack = BroughtRack {
            number: self.number,
            rack: self.rack.clone(),
            instead,
        };
        // There's only ever one, so nothing is there yet.
        let _ = self.came.one.set(CameIn::Rack(rack, all));
        Ok(())
    }
}

impl Comes {
    fn one(
        &self,
        file: &str,
        name: &str,
        fresh: &Fresh,
        goes_on: &dyn Fn() -> bool,
    ) -> Result<Imported, NotTaken> {
        let open = self.opens(file, name)?;
        let one = bring_in(open, name, fresh, goes_on).map_err(|why| refused(name, why))?;
        // The file is called by what's in it, in every song.
        match one.new.file == file {
            true => Ok(one),
            false => Err(damaged(format!(
                "The file of its sample {name} is damaged or another one"
            ))),
        }
    }

    /// Its recordings, each once, with the name of a sample that has it.
    pub fn files(&self) -> BTreeMap<&str, &str> {
        files(&self.rack).collect()
    }

    /// One of those. It waits for the disk.
    pub fn opens(&self, file: &str, name: &str) -> Result<File, NotTaken> {
        let samples = self.at.join(SAMPLES);
        let path = samples.join(file);
        let is_there = is_folder(&samples).and_then(|there| {
            // A pipe would never answer, and a link leads somewhere else.
            Ok(there && fs::symlink_metadata(&path)?.is_file())
        });
        let of = format!("The file of its sample {name}");
        let open = match is_there {
            Ok(true) => File::open(&path),
            Ok(false) => Err(ErrorKind::NotFound.into()),
            Err(e) => Err(e),
        };
        open.map_err(|e| match e.kind() {
            // Another window can have removed it just now.
            ErrorKind::NotFound if !is_folder(&self.at).unwrap_or(false) => gone(),
            ErrorKind::NotFound => damaged(format!("{of} is missing")),
            _ => NotTaken::new(
                Cant::Disk,
                format!("{of} can't be read: {}", told(e)),
                TRY_AGAIN,
            ),
        })
    }
}
