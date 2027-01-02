//! A real copy of the program saves its song while it's changed: stopped, killed, moved, started twice.
//!
//! Every folder here is made for the test, the songs' folder too.
mod common;

use common::{Dawai, Place, refused, until, with};
use dawai::folder::{self, Folder};
use dawai::songs::{self, Asked, Couldnt, LAST};
use dawai::{FIRST, Moves, OpenSong, Owner, test_song};
use link::{Door, Saving};
use serde_json::{Value, json};
use song::saving::{self, testing::open_nearly_full, testing::open_slowly};
use song::{By, Id, Kind, Step, Who};
use stage::{Ask, When};
use std::fs;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::Agent;
use window::Window;

const SONGS: [&str; 2] = ["--songs", "songs"];
const SONG: [&str; 2] = ["--song", "Song.dawai"];
const HOW: &str = r#"{"do":"how are you"}"#;

/// What a crash may lose.
const LOST_AT_MOST: Duration = Duration::from_secs(1);

/// dawai's own folder, for tests that open a song without the program.
fn own(place: &Place) -> Folder {
    folder::open(&place.at("data")).expect("it's ours")
}

/// A window that's connected to it, and the whole song as it was told.
fn connects(place: &Place, data: &str, dawai: &Dawai) -> (Window, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let secret = common::window_secret(&place.at(data));
    let whole = window.greet(&secret, None).1;
    (window, whole)
}

/// The number of a change that a window was told of.
fn number(change: &Value) -> u64 {
    change["change"]["edit"].as_u64().expect("a number")
}

/// What the song is called that opens with these words. It's closed again.
fn opens(place: &Place, words: &[&str]) -> String {
    let mut dawai = Dawai::keeps(place, "data", words);
    let whole = connects(place, "data", &dawai).1;
    assert_eq!(dawai.does(HOW)["notes"], json!([]));
    dawai.stops("TERM");
    name(&whole)
}

fn name(whole: &Value) -> String {
    let song = whole["song"].as_array().expect("a list");
    let song = song.iter().find(|one| one["id"] == "song");
    let name = song.expect("there's one")["name"].as_str();
    name.expect("a name").into()
}

