//! Songs in the folders that a person looks through, and a new name for one that's closed, as a window asks a real dawai for it.
use super::common::{Dawai, Place, app_secret, window_secret};
use super::picks::{comes, goes, new, writes};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const SONGS: [&str; 2] = ["--songs", "songs"];
/// The songs folder's number.
pub(super) const OWN: u64 = 1 << 32;

/// A window's connection for folders, and the list as it heard it last.
pub(super) struct Files {
    pub(super) window: Window,
    list: Value,
}

impl Files {
    pub(super) fn comes(dawai: &Dawai, place: &Place) -> Files {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let secret = window_secret(&place.at("data"));
        window.say(
            &json!({"is": "hello", "version": 1, "secret": secret, "folders": true, "songs": true}),
        );
        let list = window.hears("folders");
        Files { window, list }
    }

    /// Waits until the list is like this.
    fn hears(&mut self, mut is_so: impl FnMut(&Value) -> bool) {
        while !is_so(&self.list) {
            self.list = self.window.hears("folders");
        }
    }

    pub(super) fn asks(&mut self, what: Value) -> Value {
        let ask = self.window.asks(what);
        let mut said = self.window.until(ask);
        let answer = said.pop().unwrap();
        self.list = said.pop().unwrap_or(self.list.take());
        answer
    }

    pub(super) fn reads(&mut self, folder: u64) {
        let yes = self.asks(json!({"is": "open_folder", "folder": folder}));
        assert_eq!(yes["is"], "answer", "{yes}");
        self.hears(|list| {
            let mut all = list["folders"].as_array().unwrap().iter();
            all.any(|one| one["folder"] == folder && one["how"] == "read")
        });
    }

    /// The songs right in a folder, each with its number.
    fn songs(&mut self, folder: u64) -> Vec<String> {
        let found = self.asks(json!({"is": "rows", "folder": folder}));
        let rows = found["rows"].as_array().unwrap().iter();
        let songs = rows.filter(|row| row.get("song").is_some());
        let songs = songs.map(|row| format!("{} {}", row["song"], row["name"].as_str().unwrap()));
        songs.collect()
    }

    fn renames(&mut self, song: u64, name: &str) -> Value {
        self.asks(json!({"is": "rename_song", "song": song, "name": name}))
    }
}

/// The Mac app brings a folder to look through.
pub(super) fn adds(dawai: &Dawai, place: &Place, folder: &str) -> u64 {
    let mut app = Window::at(dawai.window, None).expect("it's let in");
    let picked = json!({"for": "browse", "path": place.at(folder)});
    let secret = app_secret(&place.at("data"));
    app.say(&json!({"is": "hello", "version": 1, "secret": secret, "picked": picked}));
    app.hears("picked")["folder"].as_u64().unwrap()
}

fn new_in(name: &str, folder: u64) -> Value {
    json!({"is": "new_song", "name": name, "at": {"folder": folder}})
}

