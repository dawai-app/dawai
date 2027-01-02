//! Songs in real folders, saved by the thread that does it in the program. Each test has a folder of its own.
use crate::common::{all_nodes, by};
use song::saving::testing::open_nearly_full;
use song::saving::{
    Above, Because, BesideLine, Did, Ending, Found, Glance, KeepsUp, NewVersion, Opened, Saver,
    State, agreed_name, is_being_moved, make, make_from, make_in, open, take_away,
};
use song::*;
use std::fs::{self, File, Permissions};
use std::io::{self, BufRead, BufReader};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use time::Ticks;

/// Only a fault takes this long.
pub const LONG: Duration = Duration::from_secs(60);

/// A new empty folder. It's removed at the end.
pub struct Place(pub PathBuf);

impl Place {
    pub fn new() -> Place {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("saving-{}-{n}", std::process::id());
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&path).unwrap();
        Place(path)
    }

    fn song(&self) -> PathBuf {
        self.0.join("Morning.dawai")
    }

    pub fn names(&self) -> Vec<String> {
        names(&self.0)
    }
}

/// What's in a folder, but for the files macOS puts beside ours on some disks, such as `._song.jsonl` on exFAT.
pub fn names(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = all
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with("._"))
        .collect();
    names.sort();
    names
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn rename(song: &mut Song, name: &str) -> u64 {
    let step = Step::set(Id::SONG, "name", name);
    song.edit(vec![step], by("person")).unwrap().unwrap()
}

pub fn until(saver: &Saver, what: &str, so: impl Fn(State) -> bool) {
    let since = Instant::now();
    while !so(saver.state()) {
        assert!(since.elapsed() < LONG, "waited too long until {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_song_is_saved_and_opened_again() {
    let place = Place::new();
    // The folder it's in is made too.
    let folder = place.song().join("in/another/Morning.dawai");
    let Opened {
        mut song,
        mut saver,
        notes,
        ..
    } = make(&folder, all_nodes()).unwrap();
    assert_eq!(notes, []);
    let before = fs::read(folder.join("song.jsonl")).unwrap();
    let first = rename(&mut song, "One");
    saver.save(&song);
    let saved = State {
        saved: first,
        ..State::default()
    };
    assert_eq!(saver.wait(), saved);
    // It's in the history at once, and in the song's own file when it's closed.
    let history = fs::read_to_string(folder.join("history.jsonl")).unwrap();
    assert!(history.contains("\"One\""), "{history}");
    assert_eq!(fs::read(folder.join("song.jsonl")).unwrap(), before);
    song.undo(first, by("agent 1")).unwrap();
    saver.close(&song).unwrap();
    assert_ne!(fs::read(folder.join("song.jsonl")).unwrap(), before);

    let Opened {
        song: opened,
        saver,
        notes,
        ..
    } = open(&folder, all_nodes()).unwrap();
    assert_eq!(notes, []);
    super::is_same(&song, &opened);
    // Dropping it saves too.
    let mut song = opened;
    let mut saver = saver;
    rename(&mut song, "Two");
    saver.save(&song);
    drop(saver);
    let again = open(&folder, all_nodes()).unwrap();
    super::is_same(&song, &again.song);
}

/// It's all from before its history, in the folder too.
#[test]
fn a_song_made_before_its_saved_has_an_empty_history() {
    let place = Place::new();
    let mut made = Song::new(all_nodes());
    let gone = made.new_id(Kind::Node);
    let hand = || vec![super::make(gone, "in=main is=hand name=H on=yes")];
    let first = made.edit(hand(), by("person")).unwrap().unwrap();
    made.edit(vec![Step::Remove(gone)], by("person")).unwrap();
    let last = rename(&mut made, "Made");
    let next_id = made.clone().new_id(Kind::Note);

    let is_as_made = |song: &Song| {
        assert!(song.records().iter().eq(made.records().iter()));
        assert_eq!(song.since(0).count(), 0);
        assert_eq!(song.next_undo(&Who::new("person")), (None, None));
        let mut song = song.clone();
        for number in [first, last] {
            let refusal = song.undo(number, by("person")).unwrap_err();
            assert!(refusal.wrong.contains("too old"), "{refusal}");
        }
        let refusal = song.edit(hand(), by("person")).unwrap_err();
        assert!(refusal.wrong.contains("used before"), "{refusal}");
    };
    let Opened {
        mut song, saver, ..
    } = make_from(&place.song(), made.clone()).unwrap();
    is_as_made(&song);
    assert_eq!(saver.state().saved, last);
    assert_eq!(song.new_id(Kind::Note), next_id);
    saver.close(&song).unwrap();

    let Opened {
        mut song,
        saver,
        notes,
        ..
    } = open(&place.song(), all_nodes()).unwrap();
    assert_eq!(notes, []);
    is_as_made(&song);
    assert!(song.new_id(Kind::Note).number() > next_id.number());
    // From here on it's like any other.
    let theirs = rename(&mut song, "Theirs");
    assert_eq!(theirs, last + 1);
    saver.close(&song).unwrap();
    let mut again = open(&place.song(), all_nodes()).unwrap().song;
    super::is_same(&song, &again);
    again.undo(theirs, by("person")).unwrap();
    assert_eq!(again.records().name(Id::SONG), Some("Made"));
}

#[test]
fn a_song_is_only_opened_once_at_a_time() {
    let place = Place::new();
    let opened = make(&place.song(), all_nodes()).unwrap();
    let why = open(&place.song(), all_nodes()).unwrap_err();
    assert_eq!(why.because, Because::InUse);
    assert!(why.details.contains("already open"), "{why}");
    // Nor is another made over it.
    let why = make(&place.song(), all_nodes()).unwrap_err();
    assert!(why.contains("already something"), "{why}");
    assert_eq!(place.names(), ["Morning.dawai"]);
    drop(opened);
    open(&place.song(), all_nodes()).unwrap();
}

#[test]
fn what_isnt_a_song_is_left_alone() {
    let place = Place::new();
    let why = open(&place.0, all_nodes()).unwrap_err();
    assert_eq!(why.because, Because::NoSong);
    assert!(why.details.contains("there's no song.jsonl"), "{why}");
    let why = open(&place.0.join("nowhere"), all_nodes()).unwrap_err();
    assert_eq!(why.because, Because::NoFolder);
    assert_eq!(place.names(), Vec::<String>::new());
}

/// These names belong to another app, wherever they are.
#[test]
fn the_other_apps_folders_are_refused() {
    let place = Place::new();
    drop(make(&place.song(), all_nodes()).unwrap());
    for name in [".dawai", "dawai-safe-copies"] {
        let theirs = place.0.join(name);
        fs::create_dir(&theirs).unwrap();
        fs::rename(place.song(), theirs.join("Morning.dawai")).unwrap();
        symlink(&theirs, place.0.join("link")).unwrap();
        for folder in [
            theirs.clone(),
            place.0.join("link"),
            place.0.join("x/../link"),
        ] {
            for song in ["Morning.dawai", "New.dawai"] {
                let folder = folder.join(song);
                let opened = open(&folder, all_nodes()).map_err(String::from);
                for done in [opened, make(&folder, all_nodes())] {
                    let why = done.unwrap_err();
                    assert!(why.contains("belongs to another app"), "{why}");
                }
            }
        }
        assert_eq!(names(&theirs), ["Morning.dawai"]);
        fs::remove_file(place.0.join("link")).unwrap();
        fs::rename(theirs.join("Morning.dawai"), place.song()).unwrap();
    }
    open(&place.song(), all_nodes()).unwrap();
}

/// A program that's just being started has everything open that dawai has, for a moment. It mustn't keep the song.
#[test]
fn starting_a_program_doesnt_keep_a_closed_song() {
    let place = Place::new();
    drop(make(&place.song(), all_nodes()).unwrap());
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    Command::new("true").status().unwrap();
                }
            });
        }
        let opened: Vec<_> = (0..60)
            .map(|_| open(&place.song(), all_nodes()).map(drop))
            .collect();
        done.store(true, Ordering::Relaxed);
        assert_eq!(opened, vec![Ok(()); 60]);
    });
}