/// Gives the song this name, and waits for the answer.
fn names(window: &mut Window, name: &str) {
    let steps = json!([{"set": "song", "field": "name", "now": name}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let last = window.until(ask).pop().expect("an answer");
    assert_eq!(last["is"], "change", "{last}");
}

/// Asks for it to be saved now, and gives what the answer is.
fn save(window: &mut Window) -> Value {
    let ask = window.asks(json!({"is": "save"}));
    window.until(ask).pop().expect("an answer")["is"].clone()
}

/// Waits until a window hears that this is what saving does now.
fn hears_saving(window: &mut Window, is: &str) -> Value {
    loop {
        let mut heard = window.hear().expect("it's still there");
        if heard["is"] == "saving" && heard["saving"]["saving"] == is {
            return heard["saving"].take();
        }
    }
}

/// What a window heard last of saving, when it hears that dawai stops.
fn saving_at_the_end(window: &mut Window) -> Value {
    let mut last = Value::Null;
    loop {
        let mut heard = window.hear().expect("it says that it stops");
        match heard["is"].as_str() {
            Some("saving") => last = heard["saving"].take(),
            Some("stopping") => return last,
            _ => {}
        }
    }
}

/// The song on its thread, and a window that has been told all of it.
fn with_a_window(opened: saving::Opened) -> (Owner, Window) {
    let make = || OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    let owner =
        Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).expect("it starts");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let hears = owner.clone();
    let (secret, pages) = ("secret".to_string(), vec![]);
    link::open(listener, Door { secret, pages }, move |heard| {
        hears.window(heard);
    })
    .expect("it opens");
    let mut window = Window::at(port, None).expect("it's let in");
    window.greet("secret", None);
    (owner, window)
}

/// Every change still fits, so the window hears that the disk is nearly full, and never that saving fails. Once there's room it
/// hears that it's over.
#[test]
fn a_window_hears_that_the_disk_is_nearly_full() {
    let place = Place::new();
    let folder = place.at("Song.dawai");
    drop(saving::make_from(&folder, test_song(1).expect("a song")).expect("it's made"));
    let full = Arc::new(AtomicBool::new(false));
    let opened = open_nearly_full(&folder, translator::nodes(), full.clone()).expect("it opens");
    let (owner, mut window) = with_a_window(opened);
    full.store(true, Ordering::SeqCst);
    // So many ids that more have to be set aside, which there's no room for.
    let many = |song: &mut OpenSong| {
        link::Dawai::draft(song, &mut |song| {
            for _ in 0..60_000 {
                song.new_id(Kind::Note);
            }
        });
    };
    owner.ask(many).expect("it's there");
    let said = window.hears("troubles");
    assert_eq!(said["troubles"], json!([{"what": "nearly_full"}]));
    let how = owner.ask(|song| song.saving()).expect("it's there");
    assert_eq!(how, Saving::Yes);
    full.store(false, Ordering::SeqCst);
    assert_eq!(window.hears("troubles")["troubles"], json!([]));
}

/// Nothing gets on the disk for a while. What's asked for after Cmd S is answered all the same, an edit for the next bar lands on
/// it, and nobody hears that it's saved.
#[test]
fn a_slow_disk_doesnt_hold_up_the_song() {
    let place = Place::new();
    let folder = place.at("Song.dawai");
    drop(saving::make_from(&folder, test_song(1).expect("a song")).expect("it's made"));
    let holds = Arc::new(Mutex::new(()));
    let opened = open_slowly(&folder, translator::nodes(), holds.clone()).expect("it opens");
    let (owner, mut window) = with_a_window(opened);

    let held = holds.lock().expect("nobody has it");
    names(&mut window, "One");
    let saved = window.asks(json!({"is": "save"}));
    let steps = json!([{"set": "song", "field": "name", "now": "Two"}]);
    let edit = window.asks(json!({"is": "edit", "steps": steps}));
    let mut before = window.until(edit);
    let bar = |song: &mut OpenSong| {
        song.play().expect("in steps it can");
        song.go_on(100, |_| {}).expect("it goes on");
        let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(2));
        let steps = vec![Step::set(Id::SONG, "name", "Three")];
        song.edit(steps, ask).expect("it's right");
        song.go_on(4 * 48_000, |_| {}).expect("it goes on");
        let now = song.stage().sound().name(Id::SONG).map(String::from);
        (now, song.how_are_you().is_saved)
    };
    assert_eq!(owner.ask(bar), Ok((Some("Three".into()), false)));
    let paused = window.asks(json!({"is": "pause"}));
    before.extend(window.until(paused));
    // On a very busy Mac it can say by now that the disk is slow, but never that it's saved.
    let said = |all: &[Value]| all.iter().any(|m| m["ask"] == saved && m["is"] == "answer");
    assert!(!said(&before), "{before:?}");
    drop(held);
    until("it's saved", || save(&mut window) == "answer");
    assert_eq!(owner.stop(), Ok(()));
}

/// The other way round: saving failed, and the last save of all goes well.
#[test]
fn once_its_closed_it_says_how_the_last_save_went() {
    let place = Place::new();
    let opened = songs::open(&Asked::This(place.at("Song.dawai")), &own(&place))
        .expect("it's made")
        .opened;
    let mut song = OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    let [here, away] = ["Song.dawai", "Away.dawai"].map(|name| place.at(name));
    fs::rename(&here, &away).expect("it's ours");
    rename(&mut song, "One");
    song.save_soon();
    until("it fails", || matches!(song.saving(), Saving::Failing(_)));
    fs::rename(&away, &here).expect("it's ours");
    assert_eq!(song.close(), Ok(()));
    assert_eq!(song.saving(), Saving::Yes);
}

