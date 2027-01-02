//! `project` with `export` and `cancel`, over an agent's real connection to a real dawai. Every folder is made for the
//! test. What keeps people's files safe is tried more closely in `tests/exports.rs`.
use super::agent::{Agent, person};
use super::common::{Dawai, Place, app_secret, until};
use super::window::Window;
use serde_json::{Value, json};
use sound_files::SoundFile;
use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;

const SONGS: [&str; 2] = ["--songs", "songs"];

/// A track that plays one note a bar, for this many bars.
fn line(bars: u32) -> Value {
    json!({"steps": [
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "loop": "1 bar", "for": format!("{bars} bars"),
            "notes": "1|1 C4 1"}
    ]})
}

fn exports(name: &str) -> Value {
    json!({"do": "export", "name": name})
}

fn cancels(name: &str) -> Value {
    json!({"do": "cancel", "name": name})
}

/// Every file in the songs folder's `Exports`, hidden ones too.
fn files(place: &Place) -> Vec<String> {
    let all = fs::read_dir(place.at("songs/Exports"))
        .into_iter()
        .flatten();
    let mut all: Vec<String> = all
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

/// The same call on a connection of its own, while this one goes on with something else.
fn meanwhile(
    place: &Place,
    dawai: &Dawai,
    agent: &Agent,
    fields: Value,
) -> thread::JoinHandle<String> {
    let other = Agent::again(place, dawai, &agent.name);
    thread::spawn(move || other.does("project", fields))
}

#[test]
fn what_the_reply_says_is_true_of_the_file() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // The song it opens with has music in it.
    fern.does("project", json!({"do": "new", "name": "Empty"}));
    fern.does("look", json!({}));
    let why = fern.refused("project", json!({"do": "export"}));
    assert!(why.starts_with("There's nothing on the timeline"), "{why}");
    fern.does("edit", line(1));

    let said = fern.does(
        "project",
        json!({"do": "export", "name": "Hook.wav", "bars": "1-2", "as": "32-bit float 48 kHz"}),
    );
    let mut lines = said.lines();
    let (first, at) = (lines.next().unwrap(), lines.next().unwrap());
    let file = PathBuf::from(at);
    assert_eq!(
        file,
        place.at("songs/Exports/Hook.wav").canonicalize().unwrap()
    );
    let found = SoundFile::open(&file).unwrap();
    assert_eq!(found.rate, 48_000);
    let sound = found.read(|_| ControlFlow::Continue(())).unwrap();
    let seconds = (sound.len() as f64 / 48_000.0).round() as u64;
    assert_eq!(
        first,
        format!("Exported Hook.wav: bars 1-2, 0:{seconds:02} long, 32-bit float 48 kHz.")
    );
    // The clip is one bar long.
    assert!(said.contains("Bar 2 is silent."), "{said}");
    let list = fern.does("project", json!({"do": "list"}));
    assert!(list.ends_with(&format!("\n{first}")), "{list}");

    let why = fern.refused("project", cancels("hook"));
    assert!(why.starts_with("Hook.wav is done already"), "{why}");
    assert!(file.exists());
    let why = fern.refused("project", cancels("Night"));
    assert!(
        why.starts_with("Nothing called \"Night\" is being exported"),
        "{why}"
    );
    let why = fern.refused("project", json!({"do": "cancel"}));
    assert!(why.starts_with("`cancel` needs `name`"), "{why}");

    let small = fern.does(
        "project",
        json!({"do": "export", "name": "Small", "bars": "1-1", "as": "16-bit 44.1 kHz"}),
    );
    assert!(small.contains("16-bit 44.1 kHz."), "{small}");
    let small = small.lines().nth(1).unwrap();
    assert_eq!(SoundFile::open(&PathBuf::from(small)).unwrap().rate, 44_100);
}