fn allow(folder: &Path, files: u32, itself: u32) {
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    for file in fs::read_dir(folder).unwrap() {
        fs::set_permissions(file.unwrap().path(), Permissions::from_mode(files)).unwrap();
    }
    fs::set_permissions(folder, Permissions::from_mode(itself)).unwrap();
}

#[test]
fn a_folder_that_cant_be_written_to_still_opens() {
    let place = Place::new();
    let folder = place.song();
    drop(make(&folder, all_nodes()).unwrap());
    allow(&folder, 0o400, 0o500);
    if fs::write(folder.join("try"), "").is_ok() {
        println!("SKIPPED: whoever runs this may write anywhere, such as root");
        return;
    }
    let mut opened = open(&folder, all_nodes()).unwrap();
    let trouble = opened.saver.state().trouble.expect("it says so");
    assert!(trouble.contains("isn't allowed"), "{trouble}");
    // Nobody has to wait for that.
    for _ in 0..200_000 {
        opened.song.new_id(Kind::Note);
    }
    rename(&mut opened.song, "One");
    let why = opened.saver.close(&opened.song).unwrap_err();
    assert!(
        why.contains("isn't allowed") && !why.contains("open it again"),
        "{why}"
    );
    allow(&folder, 0o600, 0o700);
    assert_eq!(open(&folder, all_nodes()).unwrap().song.since(0).count(), 0);
}

/// Its files go away while it's open. The person is told, and once they're back, everything is saved after all.
#[test]
fn trouble_is_told_and_goes_away_by_itself() {
    let place = Place::new();
    let folder = place.song();
    let Opened {
        mut song,
        mut saver,
        ..
    } = make(&folder, all_nodes()).unwrap();
    let elsewhere = place.0.join("elsewhere");
    fs::rename(&folder, &elsewhere).unwrap();
    rename(&mut song, "One");
    saver.save(&song);
    let trouble = saver.wait().trouble.expect("it says so");
    assert!(
        trouble.contains("isn't in") && trouble.contains("Put it back"),
        "{trouble}"
    );
    let last = rename(&mut song, "Two");
    saver.save(&song);
    fs::rename(&elsewhere, &folder).unwrap();
    until(&saver, "it's saved", |state| {
        state
            == State {
                saved: last,
                ..State::default()
            }
    });
    drop(saver);
    super::is_same(&song, &open(&folder, all_nodes()).unwrap().song);
}