/// An agent reads it too.
#[test]
fn an_agent_is_told_while_its_folder_is_gone() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--song", "Song.dawai"]);
    let agent = Agent::joins(&place, &dawai);
    fs::create_dir(place.at(".Trash")).expect("it's ours");
    let [here, away] = ["Song.dawai", ".Trash/Song.dawai"].map(|name| place.at(name));
    fs::rename(&here, &away).expect("it's ours");
    let edited = agent.does("edit", json!({"steps": [{"set": {"song.name": "One"}}]}));
    // It's told once, in the first reply after saving has failed. That can be the edit's own.
    let tells = |says: &str| says.contains("The song isn't being saved right now. ");
    if !tells(&edited) {
        until("it's told", || tells(&agent.does("look", json!({}))));
    }
    let says = agent.does("look", json!({}));
    assert!(says.contains("\nNot being saved. "), "{says}");
    assert!(!says.contains("right now"), "{says}");
    fs::rename(&away, &here).expect("it's ours");
    until("it's saved again", || {
        let says = agent.does("look", json!({}));
        says.contains("The song is being saved again.")
    });
}

#[test]
fn the_first_time_it_makes_our_first_song_and_then_opens_the_last_one() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let there = place.at("songs").join(format!("{FIRST}.dawai"));
    let same = |a: &std::path::Path| a.canonicalize().expect("it's there");
    assert_eq!(same(&dawai.song()), same(&there));
    let (mut window, whole) = connects(&place, "data", &dawai);
    assert_eq!(name(&whole), FIRST);
    assert_eq!(whole["saving"], json!({"saving": "yes"}));
    let health = dawai.does(HOW);
    assert_eq!(
        (&health["saved"], &health["saving"]),
        (&json!(true), &json!("yes"))
    );
    names(&mut window, "Mine");
    dawai.stops("TERM");
    // Nothing is left of how it was made.
    let all: Vec<_> = fs::read_dir(place.at("songs")).expect("a folder").collect();
    assert_eq!(all.len(), 1, "{all:?}");

    // It's theirs now, so it's opened as they left it, and never made again.
    assert_eq!(opens(&place, &SONGS), "Mine");
    // Its folder is called that too. So another first song is beside it, for someone who asks for one.
    let first = [&SONGS[..], &["--first-song"]].concat();
    assert_eq!(opens(&place, &first), FIRST);
    assert!(place.at("songs/Mine.dawai").is_dir() && there.is_dir());

    // With another one open, that's the last one.
    let mut dawai = Dawai::keeps(&place, "data", &["--song", "elsewhere/Other.dawai"]);
    let (mut other, _) = connects(&place, "data", &dawai);
    names(&mut other, "Other");
    dawai.stops("INT");
    assert_eq!(opens(&place, &SONGS), "Other");
}

/// What's happened is as it was, and what's in it can be undone.
#[test]
fn what_was_done_before_is_listed_when_it_opens_again() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, whole) = connects(&place, "data", &dawai);
    assert_eq!(
        whole["happened"],
        json!([]),
        "our first song has no history"
    );
    names(&mut window, "Mine");
    for name in ["Yours", "Ours", "Theirs"] {
        let steps = json!([{"set": "song", "field": "name", "now": name}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps, "group": "drag 1"}));
        window.until(ask);
    }
    // Another one is undone and brought back.
    let mut last = 0;
    for name in ["One", "Two"] {
        let steps = json!([{"set": "song", "field": "name", "now": name}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps, "group": "drag 2"}));
        last = number(&window.until(ask).pop().expect("an answer"));
    }
    for _ in 0..2 {
        let ask = window.asks(json!({"is": "undo", "number": last}));
        last = number(&window.until(ask).pop().expect("an answer"));
    }
    names(&mut window, "Nobody's");
    let lists = |dawai: &Dawai| connects(&place, "data", dawai).1["happened"].take();
    let before = lists(&dawai);
    let lines = before.as_array().expect("a list");
    // Mine, both drags, the undo, the one that brought it back, and Nobody's.
    assert_eq!(lines.len(), 6, "a drag is one: {before}");
    for drag in [1, 2] {
        assert!(lines[drag]["together"].is_string(), "{before}");
    }
    for (line, undone) in [(3, 2), (4, 3)] {
        assert_eq!(
            lines[line]["change"]["undoes"],
            json!([lines[undone]["change"]["edit"]]),
            "{before}"
        );
    }
    dawai.stops("TERM");

    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    assert_eq!(lists(&dawai), before);
    let (mut window, whole) = connects(&place, "data", &dawai);
    assert_eq!(name(&whole), "Nobody's");
    let mut undo = |line: &Value| {
        let ask = window.asks(json!({"is": "undo", "number": line["change"]["edit"]}));
        let change = window.until(ask).pop().expect("an answer");
        assert_eq!(change["is"], "change", "{change}");
    };
    undo(&lines[5]);
    undo(&lines[2]);
    undo(&lines[1]);
    assert_eq!(name(&connects(&place, "data", &dawai).1), "Mine");
    // They stay in it, with what undid them after them.
    let after = lists(&dawai);
    let after = after.as_array().expect("a list");
    assert_eq!((&after[..6], after.len()), (&lines[..], 9));
    dawai.stops("TERM");
}

