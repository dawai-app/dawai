//! Songs in any folder that a person chose, over the messages a window and the Mac app have with a real dawai. Nothing that a
//! window, an agent or the app hears says where a folder is, and nothing in a chosen folder but dawai's own songs is touched.
use super::agent::Agent;
use super::common::{Dawai, Place, app_secret, window_secret};
use super::moved::is_open_alone;
use super::picks::{comes, goes, new, open, writes};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

const SONGS: [&str; 2] = ["--songs", "songs"];

/// The Mac app brings what somebody picked.
fn brings(dawai: &Dawai, place: &Place, what: &str, path: &str) -> Value {
    let mut app = Window::at(dawai.window, None).expect("it's let in");
    let picked = json!({"for": what, "path": place.at(path)});
    let secret = app_secret(&place.at("data"));
    app.say(&json!({"is": "hello", "version": 1, "secret": secret, "picked": picked}));
    without_a_path(app.hear().expect("an answer"), place)
}

fn without_a_path(said: Value, place: &Place) -> Value {
    let at = place.at("").display().to_string();
    assert!(!said.to_string().contains(&at), "{said}");
    said
}

fn answer(window: &mut Window, place: &Place, what: Value) -> Value {
    let ask = window.asks(what);
    without_a_path(window.until(ask).pop().unwrap(), place)
}

fn why(window: &mut Window, place: &Place, what: Value) -> String {
    let said = answer(window, place, what);
    assert_eq!(said["is"], "refused", "{said}");
    said["why"].as_str().unwrap_or("it says nothing").into()
}

fn numbered(song: u64) -> Value {
    json!({"is": "open_song", "song": song})
}

fn new_in(name: &str, folder: u64) -> Value {
    json!({"is": "new_song", "name": name, "at": {"save_in": folder}})
}

/// The name of each and its folder, and what the folder used last is called.
fn recent(window: &mut Window, place: &Place) -> (Vec<String>, Value) {
    let all = answer(window, place, json!({"is": "recent_songs"}))["recent_songs"].take();
    let songs = all["songs"].as_array().expect("songs").iter();
    let songs = songs.map(|one| {
        let text = |what: &str| one[what].as_str().unwrap().to_string();
        format!("{} {} in {}", one["song"], text("name"), text("in"))
    });
    (songs.collect(), all["save_in"]["name"].clone())
}

fn files(place: &Place, folder: &str) -> Vec<String> {
    let all = fs::read_dir(place.at(folder)).unwrap();
    let names = all.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

#[test]
fn a_song_in_a_chosen_folder_opens_again_after_a_restart() {
    let place = Place::new();
    fs::create_dir(place.at("Album")).unwrap();
    fs::write(place.at("Album/words.txt"), "mine").unwrap();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, hello, _) = comes(&dawai, &place);
    assert_eq!(hello["song"], 1);
    let first = "1 First song in songs".to_string();
    assert_eq!(
        recent(&mut window, &place),
        (vec![first.clone()], json!("songs"))
    );
    let picked = brings(&dawai, &place, "save_in", "Album");
    assert_eq!(
        picked,
        json!({"is": "picked", "folder": 2, "name": "Album"})
    );
    // Picking it isn't using it.
    assert_eq!(recent(&mut window, &place).1, "songs");
    let free = |window: &mut Window, what: Value| answer(window, &place, what)["free_name"].take();
    let what = json!({"is": "free_name", "for": "new", "at": {"save_in": 2}});
    let in_album = |name: &str| json!({"name": name, "in": "Album"});
    assert_eq!(free(&mut window, what), in_album("New song"));
    // The same folder in Files, which has numbers of its own.
    let files_has = brings(&dawai, &place, "browse", "Album")["folder"].take();
    let what = json!({"is": "free_name", "for": "new", "at": {"folder": files_has}});
    assert_eq!(free(&mut window, what), in_album("New song"));

    let (mut window, hello, _) = goes(window, new_in("Rain", 2), &dawai, &place);
    assert_eq!(
        (&hello["song"], &hello["before"]),
        (&json!(2), &json!("First song"))
    );
    writes(&mut window, "Drops");
    let both = vec!["2 Rain in Album".to_string(), first];
    assert_eq!(recent(&mut window, &place), (both, json!("Album")));
    let (mut window, _, _) = goes(window, numbered(1), &dawai, &place);
    // Without a folder it's the one used last.
    let no = answer(&mut window, &place, new("rain"));
    assert_eq!(
        (&no["field"], no.get("why")),
        (&json!("name"), None),
        "{no}"
    );
    let what = json!({"is": "free_name", "for": "save_as"});
    assert_eq!(free(&mut window, what), in_album("First song 2"));
    drop(window);

    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, hello, _) = comes(&dawai, &place);
    let song = |name: &str, number: &Value| format!("{number} {name}");
    let (songs, save_in) = recent(&mut window, &place);
    assert_eq!(songs[0], song("First song in songs", &hello["song"]));
    assert!(songs[1].ends_with(" Rain in Album"), "{songs:?}");
    assert_eq!((songs.len(), save_in), (2, json!("Album")));
    let rain = songs[1].split(' ').next().unwrap().parse().unwrap();
    let (_, hello, rains) = goes(window, numbered(rain), &dawai, &place);
    assert!(has(&rains, "Drops"), "{rains}");
    assert_eq!(hello["song"], rain);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let secret = window_secret(&place.at("data"));
    assert_eq!(window.greet(&secret, None).1["song_in"], "Album");

    // An agent knows it by its folder's name, and goes there and back by that.
    let fern = Agent::joins(&place, &dawai);
    let opens = |name: &str| json!({"do": "open", "name": name, "anyway": true});
    fern.does("project", opens("First song"));
    let list = fern.does("project", json!({"do": "list"}));
    assert!(list.lines().any(|line| line == "Rain (in Album)"), "{list}");
    assert!(!list.contains(&place.at("").display().to_string()));
    fern.does("project", opens("Rain (in Album)"));
    assert_eq!(files(&place, "Album"), ["Rain.dawai", "words.txt"]);
    assert_eq!(fs::read(place.at("Album/words.txt")).unwrap(), b"mine");
}

