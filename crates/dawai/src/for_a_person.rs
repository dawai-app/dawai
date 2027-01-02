//! What the person asks for in a window about their songs: which there are, a new one, a copy, another one, or a file of
//! this one, a new sample of some of its bars, or a sample cut into slices. The rules are in `tools`, the same as for agents. But nobody asks a person whether they really want it.
//! And what only a person can ask for: a new key for agents, another name for themselves, and to see in Finder where an exported file is.
//!
//! Each request has a thread, which waits for the disk and takes turns on the song's. `link` sees to it that there are few.
use crate::OpenSong;
use crate::bring_in::reason;
use crate::browser::Browser;
use crate::open_song::{SavedAs, opens as opens_version, saves_as};
use crate::owner::Back;
use crate::shelf::{SavingAs, There};
use crate::you::NotRenamed;
use link::{CutInto, InFolder, OfSongs, OfVersions, SongsAsked, SongsWent, WantsExport};
use serde_json::Map;
use song::{Id, Who};
use std::io::Write;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tools::{
    Asks, Because, Call, Cant, CutAt, Depth, Made, No, Refusal, Went, Which, begin_export,
    check_new_name, cut_sample, list_songs, make_sample, open_another, open_this,
};

/// How long it goes on at most, where it isn't the disk that hangs. By then the window has been told.
const MOST: Duration = Duration::from_secs(30);

/// The words are designer-4's (#379).
const NOT_SAVED: &str = "dawai couldn't save a new one. The old one still works, and nothing has changed for your agents.";

/// A person's request.
struct Person<W> {
    back: Back,
    who: Who,
    /// The song that was open when they asked, of those since dawai started.
    run: u64,
    until: Instant,
    /// Whether their window still waits for it.
    is_wanted: W,
}

/// On the song's thread, as soon as it's asked. `song`: the one it's about.
pub(crate) fn begin(asked: SongsAsked, song: &mut OpenSong, back: Back) {
    let person = Person {
        back: back.clone(),
        who: song.you.who.clone(),
        run: song.run(),
        until: Instant::now() + MOST,
        is_wanted: asked.is_wanted(),
    };
    // As the rack or the song is now, not as it is once the disk has time.
    if asked.wants == OfSongs::StopSaveAs {
        song.stops_saving_as();
        return back.answers(asked.went(SongsWent::Done));
    }
    let begun = match &asked.wants {
        OfSongs::Racks(wants) => song.does_to_racks(wants.clone()),
        OfSongs::Versions(OfVersions::Open(_)) => None,
        OfSongs::Versions(wants) => Some(song.does_to_versions(wants.clone())),
        _ => None,
    };
    let thread = thread::Builder::new().name("songs".into());
    // Without a thread the window hears that it took too long.
    let _ = thread.spawn(move || {
        if is_about_folders(&asked.wants) {
            // Songs are looked at for iCloud before they're opened. This is for what goes online after that.
            let _ = mac::only_reads();
        }
        let back = person.back.clone();
        let went = match (begun, &asked.wants) {
            (Some(does), _) => Some(does()),
            (None, OfSongs::SaveAs { name, at }) => {
                let (far, tells) = (asked.is_at(), back.clone());
                let saving = SavingAs::new(name, move |done| tells.tells_far(far(done)));
                let went = saves_as(&back, person.run, Arc::new(saving), |there, browser| {
                    there.saves_as_in(name, *at, browser)
                });
                let done = |SavedAs { song, left_out }| SongsWent::SavedAs { song, left_out };
                Some(went.map_or_else(cant_open, done))
            }
            (None, wants) => does(&person, wants),
        };
        if let Some(went) = went {
            back.answers(asked.went(went));
        }
    });
}

/// Whether it looks in folders where a part can be online.
fn is_about_folders(wants: &OfSongs) -> bool {
    matches!(
        wants,
        OfSongs::List
            | OfSongs::Open(_)
            | OfSongs::OpenNumber { .. }
            | OfSongs::New { .. }
            | OfSongs::SaveAs { .. }
            | OfSongs::FreeName { .. }
    )
}

