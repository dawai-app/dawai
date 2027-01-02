//! "Save as": the song that's open goes on in another folder under another name, and the one it came from stays as it was. Nobody is
//! sent away, and nothing stops playing: for the sound it's the same song. How it's copied is in `song::saving`, and what becomes of
//! the two folders in `shelf/save_as.rs`.
use super::OpenSong;
use crate::browser::Browser;
use crate::for_a_person::say;
use crate::known::KeepsIn;
use crate::owner::Back;
use crate::shelf::{SavingAs, There};
use link::Once;
use song::saving::{Half, NotGone, Samples, WentOn, Whole};
use song::{By, Id, Step};
use stage::{Ask, When};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use tools::{Holds, No, Refusal, check_new_name};

/// It's done.
pub(crate) struct SavedAs {
    /// What windows know the song by now.
    pub song: u64,
    /// What couldn't be brought along, by name.
    pub left_out: Vec<String>,
}

/// What's taken on the song's thread to begin with.
struct Begun {
    there: There,
    browser: Option<Arc<Browser>>,
    whole: Whole,
    samples: Samples,
    /// The recordings that only agents' private tries need, each with what it's called.
    tried: Vec<(String, String)>,
    /// So that none of those goes before the song is in one folder alone, also if its try is dropped meanwhile.
    held: Vec<Arc<dyn Holds>>,
}

type Told = Receiver<Result<WentOn, NotGone>>;

/// Where the new song is to be, and its folder if that's to be the one used last from now on.
type Goes = (Option<KeepsIn>, PathBuf);

impl OpenSong {
    pub(crate) fn has_back(&mut self, back: Back) {
        self.back = back;
    }

    /// To this song's own thread, and which song it is.
    pub(crate) fn way_back(&self) -> (Back, u64) {
        (self.back.clone(), self.run())
    }

    /// Only one goes on at a time.
    fn begins_to_save_as(&mut self, saving: &Arc<SavingAs>) -> Result<Begun, No> {
        if self.saving_as.strong_count() > 0 {
            let wrong = "This song is being saved under another name already";
            return Err(Refusal::new(wrong, "Wait until that's done").into());
        }
        let there = self.there().map_err(|why| No::Cant(why.into()))?;
        let Some(samples) = self.samples.clone() else {
            return Err(No::Cant(
                "this song isn't kept in a folder".to_string().into(),
            ));
        };
        self.saving_as = Arc::downgrade(saving);
        Ok(Begun {
            there,
            browser: self.folders(),
            whole: Whole::of(self.stage.song(), &self.known, &self.beside),
            samples,
            tried: self
                .private
                .values()
                .flat_map(tools::Tries::recordings)
                .collect(),
            held: { self.private.values() }
                .flat_map(tools::Tries::holds)
                .collect(),
        })
    }

    /// Whoever wants that has thought better of it. Once the song has gone over it's too late, and this is nothing.
    pub(crate) fn stops_saving_as(&self) {
        if let Some(saving) = self.saving_as.upgrade() {
            saving.stops();
        }
    }

    /// Everything that was done until now is in both songs, and what comes after only in the new one. Until the one before is closed no
    /// other song can be opened: that's as long as somebody has the second of these.
    fn goes_over(&mut self, saving: &SavingAs, half: Half) -> Option<(Told, Arc<()>)> {
        // If somebody has just renamed its folder in Finder, that's the name of the one that stays.
        self.follows_finder();
        let was = self.calls_itself().to_string();
        self.save_soon();
        let saver = self.saver.as_mut()?;
        saver.save_beside(&self.beside);
        let _ = saving.was.set(was);
        saving.goes(true);
        // If yet another is still being closed, it's until both are.
        let is_closing = self.closing.upgrade().unwrap_or_default();
        self.closing = Arc::downgrade(&is_closing);
        Some((saver.goes_on_in(self.stage.song(), half), is_closing))
    }