#[test]
fn what_cannot_be_exported_is_refused_and_writes_nothing() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", line(1));
    let names = || {
        let all = fs::read_dir(place.at("songs")).unwrap();
        let mut all: Vec<_> = all.map(|one| one.unwrap().file_name()).collect();
        all.sort();
        all
    };
    let before = names();
    let beside = fs::read_dir(place.at("")).unwrap().count();
    let outside = place.at("x").display().to_string();
    for name in ["../x", &outside, "a/b", ".x", ""] {
        fern.refused("project", exports(name));
    }
    for (fields, why) in [
        (
            json!({"do": "export", "as": "mp3"}),
            "dawai can't export as \"mp3\"",
        ),
        (
            json!({"do": "export", "bars": "1-3000"}),
            "That's more than dawai can export as bars at once",
        ),
    ] {
        let said = fern.refused("project", fields);
        assert!(said.starts_with(why), "{said}");
    }
    assert_eq!(names(), before);
    assert_eq!(fs::read_dir(place.at("")).unwrap().count(), beside);
}

#[test]
fn a_song_that_is_not_in_a_folder_has_nowhere_to_go() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let fern = Agent::joins(&place, &dawai);
    let why = fern.refused("project", json!({"do": "export"}));
    assert!(why.starts_with("This song isn't kept in a folder"), "{why}");
}

#[test]
fn only_its_own_can_be_cancelled_and_then_nothing_is_left() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    // Over an hour of sound, so it's still going when it's cancelled.
    fern.does("edit", line(2_000));
    let call = meanwhile(&place, &dawai, &fern, exports("Long"));
    let list = || marlow.does("project", json!({"do": "list"}));
    let exporting = format!("\nExporting Long.wav for {}: ", fern.name);
    until("it's listed", || list().contains(&exporting));

    let why = marlow.refused("project", cancels("Long"));
    assert_eq!(
        why,
        format!(
            "Long.wav is {0}'s export, and you can only cancel your own. Ask {0}, or leave it.",
            fern.name
        )
    );
    let cancelled = "Cancelled Long.wav. Nothing of it is left.";
    assert_eq!(fern.does("project", cancels("long.wav")), cancelled);
    assert_eq!(files(&place), Vec::<String>::new());
    assert_eq!(call.join().unwrap(), cancelled);
}

#[test]
fn an_agent_gets_a_folder_with_a_file_for_each_track() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Night Drive"}));
    fern.does("look", json!({}));
    let why = fern.refused("project", json!({"do": "stems"}));
    assert!(why.starts_with("There's nothing on the timeline"), "{why}");
    fern.does("edit", line(2));
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Hats"},
            {"add": "node", "is": "notes", "to": "hats", "inside": [{"is": "saw"}]},
            {"set": {"hats.mute": true}},
            {"add": "track", "name": "Room"},
            {"add": "node", "is": "notes", "to": "room", "inside": [{"is": "saw"}]},
            {"add": "track", "name": "Group"},
            {"connect": "lead", "to": "group"},
            {"connect": "room", "to": "group"},
            {"disconnect": "room", "from": "main"}
        ]}),
    );
    let said = fern.does("project", json!({"do": "stems", "bars": "1-2"}));
    let lines: Vec<&str> = said.lines().collect();
    let first = lines[0];
    assert!(
        first.starts_with("Exported Night Drive stems: bars 1-2, 2 files, each 0:0"),
        "{said}"
    );
    assert!(first.ends_with(" long, 24-bit 48 kHz."), "{said}");
    let folder = place.at("songs/Exports/Night Drive stems");
    assert_eq!(PathBuf::from(lines[1]), folder.canonicalize().unwrap());
    assert_eq!(
        lines[2..],
        [
            "Together they're what arrives at Master, so without its level, its limiter or anything else on it.",
            "No file for Room: it only goes to Group. No file for Hats: it's muted.",
        ]
    );
    let long = ["Lead.wav", "Group.wav"].map(|name| {
        let found = SoundFile::open(&folder.join(name)).unwrap();
        found.read(|_| ControlFlow::Continue(())).unwrap().len()
    });
    assert_eq!(long[0], long[1]);
    assert_eq!(files(&place), ["Night Drive stems"]);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);

    // A file with the same name is another one, and the exact name says which.
    fern.does("project", exports("Night Drive stems"));
    for (asked, stays) in [
        (
            "night drive stems",
            "Night Drive stems is done already, so there's nothing to cancel. The files stay.",
        ),
        (
            "night drive stems.wav",
            "Night Drive stems.wav is done already, so there's nothing to cancel. The file stays.",
        ),
    ] {
        assert_eq!(fern.refused("project", cancels(asked)), stays);
    }
}