/// It says which song and why, and opens no other one.
#[test]
fn a_last_song_that_cant_be_opened_is_named() {
    let place = Place::new();
    let start = || {
        let words = with(&place.at("data"), (0, 0), &SONGS);
        // If it did start, waiting for it to end would take for ever.
        refused(&place, &words);
        let went = place.command(&words).output().expect("it runs");
        assert!(went.stdout.is_empty());
        let why = String::from_utf8(went.stderr).expect("it's text");
        assert_eq!(went.status.code(), Some(3), "{why}");
        assert!(!place.at("songs").exists(), "it made another one");
        why
    };
    let last = place.at("data").join(LAST);
    Dawai::keeps(&place, "data", &SONG).stops("TERM");
    let said = fs::read_to_string(&last).expect("it's there");

    fs::rename(place.at("Song.dawai"), place.at("Moved.dawai")).expect("it's ours");
    let why = start();
    assert!(why.contains("Song.dawai") && why.contains("moved"), "{why}");
    // What a person reads comes last, on a line of its own.
    let last_line = why.lines().last().expect("it says something");
    assert!(
        last_line.starts_with("dawai didn't start: “Song” can't be found."),
        "{why}"
    );
    fs::create_dir(place.at("Song.dawai")).expect("a folder");
    let why = start();
    let where_it_is = place.at("Song.dawai").display().to_string();
    assert!(
        why.contains(&where_it_is) && why.contains("“Song” is damaged"),
        "{why}"
    );
    assert_eq!(fs::read_to_string(&last).expect("it's there"), said);
    fs::write(&last, "nonsense").expect("it's ours");
    let why = start();
    assert!(why.contains(LAST), "{why}");

    // The way out. From then on that's the last one.
    let first = [&SONGS[..], &["--first-song"]].concat();
    assert_eq!(opens(&place, &first), FIRST);
    assert_eq!(opens(&place, &SONGS), FIRST);
}

/// A person reads what chief-designer-1 settled, and whoever repairs it finds where it is and what's wrong. Nothing in the folder
/// is another after it.
#[test]
fn each_reason_has_words_for_a_person_and_details() {
    let words: Value = serde_json::from_str(include_str!("../cant-open.json")).expect("it's JSON");
    let place = Place::new();
    let asked = Asked::This(place.at("Rain song.dawai"));
    let found = songs::open(&asked, &own(&place)).expect("it's made");
    let folder = found.folder.clone();
    let file = folder.join("song.jsonl");
    let last = Asked::Last(place.at("songs"));
    let says = |which: &str, exactly: &str| {
        let all = || {
            let files = fs::read_dir(&folder).into_iter().flatten();
            let mut all: Vec<_> = files
                .map(|file| file.expect("it's there").path())
                .map(|path| (fs::read(&path).ok(), path))
                .collect();
            all.sort();
            all
        };
        let before = all();
        let Err(Couldnt::Last(why)) = songs::open(&last, &own(&place)) else {
            panic!("{which}: it opened, or it isn't about the last song");
        };
        assert_eq!(why.said, words[which].as_str().expect("words"));
        let details = why.details.expect("details");
        assert!(details.contains(exactly), "{which}: {details}");
        if which != "no_last" {
            assert!(details.contains(&*folder.to_string_lossy()), "{details}");
        }
        assert!(
            all() == before,
            "{which}: something in its folder was changed"
        );
    };
    says("in_use", "already open");
    drop(found);
    let right = fs::read_to_string(&file).expect("it's there");
    for (from, to, which, exactly) in [
        ("\"version\":1", "\"version\":2", "newer", "newer dawai"),
        ("\"bpm\":", "\"beats\":", "newer", ": it has"),
        (
            "\"bpm\":",
            "\"bpm\"",
            "damaged",
            "song.jsonl can't be read. Line ",
        ),
    ] {
        let wrong = right.replacen(from, to, 1);
        assert!(wrong != right, "{from}: {right}");
        fs::write(&file, wrong).expect("it's ours");
        says(which, exactly);
    }
    fs::remove_file(&file).expect("it's ours");
    says("no_file", "there's no song.jsonl in it");
    fs::remove_dir_all(&folder).expect("it's ours");
    says("not_there", "there's nothing there");
    fs::write(place.at("data").join(LAST), "nonsense").expect("it's ours");
    says("no_last", LAST);
}

