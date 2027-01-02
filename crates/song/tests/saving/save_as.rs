//! "Save as": the song goes on in a new folder, and the old one stays as it was. Whatever happens on the way, every change is in at least
//! one of them.
use crate::common::{all_nodes, by};
use crate::is_same;
use crate::real::{LONG, Place, make_pipe, names, rename, until};
use song::saving::{
    BesideLine, CantSaveAs, Did, Ending, Found, Half, Helps, NewVersion, NotGone, Opened, WentOn,
    Whole, agreed_name, make, open,
};
use song::*;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Done = Box<dyn Fn(&str) + Send + Sync>;

struct Help {
    /// What's done once each step is.
    done: Done,
    /// It's stopped once it's been asked so often.
    asks: AtomicU64,
    free: Option<u64>,
    clones: bool,
    /// What it gives instead of a name.
    wont: Option<io::ErrorKind>,
    told: Mutex<Vec<f64>>,
}

impl Help {
    fn new(done: impl Fn(&str) + Send + Sync + 'static) -> Help {
        Help {
            done: Box::new(done),
            asks: AtomicU64::new(u64::MAX),
            free: None,
            clones: false,
            wont: None,
            told: Mutex::default(),
        }
    }
}

impl Helps for Help {
    fn goes_on(&self) -> bool {
        self.asks.fetch_sub(1, Ordering::SeqCst) > 0
    }
    fn is_at(&self, done: f64) {
        self.told.lock().unwrap().push(done);
    }
    fn free(&self, _: &Path) -> Option<u64> {
        self.free
    }
    fn clones(&self, from: &Path, to: &Path) -> io::Result<bool> {
        if self.clones {
            fs::copy(from, to)?;
        }
        Ok(self.clones)
    }
    fn gives_name(&self, from: &Path, to: &Path) -> io::Result<()> {
        match self.wont {
            Some(why) => Err(why.into()),
            None => fs::rename(from, to),
        }
    }
    fn has_done(&self, what: &str) {
        (self.done)(what);
    }
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for name in names(from) {
        let both = [from, to].map(|folder| folder.join(&name));
        match both[0].is_dir() {
            true => copy_all(&both[0], &both[1]),
            false => drop(fs::copy(&both[0], &both[1]).unwrap()),
        }
    }
}

fn newest(song: &Song) -> u64 {
    song.since(0).next_back().unwrap().number
}

/// A recording that the song uses, by this name.
fn uses(opened: &mut Opened, name: &str) -> (String, u64) {
    let file = opened.samples.add(name.as_bytes(), Ending::Wav).unwrap();
    let id = opened.song.new_id(Kind::Sample);
    let fields = [
        ("name", name.into()),
        ("file", file.as_str().into()),
        ("rate", 48_000i64.into()),
        ("frames", 480i64.into()),
        ("channels", 1i64.into()),
    ];
    let made = opened
        .song
        .edit(vec![Step::make(id, fields)], by("person"))
        .unwrap();
    (file, made.unwrap())
}

fn makes_version(opened: &mut Opened, name: Option<&str>) -> u64 {
    let new = NewVersion {
        name: name.map(String::from),
        date: 0,
        who: Who::new("person"),
        called: None,
    };
    let told = opened.saver.make_version(&opened.song, new);
    told.recv().unwrap().unwrap().version
}