/// Only its history is taken away. The person has to know which file to put back.
#[test]
fn a_file_thats_gone_is_named() {
    let place = Place::new();
    let folder = place.song();
    let mut made = make(&folder, all_nodes()).unwrap();
    let [there, away] = [folder.join("history.jsonl"), place.0.join("away")];
    fs::rename(&there, &away).unwrap();
    let last = rename(&mut made.song, "One");
    made.saver.save(&made.song);
    let trouble = made.saver.wait().trouble.expect("it says so");
    let said = "The file history.jsonl is gone from the song's folder. Put it back there, and dawai saves again by itself.";
    assert_eq!(trouble, said);
    fs::rename(&away, &there).unwrap();
    until(&made.saver, "it's saved", |state| state.saved == last);
    made.saver.close(&made.song).unwrap();
    super::is_same(&made.song, &open(&folder, all_nodes()).unwrap().song);
}

/// Another song is put where ours was. It isn't ours to write in, and may be open somewhere else.
#[test]
fn another_song_in_its_place_is_left_alone() {
    let place = Place::new();
    let (folder, elsewhere) = (place.song(), place.0.join("elsewhere"));
    let mut ours = make(&folder, all_nodes()).unwrap();
    let mut other = make(&place.0.join("other"), all_nodes()).unwrap();
    for name in ["A", "B", "C"] {
        rename(&mut other.song, name);
    }
    other.saver.close(&other.song).unwrap();
    fs::rename(&folder, &elsewhere).unwrap();
    fs::rename(place.0.join("other"), &folder).unwrap();
    let files = ["song.jsonl", "history.jsonl", "numbers.json"];
    let read = || files.map(|name| fs::read(folder.join(name)).unwrap());
    let before = read();

    rename(&mut ours.song, "Ours");
    ours.saver.save(&ours.song);
    let trouble = ours.saver.wait().trouble.expect("it says so");
    assert!(trouble.contains("isn't in"), "{trouble}");
    ours.saver.close(&ours.song).unwrap_err();
    assert!(read() == before);
    super::is_same(&other.song, &open(&folder, all_nodes()).unwrap().song);
}

/// What macOS says of where an open song is. It's in the test's hands: `mac` has tests for what it really says.
#[derive(Clone, Default)]
struct Finder {
    says: Arc<Mutex<PathBuf>>,
    told: Arc<Mutex<Vec<(PathBuf, PathBuf)>>>,
    /// What's done next. It's told of a move before this is written.
    next: Arc<Mutex<String>>,
}

impl Finder {
    fn says(&self, at: &Path) {
        *self.says.lock().unwrap() = at.into();
    }

    /// Moves it, as somebody does in Finder. Whoever asks meanwhile is told where it is by then, as on a Mac.
    fn moves(&self, from: &Path, to: &Path) {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        let mut says = self.says.lock().unwrap();
        fs::rename(from, to).unwrap();
        *says = to.into();
    }

    fn told(&self) -> Vec<(PathBuf, PathBuf)> {
        self.told.lock().unwrap().clone()
    }
}

impl KeepsUp for Finder {
    fn where_is(&self, _: &File) -> io::Result<PathBuf> {
        Ok(self.says.lock().unwrap().join("in-use"))
    }

    fn has_moved(&self, from: &Path, to: &Path) {
        let (next, has) = (
            self.next.lock().unwrap(),
            fs::read_to_string(to.join("history.jsonl")),
        );
        assert!(next.is_empty() || !has.unwrap().contains(&**next));
        self.told.lock().unwrap().push((from.into(), to.into()));
    }
}

/// Until the saving thread has written everything it was asked for.
fn is_at_rest(saver: &mut Saver) {
    let no_such = saver.name_version(99, None).recv().unwrap();
    assert!(no_such.is_err());
}