/// Then there's a fresh one beside it, and what's broken stays exactly as it was.
#[test]
fn a_first_song_that_cant_be_opened_is_never_written_over() {
    let place = Place::new();
    let first = Asked::First(place.at("songs"));
    let last = Asked::Last(place.at("songs"));
    let broken = place.at("songs").join(format!("{FIRST}.dawai"));
    fs::create_dir_all(&broken).expect("a folder");
    fs::write(broken.join("song.jsonl"), "broken").expect("a file");
    // Nothing was ever open, and still it says so, and makes nothing.
    match songs::open(&last, &own(&place)) {
        Err(Couldnt::Last(why)) => assert!(why.said.contains(FIRST), "{why:?}"),
        other => panic!("{other:?}"),
    }
    for _ in 0..2 {
        // The second time, the one made before is opened.
        let found = songs::open(&first, &own(&place)).expect("there's another");
        let name = format!("{FIRST} 2");
        assert!(found.folder.ends_with(format!("{name}.dawai")));
        assert_eq!(found.opened.song.records().name(Id::SONG), Some(&*name));
    }
    let left = fs::read_to_string(broken.join("song.jsonl")).expect("it's there");
    assert_eq!(left, "broken");
    let all = fs::read_dir(place.at("songs")).expect("a folder");
    assert_eq!(all.count(), 2);
}

/// Killed while edits come in as fast as they're answered.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn after_a_crash_at_most_the_last_second_is_lost_in_full() {
    let place = Place::new();
    let mut next = 1u64;
    for long in [1_200, 1_350, 1_500] {
        let mut dawai = Dawai::keeps(&place, "data", &SONG);
        let (mut window, _) = connects(&place, "data", &dawai);
        let ask = window.asks(json!({"is": "play"}));
        window.until(ask);
        let (since, mut answered) = (Instant::now(), vec![]);
        while since.elapsed() < Duration::from_millis(long) {
            names(&mut window, &format!("Take {next}"));
            answered.push((next, Instant::now()));
            next += 1;
        }
        let killed = Instant::now();
        dawai.dies();
        let kept = opens(&place, &SONG);
        let kept: u64 = kept["Take ".len()..].parse().expect("a number");
        let sure = answered
            .iter()
            .filter(|(_, at)| killed - *at > LOST_AT_MOST);
        let (sure, _) = sure.last().expect("it went on for longer than that");
        assert!((*sure..next).contains(&kept), "{kept}, not {sure} or later");
    }
}

/// Once that's answered, even a crash right after loses nothing.
#[test]
fn when_it_says_its_saved_it_is() {
    let place = Place::new();
    for n in 0..3 {
        let mut dawai = Dawai::keeps(&place, "data", &SONG);
        let (mut window, _) = connects(&place, "data", &dawai);
        let name = format!("Saved {n}");
        names(&mut window, &name);
        assert_eq!(save(&mut window), "answer");
        dawai.dies();
        assert_eq!(opens(&place, &SONG), name);
    }
    // A song for tests is kept nowhere, and that's said too.
    let mut dawai = Dawai::stepped(&place, "other", 1);
    let (mut window, whole) = connects(&place, "other", &dawai);
    assert_eq!(whole["saving"], json!({"saving": "never"}));
    assert_eq!(save(&mut window), "refused");
    dawai.stops("TERM");
}

