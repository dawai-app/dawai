//! The song's versions: making one, naming one, and what windows are told of them. The thread that saves the song does the work,
//! so nothing here waits for the disk.
use super::OpenSong;
use crate::owner::Back;
use crate::you::You;
use link::{AtVersion, OfVersions, Once, SongsWent, VersionRow, VersionsNow};
use song::saving::{
    BesideLine, CantUse, CantVersion, Did, MadeVersion, NewVersion, Opened, ReadVersion, Saver,
    Version, Versions, version_name,
};
use song::{By, Change, People, Who};
use stage::{Ask, Opening, Opens, Refused};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a window's thread waits for the disk. By then the window has been told.
const MOST: Duration = Duration::from_secs(30);

const NOT_OPENED: &str = "The version isn't opened";

/// How often the work until then is made a version before it gives up, because agents go on changing the song.
const TIMES: usize = 5;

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
        let new = new_version(name, who, called);
        let song = self.stage.song();
        Some(self.saver.as_mut()?.make_version(song, new))
    }

    /// The song in one of them, to be opened. Nothing if the song isn't kept in a folder.
    pub(crate) fn reads_version(
        &mut self,
        number: u64,
    ) -> Option<Receiver<Result<ReadVersion, CantVersion>>> {
        Some(self.saver.as_mut()?.read_version(number))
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
            OfVersions::Open(_) => "",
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
            // That takes turns on the song's thread: see `opens`.
            OfVersions::Open(_) => Box::new(|| cant(NOT_OPENED, CantVersion::NotThere)),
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

    /// The song becomes what's in `version`, all but its name, in one change that one undo takes back. `made` is the version that
    /// has the work until then, as the song was after the change `upto`. Nothing if something has changed since: then it may be in
    /// no version. Otherwise it gives what came of it, and nothing if the song was the same as that version already.
    ///
    /// `ask`: who opens it, and when it's heard. `called`: what the agent is called, if it's one.
    pub(crate) fn opens_version(
        &mut self,
        version: &ReadVersion,
        made: MadeVersion,
        upto: u64,
        ask: Ask,
        called: Option<&str>,
    ) -> Option<Result<Option<Opening>, Refused>> {
        if self.newest() != upto {
            return None;
        }
        let (by, is_person) = (ask.by.clone(), ask.person);
        let dawai = Who::new(Who::DAWAI);
        let dawais = By {
            who: dawai.clone(),
            ..by.clone()
        };
        let title = match &version.name {
            Some(name) => format!("opened “{name}”"),
            None => format!("opened Version {}", version.number),
        };
        let opens = Opens {
            song: &version.song,
            title: &title,
            kept_in: made.version,
        };
        let tempo = self.stage.tempo();
        let spares = self.spares_stay();
        let went = self.stage.opens_version(opens, ask, dawais);
        self.has_spares_back(spares);
        let opening = match went {
            Ok(Some(opening)) => opening,
            Ok(None) => return Some(Ok(None)),
            Err(no) => return Some(Err(no)),
        };
        for landed in &opening.landed {
            self.has_landed(Some(landed));
        }
        self.hand_over();
        if is_person {
            for landed in &opening.landed {
                self.what_rings_follows(vec![], Some(landed));
            }
        }
        self.what_rings_goes_by(tempo, is_person);
        self.keep_the_news();
        let is_dawais = |change: &Change| change.by.who == dawai;
        if self.stage.song().since(upto).any(is_dawais) {
            self.known.dawai();
            self.tells_who_there_is();
        }
        self.beside.add(BesideLine {
            after: self.newest(),
            date: by.date,
            who: by.who.clone(),
            name: called.map(String::from),
            did: Did::OpenedVersion {
                version: version.number,
                change: opening.number,
            },
        });
        self.tells_once(Once::VersionOpened {
            change: opening.number,
            by: by.who,
            version: version.number,
            name: version.name.clone(),
            made: (!made.same).then_some(made.version),
        });
        // The line comes after the change it names.
        self.save_soon();
        if let Some(saver) = &mut self.saver {
            saver.save_beside(&self.beside);
        }
        Some(Ok(Some(opening)))
    }

    /// Goes to the version that this song was to be opened at, right after it has been opened, and says how that went.
    pub(super) fn goes_to(&mut self, at: ToVersion) -> AtVersion {
        let version = at.number;
        let cant = |why| AtVersion::Cant { version, why };
        let Ready { read, made, upto } = match at.ready {
            Ok(ready) => ready,
            Err(why) => return cant(why),
        };
        let ask = Ask::person(self.recorded_by());
        match self.opens_version(&read, made, upto, ask, None) {
            Some(Ok(opening)) => AtVersion::Opened {
                version,
                change: opening.map(|one| one.number),
                made: (!made.same).then_some(made.version),
            },
            Some(Err(_)) | None => cant("failed"),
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
        let (you, known) = (&self.you.who, &self.known);
        let all = now.all.iter().map(|one| row_of_a_version(one, you, known));
        let on = now.on.map(|on| (on.version, on.changed));
        let all = all.collect();
        Some((now.edition, VersionsNow { all, on }))
    }
}

/// `you`: the person at this Mac. `known`: the people of the song that it's a version of.
pub(crate) fn row_of_a_version(one: &Version, you: &Who, known: &People) -> VersionRow {
    let about = one.about.as_ref();
    VersionRow {
        version: one.number,
        name: about.and_then(|about| about.name.clone()),
        date: about.map_or(0, |about| about.date),
        by: about.map_or(String::new(), |about| {
            who_made_it(&about.who, about.called.as_deref(), you, known)
        }),
        cant: one.cant,
    }
}

/// An agent is called what it was then. Of another person the song's own list knows the name.
fn who_made_it(who: &Who, called: Option<&str>, you: &Who, known: &People) -> String {
    if who.counts_as(you) {
        return "You".into();
    }
    let known = || {
        let known = known.get(who).map(|one| &*one.name);
        known.filter(|name| *name != who.id())
    };
    called.or_else(known).unwrap_or_default().into()
}

/// The version that a song is to be opened at, while that song isn't open yet.
pub(crate) struct ToVersion {
    number: u64,
    /// Or why not, in one of the words that messages.ts has.
    ready: Result<Ready, &'static str>,
}

struct Ready {
    read: ReadVersion,
    made: MadeVersion,
    /// The song's last change by then.
    upto: u64,
}

/// Reads this version of a song that has just been opened, and then makes its latest work a version, if that's in none. It waits for
/// the disk. If the version can't be read, no other is made.
pub(crate) fn gets_ready(opened: &mut Opened, number: u64, you: &You) -> ToVersion {
    let mut reads = || -> Result<Ready, CantVersion> {
        let read = hears(Some(opened.saver.read_version(number)))?;
        // So that their name is on the disk before the version that they made.
        let _ = opened.people.person(&you.who, &you.name);
        opened.saver.save_people(&opened.people);
        let upto = opened.song.since(0).next_back();
        let upto = upto.map_or(0, |change| change.number);
        let made = opened
            .saver
            .make_version(&opened.song, new_version(None, &you.who, None));
        let made = hears(Some(made))?;
        Ok(Ready { read, made, upto })
    };
    let ready = reads().map_err(|why| match why {
        CantVersion::NotThere => "not_there",
        CantVersion::Cant(CantUse::Newer) => "newer",
        CantVersion::Cant(CantUse::Damaged) => "damaged",
        CantVersion::DiskFull | CantVersion::Couldnt(_) => "failed",
    });
    ToVersion { number, ready }
}

fn new_version(name: Option<String>, who: &Who, called: Option<&str>) -> NewVersion {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    NewVersion {
        name,
        date: since.map_or(0, |since| since.as_millis() as i64),
        who: who.clone(),
        called: called.map(String::from),
    }
}

/// Opens a version for a person, in the song with this `run`. It's read first, then the work until then is made a version if it's
/// in none, and only once that's on the disk does the song change. The song goes on meanwhile, and so do the agents: if one of them
/// changes something in between, that's made a version too. `is_wanted`: once nobody waits for it any more, nothing is opened.
pub(crate) fn opens(
    back: &Back,
    run: u64,
    number: u64,
    is_wanted: impl Fn() -> bool + Clone + Send + 'static,
) -> SongsWent {
    let went = opened(back, run, number, is_wanted);
    went.unwrap_or_else(|no| no)
}

fn opened(
    back: &Back,
    run: u64,
    number: u64,
    is_wanted: impl Fn() -> bool + Clone + Send + 'static,
) -> Result<SongsWent, SongsWent> {
    let not = |wrong: &str, fix: &str| SongsWent::NotDone {
        wrong: format!("{NOT_OPENED}: {wrong}"),
        fix: fix.into(),
    };
    let gone = |why: String| not(&why, "Try again in a moment");
    // Nothing if another song is open by now, or nobody waits.
    let is_on = move |open: &OpenSong| open.run() == run && is_wanted();
    let is_still = is_on.clone();
    let reading = back.ask(move |open| {
        if !is_still(open) {
            return None;
        }
        open.reads_version(number)
    });
    let version = hears(reading.map_err(gone)?).map_err(|why| cant(NOT_OPENED, why))?;
    let version = Arc::new(version);
    for _ in 0..TIMES {
        let is_still = is_on.clone();
        let making = back.ask(move |open| {
            let who = open.you.who.clone();
            let making = is_still(open).then(|| open.makes_version(None, &who, None));
            (open.newest(), making.flatten())
        });
        let (upto, making) = making.map_err(gone)?;
        let made = hears(making).map_err(|why| cant(NOT_OPENED, why))?;
        let (is_still, version) = (is_on.clone(), version.clone());
        let went = back.ask(move |open| match is_still(open) {
            true => {
                let ask = Ask::person(open.recorded_by());
                Some(open.opens_version(&version, made, upto, ask, None))
            }
            false => None,
        });
        match went.map_err(gone)? {
            None => return Err(not("that took too long", "Try again")),
            Some(Some(Ok(None))) => {
                let wrong = "the song is the same as that version already";
                return Err(not(wrong, "Open another one"));
            }
            Some(Some(Ok(Some(opening)))) => {
                let (change, made) = (opening.number, (!made.same).then_some(made.version));
                return Ok(SongsWent::OpenedVersion { change, made });
            }
            Some(Some(Err(no))) => {
                let (wrong, fix) = match no {
                    Refused::Stage { wrong, fix } => (wrong, fix),
                    Refused::Song(no) => (no.wrong.to_string(), no.fix.to_string()),
                    no @ Refused::PersonsLoop { .. } => (no.to_string(), "Try again".into()),
                };
                return Err(not(&wrong, &fix));
            }
            Some(None) => {}
        }
    }
    Err(not(
        "the song was being changed all the time",
        "Try again once the agents are done",
    ))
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