/// The exports go from song to song, and quitting stops them. If either were lost, only half a file would show it.
#[test]
fn quitting_after_another_song_was_opened_leaves_nothing() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // Over an hour of sound, so it's still going when dawai stops.
    fern.does("edit", line(2_000));
    // It's told that dawai is closing, or finds it gone. Either way nobody waits for it.
    let _call = meanwhile(&place, &dawai, &fern, exports("Long"));
    until("it has begun", || !files(&place).is_empty());
    fern.does("project", json!({"do": "new", "name": "Other"}));
    let list = fern.does("project", json!({"do": "list"}));
    let mine = format!("\n\nExports:\nExporting Long.wav for {} (you): ", fern.name);
    assert!(list.contains(&mine), "{list}");
    assert!(!files(&place).is_empty());
    dawai.stops("TERM");
    assert_eq!(files(&place), Vec::<String>::new());
}

/// The export has to be long enough that another song is open before it's done, which takes a moment. It starts from an empty
/// song, because the one dawai opens with takes several times as long as this line, and on a busy computer over a minute.
#[test]
#[ignore = "it exports 100 s of sound"]
fn an_export_goes_on_when_another_song_is_opened_in_full() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Line"}));
    fern.does("look", json!({}));
    fern.does("edit", line(50));
    let call = meanwhile(&place, &dawai, &fern, exports("First"));
    until("it has begun", || !files(&place).is_empty());
    fern.does("project", json!({"do": "new", "name": "Other"}));
    let list = fern.does("project", json!({"do": "list"}));
    assert!(list.contains("\nExporting First.wav for "), "{list}");

    let said = call.join().unwrap();
    assert!(
        said.starts_with("Exported First.wav: all of the song, "),
        "{said}"
    );
    // The new song is empty, so this is the one that was asked for.
    assert!(!said.contains("silent"), "{said}");
    assert_eq!(files(&place), ["First.wav"]);
}

/// It's started again without its recordings, so one is missing.
#[test]
#[ignore = "it starts dawai twice"]
fn a_recording_that_is_not_loaded_is_said_in_full() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", line(1));
    fern.does(
        "edit",
        json!({"steps": [{"add": "sample", "name": "Chop", "render": ["lead"], "bars": "1"}]}),
    );
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Chops"},
            {"add": "node", "is": "notes", "name": "Box", "to": "chops", "inside": [{"is": "sampler"}]},
            {"set": {"chops/box/sampler.samples": [{"sample": "chop"}]}}
        ]}),
    );
    let song = dawai.song();
    dawai.stops("TERM");
    fs::remove_dir_all(song.join("samples")).unwrap();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // For a moment it's still looked for.
    until("it's known to be missing", || {
        let why = fern.refused("project", json!({"do": "export"}));
        assert!(why.starts_with("The sample \"Chop\" is "), "{why}");
        why.starts_with("The sample \"Chop\" is missing, so it would be silent in the file.")
    });
    assert_eq!(files(&place), Vec::<String>::new());
}

/// The exports as the window hears of them, once they're `so`. `heard`: what it has heard already. A short one can be done
/// before its answer comes.
fn once(window: &mut Window, heard: Vec<Value>, so: impl Fn(&Value) -> bool) -> Value {
    let mut heard = heard.into_iter();
    loop {
        let next = heard.next().or_else(|| window.hear());
        let next = next.expect("it's still connected");
        if next["is"] == "exports" && so(&next["exports"]) {
            return next["exports"].clone();
        }
    }
}