#[test]
fn two_programs_cant_have_the_same_song_open() {
    let place = Place::new();
    let mut first = Dawai::keeps(&place, "one", &SONG);
    let why = refused(&place, &with(&place.at("two"), (0, 0), &SONG));
    assert!(why.contains("already open"), "{why}");
    // That didn't harm it.
    let (mut window, _) = connects(&place, "one", &first);
    names(&mut window, "Still here");
    first.stops("TERM");
    assert_eq!(opens(&place, &SONG), "Still here");
}

/// There's still room for each change, and none for the song's own file. So nothing is lost, and nobody hears that it is.
#[test]
fn on_a_nearly_full_disk_whats_done_is_saved() {
    let place = Place::new();
    let asked = Asked::This(place.at("Song.dawai"));
    let opened = songs::open(&asked, &own(&place)).expect("it's made").opened;
    let mut song = OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    // Folders with the names of the new files, so that those can't be written, whoever runs the test.
    let in_the_way = ["song.jsonl.new", "numbers.json.new"];
    let in_the_way = in_the_way.map(|name| place.at("Song.dawai").join(name));
    in_the_way
        .iter()
        .for_each(|it| fs::create_dir(it).expect("a folder"));
    let file = place.at("Song.dawai").join("song.jsonl");
    let before = fs::read(&file).expect("it's there");
    rename(&mut song, "Kept");
    song.save_soon();
    until("it's saved", || song.how_are_you().is_saved);
    assert_eq!(song.saving(), Saving::Yes);
    rename(&mut song, "Kept too");
    assert_eq!(song.close(), Ok(()));
    assert_eq!(song.saving(), Saving::Yes);
    // It really couldn't be written, or this shows nothing.
    assert!(fs::read(&file).expect("it's there") == before);
    in_the_way
        .iter()
        .for_each(|it| fs::remove_dir(it).expect("it's ours"));
    assert_eq!(opens(&place, &SONG), "Kept too");
}

/// The song is whole, but nobody can undo what was done before. That's told where it's asked for, and when dawai starts.
#[test]
fn what_was_missing_when_it_opened_is_told() {
    let place = Place::new();
    Dawai::keeps(&place, "data", &SONG).stops("TERM");
    let history = place.at("Song.dawai").join("history.jsonl");
    fs::write(history, "nonsense\n").expect("it's ours");
    let mut dawai = Dawai::keeps(&place, "data", &SONG);
    let said: Value = serde_json::from_str(&dawai.said).expect("one line");
    let note = said["notes"][0].as_str().expect("a note");
    assert!(note.contains("history can't be read"), "{note}");
    assert_eq!(dawai.does(HOW)["notes"], said["notes"]);
    dawai.stops("TERM");
}

/// Then another name is no help, and the reason is about the first.
#[test]
fn our_first_song_is_only_made_again_if_its_the_one_thats_broken() {
    let place = Place::new();
    // A file, where the folder of songs should be.
    fs::write(place.at("songs"), "").expect("a file");
    let first = Asked::First(place.at("songs"));
    match songs::open(&first, &own(&place)) {
        Err(Couldnt::Open(why)) => {
            assert!(why.said.contains(&format!("{FIRST}.dawai")), "{why:?}");
        }
        other => panic!("{other:?}"),
    }
    // One that's open already is fine, so there's no second one either.
    fs::remove_file(place.at("songs")).expect("it's ours");
    let open = songs::open(&first, &own(&place)).expect("it's made");
    match songs::open(&first, &own(&place)) {
        Err(Couldnt::Open(why)) => assert!(why.said.contains("is open in another"), "{why:?}"),
        other => panic!("{other:?}"),
    }
    let all = fs::read_dir(place.at("songs")).expect("a folder");
    assert_eq!(all.count(), 1);
    drop(open);
}