/// Everything that reads or writes in it goes along: changes, recordings, versions and the name it agreed on.
#[test]
fn a_song_thats_moved_while_its_open_is_saved_where_it_is() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let at = ["Morning.dawai", "Album/Morning.dawai", "Album/Dusk.dawai"].map(|at| here.join(at));
    let mut made = make(&at[0], all_nodes()).unwrap();
    let finder = Finder::default();
    made.place.is_kept_up_by(finder.clone());
    let take = made.samples.add(&b"a take"[..], Ending::Flac).unwrap();

    // The saving thread may still be writing, each time.
    finder.moves(&at[0], &at[1]);
    // Whoever reads first finds out just as well.
    let found = Found::At(at[1].join("samples").join(&take));
    assert_eq!(made.samples.find(&take).unwrap(), found);
    assert_eq!(made.place.at(), at[1]);
    *finder.next.lock().unwrap() = "After one".into();
    let last = rename(&mut made.song, "After one");
    made.saver.save(&made.song);
    let fine = |saved| State {
        saved,
        ..State::default()
    };
    assert_eq!(made.saver.wait(), fine(last));

    finder.next.lock().unwrap().clear();
    finder.moves(&at[1], &at[2]);
    let other = made.samples.add(&b"another"[..], Ending::Flac).unwrap();
    assert!(at[2].join("samples").join(other).is_file());
    let new = NewVersion {
        name: None,
        date: 0,
        who: Who::new("p1"),
        called: None,
    };
    let version = made.saver.make_version(&made.song, new);
    assert_eq!(version.recv().unwrap().unwrap().version, 1);
    assert!(at[2].join("versions/1/song.jsonl").is_file());
    made.saver.agrees("Dusk");

    // And back to the first place, which is a move like any other.
    finder.moves(&at[2], &at[0]);
    *finder.next.lock().unwrap() = "After two".into();
    let last = rename(&mut made.song, "After two");
    made.saver.save(&made.song);
    assert_eq!(made.saver.wait(), fine(last));
    let told = [(0, 1), (1, 2), (2, 0)].map(|(from, to)| (at[from].clone(), at[to].clone()));
    assert_eq!(finder.told(), told);
    assert!(made.place.is_here());
    made.saver.close(&made.song).unwrap();
    assert!(made.place.is_here());
    assert!(!at[1].exists() && !at[2].exists(), "nothing is made there");
    assert_eq!(agreed_name(&at[0]).as_deref(), Some("Dusk"));
    super::is_same(&made.song, &open(&at[0], all_nodes()).unwrap().song);
}

/// It's in a Bin or in the other app's folder, or it's gone, and the system still says the old place. Nothing is written anywhere,
/// and once it's back it's saved by itself.
#[test]
fn a_song_thats_nowhere_to_be_saved_waits_until_it_is() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let at = here.join("Morning.dawai");
    let mut other = make(&here.join("other"), all_nodes()).unwrap();
    rename(&mut other.song, "Other");
    other.saver.close(&other.song).unwrap();
    for away in [
        ".Trash/Morning.dawai",
        ".Trash/Album/Morning 2.dawai",
        ".Trashes/501/Morning.dawai",
        "dawai-safe-copies/Morning.dawai",
        "other disk/Morning.dawai",
    ] {
        let away = here.join(away);
        let mut made = make(&at, all_nodes()).unwrap();
        let finder = Finder::default();
        made.place.is_kept_up_by(finder.clone());
        // A file that's open goes along, also into the Bin, and what was being written comes into it. So not in the middle of that.
        is_at_rest(&mut made.saver);
        finder.moves(&at, &away);
        if away.starts_with(here.join("other disk")) {
            // What it says after a move to another disk, or once it's deleted. By then another song can be there.
            fs::rename(here.join("other"), &at).unwrap();
            finder.says(&at);
        }
        let read = |folder: &Path| {
            let files = names(folder).into_iter().map(|name| folder.join(name));
            let files = files.filter(|file| file.is_file());
            files
                .map(|file| fs::read(file).unwrap())
                .collect::<Vec<_>>()
        };
        let before = (read(&away), at.exists().then(|| read(&at)));
        *finder.next.lock().unwrap() = "After".into();
        let last = rename(&mut made.song, "After");
        made.saver.save(&made.song);
        let trouble = made.saver.wait().trouble.expect("it says so");
        assert!(trouble.contains("any more. Put it back"), "{trouble}");
        assert!(!trouble.contains('/'), "{trouble}");
        assert_eq!(made.saver.state().trouble, Some(trouble));
        assert!((read(&away), at.exists().then(|| read(&at))) == before);
        assert!(finder.told().is_empty());
        assert!(!made.place.is_here());

        // Taken out again, to somewhere else.
        let out = here.join("Out.dawai");
        finder.moves(&away, &out);
        until(&made.saver, "it's saved", |state| state.saved == last);
        assert_eq!(finder.told(), [(at.clone(), out.clone())]);
        made.saver.close(&made.song).unwrap();
        super::is_same(&made.song, &open(&out, all_nodes()).unwrap().song);
        fs::remove_dir_all(out).unwrap();
    }
}

/// A folder that's somewhere else each time somebody hears where it is.
#[derive(Clone)]
struct Restless {
    at: Arc<Mutex<PathBuf>>,
    rests: Arc<AtomicBool>,
}

impl Restless {
    fn moves(&self, at: &mut PathBuf) {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let to = at.with_file_name(format!("Away {n}.dawai"));
        fs::rename(&*at, &to).unwrap();
        *at = to;
    }
}

impl KeepsUp for Restless {
    fn where_is(&self, _: &File) -> io::Result<PathBuf> {
        Ok(self.at.lock().unwrap().join("in-use"))
    }

    fn has_moved(&self, _: &Path, _: &Path) {
        if !self.rests.load(Ordering::Relaxed) {
            self.moves(&mut self.at.lock().unwrap());
        }
    }
}

