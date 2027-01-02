//! Real folders, with songs that are only folders of that name: nothing in them may matter here.
use super::*;
use crate::browser::tests::{on, reads};
use crate::folder;
use crate::library::Library;
use crate::library::tests::{Place, until};
use crate::picked::{Picked, SONGS_FOLDER};
use crate::shelf::{ForAgents, Shelf};
use link::{Browses, FolderIs, FoundRows, PickFor, WantsRows};
use song::Song;
use song::saving;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use tools::Songs;

fn known(place: &Place, songs: Option<PathBuf>) -> Arc<Known> {
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    Arc::new(Known::kept(songs, &own))
}

fn rows(browser: &Browser, folder: u64, within: Option<u64>, from: usize) -> FoundRows {
    let wants = WantsRows {
        folder,
        within,
        from,
        songs: true,
    };
    browser.rows(&wants).unwrap()
}

fn names(songs: &[FoundSong]) -> Vec<&str> {
    songs.iter().map(|song| &*song.name).collect()
}

fn is_read(browser: &Browser, folder: u64) -> bool {
    browser.all().folders[&folder].going.is_none()
}

#[test]
fn songs_are_listed_by_their_names_alone_and_keep_their_numbers() {
    let place = Place::new();
    for name in [
        "Rain 10.dawai/song.jsonl",
        "Rain 2.dawai/samples/kick.wav",
        "Album/Snow.dawai/nothing",
        "Album/Kicks/1.wav",
        "Only/Deep/Hail.dawai/song.jsonl",
        "Nothing/words.txt",
        "file.dawai",
        ".hidden.dawai/song.jsonl",
    ] {
        place.puts(name);
    }
    let at = |name: &str| place.sounds().join(name);
    symlink(at("Album/Snow.dawai"), at("link.dawai")).unwrap();
    let browser = Browser::new(Picked::holds(&[&place.sounds()]), Library::start().unwrap());
    let known = known(&place, None);
    let ten = known.opens(&*at("Rain 10.dawai"), None) as u64 + 1;
    browser.lists(known.clone(), Back::to_nobody());
    assert_eq!(browser.finds_songs("").not_read, 1);
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let has = browser.folders().folders[0].has.unwrap();
    assert_eq!((has.songs, has.sounds, has.links), (4, 1, 1));

    let top = rows(&browser, 1, None, 0);
    assert_eq!(names(&top.songs), ["Rain 2", "Rain 10"]);
    assert_eq!(top.songs[1].number, ten);
    let folders = top.folders.iter();
    let folders = folders.map(|one| (&*one.name, one.sounds, one.songs));
    let folders: Vec<_> = folders.collect();
    assert_eq!(folders, [("Album", 1, 1), ("Only", 0, 1)]);
    assert_eq!((top.sounds.len(), top.all), (0, 4));
    let album = rows(&browser, 1, Some(top.folders[0].number), 0);
    assert_eq!((names(&album.songs), album.all), (vec!["Snow"], 2));
    let lies_in = (top.folders[0].number, "Album".to_string());
    assert_eq!(album.songs[0].lies_in, Some(lies_in));
    // A window that shows no songs hears nothing of them.
    let without = WantsRows {
        folder: 1,
        ..WantsRows::default()
    };
    let without = browser.rows(&without).unwrap();
    assert_eq!((without.songs.len(), without.all), (0, 1));
    assert_eq!(without.folders[0].name, "Album");

    let finds = |text: &str| {
        let found = browser.finds_songs(text);
        let names: Vec<String> = found.songs.iter().map(|song| song.name.clone()).collect();
        assert_eq!((found.all, found.not_read), (names.len(), 0));
        names
    };
    assert_eq!(finds(""), ["Rain 2", "Rain 10", "Snow", "Hail"]);
    assert_eq!(finds(" RAIN 1"), ["Rain 10"]);
    assert_eq!(finds("album"), ["Snow"]);

    // A new name is there at once, and nothing is read for it.
    let named = browser.folders().named;
    fs::rename(at("Rain 10.dawai"), at("Aged.dawai")).unwrap();
    known.moved(&at("Rain 10.dawai"), &at("Aged.dawai"));
    assert!(is_read(&browser, 1) && browser.folders().named > named);
    let top = rows(&browser, 1, None, 0);
    assert_eq!(names(&top.songs), ["Aged", "Rain 2"]);
    assert_eq!(top.songs[0].number, ten);
    // One that dawai makes is there soon, and the others have the same numbers.
    place.puts("Only/New.dawai/song.jsonl");
    known.made(&at("Only/New.dawai"));
    until("the new one is there", || finds("").len() == 5);
    assert_eq!(rows(&browser, 1, None, 0).songs, top.songs);

    // One in the Bin is gone at once, and soon it isn't counted any more.
    let gone = at("Only/New.dawai");
    fs::remove_dir_all(&gone).unwrap();
    let number = known.numbers([gone.clone()])[0];
    known.binned(number as usize - 1, &gone);
    assert_eq!(finds("").len(), 4);
    until("it isn't counted", || {
        browser.folders().folders[0].has.unwrap().songs == 4
    });
}