/// Something that takes a while when dawai is asked to stop costs none of what was done, before it or by it.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn stopping_waits_for_a_busy_song_thats_kept_in_full() {
    let place = Place::new();
    let asked = Asked::This(place.at("Song.dawai"));
    let opened = songs::open(&asked, &own(&place)).expect("it's made").opened;
    let make = || OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    let owner =
        Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).expect("it starts");
    let (busy, begun) = std::sync::mpsc::channel();
    let its = owner.clone();
    let job = std::thread::spawn(move || {
        its.ask(move |song| {
            busy.send(()).expect("it's waited for");
            // Longer than a song that's kept nowhere gets.
            std::thread::sleep(Duration::from_millis(2_500));
            rename(song, "Late");
        })
    });
    begun.recv().expect("it began");
    assert_eq!(owner.stop(), Ok(()));
    job.join().expect("no fault").expect("it's done");
    let song = songs::open(&asked, &own(&place))
        .expect("it opens")
        .opened
        .song;
    assert_eq!(song.records().name(Id::SONG), Some("Late"));
}

/// With nothing to lose, something that hangs doesn't hold up stopping for long.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn stopping_doesnt_wait_long_for_a_song_thats_kept_nowhere_in_full() {
    let make = || OpenSong::new(test_song(1).expect("a song"), Moves::Steps);
    let owner =
        Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).expect("it starts");
    let (busy, begun) = std::sync::mpsc::channel();
    let (go_on, hangs) = std::sync::mpsc::channel::<()>();
    let its = owner.clone();
    let job = std::thread::spawn(move || {
        its.ask(move |_| {
            busy.send(()).expect("it's waited for");
            let _ = hangs.recv();
        })
    });
    begun.recv().expect("it began");
    let since = Instant::now();
    assert_eq!(owner.stop(), Ok(()));
    let took = since.elapsed();
    assert!(took < Duration::from_secs(10), "{took:?}");
    drop(go_on);
    job.join().expect("no fault").expect("it's done");
}