#[test]
fn a_folder_thats_gone_renamed_a_link_or_not_to_be_written_in_says_so_and_nothing_is_made() {
    let place = Place::new();
    for folder in ["Album", "Other"] {
        fs::create_dir(place.at(folder)).unwrap();
    }
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    brings(&dawai, &place, "save_in", "Album");
    let (mut window, _, _) = goes(window, new_in("Rain", 2), &dawai, &place);
    writes(&mut window, "Drops");
    let (mut window, _, _) = goes(window, numbered(1), &dawai, &place);
    is_open_alone(&place, "songs/First song.dawai");
    let listed = recent(&mut window, &place);

    fs::rename(place.at("Album"), place.at("Moved")).unwrap();
    let was = files(&place, "Moved/Rain.dawai");
    let used_last = json!({"is": "free_name", "for": "new"});
    let named = json!({"is": "free_name", "for": "new", "at": {"save_in": 2}});
    for is_a_link in [false, true] {
        if is_a_link {
            symlink(place.at("Moved"), place.at("Album")).unwrap();
        }
        for what in [numbered(2), new_in("Snow", 2), named.clone()] {
            assert_eq!(why(&mut window, &place, what), "not_there");
        }
        // The one used last is only where it begins, so then it's the songs folder.
        let free = answer(&mut window, &place, used_last.clone());
        assert_eq!(free["free_name"]["in"], "songs");
        assert_eq!(recent(&mut window, &place), listed);
        assert_eq!(place.at("Album").exists(), is_a_link);
    }
    assert_eq!(files(&place, "Moved"), ["Rain.dawai"]);
    assert_eq!(files(&place, "Moved/Rain.dawai"), was);
    for what in [numbered(9), new_in("Snow", 9)] {
        assert_eq!(why(&mut window, &place, what), "not_there");
    }

    // "Find it…": it takes the lost one's place.
    fs::remove_file(place.at("Album")).unwrap();
    fs::create_dir(place.at("data/Mine")).unwrap();
    for (what, path, why) in [
        ("song", "Other", "not_a_song"),
        ("save_in", "Moved/Rain.dawai", "is_a_song"),
        ("save_in", "", "home"),
        ("save_in", "data", "dawais_own"),
        ("save_in", "data/Mine", "dawais_own"),
    ] {
        let no = brings(&dawai, &place, what, path);
        assert_eq!(no["why"], why, "{no}");
    }
    // Nor through Files.
    let mine = brings(&dawai, &place, "browse", "data/Mine")["folder"].take();
    let what = json!({"is": "new_song", "name": "Snow", "at": {"folder": mine}});
    assert_eq!(why(&mut window, &place, what), "not_allowed");
    assert_eq!(files(&place, "data/Mine"), [""; 0]);
    let found = brings(&dawai, &place, "song", "Moved/Rain.dawai");
    assert_eq!(found, json!({"is": "picked", "song": 3, "name": "Rain"}));
    let what = json!({"is": "open_song", "song": 3, "instead": 2});
    let (mut window, _, rain) = goes(window, what, &dawai, &place);
    assert!(has(&rain, "Drops"), "{rain}");
    let now = ["3 Rain in Moved", "1 First song in songs"];
    assert_eq!(recent(&mut window, &place).0, now);

    // In the Bin while it's open: it stays open, and everything is saved once the folder is back.
    fs::create_dir(place.at(".Trash")).unwrap();
    fs::rename(place.at("Moved"), place.at(".Trash/Moved")).unwrap();
    writes(&mut window, "Late");
    let port = dawai.window;
    let mut how = || dawai.does(r#"{"do":"how are you"}"#);
    until("it can't be saved", || how()["saving"] != "yes");
    let said = without_a_path(how(), &place);
    assert!(
        said.to_string().contains("isn't in “Moved” any more"),
        "{said}"
    );
    let no = answer(&mut window, &place, numbered(1));
    assert!(no["wrong"].to_string().contains("stays open"), "{no}");
    let mut other = Window::at(port, None).expect("it's let in");
    let whole = other.greet(&window_secret(&place.at("data")), None).1;
    assert_ne!(without_a_path(whole, &place)["saving"]["saving"], "yes");
    assert!(!place.at("Moved").exists());
    fs::rename(place.at(".Trash/Moved"), place.at("Moved")).unwrap();
    until("it's saved again", || {
        let how = how();
        (&how["saved"], &how["saving"]) == (&json!(true), &json!("yes"))
    });

    brings(&dawai, &place, "save_in", "Other");
    let may = |mode| fs::set_permissions(place.at("Other"), Permissions::from_mode(mode)).unwrap();
    may(0o555);
    let no = why(&mut window, &place, new_in("Snow", 3));
    may(0o755);
    assert_eq!(no, "not_allowed");
    assert_eq!(files(&place, "Other"), [""; 0]);
    drop(window);

    // A list that's damaged is set aside, and the songs are where they were.
    dawai.stops("TERM");
    fs::write(place.at("data/newest-songs.json"), "nonsense").unwrap();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, _, rain) = comes(&dawai, &place);
    assert!(has(&rain, "Drops") && has(&rain, "Late"), "{rain}");
    let only = vec!["1 Rain in Moved".to_string()];
    assert_eq!(recent(&mut window, &place), (only, json!("songs")));
    let aside = fs::read(place.at("data/newest-songs.json.damaged")).unwrap();
    assert_eq!(aside, b"nonsense");
}