#[test]
fn many_songs_come_in_pages_before_the_rest() {
    let place = Place::new();
    for n in 0..205 {
        fs::create_dir(place.sounds().join(format!("{n}.dawai"))).unwrap();
    }
    for n in 0..3 {
        place.puts(&format!("Folder {n}/Song.dawai/song.jsonl"));
        place.puts(&format!("{n}.wav"));
    }
    let browser = Browser::new(Picked::holds(&[&place.sounds()]), Library::start().unwrap());
    browser.lists(known(&place, None), Back::to_nobody());
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let songs = (0..205).map(|n| n.to_string());
    let folders = (0..3).map(|n| format!("Folder {n}"));
    let sounds = (0..3).map(|n| format!("{n}.wav"));
    let right: Vec<String> = songs.chain(folders).chain(sounds).collect();
    for from in [0, 200, 204, 205, 207, 208, 209, 211] {
        let page = rows(&browser, 1, None, from);
        assert_eq!(page.all, right.len());
        let mut its: Vec<String> = page.songs.into_iter().map(|one| one.name).collect();
        its.extend(page.folders.into_iter().map(|one| one.name));
        its.extend(page.sounds.into_iter().map(|one| one.name));
        assert_eq!(its, right[from..right.len().min(from + ROWS)], "{from}");
    }
    let found = browser.finds_songs("");
    assert_eq!((found.songs.len(), found.all), (ROWS, 208));
}

#[test]
fn the_songs_folder_is_always_there_once_and_empty_before_its_first_song() {
    let place = Place::new();
    let songs = place.sounds().join("Mine");
    let picked = Picked::new(Some("/usr".into()));
    let browser = Browser::new(picked, Library::start().unwrap());
    let known = known(&place, Some(songs.clone()));
    browser.lists(known.clone(), Back::to_nobody());
    let list = || {
        let all = browser.folders().folders.into_iter();
        let all = all.map(|one| (one.number, one.name, one.is_own, one.is_picked));
        all.collect::<Vec<_>>()
    };
    let mine = |is_picked| (SONGS_FOLDER, "Mine".to_string(), true, is_picked);
    assert_eq!(list(), [mine(false)]);
    assert_eq!(reads(&browser, SONGS_FOLDER), FolderIs::Read);
    assert_eq!(rows(&browser, SONGS_FOLDER, None, 0).all, 0);

    let first = songs.join("First.dawai");
    fs::create_dir_all(&first).unwrap();
    known.made(&first);
    until("its first song is there", || {
        rows(&browser, SONGS_FOLDER, None, 0).all == 1
    });
    // Picked as well, and one that it's in. A song is found once.
    let (number, _) = browser.takes(PickFor::Browse, &songs).unwrap();
    assert_eq!(number, SONGS_FOLDER);
    let (around, _) = browser.takes(PickFor::Browse, &place.sounds()).unwrap();
    let sounds = (around, "Sounds".to_string(), false, true);
    assert_eq!(list(), [mine(true), sounds]);
    assert_eq!(reads(&browser, around), FolderIs::Read);
    let found = browser.finds_songs("first");
    assert_eq!((found.all, found.songs[0].folder), (1, SONGS_FOLDER));
    assert!(!browser.takes_out(SONGS_FOLDER));
    let to_make = browser.for_songs(SONGS_FOLDER, None).unwrap();
    assert_eq!(to_make.path(), songs);
}