#[test]
fn a_person_gets_the_file_the_window_says_and_none_is_written_over() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Night"}));
    fern.does("look", json!({}));
    let (mut window, _) = person(&dawai, &place);
    let export = |name: &str, first: i64, last: i64| {
        json!({"is": "export", "depth": "16-bit", "rate": 44_100, "name": name,
            "bars": {"first": first, "last": last}})
    };
    let refused = |window: &mut Window, what: Value| {
        let ask = window.asks(what);
        let no = window.until(ask).pop().unwrap();
        assert_eq!(no["is"], "refused", "{no}");
        (
            no["field"].clone(),
            no["wrong"].as_str().unwrap().to_string(),
        )
    };
    let (field, wrong) = refused(&mut window, export("Hook", 1, 3));
    assert_eq!(field, Value::Null);
    assert_eq!(
        wrong,
        "There's nothing on the timeline, so there's nothing to export."
    );
    fern.does("edit", line(2));
    for name in ["../x", "a/b", ".x", ""] {
        assert_eq!(refused(&mut window, export(name, 1, 3)).0, "name");
    }
    assert_eq!(refused(&mut window, export("Hook", 3, 1)).0, "bars");
    assert_eq!(files(&place), Vec::<String>::new());

    let folder = place.at("songs/Exports");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("hook.wav"), "someone's").unwrap();
    let ask = window.asks(export("Hook.wav", 1, 3));
    let heard = window.until(ask);
    let answer = heard.last().unwrap();
    assert_eq!(answer["export"], 1, "{answer}");
    let all = once(&mut window, heard, |all| all[0]["how"] == "done");
    let done = &all[0];
    assert_eq!(done["name"], "Hook 2.wav");
    assert_eq!(done["bars"], json!({"first": 1, "last": 3}));
    assert_eq!(done["silent"], json!([{"first": 3, "last": 3}]));
    assert_eq!(done.get("by_name"), None);
    assert_eq!(files(&place), ["Hook 2.wav", "hook.wav"]);
    assert_eq!(fs::read(folder.join("hook.wav")).unwrap(), b"someone's");
    let found = SoundFile::open(&folder.join("Hook 2.wav")).unwrap();
    assert_eq!(found.rate, 44_100);
    let long = found.read(|_| ControlFlow::Continue(())).unwrap().len();
    assert_eq!(done["seconds"], long as f64 / 44_100.0);
    // Agents see it too, and whose it is.
    let list = fern.does("project", json!({"do": "list"}));
    assert!(list.contains("\nExported Hook 2.wav: bars 1-3, "), "{list}");

    let ask =
        window.asks(json!({"is": "export", "depth": "24-bit", "rate": 48_000, "stems": true}));
    let heard = window.until(ask);
    assert_eq!(heard.last().unwrap()["export"], 2);
    let all = once(&mut window, heard, |all| all[1]["how"] == "done");
    assert_eq!(
        (&all[1]["name"], &all[1]["files"]),
        (&json!("Night stems"), &json!(1))
    );
    assert!(folder.join("Night stems/Lead.wav").exists());

    // Only what can't be shown is tried: the rest would open Finder on a Mac.
    fs::remove_file(folder.join("Hook 2.wav")).unwrap();
    let show = |export: u64| json!({"is": "show_export", "export": export});
    assert_eq!(
        refused(&mut window, show(1)).1,
        "“Hook 2.wav” isn't in Exports any more. It may have been moved, renamed or deleted."
    );
    let (_, wrong) = refused(&mut window, show(3));
    assert_eq!(wrong, "That export isn't there any more.");
}

