//! Real songs in a made-up folder, closed, and what a window is told of them. Whatever is done, they stay as they are.
use super::*;
use crate::browser::hears::{Beginning, CantHear};
use crate::browser::tests::{on, reads};
use crate::folder;
use crate::known::Known;
use crate::library::Library;
use crate::library::tests::{Place, tree, until};
use crate::owner::Back;
use crate::picked::Picked;
use link::{Browses, Cant, Coming, NotTaken, WantsRows};
use song::saving::{self, Ending, NewVersion, Opened};
use song::{By, Id, Kind, Song, Step, Value};
use sound_files::float_wav;
use std::fs;
use std::os::unix::fs::symlink;
use std::sync::Arc;
use std::time::{Duration, Instant};
use time::Ticks;

const RATE: u32 = 8_000;

fn edit(song: &mut Song, steps: Vec<Step>) {
    let by = By::new(&Who::new("p1"), 0, 1);
    song.edit(steps, by).unwrap();
}

/// So many seconds of a sound that's always the same.
fn wav(seconds: u32, level: f32) -> Vec<u8> {
    float_wav(&vec![[level; 2]; (seconds * RATE) as usize], RATE).unwrap()
}

fn sample(song: &mut Song, name: &str, file: &str, seconds: u32) -> Id {
    let id = song.new_id(Kind::Sample);
    let fields = [
        ("name", Value::from(name)),
        ("file", file.into()),
        ("rate", i64::from(RATE).into()),
        ("frames", i64::from(seconds * RATE).into()),
        ("channels", 2i64.into()),
    ];
    edit(song, vec![Step::make(id, fields)]);
    id
}

fn version(opened: &mut Opened, name: Option<&str>) {
    let new = NewVersion {
        name: name.map(String::from),
        date: 1_798_453_200_000,
        who: Who::new("p1"),
        called: None,
    };
    let told = opened.saver.make_version(&opened.song, new);
    told.recv().unwrap().unwrap();
}

/// `Rain.dawai`, closed: a kick of a second that was called Take in its first version, and rain of two.
fn rain(place: &Place) -> (PathBuf, [String; 2]) {
    let at = place.sounds().join("Rain.dawai");
    let mut opened = saving::make(&at, translator::nodes()).unwrap();
    let add = |all: Vec<u8>| opened.samples.add(&all[..], Ending::Wav).unwrap();
    let files = [add(wav(1, 0.25)), add(wav(2, 0.5))];
    let kick = sample(&mut opened.song, "Take", &files[0], 1);
    version(&mut opened, Some("First"));
    let name = Step::set(kick, "name", Value::from("Kick"));
    edit(&mut opened.song, vec![name]);
    sample(&mut opened.song, "Rain on the roof", &files[1], 2);
    version(&mut opened, None);
    opened.saver.close(&opened.song).unwrap();
    (at, files)
}

/// A browser that has read the sounds folder, and the number of the one song there.
fn of(place: &Place) -> (Arc<Browser>, u64) {
    let browser = Browser::new(Picked::holds(&[&place.sounds()]), Library::start().unwrap());
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    browser.lists(Arc::new(Known::kept(None, &own)), Back::to_nobody());
    reads(&browser, 1);
    let wants = WantsRows {
        folder: 1,
        songs: true,
        ..WantsRows::default()
    };
    let song = browser.rows(&wants).unwrap().songs[0].number;
    (browser, song)
}

fn asks(
    browser: &Browser,
    song: u64,
    version: Option<u64>,
    from: usize,
) -> Result<FoundInside, NotInside> {
    let (tells, told) = channel();
    let wants = WantsInside {
        song,
        version,
        from,
    };
    let then = move |went| drop(tells.send(went));
    browser.looks_inside(wants, Box::new(then));
    told.recv_timeout(Duration::from_secs(30)).unwrap()
}

fn names(found: &FoundInside) -> Vec<(&str, f64, bool)> {
    let each = found.sounds.iter();
    each.map(|one| (&*one.name, one.length, one.is_missing))
        .collect()
}