#[test]
fn a_folder_is_read_once_more_if_a_song_was_made_or_renamed_meanwhile() {
    let place = Place::new();
    let (browser, tries) = on(&["/top"]);
    let known = known(&place, None);
    browser.lists(known.clone(), Back::to_nobody());
    assert!(browser.reads(1, false));
    until("it hangs", || tries.disk.stuck() == 1);
    known.moved(Path::new("/top/Rain.dawai"), Path::new("/top/Snow.dawai"));
    tries.disk.lets_go();
    until("it's read", || is_read(&browser, 1));
    let twice = tries.disk.asked();
    // Nothing in another folder matters.
    known.made(Path::new("/other/Hail.dawai"));
    assert!(is_read(&browser, 1));
    known.made(Path::new("/top/Hail.dawai"));
    until("it's read again", || is_read(&browser, 1));
    assert_eq!(twice, 2 * (tries.disk.asked() - twice));
}

/// What was read of a folder stays listed until it's read again, and agents have their lists from that.
#[test]
fn an_agent_hears_no_more_of_a_binned_song_and_makes_none_in_dawais_own_folder() {
    let place = Place::new();
    let data = place.sounds().with_file_name("data");
    let own = folder::open(&data).unwrap();
    let [album, kept] = [place.sounds().join("Album"), data.join("Kept")];
    let makes = |folder: &Path, name: &str| {
        fs::create_dir_all(folder).unwrap();
        let at = folder.join(format!("{name}.dawai"));
        saving::make_from(&at, Song::new(translator::nodes())).unwrap()
    };
    for (folder, name) in [(&album, "Hail"), (&album, "Snow"), (&kept, "Fog")] {
        let closed = makes(folder, name);
        closed.saver.close(&closed.song).unwrap();
    }
    let open = makes(&place.sounds(), "Rain");
    let shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
    let browser = Browser::new(Picked::holds(&[&album, &kept]), Library::start().unwrap());
    browser.lists(shelf.known(), Back::to_nobody());
    for folder in [1, 2] {
        assert_eq!(reads(&browser, folder), FolderIs::Read);
    }
    let there = || shelf.there("Rain");
    let agents = ForAgents::new(
        there(),
        Some(browser),
        (&song::Who::new("a1"), "Fern"),
        (Back::to_nobody(), 0),
    );
    let names = || {
        let all = agents.all().unwrap().into_iter();
        all.map(|one| one.name).collect::<Vec<_>>()
    };
    assert_eq!(names(), ["Album/Hail", "Album/Snow", "Kept/Fog", "Rain"]);

    let snow = album.join("Snow.dawai");
    let number = shelf.known().numbers([snow])[0];
    let went = there().bins(number, |from| {
        fs::rename(from, place.sounds().join("binned")).unwrap();
        Ok(())
    });
    assert!(went.is_ok());
    assert_eq!(names(), ["Album/Hail", "Kept/Fog", "Rain"]);

    assert!(agents.makes("Album/Mist").is_ok());
    let Err(No::Cant(no)) = agents.makes("Kept/Mist").map(drop) else {
        panic!("it's made in dawai's own folder")
    };
    assert!(no.why.contains("where dawai keeps its own"), "{}", no.why);
    assert!(!kept.join("Mist.dawai").exists());
}