#[test]
fn a_person_exports_into_a_folder_they_picked_and_nobody_hears_where_it_is() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // The first song is two minutes long, and the agent exports all of what's open.
    fern.does("project", json!({"do": "new", "name": "Night"}));
    fern.does("look", json!({}));
    fern.does("edit", line(1));
    fs::create_dir(place.at("Bounces")).unwrap();
    let secret = app_secret(&place.at("data"));
    let picks = |what: &str| {
        let mut app = Window::at(dawai.window, None).unwrap();
        let picked = json!({"for": what, "path": place.at("Bounces")});
        app.say(&json!({"is": "hello", "version": 1, "secret": secret, "picked": picked}));
        app.hears("picked")["folder"].as_u64().unwrap()
    };
    let (browse, bounces) = (picks("browse"), picks("exports"));
    let (mut window, _) = person(&dawai, &place);
    let export = |folder: u64| {
        json!({"is": "export", "depth": "24-bit", "rate": 48_000, "name": "Hook",
            "bars": {"first": 1, "last": 1}, "folder": folder})
    };
    // One to look through is none to write to.
    for not in [browse, bounces + 1] {
        let ask = window.asks(export(not));
        let no = window.until(ask).pop().unwrap();
        assert_eq!(
            (&no["why"], &no["field"]),
            (&json!("not_there"), &json!("folder"))
        );
    }
    let ask = window.asks(export(bounces));
    let heard = window.until(ask);
    let all = once(&mut window, heard, |all| all[0]["how"] == "done");
    assert_eq!(all[0]["name"], "Hook.wav");
    assert_eq!(all[0]["folder"], "Bounces");
    assert!(SoundFile::open(&place.at("Bounces/Hook.wav")).is_ok());
    let at = place.at("").display().to_string();
    assert!(!all.to_string().contains(&at), "{all}");

    let list = fern.does("project", json!({"do": "list"}));
    let said = list.lines().find(|line| line.contains("Hook.wav"));
    let said = said.expect("agents see it too");
    assert!(
        said.ends_with(" It's in a folder the person chose."),
        "{said}"
    );
    // That folder is under Folders too, where an agent hears its name. But not that the file is in there, nor where it is.
    let says_nowhere = |list: &str| {
        let others = list.replace("\"Bounces\" isn't read yet", "");
        assert!(!others.contains("Bounces"), "{list}");
        assert!(!list.contains(&at), "{list}");
    };
    says_nowhere(&list);
    // An agent's goes where it always did, and takes no number from the person's.
    let theirs = fern.does("project", exports("Hook"));
    assert!(theirs.contains("songs/Exports/Hook.wav"), "{theirs}");

    // Finder can't come up here, so this is what's said when it doesn't. On a Mac it would.
    if !cfg!(target_os = "macos") {
        let ask = window.asks(json!({"is": "show_export", "export": all[0]["export"]}));
        let no = window.until(ask).pop().unwrap();
        assert_eq!(no["wrong"], "Finder couldn't show it. It's in Bounces.");
    }

    fs::rename(place.at("Bounces"), place.at("Away")).unwrap();
    let ask = window.asks(export(bounces));
    let heard = window.until(ask);
    let all = once(&mut window, heard, |all| {
        all.as_array()
            .unwrap()
            .iter()
            .any(|one| one["how"] == "failed")
    });
    let failed = all.as_array().unwrap().last().unwrap();
    assert_eq!(failed["why"], "the chosen folder isn't there any more");
    assert_eq!(failed["folder"], "Bounces");
    assert!(!place.at("Bounces").exists());
    let list = fern.does("project", json!({"do": "list"}));
    says_nowhere(&list);
    dawai.stops("TERM");
    let said = dawai.said.clone() + &dawai.rest();
    assert!(!said.contains("Bounces"), "{said}");
}

#[test]
fn a_person_sees_an_agents_export_go_on_and_can_cancel_it() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // Long enough that it's still going when it's cancelled. Every hundredth is waited for, and on a busy computer an export is slow.
    fern.does("edit", line(400));
    let (mut window, _) = person(&dawai, &place);
    let call = meanwhile(&place, &dawai, &fern, exports("Long"));
    // Nobody does anything to the song meanwhile, and still it's told.
    let far = |all: &Value| all[0]["done"].as_f64().unwrap_or(0.0);
    let first = far(&once(&mut window, vec![], |all| far(all) > 0.0));
    let all = once(&mut window, vec![], |all| far(all) > first);
    assert_eq!(all[0]["by_name"], fern.name.as_str());
    let ask = window.asks(json!({"is": "cancel_export", "export": all[0]["export"]}));
    window.until(ask);
    let said = "The person cancelled Long.wav. Nothing of it is left. Don't export it again unless they ask.";
    assert_eq!(call.join().unwrap(), said);
    assert_eq!(files(&place), Vec::<String>::new());
    let list = fern.does("project", json!({"do": "list"}));
    assert!(list.ends_with(said), "{list}");
}

