use super::*;
use crate::folder;
use crate::songs::{self, Asked, LAST};
use crate::{FIRST, PERSON};
use song::{Song, Who};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of songs, and dawai's own. They're gone again after the test.
struct Place {
    at: PathBuf,
    own: folder::Folder,
}

impl Place {
    fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("follows-{}-{next}", std::process::id());
        let at = std::env::temp_dir().join(name);
        fs::create_dir_all(at.join("songs")).unwrap();
        // The system's own folder for such things can be behind a link.
        let at = fs::canonicalize(at).unwrap();
        let own = folder::open(&at.join("data")).unwrap();
        Place { at, own }
    }

    fn songs(&self) -> PathBuf {
        self.at.join("songs")
    }

    fn song(&self, name: &str) -> PathBuf {
        self.songs().join(format!("{name}.{ENDS}"))
    }

    fn follows(&self) -> Follows {
        Follows::new(self.songs(), self.own.keeps(LAST))
    }

    fn opens(&self, at: &Path) -> (Opened, PathBuf) {
        let opened = self.follows().opens(at.into(), &self.own.keeps(PERSON));
        opened.unwrap()
    }

    /// What's in the songs folder.
    fn all(&self) -> Vec<String> {
        let all = fs::read_dir(self.songs()).unwrap();
        let names = all.map(|one| one.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    /// What's in the file that says which song was open last.
    fn last(&self) -> String {
        fs::read_to_string(self.at.join("data").join(LAST)).unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.at);
    }
}

fn makes(at: &Path, name: &str) {
    let opened = saving::make_from(at, Song::new(translator::nodes())).unwrap();
    opened.saver.close(&opened.song).unwrap();
    renames(at, name);
}

/// As dawai leaves it if it's killed before the folder follows.
fn renames(at: &Path, name: &str) {
    let mut opened = saving::open(at, translator::nodes()).unwrap();
    let steps = vec![Step::set(Id::SONG, "name", name)];
    let by = By::new(&Who::new("p1"), 0, 1);
    opened.song.edit(steps, by).unwrap();
    opened.saver.close(&opened.song).unwrap();
}

/// Opens and closes it, as if it had been open until now. Nobody has looked at the two names.
fn was_open(at: &Path) -> saving::Place {
    let opened = saving::open(at, translator::nodes()).unwrap();
    opened.saver.close(&opened.song).unwrap();
    opened.place
}

fn is_from_before_this(at: &Path) {
    fs::remove_file(at.join("name.json")).unwrap();
}

/// Each file right in this folder, and what's in it.
fn files(at: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let all = fs::read_dir(at).unwrap().map(|one| one.unwrap().path());
    let mut all: Vec<_> = all.map(|at| (at.clone(), fs::read(at).unwrap())).collect();
    all.sort();
    all
}

#[test]
fn wherever_it_stops_the_song_is_found_with_its_own_name() {
    for stops_at in ["both", "moves", "agrees", "one", "nowhere"] {
        let place = Place::new();
        let (rain, snow) = (place.song("Rain"), place.song("Snow"));
        makes(&rain, "Rain");
        remember(&place.own.keeps(LAST), &rain).unwrap();
        renames(&rain, "Snow");
        let follows = place.follows();
        let moves = || {
            follows.moves(&rain, &snow, "Snow", |step| {
                assert!(step != stops_at, "it stops here, for a test");
            })
        };
        let went = catch_unwind(AssertUnwindSafe(moves));
        assert_eq!(went.is_err(), stops_at != "nowhere");
        assert_eq!(place.all().len(), 1);

        let found = songs::open(&Asked::Last(place.songs()), &place.own).unwrap();
        assert_eq!(found.folder, snow, "{stops_at}");
        assert_eq!(own_name(&found.opened), "Snow");
        assert_eq!(found.opened.agreed.name(), Some("Snow"));
        assert_eq!(found.opened.notes, []);
        assert_eq!(place.all(), ["Snow.dawai"]);
        let last = place.last();
        assert!(last.contains("Snow") && !last.contains("Rain"), "{last}");
    }
}

/// What it was called when the two names were last the same, if that's known; its own name, its folder's, and the one that's left.
#[test]
fn whoever_renamed_it_last_wins() {
    for (was, own, folder, left) in [
        (Some("Rain"), "Snow", "Rain", "Snow"),
        (Some("Rain"), "Rain", "Hail", "Hail"),
        (Some("Rain"), "Snow", "Hail", "Hail"),
        (Some("Rain"), "rain", "Rain", "rain"),
        (Some("Rain"), "Über 2", "Rain", "Über 2"),
        // From before this.
        (None, "Snow", "Rain", "Snow"),
        (None, "Rain", "Rain", "Rain"),
    ] {
        let place = Place::new();
        let at = place.song(folder);
        let first = place.song(was.unwrap_or(folder));
        makes(&first, own);
        if was.is_none() {
            is_from_before_this(&first);
        }
        if first != at {
            // As Finder does.
            fs::rename(&first, &at).unwrap();
        }
        let mut at = at;
        // The second time nothing is left to do.
        for _ in 0..2 {
            let (opened, now) = place.opens(&at);
            assert_eq!(own_name(&opened), left);
            assert_eq!(now, place.song(left));
            assert_eq!(opened.agreed.name(), Some(left));
            assert_eq!(opened.notes, []);
            at = now;
        }
        assert_eq!(place.all(), [format!("{left}.dawai")]);
    }
}