/// In the Bin it isn't saved on any computer, whoever runs the test.
#[test]
fn when_saving_fails_the_window_is_told_and_the_song_stays_open() {
    let place = Place::new();
    fs::create_dir(place.at(".Trash")).expect("it's ours");
    let [here, away] = ["Song.dawai", ".Trash/Song.dawai"].map(|name| place.at(name));
    let mut dawai = Dawai::keeps(&place, "data", &SONG);
    let (mut window, _) = connects(&place, "data", &dawai);
    fs::rename(&here, &away).expect("it's ours");
    let steps = json!([{"set": "song", "field": "name", "now": "One"}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    // Who is here is written as soon as it opens, so that can fail before the edit does.
    let mut before = window.until(ask).into_iter();
    let failing = before.find(|m| m["is"] == "saving" && m["saving"]["saving"] == "failing");
    let why = match failing {
        Some(mut said) => said["saving"]["why"].take(),
        None => hears_saving(&mut window, "failing")["why"].take(),
    };
    assert!(why.is_string());
    assert_eq!(save(&mut window), "refused");
    let health = dawai.does(HOW);
    assert_eq!((&health["saved"], &health["saving"]), (&json!(false), &why));

    // It can still be changed. Once the folder is back all of it is saved, with nobody asking.
    names(&mut window, "Two");
    fs::rename(&away, &here).expect("it's ours");
    hears_saving(&mut window, "yes");
    until("it's all saved", || dawai.does(HOW)["saved"] == true);

    // If the last of it can't be saved when dawai stops, that's said, and the window hears it before it hears the end.
    fs::rename(&here, &away).expect("it's ours");
    names(&mut window, "Three");
    assert!(common::send("TERM", dawai.child.id()));
    assert_eq!(saving_at_the_end(&mut window)["saving"], "failing");
    until("it stopped", || !dawai.is_running());
    let how = dawai.child.wait().expect("it ended");
    assert_eq!(how.code(), Some(4));
    fs::rename(&away, &here).expect("it's ours");
    assert_eq!(opens(&place, &SONG), "Two");
}

fn rename(song: &mut OpenSong, name: &str) {
    let ask = Ask::person(By::new(&Who::new("p1"), 0, 1));
    let steps = vec![Step::set(Id::SONG, "name", name)];
    song.edit(steps, ask).expect("it's allowed");
}

/// A press takes a number from the count that edits have, but nothing in the song is different.
#[test]
fn play_and_pause_leave_a_saved_song_saved() {
    let place = Place::new();
    let asked = Asked::This(place.at("Song.dawai"));
    let opened = songs::open(&asked, &own(&place)).expect("it's made").opened;
    let mut song = OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    rename(&mut song, "Mine");
    until("it's saved", || {
        song.save_soon();
        link::Dawai::saved(&song) == song.stage().song().since(0).next_back().unwrap().number
    });
    let saved = link::Dawai::saved(&song);
    let by = || By::new(&Who::new("p1"), 0, 1);
    link::Dawai::play(&mut song, true, by()).unwrap();
    link::Dawai::pause(&mut song, by()).unwrap();
    assert!(song.stage().log_since(saved).count() > 0);
    let newest = song.stage().song().since(0).next_back().unwrap().number;
    assert_eq!(link::Dawai::saved(&song), newest);
}

/// A fault in the thread that has the song. What was done before is kept, and what may be half done isn't.
#[test]
fn after_a_fault_nothing_more_is_saved_and_it_opens_as_it_was_before() {
    let place = Place::new();
    let asked = Asked::This(place.at("Song.dawai"));
    let opened = songs::open(&asked, &own(&place)).expect("it's made").opened;
    let make = || OpenSong::opened(opened, Moves::Steps, dawai::You::nobody());
    let owner =
        Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).expect("it starts");
    owner.ask(|song| rename(song, "Before")).expect("it's done");
    let fault = owner.ask(|song| -> () {
        rename(song, "Half done");
        panic!("a fault, for a test")
    });
    assert!(fault.is_err());
    assert!(owner.ask(|song| rename(song, "After")).is_err());
    assert_eq!(owner.stop(), Ok(()));
    // It has let go of the folder too.
    let song = songs::open(&asked, &own(&place))
        .expect("it opens")
        .opened
        .song;
    assert_eq!(song.records().name(Id::SONG), Some("Before"));
}

#[test]
fn songs_in_the_other_apps_folders_are_refused_and_nothing_is_made() {
    let place = Place::new();
    for asked in [
        Asked::This(place.at(".dawai/Song.dawai")),
        Asked::First(place.at("dawai-safe-copies")),
        Asked::Last(place.at(".dawai")),
    ] {
        match songs::open(&asked, &own(&place)) {
            Err(Couldnt::Open(why)) => {
                assert!(why.said.contains("belongs to another app"), "{why:?}");
            }
            other => panic!("{asked:?}: {other:?}"),
        }
    }
    // Only dawai's own folder is there.
    let all = fs::read_dir(place.at("")).expect("a folder");
    assert_eq!(all.count(), 1);
}

/// It's a finished song to whoever gets it, not a long list of things that dawai did.
#[test]
fn nobody_can_undo_a_part_of_the_first_song() {
    let place = Place::new();
    let last = Asked::Last(place.at("songs"));
    for _ in 0..2 {
        // Once made, and once opened again.
        let found = songs::open(&last, &own(&place)).expect("it opens");
        let song = &found.opened.song;
        assert!(song.records().of(Kind::Section).count() > 0);
        assert_eq!(song.since(0).count(), 0);
        for who in ["dawai", "p1"] {
            assert_eq!(song.next_undo(&Who::new(who)), (None, None));
        }
    }
}

/// A crash while our first song was being made leaves a part of it under another name. That's never opened.
#[test]
fn the_first_song_is_there_whole_or_not_at_all() {
    let place = Place::new();
    let half = place.at("songs").join(format!(".{FIRST}.dawai.1.new"));
    drop(songs::open(&Asked::This(half.clone()), &own(&place)).expect("it's made"));
    let first = Asked::First(place.at("songs"));
    let found = songs::open(&first, &own(&place)).expect("it opens");
    let sections = found.opened.song.records().of(Kind::Section).count();
    assert!(sections > 0, "it isn't the whole song");
    assert!(half.exists(), "what someone else made isn't ours to remove");
}