/// Then nobody can tell what's in it. It's never said that something isn't there, and nothing is done twice.
#[test]
fn what_cant_be_found_because_the_song_keeps_moving_isnt_taken_for_gone() {
    let place = Place::new();
    let at = fs::canonicalize(&place.0).unwrap().join("Morning.dawai");
    let mut made = make(&at, all_nodes()).unwrap();
    let take = made.samples.add(&b"a take"[..], Ending::Flac).unwrap();
    let new = || NewVersion {
        name: None,
        date: 0,
        who: Who::new("p1"),
        called: None,
    };
    let version = made.saver.make_version(&made.song, new());
    assert_eq!(version.recv().unwrap().unwrap().version, 1);
    made.saver.close(&made.song).unwrap();

    let mut made = open(&at, all_nodes()).unwrap();
    is_at_rest(&mut made.saver);
    let finder = Restless {
        at: Arc::new(Mutex::new(at)),
        rests: Arc::default(),
    };
    made.place.is_kept_up_by(finder.clone());
    finder.moves(&mut finder.at.lock().unwrap());
    let why = made.samples.find(&take).unwrap_err();
    assert!(is_being_moved(&why), "{why}");
    let why = made.samples.add(&b"another"[..], Ending::Flac).unwrap_err();
    assert!(is_being_moved(&why), "{why}");
    // A name alone makes no other version.
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(256.0));
    let after = vec![Step::set(Id::SONG, "name", "After"), end];
    let last = made.song.edit(after, by("person")).unwrap().unwrap();
    let version = made.saver.make_version(&made.song, new());
    let why = version.recv().unwrap().unwrap_err();
    assert!(format!("{why:?}").contains("being moved"), "{why:?}");
    made.beside.add(saved_rack(last, "First"));
    made.saver.save_beside(&made.beside);
    let trouble = made.saver.wait().trouble.expect("it says so");
    let said = "The song's folder is being moved. dawai keeps trying.";
    assert!(trouble.contains(said), "{trouble}");

    finder.rests.store(true, Ordering::Relaxed);
    until(&made.saver, "it's saved", |state| state.saved == last);
    let at = finder.at.lock().unwrap().clone();
    let found = Found::At(at.join("samples").join(&take));
    assert_eq!(made.samples.find(&take).unwrap(), found);
    let version = made.saver.make_version(&made.song, new());
    assert_eq!(version.recv().unwrap().unwrap().version, 2);
    assert_eq!(names(&at.join("versions")), ["1", "2"]);
    made.saver.close(&made.song).unwrap();
    let history = fs::read_to_string(at.join("history.jsonl")).unwrap();
    let changes = history.lines().filter(|line| line.contains("\"edit\":"));
    assert_eq!(changes.count(), 1, "{history}");
    let beside = fs::read_to_string(at.join("beside.jsonl")).unwrap();
    assert_eq!(beside.matches("First").count(), 1, "{beside}");
    super::is_same(&made.song, &open(&at, all_nodes()).unwrap().song);
}

/// More numbers than are set aside at once. There was some trouble before, but not any more.
#[test]
fn numbers_are_on_disk_before_theyre_given_out() {
    let place = Place::new();
    let Opened {
        mut song,
        mut saver,
        ..
    } = make(&place.song(), all_nodes()).unwrap();
    let elsewhere = place.0.join("elsewhere");
    fs::rename(place.song(), &elsewhere).unwrap();
    rename(&mut song, "One");
    saver.save(&song);
    assert!(saver.wait().trouble.is_some());
    fs::rename(&elsewhere, place.song()).unwrap();
    until(&saver, "it's saved", |state| state.trouble.is_none());
    let (mut last, mut longest) = (0, Duration::ZERO);
    for _ in 0..350_000 {
        let start = Instant::now();
        last = song.new_id(Kind::Note).number();
        longest = longest.max(start.elapsed());
        // It only waits a second. After that a disk counts as failing, and a busy one can take as long.
        if last % 25_000 == 0 && longest < Duration::from_secs(1) {
            let text = fs::read_to_string(place.song().join("numbers.json")).unwrap();
            let (_, ids) = text.split_once("\"ids\":").unwrap();
            let ids: u64 = ids.trim_end_matches(['}', '\n']).parse().unwrap();
            assert!(ids >= last, "{last} was given out: {text}");
        }
    }
    assert_eq!(saver.state().trouble, None);
    drop(saver); // without saying which were given out, as in a crash
    let mut opened = open(&place.song(), all_nodes()).unwrap();
    assert!(opened.song.new_id(Kind::Note).number() > last);
}

const FOLDER: &str = "SAVING_WORKS_IN";

/// What's killed in the test below. Change 5 names the song `5`.
#[test]
#[ignore = "it only runs inside another test"]
fn works_until_its_killed() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    let mut opened = open(Path::new(&folder), all_nodes()).unwrap();
    loop {
        let id = opened.song.new_id(Kind::Note).number();
        let number = opened.song.new_number() + 1;
        assert_eq!(rename(&mut opened.song, &number.to_string()), number);
        opened.saver.save(&opened.song);
        if number.is_multiple_of(3) {
            opened.saver.wait();
        }
        println!("saved {} {number} {id}.", opened.saver.state().saved);
    }
}