/// Nothing once another song is open.
fn does(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
    wants: &OfSongs,
) -> Option<SongsWent> {
    let went = match wants {
        OfSongs::List => list_songs(person).map(|all| {
            let all = all.into_iter().map(|one| (one.name, one.is_open));
            Some(SongsWent::Listed(all.collect()))
        }),
        OfSongs::Open(name) => opens(person, Which::Open, name),
        OfSongs::OpenNumber {
            song,
            instead,
            version,
        } => {
            let went = opens_number(person, *song, *instead, *version);
            return went.unwrap_or_else(|no| Some(cant_open(no)));
        }
        OfSongs::New { name, at } => {
            return makes(person, name, *at).unwrap_or_else(|no| Some(cant_open(no)));
        }
        OfSongs::Recent => return Some(recent(&person.back)),
        OfSongs::FreeName { save_as, at } => {
            return Some(free_name(person, *save_as, *at).unwrap_or_else(cant_open));
        }
        OfSongs::Copy(name) => opens(person, Which::Copy, name),
        OfSongs::Export(wants) => return Some(exports(person, wants)),
        OfSongs::MakeSample { of, bars, tail } => {
            return Some(made(make_sample(person, *of, *bars, tail.as_deref())));
        }
        OfSongs::Cut { sample, into } => return Some(cuts(person, *sample, *into)),
        OfSongs::ShowExport(number) => return Some(shows(person, *number)),
        OfSongs::NewKey => return Some(new_key(&person.back)),
        OfSongs::YourName(name) => return Some(your_name(&person.back, name)),
        OfSongs::Versions(OfVersions::Open(number)) => {
            let is_wanted = person.is_wanted.clone();
            return Some(opens_version(&person.back, person.run, *number, is_wanted));
        }
        // The others of a version have begun already, and whoever calls this does a "Save as".
        OfSongs::Racks(_) | OfSongs::Versions(_) | OfSongs::SaveAs { .. } | OfSongs::StopSaveAs => {
            return Some(SongsWent::NotDone {
                wrong: "This dawai has no saved racks".into(),
                fix: "Quit dawai and open it again".into(),
            });
        }
    };
    went.unwrap_or_else(|no| {
        says_exactly(&no);
        Some(SongsWent::Refused {
            wrong: no.for_a_person(),
            field: no.is_about_the_name().then_some("name"),
        })
    })
}

/// The window's words send a person to the log.
pub(crate) fn says_exactly(no: &No) {
    if let No::Cant(Cant {
        why, said: Some(_), ..
    }) = no
    {
        say(&format!("What's wrong exactly: {why}"));
    }
}

fn opens(person: &impl Asks, which: Which, name: &str) -> Result<Option<SongsWent>, No> {
    open_another(person, which, name).map(is_open)
}

/// The windows have the new song by now, with its own notes.
fn is_open(went: Went) -> Option<SongsWent> {
    went.closing.iter().for_each(|note| say(note));
    None
}

/// The songs there are, as they are now.
fn there(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
) -> Result<(There, Option<Arc<Browser>>), No> {
    let there = person.on_song(|open| Ok::<_, String>((open.there(false)?, open.folders())))?;
    there.map_err(|why| No::Cant(why.into()))
}

fn opens_number(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
    song: u64,
    instead: Option<u64>,
    version: Option<u64>,
) -> Result<Option<SongsWent>, No> {
    let (songs, _) = there(person)?;
    let you = person.on_song(|open| open.you.clone())?;
    let looks = || songs.numbered(song).map(drop);
    let version = version.map(|number| (number, &you));
    let gets = || songs.opens_number(song, instead, version);
    let names = ("", songs.open_name());
    open_this(person, Which::Open, names, looks, gets).map(is_open)
}

fn makes(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
    name: &str,
    at: Option<InFolder>,
) -> Result<Option<SongsWent>, No> {
    // Before the disk is asked which others there are.
    check_new_name(name, [])?;
    let (songs, browser) = there(person)?;
    let browser = browser.as_deref();
    let looks = || songs.may_make(name, at, browser);
    let gets = || songs.makes_in(name, at, browser);
    let names = (name, songs.open_name());
    open_this(person, Which::New, names, looks, gets).map(is_open)
}