/// Another name for the song that's open.
fn calls_it(window: &mut Window, name: &str) -> Value {
    let steps = json!([{"set": "song", "field": "name", "now": name}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    window.until(ask).pop().unwrap()
}

/// Every file in there, and what's in it.
fn files(at: PathBuf) -> Vec<(PathBuf, Vec<u8>)> {
    let (mut all, mut to_go) = (vec![], vec![at]);
    while let Some(at) = to_go.pop() {
        for one in fs::read_dir(at).unwrap() {
            let path = one.unwrap().path();
            match path.is_dir() {
                true => to_go.push(path),
                false => all.push((path.clone(), fs::read(path).unwrap())),
            }
        }
    }
    all.sort();
    all
}

/// What's in a folder, as it's written there.
pub(super) fn names(at: PathBuf) -> Vec<String> {
    let all = fs::read_dir(at).unwrap();
    let names = all.map(|one| one.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

#[test]
fn a_closed_song_gets_another_name_where_it_lies_and_is_the_same_song() {
    let place = Place::new();
    fs::create_dir(place.at("Album")).unwrap();
    fs::write(place.at("Album/words.txt"), "mine").unwrap();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let mut list = Files::comes(&dawai, &place);
    let own = json!({"folder": OWN, "name": "songs", "how": "not_read", "own": true});
    assert_eq!(list.list["folders"], json!([own]));
    list.reads(OWN);
    assert_eq!(list.songs(OWN), ["1 First song"]);
    let album = adds(&dawai, &place, "Album");

    // A new one goes where its number in Files says, also for the songs folder.
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new_in("Rain", album), &dawai, &place);
    writes(&mut window, "Drops");
    list.reads(album);
    assert_eq!(list.songs(album), ["2 Rain"]);
    let (window, hello, _) = goes(window, new_in("Snow", OWN), &dawai, &place);
    assert_eq!(hello["song"], 3);
    // Nobody looked again.
    let both = ["1 First song", "3 Snow"];
    until("the new one is listed", || list.songs(OWN) == both);
    let (mut window, _, _) = goes(window, new_in("Hail", album), &dawai, &place);
    let both = ["4 Hail", "2 Rain"];
    until("that one is too", || list.songs(album) == both);

    let mut other = Files::comes(&dawai, &place);
    let named = other.list["named"].as_u64().unwrap();
    let yes = list.renames(2, "Storm");
    assert_eq!(yes["is"], "answer", "{yes}");
    other.hears(|list| list["named"].as_u64().unwrap() > named);
    for list in [&mut list, &mut other] {
        assert_eq!(list.songs(album), ["4 Hail", "2 Storm"]);
    }
    let found = list.asks(json!({"is": "find_songs", "for": "storm"}));
    assert_eq!(found["all"], 1);
    assert_eq!(found["songs"][0]["song"], 2);
    let in_album = ["Hail.dawai", "Storm.dawai", "words.txt"];
    assert_eq!(names(place.at("Album")), in_album);
    assert_eq!(fs::read(place.at("Album/words.txt")).unwrap(), b"mine");
    // Among the newest it's the same one, and the open one can't have that name now.
    let ask = window.asks(json!({"is": "recent_songs"}));
    let recent = window.until(ask).pop().unwrap()["recent_songs"]["songs"].take();
    let mut recent = recent.as_array().unwrap().iter();
    let storm = recent.find(|one| one["song"] == 2).expect("it's there");
    assert_eq!(storm["name"], "Storm");
    let no = calls_it(&mut window, "storm");
    assert_eq!(no["is"], "refused", "{no}");

    // Opened, it has that name itself, and all that was in it.
    let what = json!({"is": "open_song", "song": 2});
    let (window, hello, storm) = goes(window, what, &dawai, &place);
    assert_eq!((&hello["song"], hello.get("notes")), (&json!(2), None));
    assert!(has(&storm, "Storm") && has(&storm, "Drops"), "{storm}");
    drop(window);
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert!(dawai.song().ends_with("Album/Storm.dawai"));
    assert_eq!(comes(&dawai, &place).2, storm);
}

#[test]
fn a_song_that_cant_get_the_name_is_left_as_it_is_and_says_why() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, _, _) = comes(&dawai, &place);
    for name in ["Rain", "Snow", "Hail"] {
        window = goes(window, new(name), &dawai, &place).0;
    }
    // Its folder gets this name once it's closed.
    let yes = calls_it(&mut window, "Dusk");
    assert_ne!(yes["is"], "refused", "{yes}");
    let mut list = Files::comes(&dawai, &place);
    list.reads(OWN);
    let all = ["1 First song", "4 Hail", "2 Rain", "3 Snow"];
    assert_eq!(list.songs(OWN), all);

    let other = Dawai::keeps(&place, "other", &["--song", "songs/Snow.dawai"]);
    assert!(other.song().ends_with("songs/Snow.dawai"));
    let songs = || ["First song", "Rain"].map(|one| files(place.at(&format!("songs/{one}.dawai"))));
    let before = (songs(), names(place.at("songs")));
    let at = place.at("").display().to_string();
    for (song, name, why, field) in [
        (4, "Storm", Some("open"), None),
        (3, "Storm", Some("in_use"), None),
        (9, "Storm", Some("not_there"), None),
        (2, "first SONG", None, Some("name")),
        (2, "dusk", None, Some("name")),
        (2, "a/b", None, Some("name")),
        (2, " ", None, Some("name")),
    ] {
        let no = list.renames(song, name);
        assert_eq!(no["is"], "refused", "{no}");
        let said = (no["why"].as_str(), no["field"].as_str());
        assert_eq!(said, (why, field), "{song} {name}: {no}");
        assert!(!no.to_string().contains(&at), "{no}");
    }
    assert_eq!((songs(), names(place.at("songs"))), before);
    assert_eq!(list.songs(OWN), all);
    drop(other);

    // What's no song is in the way too. Other capitals are a name of its own. And then the song goes.
    fs::write(place.at("songs/Storm.dawai"), "mine").unwrap();
    assert_eq!(list.renames(2, "Storm")["field"], "name");
    assert_eq!(fs::read(place.at("songs/Storm.dawai")).unwrap(), b"mine");
    assert_eq!(list.renames(2, "RAIN")["is"], "answer");
    assert!(names(place.at("songs")).contains(&"RAIN.dawai".into()));
    fs::rename(place.at("songs/RAIN.dawai"), place.at("songs/Away.dawai")).unwrap();
    assert_eq!(list.renames(2, "Mist")["why"], "not_there");
    assert!(!place.at("songs/Mist.dawai").exists());
    assert!(place.at("songs/Away.dawai/song.jsonl").is_file());
}

/// What goes in a real Bin, and what Finder really shows, was tried on one of GitHub's Macs: here it would be a person's own. So on a
/// Mac only what's refused is asked for.
#[test]
fn a_song_that_cant_go_in_the_bin_stays_and_a_link_is_neither_binned_nor_shown() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, _, _) = comes(&dawai, &place);
    for name in ["Rain", "Snow", "Hail"] {
        window = goes(window, new(name), &dawai, &place).0;
    }
    let mut list = Files::comes(&dawai, &place);
    list.reads(OWN);
    let all = ["1 First song", "4 Hail", "2 Rain", "3 Snow"];
    assert_eq!(list.songs(OWN), all);
    let other = Dawai::keeps(&place, "other", &["--song", "songs/Snow.dawai"]);
    fs::rename(place.at("songs/Rain.dawai"), place.at("Rain.dawai")).unwrap();
    symlink(place.at("Rain.dawai"), place.at("songs/Rain.dawai")).unwrap();

    let first = || files(place.at("songs/First song.dawai"));
    let before = (
        first(),
        names(place.at("songs")),
        files(place.at("Rain.dawai")),
    );
    let at = place.at("").display().to_string();
    let mut asks = vec![
        ("bin_song", 4, "open"),
        ("bin_song", 3, "in_use"),
        ("bin_song", 2, "not_there"),
        ("bin_song", 9, "not_there"),
        ("show_song", 2, "not_there"),
        ("show_song", 9, "not_there"),
    ];
    if !cfg!(target_os = "macos") {
        // There's no Bin here, and no Finder.
        asks.extend([("bin_song", 1, "failed"), ("show_song", 4, "failed")]);
    }
    for (is, song, why) in asks {
        let no = list.asks(json!({"is": is, "song": song}));
        let said = (no["is"].as_str(), no["why"].as_str());
        assert_eq!(said, (Some("refused"), Some(why)), "{is} {song}: {no}");
        assert!(!no.to_string().contains(&at), "{no}");
    }
    let after = (
        first(),
        names(place.at("songs")),
        files(place.at("Rain.dawai")),
    );
    assert_eq!(after, before);
    assert_eq!(list.songs(OWN), all);
    drop(other);
}