/// Then the song gets the folder's name, says so once, and what's in the way isn't touched.
#[test]
fn a_folder_is_never_moved_onto_anything() {
    for other in ["song", "empty folder", "file", "link"] {
        for is_old in [true, false] {
            let place = Place::new();
            let (rain, snow) = (place.song("Rain"), place.song("Snow"));
            makes(&rain, "Snow");
            if is_old {
                is_from_before_this(&rain);
            }
            match other {
                "song" => makes(&snow, "Snow"),
                "file" => fs::write(&snow, "mine").unwrap(),
                "link" => std::os::unix::fs::symlink("nowhere", &snow).unwrap(),
                _ => fs::create_dir(&snow).unwrap(),
            }
            let before = snow.is_dir().then(|| files(&snow));
            // Also if it came right after dawai looked.
            let went = place.follows().moves(&rain, &snow, "Snow", |_| ());
            assert_eq!(went, Err(Stays::Taken), "{other}");

            let (opened, at) = place.opens(&rain);
            assert_eq!((own_name(&opened), at), ("Rain".into(), rain.clone()));
            let [note] = &opened.notes[..] else {
                panic!("{:?}", opened.notes)
            };
            assert!(note.says.contains("now it's called “Rain”"), "{note:?}");
            drop(opened);
            assert_eq!(place.opens(&rain).0.notes, []);
            assert_eq!(place.all(), ["Rain.dawai", "Snow.dawai"]);
            assert_eq!(snow.is_dir().then(|| files(&snow)), before);
        }
    }
}

#[test]
fn a_name_that_no_folder_can_have_gives_way() {
    for name in ["a/b", ".Rain", &"a".repeat(81)] {
        let place = Place::new();
        makes(&place.song("Rain"), name);
        let (opened, at) = place.opens(&place.song("Rain"));
        assert_eq!(at, place.song("Rain"));
        assert_eq!(own_name(&opened), "Rain");
        assert_eq!(opened.notes.len(), 1);
    }
}

/// The link would lead to nothing, and the song would be gone from the list.
#[test]
fn a_folder_that_a_link_leads_to_stays() {
    let place = Place::new();
    let elsewhere = place.at.join("Rain.dawai");
    makes(&elsewhere, "Snow");
    std::os::unix::fs::symlink(&elsewhere, place.song("Rain")).unwrap();
    let (opened, at) = place.opens(&elsewhere);
    assert_eq!((own_name(&opened), at), ("Rain".into(), elsewhere));
}

/// If dawai can't write down where the song will be, a crash could lose it. So it stays, and is tried again.
#[test]
fn nothing_is_moved_if_it_might_not_be_found_again() {
    let place = Place::new();
    let rain = place.song("Rain");
    makes(&rain, "Snow");
    let was = was_open(&rain);
    remember(&place.own.keeps(LAST), &rain).unwrap();
    // No whole file can be written there now.
    let in_the_way = place.at.join("data").join(format!("{LAST}.new"));
    fs::create_dir(&in_the_way).unwrap();
    let why = place.follows().closed(&was, "Snow").unwrap_err();
    assert!(why.contains("“Snow” is still called “Rain”"), "{why}");
    let (opened, at) = place.opens(&rain);
    assert_eq!((own_name(&opened), &at), ("Snow".into(), &rain));
    assert_eq!(opened.notes.len(), 1);

    fs::remove_dir(in_the_way).unwrap();
    // Nor while somebody has it open.
    let why = place.follows().closed(&was, "Snow").unwrap_err();
    assert!(why.contains("the song is open"), "{why}");
    assert_eq!(place.all(), ["Rain.dawai"]);
    drop(opened);
    assert_eq!(place.follows().closed(&was, "Snow"), Ok(place.song("Snow")));
    assert_eq!(place.all(), ["Snow.dawai"]);
    assert!(place.last().contains("Snow"));
}

/// What somebody did in Finder in the last moment, when nobody was left to hear of it, stays as it is.
#[test]
fn only_the_song_that_was_open_follows_and_not_over_a_name_from_finder() {
    let place = Place::new();
    let rain = place.song("Rain");
    makes(&rain, "Snow");
    let was = was_open(&rain);
    fs::rename(&rain, place.at.join("Away.dawai")).unwrap();
    // Another one of that name.
    makes(&rain, "Rain");
    let before = files(&rain);
    assert_eq!(place.follows().closed(&was, "Snow"), Ok(rain.clone()));
    assert_eq!(place.all(), ["Rain.dawai"]);
    assert_eq!(files(&rain), before);

    let hail = place.song("Hail");
    fs::rename(place.at.join("Away.dawai"), &hail).unwrap();
    let was = was_open(&hail);
    assert_eq!(place.follows().closed(&was, "Snow"), Ok(hail));
    assert_eq!(place.all(), ["Hail.dawai", "Rain.dawai"]);
}

