//! What the person asks for in a window about their songs: which there are, a new one, a copy, another one, or a file of
//! this one, a new sample of some of its bars, or a sample cut into slices. The rules are in `tools`, the same as for agents. But nobody asks a person whether they really want it.
//! And what only a person can ask for: a new key for agents, another name for themselves, and to see in Finder where an exported file is.
//!
//! Each request has a thread, which waits for the disk and takes turns on the song's. `link` sees to it that there are few.
use crate::OpenSong;
use crate::bring_in::reason;
use crate::open_song::opens;
use crate::owner::Back;
use crate::you::NotRenamed;
use link::{CutInto, OfSongs, OfVersions, SongsAsked, SongsWent, WantsExport};
use serde_json::Map;
use song::{Id, Who};
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};
use tools::{
    Asks, Call, Cant, CutAt, Depth, Made, No, Refusal, Which, begin_export, cut_sample, list_songs,
    make_sample, open_another,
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
        back,
        who: song.you.who.clone(),
        run: song.run(),
        until: Instant::now() + MOST,
        is_wanted: asked.is_wanted(),
    };
    // As the rack or the song is now, not as it is once the disk has time.
    let begun = match &asked.wants {
        OfSongs::Racks(wants) => song.does_to_racks(wants.clone()),
        OfSongs::Versions(OfVersions::Open(_)) => None,
        OfSongs::Versions(wants) => Some(song.does_to_versions(wants.clone())),
        _ => None,
    };
    let thread = thread::Builder::new().name("songs".into());
    // Without a thread the window hears that it took too long.
    let _ = thread.spawn(move || {
        let back = person.back.clone();
        let went = match begun {
            Some(does) => Some(does()),
            None => does(&person, &asked.wants),
        };
        if let Some(went) = went {
            back.answers(asked.went(went));
        }
    });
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
        OfSongs::Open(name) => opens_song(person, Which::Open, name),
        OfSongs::New(name) => opens_song(person, Which::New, name),
        OfSongs::Copy(name) => opens_song(person, Which::Copy, name),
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
            return Some(opens(&person.back, person.run, *number, is_wanted));
        }
        // The others of a version have begun already.
        OfSongs::Racks(_) | OfSongs::Versions(_) => {
            return Some(SongsWent::NotDone {
                wrong: "This dawai has no saved racks".into(),
                fix: "Quit dawai and open it again".into(),
            });
        }
    };
    went.unwrap_or_else(|no| {
        if let No::Cant(Cant { why, said: Some(_) }) = &no {
            // The window's words send them here.
            say(&format!("What's wrong exactly: {why}"));
        }
        Some(SongsWent::Refused {
            wrong: no.for_a_person(),
            field: no.is_about_the_name().then_some("name"),
        })
    })
}

fn opens_song(person: &impl Asks, which: Which, name: &str) -> Result<Option<SongsWent>, No> {
    let went = open_another(person, which, name)?;
    // The windows have the new song by now, with its own notes.
    went.closing.iter().for_each(|note| say(note));
    Ok(None)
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
fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "dawai: {line}");
}

impl<W: Fn() -> bool + Send + Clone + 'static> Asks for Person<W> {
    fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let (who, song, is_wanted) = (self.who.clone(), self.run, self.is_wanted.clone());
        let done = self.back.ask(move |open| {
            if open.run() != song {
                return Err(refusal("Another song was opened meanwhile"));
            }
            // The window is told that it's over on this same thread, so nothing can come of it after that.
            if !is_wanted() {
                return Err(too_late());
            }
            Ok(run(&mut Call {
                by: &who,
                name: "the person",
                is_new: false,
                fields: &Map::new(),
                here: &[],
                dawai: open,
            }))
        });
        done.map_err(refusal)?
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