    /// The song has gone over to another folder. It gets its new name as a change by dawai itself, so that nobody's undo takes it for
    /// their own, unless somebody has renamed it meanwhile. For everybody who was here it's still the same song. `before`: the place of
    /// the one it came from.
    pub(super) fn has_gone_over(&mut self, before: usize) {
        let (Some(saving), Some(shelf)) = (self.saving_as.upgrade(), &self.shelf) else {
            return;
        };
        saving.goes(false);
        let was = saving.was.get().cloned().unwrap_or_default();
        shelf.has_gone_over(before, &was, &saving.name);
        let (now, folder) = (shelf.open(), shelf.folder_name());
        for knows in self.knows.values_mut().filter(|knows| **knows == before) {
            *knows = now;
        }
        if self.calls_itself() == was && was != saving.name {
            let since = SystemTime::now().duration_since(UNIX_EPOCH);
            let date = since.map_or(0, |since| since.as_millis() as i64);
            let by = By::new(&self.known.dawai(), date, 1);
            self.tells_who_there_is();
            let steps = vec![Step::set(Id::SONG, "name", saving.name.clone())];
            if let Err(no) = self.edit(steps, Ask::agent(by).at(When::Now)) {
                // It gets its folder's name when it's next opened.
                say(&format!("the song couldn't get its new name: {no}"));
                return;
            }
        }
        self.save_soon();
        if let Some(saver) = &mut self.saver {
            saver.agrees(&folder);
        }
    }
}

impl OpenSong {
    /// Every window hears who did it. Only once the new song really is the open one, with its name and number. `before`: the place of the
    /// one it came from.
    fn tells_that_its_saved_as(&mut self, saving: &SavingAs, before: usize, left_out: Vec<String>) {
        let name = self.calls_itself().to_string();
        let Some(shelf) = self.shelf.as_ref().filter(|shelf| shelf.open() != before) else {
            return;
        };
        let was = shelf.called(before, &name);
        self.tells_once(Once::SavedAs {
            by: saving.by.clone(),
            name,
            before: (before as u64 + 1, was),
            left_out,
        });
    }
}

/// On a thread of its own, which can wait and gives way to the music from then on. `run`: the song that it's about. `goes` says where the
/// new one is to be, once it's known that it may be made. It goes on however long it takes, until somebody stops it or opens another
/// song. After a refusal the song is where it was, as if nothing had been.
pub(crate) fn saves_as(
    back: &Back,
    run: u64,
    saving: Arc<SavingAs>,
    goes: impl FnOnce(&There, Option<&Browser>) -> Result<Goes, No>,
) -> Result<SavedAs, No> {
    let gone = |why: String| No::Cant(why.into());
    let another = || No::from(Refusal::new("Another song was opened meanwhile", ""));
    // Copying is long work that nobody hears. The step isn't done here, but on the thread that saves.
    let _ = system::gives_way(); // if it's refused it only gives way less
    // Before any disk is asked.
    check_new_name(&saving.name, [])?;
    let begins = saving.clone();
    let begun = back.ask(move |open| match open.run() == run {
        true => open.begins_to_save_as(&begins).map(Some),
        false => Ok(None),
    });
    let begun = begun.map_err(gone)??;
    let Begun {
        there,
        browser,
        whole,
        samples,
        tried,
        held: _tried,
    } = begun.ok_or_else(another)?;
    let (folder, to) = goes(&there, browser.as_deref())?;
    let cant = |why| there.cant_save_as(&saving.name, &to, why);
    let mut half = Half::make(&to, whole, tried, &samples, saving.clone()).map_err(cant)?;

    // From here until it has gone over no recording comes in.
    let held = half.holds(&samples).map_err(cant)?;
    let takes = saving.clone();
    let went = back.ask(move |open| match open.run() == run {
        true => Some(open.goes_over(&takes, half)),
        false => None,
    });
    let unsaved = || gone("the song isn't being saved any more".into());
    let (told, is_closing) = went
        .map_err(gone)?
        .ok_or_else(another)?
        .ok_or_else(unsaved)?;
    let went = told.recv();
    drop(held);
    let went = went.map_err(|_| unsaved())?;
    let WentOn {
        left_out,
        before,
        closes,
        note,
    } = went.map_err(|no| cant(no.why.clone()))?;
    there.has_saved_as(folder.as_ref(), &to);
    let (saved, before_it, out) = (saving.clone(), there.open_place(), left_out.clone());
    let song = back.ask(move |open| {
        open.follows_finder();
        open.notes.extend(note);
        open.tells_that_its_saved_as(&saved, before_it, out);
        open.number()
    });
    let was = saving.was.get().cloned().unwrap_or_default();
    // Nobody waits for the old disk. Without a thread it's let go of here, and nothing is lost: all of it is in the new song.
    let closing = thread::Builder::new().name("closing".into());
    let _ = closing.spawn(move || {
        let _is_closing = is_closing;
        for wrong in there.closes_the_one_before(&before, &was, closes) {
            say(&wrong);
        }
    });
    Ok(SavedAs {
        song: song.map_err(gone)?.unwrap_or_default(),
        left_out,
    })
}