/// A song with a recording that it uses, one that only an undo brings back, one that only a version has, and one that nothing in it uses,
/// such as of a private try.
fn with_everything(at: &Path) -> (Opened, [String; 4]) {
    let mut opened = make(at, all_nodes()).unwrap();
    opened.people.person(&Who::new("person"), "Anna").unwrap();
    opened.people.agent(&Who::new("agent 1"), "Moss").unwrap();
    opened.saver.save_people(&opened.people);
    rename(&mut opened.song, "Morning");
    let (kick, _) = uses(&mut opened, "Kick");
    let (snare, made) = uses(&mut opened, "Snare");
    opened.song.undo(made, by("person")).unwrap();
    let (rain, made) = uses(&mut opened, "Rain");
    assert_eq!(makes_version(&mut opened, Some("With rain")), 1);
    opened.song.undo(made, by("person")).unwrap();
    let tried = opened.samples.add(&b"a try"[..], Ending::Flac).unwrap();
    opened.beside.add(BesideLine {
        after: made,
        date: 5,
        who: Who::new("agent 1"),
        name: Some("Moss".into()),
        did: Did::SavedRack("Growl".into()),
    });
    opened.saver.save(&opened.song);
    opened.saver.save_beside(&opened.beside);
    assert_eq!(opened.saver.wait().trouble, None);
    (opened, [kick, snare, rain, tried])
}

fn half(opened: &Opened, to: &Path, help: Help) -> Result<Half, CantSaveAs> {
    let whole = Whole::of(&opened.song, &opened.people, &opened.beside);
    Half::make(to, whole, [], &opened.samples, Arc::new(help))
}

fn goes(opened: &mut Opened, mut half: Half) -> Result<WentOn, NotGone> {
    let samples = opened.samples.clone();
    let _held = half.holds(&samples).unwrap();
    let told = opened.saver.goes_on_in(&opened.song, half);
    told.recv_timeout(LONG).unwrap()
}

/// The two folders read as the same song, by the code that opens any.
fn are_the_same(one: &Path, other: &Path) -> Opened {
    let [mut one, mut other] = [one, other].map(|at| open(at, all_nodes()).unwrap());
    assert_eq!((&one.notes, &other.notes), (&vec![], &vec![]));
    is_same(&one.song, &other.song);
    assert!(one.people == other.people);
    let lines = |opened: &Opened| {
        let all = opened.beside.lines();
        all.map(|(_, line)| line.clone()).collect::<Vec<_>>()
    };
    assert_eq!(lines(&one), lines(&other));
    let all = [&mut one, &mut other].map(|opened| {
        until(&opened.saver, "its versions are found", |_| {
            opened.saver.versions().is_some()
        });
        opened.saver.versions().unwrap()
    });
    assert_eq!((&all[0].all, all[0].on), (&all[1].all, all[1].on));
    other
}