/// Holds a lease on a file until it's killed. Until then, or for the 45 seconds that Linux gives it, whoever opens the file waits,
/// as on a disk that doesn't answer.
#[cfg(target_os = "linux")]
pub(super) const HOLDS: &str = "
import fcntl, signal, sys, time
signal.signal(signal.SIGIO, signal.SIG_IGN)
file = open(sys.argv[1], 'r+')
while True:
    try:
        fcntl.fcntl(file, fcntl.F_SETLEASE, fcntl.F_WRLCK)
        break
    except BlockingIOError:
        time.sleep(0.01)
print('held', flush=True)
time.sleep(60)
";

#[cfg(target_os = "linux")]
#[test]
fn a_song_whose_disk_hangs_holds_up_nobody_else_and_opens_once_it_answers() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    writes(&mut window, "Drops");
    let (mut window, _, _) = goes(window, open("First song"), &dawai, &place);
    let mut holds = Command::new("python3")
        .args(["-I", "-c", HOLDS])
        .arg(place.at("songs/Rain.dawai/history.jsonl"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3");
    let mut said = String::new();
    let out = holds.stdout.take().unwrap();
    BufReader::new(out).read_line(&mut said).unwrap();
    assert_eq!(said, "held\n");

    window.asks(numbered(2));
    let (mut other, _, _) = comes(&dawai, &place);
    for (window, track) in [(&mut window, "Lead"), (&mut other, "Bells")] {
        let (songs, _) = recent(window, &place);
        assert_eq!(songs, ["1 First song in songs", "2 Rain in songs"]);
        writes(window, track);
        let free = json!({"is": "free_name", "for": "new"});
        let free = answer(window, &place, free);
        assert_eq!(free["free_name"]["name"], "New song", "{free}");
    }
    let no = answer(&mut other, &place, new("Snow"));
    assert!(no["wrong"].to_string().contains("already"), "{no}");
    assert!(!place.at("songs/Snow.dawai").exists());

    holds.kill().unwrap();
    holds.wait().unwrap();
    while other.hear().is_some() {}
    let (window, _, rain) = comes(&dawai, &place);
    assert!(has(&rain, "Drops") && !has(&rain, "Bells"), "{rain}");
    let (_, _, first) = goes(window, numbered(1), &dawai, &place);
    assert!(has(&first, "Lead") && has(&first, "Bells"), "{first}");
}
