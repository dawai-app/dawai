//! The song's versions: making one, naming one, and what windows are told of them. The thread that saves the song does the work,
//! so nothing here waits for the disk.
use super::OpenSong;
use link::{OfVersions, SongsWent, VersionRow, VersionsNow};
use song::Who;
use song::saving::{
    CantUse, CantVersion, MadeVersion, NewVersion, Saver, Version, Versions, version_name,
};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a window's thread waits for the disk. By then the window has been told.
const MOST: Duration = Duration::from_secs(30);

const NO_FOLDER: &str = "This song isn't kept in a folder, so it can't have versions";

/// What's to be told once the disk has done it. It waits for that, so it's for another thread.
type Later = Box<dyn FnOnce() -> SongsWent + Send>;

impl OpenSong {
    /// Makes a version of the song as it is now, with what still waits to land, unless nothing has changed since the one it's on.
    /// `called`: what the agent is called that wants it, if it's one. Nothing if the song isn't kept in a folder.
    pub(crate) fn makes_version(
        &mut self,
        name: Option<String>,
        who: &Who,
        called: Option<&str>,
    ) -> Option<Receiver<Result<MadeVersion, CantVersion>>> {
        // People go first, and so does everything that was done before this.
        self.save_soon();
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let new = NewVersion {
            name,
            date: since.map_or(0, |since| since.as_millis() as i64),
            who: who.clone(),
            called: called.map(String::from),
        };
        let song = self.stage.song();
        Some(self.saver.as_mut()?.make_version(song, new))
    }

    /// All of them, as far as the thread that saves knows them yet.
    pub(crate) fn saved_versions(&self) -> Option<Arc<Versions>> {
        self.saver.as_ref()?.versions()
    }

    /// What a window wants of them, begun here and now: a new one has the song as it is when it's asked.
    pub(crate) fn does_to_versions(&mut self, wants: OfVersions) -> Later {
        let typed = match &wants {
            OfVersions::New(name) => name.as_deref().unwrap_or_default(),
            OfVersions::Name(_, name) => name,
        };
        let name = match version_name(typed) {
            Ok(name) => name,
            Err(wrong) => return no_name(wrong),
        };
        match wants {
            OfVersions::New(_) => {
                let who = self.you.who.clone();
                let told = self.makes_version(name, &who, None);
                Box::new(move || match hears(told) {
                    Ok(MadeVersion { version, same }) => SongsWent::Version { version, same },
                    Err(why) => cant("There's no new version", why),
                })
            }
            OfVersions::Name(number, _) => {
                let told = self.saver.as_mut();
                let told = told.map(|saver| saver.name_version(number, name));
                Box::new(move || match hears(told) {
                    Ok(()) => SongsWent::Done,
                    Err(why) => cant("The version's name is as it was", why),
                })
            }
        }
    }

    /// Whether windows will soon have something else to be told of them.
    pub(crate) fn versions_are_behind(&self) -> bool {
        self.saver.as_ref().is_some_and(Saver::versions_are_behind)
    }

    /// Another number whenever there's news of them.
    pub(crate) fn versions_edition(&self) -> u64 {
        let all = self.saver.as_ref().and_then(Saver::versions);
        all.map_or(0, |all| all.edition)
    }

    /// For windows, if it isn't what they know.
    pub(super) fn versions_for_windows(&self, known: u64) -> Option<(u64, VersionsNow)> {
        let now = self.saver.as_ref()?.versions()?;
        if now.edition == known {
            return None;
        }
        let all = now.all.iter().map(|one| self.row_of_a_version(one));
        let on = now.on.map(|on| (on.version, on.changed));
        let all = all.collect();
        Some((now.edition, VersionsNow { all, on }))
    }

    fn row_of_a_version(&self, one: &Version) -> VersionRow {
        let about = one.about.as_ref();
        VersionRow {
            version: one.number,
            name: about.and_then(|about| about.name.clone()),
            date: about.map_or(0, |about| about.date),
            by: about.map_or(String::new(), |about| {
                self.who_made_it(&about.who, about.called.as_deref())
            }),
            cant: one.cant,
        }
    }

    /// An agent is called what it was then. Of another person the song's own list knows the name.
    fn who_made_it(&self, who: &Who, called: Option<&str>) -> String {
        if who.counts_as(&self.you.who) {
            return "You".into();
        }
        let known = || {
            let known = self.known.get(who).map(|one| &*one.name);
            known.filter(|name| *name != who.id())
        };
        called.or_else(known).unwrap_or_default().into()
    }
}

/// What the thread that saves says, once it does.
fn hears<T>(told: Option<Receiver<Result<T, CantVersion>>>) -> Result<T, CantVersion> {
    let told = told.ok_or_else(|| CantVersion::Couldnt(String::new()))?;
    let went = told.recv_timeout(MOST);
    went.unwrap_or_else(|_| Err(CantVersion::Couldnt("the song isn't being saved".into())))
}

fn no_name(wrong: String) -> Later {
    Box::new(move || SongsWent::NotRenamed {
        wrong,
        fix: "Choose another name".into(),
        beside: None,
    })
}

/// `what` didn't come of it.
fn cant(what: &str, why: CantVersion) -> SongsWent {
    let (wrong, fix) = match why {
        CantVersion::NotThere => ("That version isn't there".into(), "Choose another one"),
        CantVersion::Cant(CantUse::Newer) => (
            format!("{what}: it was made by a newer dawai"),
            "Update dawai to use it",
        ),
        CantVersion::Cant(CantUse::Damaged) => (
            format!("{what}: its file is damaged"),
            "It's left as it is. Choose another one",
        ),
        CantVersion::DiskFull => (
            format!("{what}: the disk is full"),
            "Make room, and then try again",
        ),
        CantVersion::Couldnt(why) if why.is_empty() => {
            (NO_FOLDER.into(), "Open a song that is, or make a new one")
        }
        CantVersion::Couldnt(why) => (format!("{what}: {why}"), "Try again in a moment"),
    };
    SongsWent::NotDone {
        wrong,
        fix: fix.into(),
    }
}