/// As if dawai were stopped after each step: the folders as they are then are opened, and every change is in one of them.
#[test]
fn stopped_at_any_step_every_change_is_in_one_of_them() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let (old, new) = (here.join("Morning.dawai"), here.join("Album/Dusk.dawai"));
    fs::create_dir(here.join("Album")).unwrap();
    let (mut opened, files) = with_everything(&old);

    let shots = Arc::new(Mutex::new(vec![]));
    let (its, at) = (shots.clone(), here.clone());
    let help = Help::new(move |what| {
        let to = at.join(format!("after {what}"));
        fs::create_dir(&to).unwrap();
        for folder in ["Morning.dawai", "Album"] {
            copy_all(&at.join(folder), &to.join(folder));
        }
        its.lock().unwrap().push((what.to_string(), to));
    });
    let half = half(&opened, &new, help).unwrap();
    // Meanwhile somebody works on it, another recording comes in, and a version is made and one renamed.
    let (late, _) = uses(&mut opened, "Late");
    let named = opened.saver.name_version(1, Some("Rain".into()));
    named.recv().unwrap().unwrap();
    assert_eq!(makes_version(&mut opened, None), 2);
    opened.people.agent(&Who::new("agent 2"), "Fern").unwrap();
    opened.saver.save_people(&opened.people);
    let last = rename(&mut opened.song, "Noon");
    let went = goes(&mut opened, half).unwrap();
    assert!(went.left_out.is_empty() && went.note.is_none(), "{went:?}");
    assert_eq!(
        (opened.place.at(), went.before.at()),
        (new.clone(), old.clone())
    );
    assert!(opened.place.is_here() && went.before.is_here());
    let step = opened.song.clone();
    // It goes on there.
    let after = rename(&mut opened.song, "Later");
    opened.saver.save(&opened.song);
    assert_eq!(opened.saver.wait().saved, after);

    let shots = std::mem::take(&mut *shots.lock().unwrap());
    let steps: Vec<&str> = shots.iter().map(|(what, _)| &**what).collect();
    assert_eq!(steps, ["made", "caught up", "named", "gone on"]);
    for (what, at) in &shots {
        let (old, new) = (at.join("Morning.dawai"), at.join("Album/Dusk.dawai"));
        let is_named = matches!(&**what, "named" | "gone on");
        assert_eq!(new.exists(), is_named, "{what}");
        if what == "made" {
            // Only what was there when it began.
            assert!(open(&old, all_nodes()).unwrap().song.change(last).is_none());
            continue;
        }
        if is_named {
            drop(are_the_same(&old, &new));
            // Whoever opens it gives it its folder's name.
            assert_eq!(agreed_name(&new).as_deref(), Some("Noon"));
        }
        is_same(&step, &open(&old, all_nodes()).unwrap().song);
    }

    went.closes.close().unwrap();
    is_same(&step, &open(&old, all_nodes()).unwrap().song);
    opened.saver.close(&opened.song).unwrap();
    assert_eq!(names(&here.join("Album")), ["Dusk.dawai"]);

    // Everything is in the new one, also once the other is gone.
    fs::remove_dir_all(&old).unwrap();
    let mut again = open(&new, all_nodes()).unwrap();
    is_same(&opened.song, &again.song);
    for file in files.iter().chain([&late]) {
        let found = again.samples.find(file).unwrap();
        assert!(matches!(found, Found::At(_)), "{file}: {found:?}");
    }
    let read = again.saver.read_version(1).recv().unwrap().unwrap();
    assert_eq!(read.name.as_deref(), Some("Rain"));
    assert_eq!(read.song.of(Kind::Sample).count(), 2);
}

/// Whoever stops it, and whatever goes wrong: the song goes on as it was, and nothing of the other one is left.
#[test]
fn what_doesnt_come_about_leaves_nothing() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let (old, new) = (here.join("Morning.dawai"), here.join("Dusk.dawai"));
    let (mut opened, _) = with_everything(&old);
    let is_as_it_was = |opened: &mut Opened| {
        assert_eq!(place.names(), ["Morning.dawai"]);
        assert_eq!(opened.place.at(), old);
        let name = newest(&opened.song).to_string();
        let last = rename(&mut opened.song, &name);
        opened.saver.save(&opened.song);
        let state = opened.saver.wait();
        assert_eq!((state.saved, state.trouble), (last, None));
        opened.samples.add(&b"more"[..], Ending::Flac).unwrap();
    };
    let help = || Help::new(|_| ());

    // Each time it's asked in turn.
    let mut stopped = 0;
    for asks in 0.. {
        let help = help();
        help.asks.store(asks, Ordering::SeqCst);
        match half(&opened, &new, help) {
            Ok(_) => break,
            Err(why) => assert_eq!(why, CantSaveAs::Stopped),
        }
        is_as_it_was(&mut opened);
        stopped += 1;
    }
    assert!(stopped > 8, "{stopped}");

    let full = Help {
        free: Some(1_000_000_001),
        ..help()
    };
    assert_eq!(half(&opened, &new, full).err(), Some(CantSaveAs::DiskFull));
    is_as_it_was(&mut opened);
    for (wont, why) in [
        (io::ErrorKind::AlreadyExists, CantSaveAs::Taken),
        (io::ErrorKind::StorageFull, CantSaveAs::DiskFull),
    ] {
        let wont = Some(wont);
        let half = half(&opened, &new, Help { wont, ..help() }).unwrap();
        assert_eq!(goes(&mut opened, half).unwrap_err().why, why);
        is_as_it_was(&mut opened);
    }
    // It can't be written there any more, in the very middle of the step.
    let hidden = here.join(format!(".Dusk.dawai.{}.new", std::process::id()));
    let made = half(&opened, &new, help()).unwrap();
    let samples = opened.samples.clone();
    fs::create_dir(hidden.join("people.json.new")).unwrap();
    fs::write(hidden.join("people.json.new/in the way"), "").unwrap();
    opened.people.agent(&Who::new("agent 3"), "Ash").unwrap();
    opened.saver.save_people(&opened.people);
    let mut made = made;
    let held = made.holds(&samples).unwrap();
    let went = opened.saver.goes_on_in(&opened.song, made);
    went.recv_timeout(LONG).unwrap().unwrap_err();
    drop(held);
    is_as_it_was(&mut opened);

    // Nothing is ever replaced, not even what's only an empty folder.
    fs::create_dir(&new).unwrap();
    assert_eq!(half(&opened, &new, help()).err(), Some(CantSaveAs::Taken));
    fs::remove_dir(&new).unwrap();
    let nowhere = here.join("Album/Dusk.dawai");
    let went = half(&opened, &nowhere, help()).err();
    assert_eq!(went, Some(CantSaveAs::NoFolder));
    is_as_it_was(&mut opened);
}