/// A real process, killed at any moment. The system still writes what it had been given, so it's not the same as a power
/// cut.
#[test]
fn killing_it_loses_nothing_that_was_saved() {
    let place = Place::new();
    let folder = place.song();
    drop(make(&folder, all_nodes()).unwrap());
    let mut dice = random::Dice::new(7);
    for _ in 0..5 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "real::works_until_its_killed",
                "--ignored",
                "--nocapture",
            ])
            .env(FOLDER, &folder)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let said = |line: String| {
            let words = line.split_once("saved ")?.1.strip_suffix('.')?;
            let numbers = words.split(' ').map(|n| n.parse().unwrap());
            Some(numbers.collect::<Vec<u64>>())
        };
        let mut last = vec![];
        for _ in 0..dice.whole(1, 60) {
            last = lines.by_ref().map_while(Result::ok).find_map(said).unwrap();
        }
        // Another process can't open it meanwhile.
        assert!(
            open(&folder, all_nodes())
                .unwrap_err()
                .details
                .contains("already open")
        );
        child.kill().unwrap();
        child.wait().unwrap();
        // It may have got further since.
        last = lines
            .map_while(Result::ok)
            .filter_map(said)
            .last()
            .unwrap_or(last);
        let mut opened = open(&folder, all_nodes()).unwrap();
        assert_eq!(opened.notes, []);
        let song = &mut opened.song;
        let newest = song.since(0).next_back().unwrap().number;
        assert!(newest >= last[0], "{newest}: {last:?}");
        assert_eq!(song.records().name(Id::SONG), Some(&*newest.to_string()));
        assert!(song.new_number() > last[1], "{last:?}");
        assert!(song.new_id(Kind::Note).number() > last[2], "{last:?}");
        song.records().check().unwrap();
    }
}

#[test]
fn people_are_saved_with_the_song() {
    let place = Place::new();
    let folder = place.song();
    let mut opened = make(&folder, all_nodes()).unwrap();
    let one = Who::new("agent 1");
    let on_disk = || fs::read_to_string(folder.join("people.json")).unwrap();
    assert!(!on_disk().contains("Juniper"));
    opened.people.agent(&one, "Juniper").unwrap();
    opened.saver.save_people(&opened.people);
    opened.saver.wait();
    assert!(on_disk().contains("Juniper"));
    rename(&mut opened.song, "One");
    // How far it has seen is written when the song is closed.
    opened.people.has_seen(&one, 2, 0);
    opened.saver.save_people(&opened.people);
    opened.saver.close(&opened.song).unwrap();
    let again = open(&folder, all_nodes()).unwrap();
    assert_eq!(again.people.get(&one).unwrap().not_seen, 2);
    // Whoever worked on it without being put in is there too.
    let unnamed: Vec<_> = again.people.unnamed().map(|one| one.who.id()).collect();
    assert_eq!(unnamed, ["person"]);
}

/// It's how whoever misses a recording knows when to read again, so it has to see every way that a file can come or change.
#[test]
fn a_glance_sees_what_has_changed() {
    let place = Place::new();
    let folder = place.song();
    let opened = make(&folder, all_nodes()).unwrap();
    let samples = opened.samples;
    let file = samples.add(&b"a take"[..], Ending::Flac).unwrap();
    let path = folder.join("samples").join(&file);
    let mut seen = vec![samples.glance(&file)];
    let mut is_new = |what: &str| {
        let now = samples.glance(&file);
        assert_eq!(now, samples.glance(&file), "{what}");
        assert!(!seen.contains(&now), "{what}");
        seen.push(now);
    };
    let aside = folder.join("aside");
    fs::rename(&path, &aside).unwrap();
    is_new("gone");
    // As long as the first, and with its date.
    let date = fs::metadata(&aside).unwrap().modified().unwrap();
    fs::write(&path, "b take").unwrap();
    let other = fs::File::options().append(true).open(&path).unwrap();
    other.set_modified(date).unwrap();
    is_new("another");
    fs::remove_file(&path).unwrap();
    fs::rename(&aside, path.with_extension("wav")).unwrap();
    is_new("back, with another ending");
    // It can't be looked at, and that isn't the same as nothing being there.
    fs::remove_file(path.with_extension("wav")).unwrap();
    std::os::unix::fs::symlink(&path, &path).unwrap();
    is_new("in a circle");
    // A song can't ask for a file that isn't one of these.
    fs::write(folder.join("x.wav"), "x").unwrap();
    assert_eq!(samples.glance("../x.wav"), Glance::default());
}

#[test]
fn recordings_are_kept_in_the_folder() {
    let place = Place::new();
    let folder = place.song();
    let opened = make(&folder, all_nodes()).unwrap();
    let samples = opened.samples.clone();
    let add = move || samples.add(&b"a take"[..], Ending::Flac).unwrap();
    let file = std::thread::spawn(add).join().unwrap();
    let path = folder.join("samples").join(&file);
    let samples = opened.samples;
    assert_eq!(samples.find(&file).unwrap(), Found::At(path.clone()));
    assert_eq!(fs::read(&path).unwrap(), b"a take");
    // Under any ending: it's the same recording.
    let other = file.replace(".flac", ".wav");
    assert_eq!(samples.find(&other).unwrap(), Found::At(path.clone()));
    // A song can't ask for a file that isn't one of these.
    for not in ["../song.jsonl", "song.jsonl", "", "x.wav"] {
        assert_eq!(samples.find(not).unwrap(), Found::Missing);
    }
    fs::write(&path, "another").unwrap();
    assert_eq!(samples.find(&file).unwrap(), Found::Changed);
    fs::remove_file(&path).unwrap();
    assert_eq!(samples.find(&file).unwrap(), Found::Missing);
    assert!(!samples.put_back(&file, &b"another"[..]).unwrap());
    assert!(samples.put_back(&file, &b"a take"[..]).unwrap());
    assert_eq!(samples.find(&file).unwrap(), Found::At(path));
    // Once the song is closed someone else may have it open.
    drop(opened.saver);
    let why = samples.add(&b"late"[..], Ending::Wav).unwrap_err();
    assert!(why.to_string().contains("closed"), "{why}");
}