#[test]
fn what_the_file_has_otherwise_than_what_is_heard_is_said_to_both() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Night"}));
    fern.does("look", json!({}));
    let (mut window, _) = person(&dawai, &place);
    fern.does("edit", line(2));
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "macro", "name": "Energy"},
            {"set": {"energy": "35 %"}},
            {"curve": "lead.level", "are": "1|1 -6 dB"}
        ]}),
    );
    let export = |name: &str, stems: bool| {
        let does = if stems { "stems" } else { "export" };
        fern.does("project", json!({"do": does, "name": name, "bars": "1-1"}))
    };
    let said = export("Plain", false);
    assert!(
        !said.contains(" now. ") && !said.contains("moved"),
        "{said}"
    );

    fern.does(
        "cue",
        json!({"do": [
            {"ramp": "energy", "to": "90 %", "over": "1 bar"},
            {"ramp": "lead.level", "to": "-20 dB", "over": "1 bar"},
            {"ramp": "master.level", "to": "-20 dB", "over": "1 bar"}
        ]}),
    );
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    // Four bars at 120 beats a minute.
    dawai.does(r#"{"do":"go on","samples":384000}"#);
    let off = "\nLead.level has its automation off now. The file has the automation.";
    let said = export("Stems", true);
    assert!(said.contains(off), "{said}");
    let energy = "\nEnergy was moved while playing. The file has the song's own value, 35 %.";
    assert!(said.contains(energy), "{said}");
    let said = export("Mix", false);
    assert!(said.contains(off), "{said}");
    let both =
        "\nMaster.level and Energy were moved while playing. The file has the song's own values.";
    assert!(said.contains(both), "{said}");

    // The window has the same, in its own words, with each of the files.
    let all = once(&mut window, vec![], |all| all[2]["how"] == "done");
    let names = |one: &Value, field: &str| -> Vec<String> {
        let names = one[field].as_array().into_iter().flatten();
        let mut names: Vec<String> = names.map(|name| name.as_str().unwrap().into()).collect();
        names.sort();
        names
    };
    let of = |n: usize| (names(&all[n], "off"), names(&all[n], "moved"));
    assert_eq!(of(0), (vec![], vec![]));
    assert_eq!(of(1), (vec!["Lead level".into()], vec!["Energy".into()]));
    let moved = vec!["Energy".into(), "Master level".into()];
    assert_eq!(of(2), (vec!["Lead level".into()], moved));

    // Given back, there's nothing to say.
    fern.does(
        "cue",
        json!({"do": [{"automation_on": true}, {"back": "energy"}, {"back": "master.level"}]}),
    );
    dawai.does(r#"{"do":"go on","samples":192000}"#);
    let said = export("Again", false);
    assert!(
        !said.contains("automation") && !said.contains("moved"),
        "{said}"
    );
}

/// A person takes a knob from a ramp and lets go, and then an agent sets it. What's heard stays where the person left it.
#[test]
fn what_an_agent_sets_under_a_persons_hold_is_said_to_both() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Night"}));
    fern.does("look", json!({}));
    fern.does("edit", line(2));
    let macro_ = json!([{"add": "macro", "name": "Energy"}, {"set": {"energy": "35 %"}}]);
    fern.does("edit", json!({"steps": macro_}));
    let (mut window, song) = person(&dawai, &place);
    let mut all = song.as_array().unwrap().iter();
    let energy = all.find(|one| one["name"] == "Energy").unwrap()["id"].clone();
    // The next list of what's taken from the song.
    let taken = |window: &mut Window| loop {
        let next = window.hear().expect("it's still connected");
        if next["is"] == "taken" {
            return next["taken"].clone();
        }
    };
    let ramp = json!({"ramp": "energy", "to": "90 %", "over": "1 bar"});
    fern.does("cue", json!({"do": [ramp]}));
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    dawai.does(r#"{"do":"go on","samples":384000}"#);
    let said = fern.does("project", exports("Ramp"));
    assert!(said.contains("Energy was moved while"), "{said}");

    let mut heard = vec![];
    for what in ["turn", "let_go"] {
        let all = json!([{"set": energy, "field": "set.value", "now": 50}]);
        let ask = window.asks(json!({"is": what, "group": "energy", "all": all}));
        heard.extend(window.until(ask));
    }
    let last = heard.iter().rfind(|one| one["is"] == "taken").unwrap();
    assert_eq!(last["taken"], json!([]), "the hand's own turn");
    dawai.does(r#"{"do":"go on","samples":96000}"#);
    let said = fern.does("project", exports("Turned"));
    assert!(!said.contains("moved while"), "{said}");

    fern.does("look", json!({}));
    let sets = |to: &str| fern.does("edit", json!({"steps": [{"set": {"energy": to}}]}));
    sets("70 %");
    // It's the next list, so letting go showed nothing.
    let held = taken(&mut window);
    let one = &held[0];
    assert_eq!(held.as_array().unwrap().len(), 1, "{held}");
    assert_eq!((&one["set"], &one["does"]), (&energy, &json!("hand")));
    assert_eq!(
        (&one["back"], &one["file"]),
        (&json!("song"), &json!("song"))
    );
    assert_eq!(one["on"], false);
    let said = fern.does("project", exports("Set"));
    let moved = "\nEnergy was moved while playing. The file has the song's own value, 70 %.";
    println!("{said}");
    assert!(said.contains(moved), "{said}");
    let done = once(&mut window, vec![], |all| all[2]["how"] == "done");
    assert_eq!(done[2]["moved"], json!(["Energy"]), "{done}");

    sets("50 %");
    assert_eq!(taken(&mut window), json!([]), "the same again");

    // "Back to 60 %".
    sets("60 %");
    assert_eq!(taken(&mut window)[0]["file"], "song");
    window.asks(json!({"is": "give_back", "set": energy, "field": "set.value"}));
    assert_eq!(taken(&mut window), json!([]), "given back");
}

#[test]
fn a_running_player_that_a_file_leaves_out_is_named_to_both() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Night"}));
    fern.does("look", json!({}));
    let (mut window, _) = person(&dawai, &place);
    fern.does("edit", line(4));
    let up = "function loop({notes}) { return notes.map(x => ({...x, pitch: x.pitch + 12})) }";
    let all = "function loop() { return {lead: [0, 4, 8, 12].map(at => ({at, pitch: 50, length: 1, velocity: 90}))} }";
    let swell = "function loop() { return [{at: 0, value: '-12 dB'}] }";
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "player", "name": "gaps", "to": "lead/Hook", "code": up},
            {"add": "player", "name": "swell", "to": "lead.level", "code": swell},
            {"add": "player", "name": "fills", "to": "song", "code": all}
        ]}),
    );
    let export = |bars: &str| {
        let name = format!("Bars {bars}");
        fern.does(
            "project",
            json!({"do": "export", "name": name, "bars": bars}),
        )
    };
    let cue = |act: Value| fern.does("cue", json!({"do": [act], "when": "now"}));
    // At 120 beats a minute.
    let mut goes_on = |bars: u32| {
        let samples = bars * 96_000;
        dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
    };
    let none = export("1-1");
    assert!(!none.contains("running"), "{none}");

    cue(json!({"start": "gaps"}));
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    goes_on(2);
    let said = export("4-5");
    let gaps = "\ngaps is running on Lead/Hook. The file has what's written, so what gaps gives is only in it where it was \
                kept. To keep it, see \"keep\" in find, then export again.";
    assert!(said.contains(gaps), "{said}");
    let said = export("5-6");
    assert!(!said.contains("running"), "{said}");
    let record = |name: &str, what: &str| {
        let step = json!({"add": "sample", "name": name, "render": [what], "bars": "1"});
        fern.does("edit", json!({"steps": [step]}))
    };
    let said = record("Chop", "lead");
    let gaps = "gaps is running on Lead/Hook. The recording has what's written, so what gaps gives is only in it where it \
                was kept. To keep it, see \"keep\" in find, then record again\n";
    assert!(said.contains(gaps), "{said}");

    // It's still true once it was kept, and the player runs on.
    cue(json!({"stop": "gaps"}));
    cue(json!({"start": "fills"}));
    goes_on(6);
    fern.does(
        "edit",
        json!({"steps": [{"keep": "last 1 bars", "at": "9|1"}]}),
    );
    let said = export("9-9");
    let fills = "\nfills is running on the song. The file has what's written, so what fills gives is only in it where it \
                 was kept.";
    assert!(said.contains(fills), "{said}");
    cue(json!({"start": "swell"}));
    goes_on(4);
    let said = export("20-20");
    let both = "\nswell and fills are running. The file has what's written, so what they give is only in it where it was \
                kept.";
    assert!(said.contains(both), "{said}");

    let all = once(&mut window, vec![], |all| {
        let last = all.as_array().and_then(|all| all.last());
        last.is_some_and(|one| one["name"] == "Bars 20-20.wav" && one["how"] == "done")
    });
    // Only the newest five are kept.
    let names: Vec<&Value> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["players"])
        .collect();
    let nothing = &Value::Null;
    let (gaps, fills, both) = (json!(["gaps"]), json!(["fills"]), json!(["swell", "fills"]));
    assert_eq!(names, [nothing, &gaps, nothing, &fills, &both]);
    let to = place.at("mix.wav");
    let said = dawai.does(&json!({"do": "render", "to": to}).to_string());
    let without = said.to_string();
    assert!(without.contains("swell is a running player"), "{without}");
}