/// The old song's folder is gone in the middle of it, with a change that could never be saved there. All the rest comes along, and what
/// couldn't is told by name.
#[test]
fn a_song_that_cant_be_saved_goes_on_elsewhere() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let (old, new) = (here.join("Morning.dawai"), here.join("Dusk.dawai"));
    let (mut opened, [kick, snare, rain, _]) = with_everything(&old);
    assert_eq!(makes_version(&mut opened, None), 2);
    // One recording is a pipe that never answers, one isn't what its name says, and a version can't be read.
    fs::remove_file(old.join("samples").join(&kick)).unwrap();
    make_pipe(&old.join("samples").join(&kick));
    fs::write(old.join("samples").join(&rain), "another").unwrap();
    let version = old.join("versions/2/song.jsonl");
    fs::remove_file(&version).unwrap();
    fs::create_dir(&version).unwrap();
    // And what comes from a private try.
    let tried = (format!("{}.wav", "0".repeat(64)), "A try".to_string());
    let whole = Whole::of(&opened.song, &opened.people, &opened.beside);
    let help = Arc::new(Help::new(|_| ()));
    let half = Half::make(&new, whole, [tried], &opened.samples, help).unwrap();

    fs::remove_dir_all(&old).unwrap();
    rename(&mut opened.song, "Noon");
    opened.saver.save(&opened.song);
    until(&opened.saver, "it can't be saved", |state| {
        state.trouble.is_some()
    });
    let went = goes(&mut opened, half).unwrap();
    assert_eq!(went.left_out, ["A try", "Kick", "Rain", "Version 2"]);
    let last = rename(&mut opened.song, "Later");
    opened.saver.save(&opened.song);
    let state = opened.saver.wait();
    assert_eq!((state.saved, state.trouble), (last, None));
    went.closes.close().unwrap_err();
    assert_eq!(place.names(), ["Dusk.dawai"]);
    opened.saver.close(&opened.song).unwrap();
    let again = open(&new, all_nodes()).unwrap();
    is_same(&opened.song, &again.song);
    assert_eq!(names(&new.join("samples")).len(), 2);
    assert!(new.join("samples").join(snare).exists());
}