fn hears(browser: &Arc<Browser>, number: u64) -> Result<Beginning, CantHear> {
    let reading = browser.hears(number, None);
    let mut came = None;
    for _ in 0..30_000 {
        came = reading.came();
        if came.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    came.expect("it's answered")
}

/// All of it, as it goes into a song, and what its file is called there.
fn brings(browser: &Browser, number: u64) -> Result<(String, Vec<u8>), NotTaken> {
    let mut sound = browser.sound(number).expect("it's listed");
    let (name, mut all) = (sound.name(), vec![]);
    loop {
        match sound.next(Duration::from_secs(30))? {
            Coming::Waits | Coming::Begins(_) => {}
            Coming::Piece(piece) => all.extend(piece),
            Coming::End => return Ok((name, all)),
        }
    }
}

#[test]
fn a_closed_songs_sounds_are_told_heard_and_brought_in_and_it_stays_as_it_was() {
    let place = Place::new();
    rain(&place);
    let (before, _) = tree(&place.sounds());
    let (browser, song) = of(&place);

    let now = asks(&browser, song, None, 0).unwrap();
    let both = [("Kick", 1.0, false), ("Rain on the roof", 2.0, false)];
    assert_eq!((names(&now), now.all), (both.to_vec(), 2));
    let versions = now.versions.iter();
    let versions = versions.map(|one| (one.version, one.name.as_deref(), &*one.by));
    let right = [(2, None, "You"), (1, Some("First"), "You")];
    assert_eq!(versions.collect::<Vec<_>>(), right);
    // The same number each time, and in each version where it has the same name.
    assert_eq!(asks(&browser, song, None, 0), Ok(now.clone()));
    let second = asks(&browser, song, Some(2), 0).unwrap();
    assert_eq!((&second.sounds, second.versions.len()), (&now.sounds, 0));
    let first = asks(&browser, song, Some(1), 0).unwrap();
    assert_eq!(names(&first), [("Take", 1.0, false)]);
    let (kick, take) = (now.sounds[0].number, first.sounds[0].number);
    assert_ne!(kick, take);
    // A page further there's only the last one.
    let rest = asks(&browser, song, None, 1).unwrap();
    assert_eq!((&rest.sounds[..], rest.all), (&now.sounds[1..], 2));

    let heard = hears(&browser, kick).ok().unwrap();
    assert!(*heard.sound.sound() == vec![[0.25; 2]; RATE as usize]);
    // Under the name that was seen, whichever was listed last.
    let whole = wav(1, 0.25);
    assert_eq!(
        brings(&browser, kick),
        Ok(("Kick.wav".into(), whole.clone()))
    );
    assert_eq!(brings(&browser, take), Ok(("Take.wav".into(), whole)));
    let found = browser.finds(&Default::default()).unwrap();
    assert_eq!(found.all, 0, "and no search finds them");
    assert_eq!(tree(&place.sounds()).0, before);

    // It gets another name meanwhile, and its sounds are the same.
    let (old, new) = ("Rain.dawai", "Snow.dawai");
    let at = |name: &str| place.sounds().join(name);
    fs::rename(at(old), at(new)).unwrap();
    let known = &browser.songs.get().unwrap().known;
    known.moved(&at(old), &at(new));
    assert_eq!(asks(&browser, song, None, 0), Ok(now));
    assert!(hears(&browser, kick).is_ok());
}

#[test]
fn a_recording_that_isnt_what_it_was_is_neither_heard_nor_brought_in() {
    let place = Place::new();
    let (at, files) = rain(&place);
    let (browser, song) = of(&place);
    let found = asks(&browser, song, None, 0).unwrap();
    let [kick, rain] = [0, 1].map(|nth: usize| found.sounds[nth].number);
    // Another sound, just as long. Nobody can tell before all of it is read.
    let file = at.join("samples").join(&files[0]);
    fs::write(&file, wav(1, 0.75)).unwrap();
    assert!(!asks(&browser, song, None, 0).unwrap().sounds[0].is_missing);
    assert_eq!(hears(&browser, kick).err(), Some(CantHear::Changed));
    assert!(asks(&browser, song, None, 0).unwrap().sounds[0].is_missing);
    assert_eq!(brings(&browser, kick).unwrap_err().why, Cant::Damaged);
    // It's put right.
    fs::write(&file, wav(1, 0.25)).unwrap();
    assert!(hears(&browser, kick).is_ok());
    assert!(!asks(&browser, song, None, 0).unwrap().sounds[0].is_missing);

    fs::remove_file(at.join("samples").join(&files[1])).unwrap();
    let now = asks(&browser, song, None, 0).unwrap();
    assert!(now.sounds[1].is_missing && !now.sounds[0].is_missing);
    assert_eq!(hears(&browser, rain).err(), Some(CantHear::Gone));
    assert_eq!(brings(&browser, rain).unwrap_err().why, Cant::Gone);
}

#[test]
fn a_song_from_someone_else_cant_ask_for_another_file() {
    let place = Place::new();
    let at = place.sounds().join("Rain.dawai");
    let secret = place.sounds().join("secret.wav");
    fs::write(&secret, wav(1, 0.5)).unwrap();
    let mut opened = saving::make(&at, translator::nodes()).unwrap();
    let linked = opened.samples.add(&wav(1, 0.5)[..], Ending::Wav).unwrap();
    sample(&mut opened.song, "a", &linked, 1);
    sample(&mut opened.song, "b", "b.wav", 1);
    opened.saver.close(&opened.song).unwrap();
    // Whoever wrote it by hand can have put anything there.
    let file = at.join("song.jsonl");
    let text = fs::read_to_string(&file).unwrap();
    let up = ["..", "..", "secret.wav"].join("/");
    fs::write(&file, text.replace("\"b.wav\"", &format!("\"{up}\""))).unwrap();
    let linked = at.join("samples").join(linked);
    fs::remove_file(&linked).unwrap();
    symlink(&secret, &linked).unwrap();

    let (browser, song) = of(&place);
    let found = asks(&browser, song, None, 0).unwrap();
    assert_eq!(names(&found), [("a", 1.0, true), ("b", 1.0, true)]);
    for one in &found.sounds {
        assert_eq!(hears(&browser, one.number).err(), Some(CantHear::Gone));
        if let Some(mut sound) = browser.sound(one.number) {
            let went = loop {
                match sound.next(Duration::from_secs(30)) {
                    Ok(Coming::Waits) => {}
                    went => break went,
                }
            };
            assert_eq!(went.unwrap_err().why, Cant::Gone);
        }
    }
}

#[test]
fn what_cant_be_read_is_said_in_place_of_its_sounds() {
    let place = Place::new();
    let (at, _) = rain(&place);
    let (browser, song) = of(&place);
    let no = |version| asks(&browser, song, version, 0).unwrap_err();
    let file = at.join("song.jsonl");
    let right = fs::read_to_string(&file).unwrap();
    for (text, why) in [
        ("nonsense".into(), "damaged"),
        (
            right.replacen("\"version\":1", "\"version\":99", 1),
            "newer",
        ),
    ] {
        fs::write(&file, text).unwrap();
        let (before, _) = tree(&at);
        let no = no(None);
        assert_eq!((no.why, no.versions.as_ref().map(Vec::len)), (why, Some(2)));
        assert!(no.wrong.contains("“Rain”") && !no.wrong.contains('/'));
        assert_eq!(tree(&at).0, before);
        // Its versions can be read all the same.
        assert!(asks(&browser, song, Some(1), 0).is_ok());
    }
    fs::remove_file(&file).unwrap();
    assert_eq!(no(None).why, "damaged");
    assert_eq!((no(Some(3)).why, no(Some(3)).versions), ("not_there", None));
    fs::write(at.join("versions/1/song.jsonl"), "nonsense").unwrap();
    assert_eq!(no(Some(1)).why, "damaged");
    fs::rename(&at, place.sounds().join("gone")).unwrap();
    assert_eq!(no(None).why, "not_there");
    assert_eq!(asks(&browser, 99, None, 0).unwrap_err().why, "not_there");
}

/// Nobody waits for ever, and what's only online isn't fetched.
#[test]
fn a_disk_that_hangs_is_said_too() {
    let (browser, tries) = on(&["/stuck"]);
    let place = Place::new();
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    let known = Arc::new(Known::kept(None, &own));
    let song = known.opens(Path::new("/stuck/Rain"), None) as u64 + 1;
    let online = known.opens(Path::new("/good/online"), None) as u64 + 1;
    browser.lists(known, Back::to_nobody());
    assert_eq!(
        asks(&browser, online, None, 0).unwrap_err().why,
        "only_online"
    );
    let asked = thread::spawn(move || asks(&browser, song, None, 0));
    until("it's stuck", || tries.disk.stuck() == 1);
    tries.passes(11);
    let no = asked.join().unwrap().unwrap_err();
    assert_eq!(no.wrong, "The disk with “Rain” isn't answering");
    tries.disk.lets_go();
}

/// 200 tracks, each with a clip of 25 notes, and a sample each.
#[test]
fn a_big_song_gives_its_sounds_at_once() {
    let place = Place::new();
    let at = place.sounds().join("Big.dawai");
    let mut opened = saving::make(&at, translator::nodes()).unwrap();
    let song = &mut opened.song;
    for n in 0..200 {
        let (track, mut steps) = song.new_track(&format!("Track {n}"), 1, f64::from(n));
        let clip = song.new_id(Kind::Clip);
        let beats = |beats: f64| Value::from(Ticks::from_quarters(beats));
        let fields = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("at", beats(0.0)),
            ("for", beats(32.0)),
            ("loop", beats(32.0)),
            ("from", beats(0.0)),
        ];
        steps.push(Step::make(clip, fields));
        for note in 0..25 {
            let fields = [
                ("in", clip.into()),
                ("at", beats(f64::from(note))),
                ("len", beats(0.5)),
                ("pitch", 60i64.into()),
                ("vel", 100i64.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), fields));
        }
        edit(song, steps);
        sample(song, &format!("Take {n}"), &format!("{n}.wav"), 1);
    }
    sample(song, "Take 200", "200.wav", 1);
    opened.saver.close(&opened.song).unwrap();

    let (browser, song) = of(&place);
    let began = Instant::now();
    let found = asks(&browser, song, None, 0).unwrap();
    let took = began.elapsed();
    println!("the sounds of a song with 200 tracks and 5,000 notes took {took:?}");
    assert!(took < Duration::from_millis(900), "{took:?}");
    assert_eq!((found.sounds.len(), found.all), (ROWS, 201));
    assert_eq!(found.sounds[10].name, "Take 10", "as Finder has them");
    let rest = asks(&browser, song, None, ROWS).unwrap();
    assert_eq!((rest.sounds.len(), rest.all), (1, 201));
}

/// Such as into the Bin. It's moved a little later each time, so it goes before, while and after it's read.
#[test]
fn a_song_that_goes_while_its_looked_into_is_never_called_damaged() {
    let place = Place::new();
    let (at, _) = rain(&place);
    let (browser, song) = of(&place);
    let away = place.sounds().join("away");
    let took = Instant::now();
    let whole = asks(&browser, song, None, 0).unwrap();
    let took = took.elapsed();
    for nth in 0..60 {
        let (tells, told) = channel();
        let wants = WantsInside {
            song,
            version: None,
            from: 0,
        };
        browser.looks_inside(wants, Box::new(move |went| drop(tells.send(went))));
        thread::sleep(took * nth / 40);
        fs::rename(&at, &away).unwrap();
        match told.recv_timeout(Duration::from_secs(30)).unwrap() {
            Ok(found) => assert_eq!(found, whole),
            Err(no) => assert_eq!(no.why, "not_there", "{}", no.wrong),
        }
        fs::rename(&away, &at).unwrap();
    }
}