/// Otherwise a recording would go somewhere outside the song.
#[test]
fn a_link_isnt_a_folder_for_recordings() {
    let place = Place::new();
    let folder = place.song();
    let opened = make(&folder, all_nodes()).unwrap();
    let elsewhere = place.0.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    symlink(&elsewhere, folder.join("samples")).unwrap();
    let added = opened.samples.add(&b"a take"[..], Ending::Wav);
    let why = added.unwrap_err().to_string();
    assert!(why.contains("is a link"), "{why}");
    assert_eq!(names(&elsewhere), Vec::<String>::new());
}

fn make_pipe(at: &Path) {
    let _ = fs::remove_file(at);
    assert!(Command::new("mkfifo").arg(at).status().unwrap().success());
}

/// In a song from someone else, any of its files can be something that never answers. Then it's refused, and nothing waits.
#[test]
fn a_song_with_a_pipe_for_a_file_is_refused() {
    for (name, says) in [
        ("song.jsonl", "there's no song.jsonl in it"),
        (
            "numbers.json",
            "numbers.json couldn't be read: it isn't a file",
        ),
        (
            "history.jsonl",
            "history.jsonl couldn't be read: it isn't a file",
        ),
        ("in-use", "in-use isn't a file"),
    ] {
        let place = Place::new();
        let folder = place.song();
        drop(make(&folder, all_nodes()).unwrap());
        make_pipe(&folder.join(name));
        // On a thread of its own, so that this test ends if it waits for ever.
        let (tell, told) = channel();
        std::thread::spawn(move || tell.send(open(&folder, all_nodes()).map(drop)));
        let why = told.recv_timeout(Duration::from_secs(20));
        let why = why.unwrap_or_else(|_| panic!("{name}: no answer"));
        let why = why.unwrap_err();
        assert!(why.details.ends_with(says), "{why}");
    }
}

#[test]
fn a_pipe_in_the_way_of_saving_is_taken_away() {
    let place = Place::new();
    let folder = place.song();
    let Opened {
        mut song, saver, ..
    } = make(&folder, all_nodes()).unwrap();
    make_pipe(&folder.join("song.jsonl.new"));
    rename(&mut song, "One");
    let (tell, told) = channel();
    let closes = song.clone();
    std::thread::spawn(move || tell.send(saver.close(&closes)));
    let closed = told.recv_timeout(Duration::from_secs(20));
    closed.expect("it waits for ever").unwrap();
    let opened = open(&folder, all_nodes()).unwrap();
    super::is_same(&song, &opened.song);
}

/// Whatever the folder it came from has in it, only recordings are copied, and it's whole before it has its name.
#[test]
fn a_copy_has_the_song_and_its_recordings_and_no_history() {
    let place = Place::new();
    let mut opened = make(&place.song(), all_nodes()).unwrap();
    let mut add = |name: &str, text: &str| {
        let file = opened.samples.add(text.as_bytes(), Ending::Wav).unwrap();
        let id = opened.song.new_id(Kind::Sample);
        let fields = [
            ("name", name.into()),
            ("file", file.as_str().into()),
            ("rate", 48_000i64.into()),
            ("frames", 480i64.into()),
            ("channels", 1i64.into()),
        ];
        let made = opened.song.edit(vec![Step::make(id, fields)], by("person"));
        made.unwrap();
        file
    };
    let (kick, gone) = (add("Kick", "a kick"), add("Gone", "a snare"));
    let samples = place.song().join("samples");
    fs::remove_file(samples.join(&gone)).unwrap();
    make_pipe(&samples.join(&gone));
    // Nobody may write in it, and the copy is on the disk all the same.
    fs::set_permissions(samples.join(&kick), fs::Permissions::from_mode(0o400)).unwrap();

    let to = place.0.join("Evening.dawai");
    let song = opened.song.clone();
    let copied =
        song::saving::copy(&to, song, &opened.samples, Above::HasToBeThere, || true).unwrap();
    assert_eq!(copied.notes.len(), 1, "{:?}", copied.notes);
    assert!(copied.notes[0].says.contains("Gone"), "{:?}", copied.notes);
    assert_eq!(fs::read(to.join("samples").join(&kick)).unwrap(), b"a kick");
    assert_eq!(names(&to.join("samples")), [kick]);
    assert_eq!(copied.song.since(0).count(), 0);
    assert_eq!(opened.song.since(0).count(), 2);
    assert_eq!(copied.song.records().len(), opened.song.records().len());
    drop(copied);

    // One that's called off leaves nothing, and what's there is never written over.
    let song = || opened.song.clone();
    let late = place.0.join("Late.dawai");
    assert!(
        song::saving::copy(&late, song(), &opened.samples, Above::HasToBeThere, || {
            false
        })
        .is_err()
    );
    assert!(
        song::saving::copy(&to, song(), &opened.samples, Above::HasToBeThere, || true).is_err()
    );
    assert_eq!(place.names(), ["Evening.dawai", "Morning.dawai"]);
}