/// People and agents work on it from beginning to end. The old song is the song at one change, with nothing that came later, and the new
/// one has it all. Recordings wait for a moment, and then they come into the new one.
#[test]
fn it_goes_on_while_everybody_works() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let (old, new) = (here.join("Morning.dawai"), here.join("Dusk.dawai"));
    let (mut opened, _) = with_everything(&old);
    // So that there's something to copy.
    for n in 0..20u8 {
        opened
            .samples
            .add(&*vec![n; 1_000_000], Ending::Flac)
            .unwrap();
    }
    let whole = Whole::of(&opened.song, &opened.people, &opened.beside);
    let (samples, to) = (opened.samples.clone(), new.clone());
    let ready = Arc::new(AtomicBool::new(false));
    let is_ready = ready.clone();
    let makes = thread::spawn(move || {
        let help = Arc::new(Help::new(|_| ()));
        let half = Half::make(&to, whole, [], &samples, help.clone()).unwrap();
        is_ready.store(true, Ordering::SeqCst);
        let told = std::mem::take(&mut *help.told.lock().unwrap());
        (half, told)
    });
    let work = |opened: &mut Opened| {
        let name = newest(&opened.song).to_string();
        let last = rename(&mut opened.song, &name);
        opened.saver.save(&opened.song);
        thread::sleep(Duration::from_millis(1));
        last
    };
    let since = Instant::now();
    while !ready.load(Ordering::SeqCst) {
        work(&mut opened);
        assert!(since.elapsed() < LONG, "it's never made");
    }
    let (mut half, told) = makes.join().unwrap();
    assert!(told.is_sorted() && told.last() == Some(&1.0), "{told:?}");
    let samples = opened.samples.clone();
    let held = half.holds(&samples).unwrap();
    let theirs = samples.clone();
    let comes_in = thread::spawn(move || theirs.add(&b"late"[..], Ending::Wav).unwrap());
    let last = newest(&opened.song);
    let step = opened.song.clone();
    let told = opened.saver.goes_on_in(&opened.song, half);
    let went = loop {
        // These are all for the new one.
        work(&mut opened);
        match told.try_recv() {
            Ok(went) => break went.unwrap(),
            Err(_) => assert!(since.elapsed() < LONG, "it never goes on there"),
        }
    };
    drop(held);
    let late = comes_in.join().unwrap();
    went.closes.close().unwrap();
    for _ in 0..20 {
        work(&mut opened);
    }
    opened.saver.close(&opened.song).unwrap();

    let was = open(&old, all_nodes()).unwrap();
    assert_eq!(newest(&was.song), last);
    is_same(&step, &was.song);
    assert!(!old.join("samples").join(&late).exists());
    let mut now = open(&new, all_nodes()).unwrap();
    is_same(&opened.song, &now.song);
    assert!(new.join("samples").join(&late).exists());
    assert_eq!(names(&new.join("samples")).len(), 25);
    // No number is ever given out twice, whichever of them goes on.
    let [theirs, ours] = [&mut now.song, &mut opened.song].map(|song| song.new_id(Kind::Track));
    assert!(theirs >= ours, "{theirs} {ours}");
}

/// Lines that only a newer dawai can read aren't in memory. Their file comes along as it is, and stays so.
#[test]
fn lines_of_a_newer_dawai_come_along() {
    let place = Place::new();
    let here = fs::canonicalize(&place.0).unwrap();
    let (old, new) = (here.join("Morning.dawai"), here.join("Dusk.dawai"));
    let (opened, _) = with_everything(&old);
    drop(opened);
    let newer = b"{\"dawai\":\"beside\",\"version\":99}\n{\"who\":\"knows\"}\n";
    fs::write(old.join("beside.jsonl"), newer).unwrap();
    let mut opened = open(&old, all_nodes()).unwrap();
    let help = Help {
        clones: true,
        ..Help::new(|_| ())
    };
    let half = half(&opened, &new, help).unwrap();
    let went = goes(&mut opened, half).unwrap();
    assert_eq!(went.left_out, [""; 0]);
    went.closes.close().unwrap();
    rename(&mut opened.song, "Later");
    opened.saver.close(&opened.song).unwrap();
    for folder in [&old, &new] {
        assert_eq!(fs::read(folder.join("beside.jsonl")).unwrap(), newer);
    }
    assert_eq!(names(&old.join("samples")), names(&new.join("samples")));
}