/// One of 24 December 2026, which has another name than its folder. Everything else in it stays.
#[test]
fn a_song_of_an_older_dawai_opens_as_it_was() {
    for version in ["a2ed9248", "172e4a70"] {
        let place = Place::new();
        let old = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/old");
        let [song, same] = [place.song("Song"), place.at.join("Same.dawai")];
        for to in [&song, &same] {
            fs::create_dir(to).unwrap();
            for (from, all) in files(&old.join(version).join("Song.dawai")) {
                fs::write(to.join(from.file_name().unwrap()), all).unwrap();
            }
        }
        let same = saving::open(&same, translator::nodes()).unwrap();
        let (opened, at) = place.opens(&song);
        assert_eq!(at, place.song(&own_name(&same)));
        assert_ne!(at, song);
        assert!(opened.song.records().iter().eq(same.song.records().iter()));
        assert_eq!(opened.song.since(0).count(), same.song.since(0).count());
    }
}

/// Our own first song is no other than that.
#[test]
fn a_new_first_song_has_nothing_to_settle() {
    let place = Place::new();
    for _ in 0..2 {
        let found = songs::open(&Asked::Last(place.songs()), &place.own).unwrap();
        assert_eq!(found.folder, place.song(FIRST));
        assert_eq!(found.opened.agreed.name(), Some(FIRST));
        assert_eq!(found.opened.song.since(0).count(), 0);
    }
}

/// What the small file says, the song's own name, its folder's and the new one, and then what it's called if dawai stops before the
/// folder has that.
#[test]
fn a_closed_song_that_gets_another_name_has_one_name_wherever_it_stops() {
    for (was, own, folder, new, before) in [
        (Some("Rain"), "Rain", "Rain", "Snow", "Rain"),
        // Renamed in Finder since, also from the name that it gets back now.
        (Some("Rain"), "Rain", "Hail", "Snow", "Hail"),
        (Some("Rain"), "Rain", "Hail", "Rain", "Rain"),
        // Renamed in dawai, which was killed then.
        (Some("Rain"), "Hail", "Rain", "Snow", "Hail"),
        (Some("Rain"), "Rain", "Rain", "rain", "Rain"),
        // From before there was such a file.
        (None, "Rain", "Rain", "Snow", "Rain"),
        (None, "Rain", "Rain", "rain", "Rain"),
    ] {
        for stops_at in ["before", "after", "nowhere"] {
            let case = format!("{was:?} {own} {folder} {new} {stops_at}");
            let place = Place::new();
            let (at, to) = (place.song(folder), place.song(new));
            let first = place.song(was.unwrap_or(folder));
            makes(&first, own);
            if was.is_none() {
                is_from_before_this(&first);
            }
            if first != at {
                fs::rename(&first, &at).unwrap();
            }
            let goes = || {
                saving::rename_folder(&at, &to, |at, to| {
                    assert!(stops_at != "before", "it stops here, for a test");
                    system::rename_onto_nothing(at, to)?;
                    assert!(stops_at != "after", "it stops here, for a test");
                    Ok(())
                })
            };
            let went = catch_unwind(AssertUnwindSafe(goes));
            assert_eq!(went.is_err(), stops_at != "nowhere", "{case}");

            let (mut at, left) = match stops_at {
                "before" => (at, before),
                _ => (to, new),
            };
            // The second time nothing is left to do.
            for _ in 0..2 {
                let (opened, now) = place.opens(&at);
                assert_eq!(own_name(&opened), left, "{case}");
                assert_eq!(now, place.song(left), "{case}");
                assert_eq!(opened.agreed.name(), Some(left), "{case}");
                assert_eq!(opened.notes, [], "{case}");
                at = now;
            }
            assert_eq!(place.all(), [format!("{left}.dawai")], "{case}");
        }
    }
}

#[test]
fn a_song_that_cant_get_another_name_stays_as_it_was() {
    for what in ["is open", "has no room", "is taken"] {
        let place = Place::new();
        let (rain, snow) = (place.song("Rain"), place.song("Snow"));
        makes(&rain, "Rain");
        let keeps = (what == "is open").then(|| place.opens(&rain));
        let in_the_way = rain.join("name.json.new");
        if what == "has no room" {
            is_from_before_this(&rain);
            fs::create_dir(&in_the_way).unwrap();
        }
        if what == "is taken" {
            fs::create_dir(&snow).unwrap();
        }
        let now = || (place.all(), fs::read_dir(&rain).unwrap().count());
        let before = now();
        let mut is_tried = false;
        let went = saving::rename_folder(&rain, &snow, |at, to| {
            is_tried = true;
            system::rename_onto_nothing(at, to)
        });
        let kind = went.unwrap_err().kind();
        assert_eq!(kind == ErrorKind::ResourceBusy, what == "is open");
        assert_eq!(kind == ErrorKind::AlreadyExists, what == "is taken");
        assert_eq!(is_tried, what == "is taken");
        assert_eq!(now(), before);
        drop(keeps);
        let _ = fs::remove_dir(&in_the_way);
        assert_eq!(own_name(&place.opens(&rain).0), "Rain");
    }
}