/// What an agent did that's no change to the song.
fn saved_rack(after: u64, rack: &str) -> BesideLine {
    BesideLine {
        after,
        date: 1_798_453_200_000,
        who: Who::new("a7"),
        name: Some("Moss".into()),
        did: Did::SavedRack(rack.into()),
    }
}

/// The thread writes it at once. If it can't, changes are saved all the same, and it's written once it can be.
#[test]
fn a_line_beside_the_history_never_holds_up_the_song() {
    let place = Place::new();
    let folder = place.song();
    drop(make(&folder, all_nodes()).unwrap());
    let full = Arc::new(AtomicBool::new(false));
    let mut opened = open_nearly_full(&folder, all_nodes(), full.clone()).unwrap();
    let on_disk = |rack: &str| {
        let file = fs::read_to_string(folder.join("beside.jsonl"));
        file.is_ok_and(|all| all.contains(rack))
    };
    opened.beside.add(saved_rack(0, "First"));
    opened.saver.save_beside(&opened.beside);
    assert_eq!(opened.saver.wait().warning, None);
    assert!(on_disk("First"));

    full.store(true, Ordering::SeqCst);
    opened.beside.add(saved_rack(0, "Second"));
    opened.saver.save_beside(&opened.beside);
    let warning = opened.saver.wait().warning.expect("it says so");
    assert!(warning.contains("beside.jsonl"), "{warning}");
    let last = rename(&mut opened.song, "One");
    opened.saver.save(&opened.song);
    let state = opened.saver.wait();
    assert_eq!((state.saved, state.trouble), (last, None));
    assert!(on_disk("First") && !on_disk("Second"));

    // Nobody asks for it again.
    full.store(false, Ordering::SeqCst);
    until(&opened.saver, "it's written", |state| {
        state.warning.is_none()
    });
    assert!(on_disk("Second"));
    // What was handed over just before closing is written too.
    opened.beside.add(saved_rack(last, "Third"));
    opened.saver.save_beside(&opened.beside);
    opened.saver.close(&opened.song).unwrap();
    let again = open(&folder, all_nodes()).unwrap();
    assert_eq!(again.notes, []);
    assert_eq!(again.beside.lines().count(), 3);
}

/// Something that isn't a file is there instead. Nobody knows what it is, so it stays.
#[test]
fn what_cant_be_read_beside_the_history_is_left_alone() {
    let place = Place::new();
    let folder = place.song();
    drop(make(&folder, all_nodes()).unwrap());
    let there = folder.join("beside.jsonl");
    fs::create_dir(&there).unwrap();
    let mut opened = open(&folder, all_nodes()).unwrap();
    assert_eq!(opened.notes.len(), 1, "{:?}", opened.notes);
    opened.beside.add(saved_rack(0, "First"));
    opened.saver.save_beside(&opened.beside);
    rename(&mut opened.song, "One");
    opened.saver.save(&opened.song);
    let state = opened.saver.wait();
    assert_eq!((state.trouble, state.warning), (None, None));
    opened.saver.close(&opened.song).unwrap();
    assert!(there.is_dir());
}

/// Where a disk was that's gone, it would be a folder on the Mac's own.
#[test]
fn a_song_isnt_made_in_a_folder_that_has_to_be_there_and_isnt() {
    let place = Place::new();
    let album = place.0.join("Album");
    let makes = || {
        make_in(
            &album.join("Rain.dawai"),
            Song::new(all_nodes()),
            Above::HasToBeThere,
        )
    };
    assert!(makes().is_err());
    let kept = make(&place.song(), all_nodes()).unwrap();
    let to = album.join("Rain.dawai");
    let song = Song::new(all_nodes());
    let copied = song::saving::copy(&to, song, &kept.samples, Above::HasToBeThere, || true);
    assert!(copied.is_err());
    assert_eq!(place.names(), ["Morning.dawai"]);
    fs::create_dir(&album).unwrap();
    assert!(makes().is_ok());
}

#[test]
fn nobody_can_open_a_song_while_its_taken_away_and_an_open_one_stays() {
    let place = Place::new();
    let (at, to) = (place.song(), place.0.join("Away"));
    let opened = make(&at, all_nodes()).unwrap();
    let no = take_away(&at, || panic!("it's open")).unwrap_err();
    assert_eq!(no.kind(), io::ErrorKind::ResourceBusy);
    opened.saver.close(&opened.song).unwrap();
    take_away(&at, || {
        let cant = open(&at, all_nodes()).unwrap_err();
        assert!(matches!(cant.because, Because::InUse));
        fs::rename(&at, &to)
    })
    .unwrap()
    .unwrap();
    assert!(open(&to, all_nodes()).is_ok());
    let no = take_away(&at, || panic!("there's none")).unwrap_err();
    assert_eq!(no.kind(), io::ErrorKind::NotFound);
}