/// It waits for no disk.
fn recent(back: &Back) -> SongsWent {
    let there = back.ask(|open| open.there(false));
    // A song that's kept nowhere has no others beside it.
    let (songs, save_in) = match there {
        Ok(Ok(songs)) => songs.recent(),
        _ => Default::default(),
    };
    SongsWent::Recent { songs, save_in }
}

fn free_name(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
    save_as: bool,
    at: Option<InFolder>,
) -> Result<SongsWent, No> {
    let (songs, browser) = there(person)?;
    let (name, lies_in) = songs.free_name(save_as, at, browser.as_deref())?;
    Ok(SongsWent::FreeName { name, lies_in })
}

/// The same as for a song from the list, and what's in the way in one word, so that the window can offer something.
fn cant_open(no: No) -> SongsWent {
    says_exactly(&no);
    let wrong = no.for_a_person();
    if no.is_about_the_name() {
        return SongsWent::Refused {
            wrong,
            field: Some("name"),
        };
    }
    let why = in_a_word(&no);
    SongsWent::CantOpen { wrong, why }
}

/// What's in the way, as messages.ts has it.
pub(crate) fn in_a_word(no: &No) -> &'static str {
    match no.because().unwrap_or(Because::Failed) {
        Because::NotThere => "not_there",
        Because::OnlyOnline => "only_online",
        Because::InUse => "in_use",
        Because::Newer => "newer",
        Because::Damaged => "damaged",
        Because::NotAllowed => "not_allowed",
        Because::Failed => "failed",
    }
}

fn exports(
    person: &Person<impl Fn() -> bool + Send + Clone + 'static>,
    wants: &WantsExport,
) -> SongsWent {
    let refused = |wrong: String, field| SongsWent::Refused { wrong, field };
    let Some(depth) = Depth::called(&wants.depth) else {
        return refused(format!("dawai can't export as {}.", wants.depth), None);
    };
    if let Some(folder) = wants.folder {
        let is_known = person.back.ask(move |open| {
            let folders = open.folders();
            folders.is_some_and(|folders| folders.for_exports(folder).is_some())
        });
        match is_known {
            Ok(true) => {}
            Ok(false) => return SongsWent::NoSuchFolder,
            Err(why) => return refused(why, None),
        }
    }
    let begun = begin_export(
        person,
        tools::WantsExport {
            name: wants.name.clone(),
            stems: wants.stems,
            bars: wants.bars.map(|(first, last)| format!("{first}-{last}")),
            depth,
            rate: wants.rate,
            folder: wants.folder,
        },
    );
    let export = match begun {
        Ok(export) => export,
        Err(no) => return refused(no.for_a_person(), no.field),
    };
    // A window that has been told that nothing is exported mustn't find a file later. If another song is open by now it goes
    // on, as any does.
    let (song, is_wanted) = (person.run, person.is_wanted.clone());
    let is_late = person
        .back
        .ask(move |open| open.run() == song && !is_wanted());
    if is_late == Ok(true) {
        export.cancel(None);
    }
    SongsWent::Exports(export.number())
}

fn cuts(person: &impl Asks, sample: Id, into: CutInto) -> SongsWent {
    let at = match into {
        CutInto::Equal(parts) => CutAt::Equal(parts),
        CutInto::Hits => CutAt::Hits,
    };
    made(cut_sample(person, sample, at))
}

/// A sample that's new, or newly cut.
fn made(went: Result<Made, Refusal>) -> SongsWent {
    match went {
        Ok(made) => SongsWent::Made {
            sample: made.sample,
            number: made.number,
            notes: made.notes,
        },
        Err(Refusal { wrong, fix }) => {
            // Such as why it's silent. What an agent would write is no help here, nor to be sent to oneself.
            let is_for_agents =
                fix.is_empty() || fix.contains(['"', '{']) || fix.contains("the person");
            let wrong = match is_for_agents {
                true => format!("{wrong}."),
                false => format!("{wrong}. {fix}."),
            };
            SongsWent::Refused { wrong, field: None }
        }
    }
}

/// The window only has its number, so nothing but what dawai exported can be shown. It may be of a song that was open before.
fn shows(person: &Person<impl Fn() -> bool + Send + Clone + 'static>, number: u64) -> SongsWent {
    let refused = |wrong: String| SongsWent::Refused { wrong, field: None };
    let export = match person.back.ask(move |open| open.export(number)) {
        Ok(Some(export)) => export,
        Ok(None) => return refused("That export isn't there any more.".into()),
        Err(why) => return refused(why),
    };
    let went = export.show(|file| {
        // The disk may have been slow, and Finder mustn't come up long after the window gave up.
        if !(person.is_wanted)() {
            return Err("That took too long.".into());
        }
        mac::show_in_finder(file).map_err(|why| {
            // Where a picked folder is isn't said, and the Mac's own words can have it.
            if let Some(folder) = export.picked() {
                say("Finder couldn't show an export in a folder that was picked.");
                return format!("Finder couldn't show it. It's in {folder}.");
            }
            say(&format!("Finder couldn't show {}: {why}", file.display()));
            let folder = file.parent().unwrap_or(file).display();
            format!("Finder couldn't show it. It's in {folder}.")
        })
    });
    match went {
        Ok(()) => SongsWent::Shown,
        Err(why) => refused(why),
    }
}

/// It's not about a song, so it goes on whichever is open. And once the new key is saved it counts, also if the window doesn't
/// wait any more: the old one is no longer on the disk.
fn new_key(back: &Back) -> SongsWent {
    let refused = |wrong| SongsWent::Refused { wrong, field: None };
    let keys = match back.ask(|open| open.keys()).and_then(|keys| keys) {
        Ok(keys) => keys,
        Err(why) => return refused(why),
    };
    match keys.replace() {
        Ok(at) => {
            let now = at.clone();
            // An error is that the song's thread has stopped, and the windows are told of that.
            let _ = back.ask(move |open| open.has_a_new_key(now));
            SongsWent::NewKey(at)
        }
        Err(e) => {
            let why = reason(&e);
            say(&format!("a new key for agents couldn't be saved: {why}."));
            refused(NOT_SAVED.into())
        }
    }
}

/// Not about a song either: whichever is open gets the name, once it's saved. And it counts from then on, also if the window
/// doesn't wait any more.
fn your_name(back: &Back, name: &str) -> SongsWent {
    let refused = |wrong, field| SongsWent::Refused { wrong, field };
    let you = match back.ask(|open| open.you.clone()) {
        Ok(you) => you,
        Err(why) => return refused(why, None),
    };
    let went = you.rename(name, |name| {
        // As with a new key, windows are told if this can't be done.
        let _ = back.ask(move |open| open.calls_you(name));
    });
    match went {
        Ok(()) => SongsWent::Done,
        Err(NotRenamed::Wrong(why)) => refused(why, Some("name")),
        Err(NotRenamed::Couldnt(why)) => refused(why, None),
    }
}

/// On the error stream. Nobody has to be listening.
pub(crate) fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "dawai: {line}");
}

impl<W: Fn() -> bool + Send + Clone + 'static> Person<W> {
    /// On the song's thread, if what they asked is still about the song that's open and their window still waits.
    fn on_song<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut OpenSong) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let (song, is_wanted) = (self.run, self.is_wanted.clone());
        let done = self.back.ask(move |open| {
            if open.run() != song {
                return Err(refusal("Another song was opened meanwhile"));
            }
            // The window is told that it's over on this same thread, so nothing can come of it after that.
            if !is_wanted() {
                return Err(too_late());
            }
            Ok(run(open))
        });
        done.map_err(refusal)?
    }
}

impl<W: Fn() -> bool + Send + Clone + 'static> Asks for Person<W> {
    fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let who = self.who.clone();
        self.on_song(move |open| {
            run(&mut Call {
                by: &who,
                name: "the person",
                is_new: false,
                fields: &Map::new(),
                here: &[],
                dawai: open,
            })
        })
    }

    fn goes_on(&self) -> Result<(), Refusal> {
        match (self.is_wanted)() {
            true => Ok(()),
            false => Err(too_late()),
        }
    }

    fn until(&self) -> Instant {
        self.until
    }

    /// Always: they can see what plays and who's here, and the song before is one press away.
    fn may(_: &Call) -> Result<Vec<String>, Refusal> {
        Ok(vec![])
    }
}

/// A person is only told what's wrong.
fn refusal(wrong: impl Into<String>) -> Refusal {
    Refusal::new(wrong, "")
}

fn too_late() -> Refusal {
    refusal("That took too long")
}
