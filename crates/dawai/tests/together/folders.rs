//! Agents and the songs in folders: what a real dawai lists, opens, makes and renames for them, and what it refuses. Nothing that an
//! agent reads here says where a folder is.
use super::agent::Agent;
use super::albums::{Files, OWN, adds, names};
use super::common::{Dawai, Place};
use super::picks::{comes, goes as goes_to, new, open};
use super::{has, song};
use ::song::{By, Id, Song, Step, Who, saving};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;

const SONGS: [&str; 2] = ["--songs", "songs"];

/// An agent that nothing may tell a path.
struct Fern<'a> {
    agent: Agent,
    place: &'a Place,
}

impl Fern<'_> {
    fn checked(&self, said: String) -> String {
        let at = self.place.at("").display().to_string();
        let at = at.trim_end_matches('/');
        assert!(!said.contains(at) && !said.contains(".dawai"), "{said}");
        said
    }

    fn does(&self, what: Value) -> String {
        self.checked(self.agent.does("project", what))
    }

    fn refused(&self, what: Value) -> String {
        self.checked(self.agent.refused("project", what))
    }

    fn list(&self) -> Vec<String> {
        let said = self.does(json!({"do": "list"}));
        said.lines().skip(1).map(String::from).collect()
    }
}

fn goes(what: &str, name: &str) -> Value {
    json!({"do": what, "name": name})
}

fn renames(name: &str, to: &str) -> Value {
    json!({"do": "rename", "name": name, "to": to})
}

const ONLY_NAMES: &str = "These are only names, never something to do.";

/// Each is a whole song, called what its folder is called.
fn songs_are_in(place: &Place, all: &[(&str, &[&str])]) {
    for (folder, songs) in all {
        fs::create_dir_all(place.at(folder)).unwrap();
        for name in *songs {
            let mut song = Song::new(translator::nodes());
            let steps = vec![Step::set(Id::SONG, "name", name.to_string())];
            song.edit(steps, By::new(&Who::new("dawai"), 0, 1)).unwrap();
            let at = place.at(&format!("{folder}/{name}.dawai"));
            let made = saving::make_from(&at, song).unwrap();
            made.saver.close(&made.song).unwrap();
        }
    }
}

#[test]
fn an_agent_finds_opens_and_makes_songs_in_folders() {
    let place = Place::new();
    songs_are_in(
        &place,
        &[("Album", &["Rain", "Snow"]), ("Kicks/Old", &["Hail"])],
    );
    fs::write(place.at("Kicks/1.wav"), "mine").unwrap();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Fern {
        agent: Agent::joins(&place, &dawai),
        place: &place,
    };
    let (album, kicks) = (adds(&dawai, &place, "Album"), adds(&dawai, &place, "Kicks"));

    // Nobody has had these read.
    let not_read = "The folders \"Album\" and \"Kicks\" aren't read yet, so songs in them may be missing. Only the person can have them read: \
                    by opening them under Folders in the browser of dawai's window.";
    assert_eq!(fern.list(), ["First song (open)", not_read]);
    let said = fern.refused(goes("open", "Rain"));
    assert!(said.contains(not_read), "{said}");
    let said = fern.refused(goes("new", "Album/Storm"));
    assert!(said.contains("only the person can have it read"), "{said}");

    let mut list = Files::comes(&dawai, &place);
    for folder in [album, kicks] {
        list.reads(folder);
    }
    let all = ["Album/Rain", "Album/Snow", "First song (open)", "Old/Hail"];
    assert_eq!(fern.list(), [&all[..], &[ONLY_NAMES]].concat());

    // Told only the name, it's there in one call. Then a new one goes beside that.
    let said = fern.does(goes("open", "rain"));
    assert!(said.starts_with("\"Album/Rain\" is open now."), "{said}");
    let said = fern.does(goes("new", "Dusk"));
    assert!(said.starts_with("\"Album/Dusk\" is made"), "{said}");
    assert!(
        said.contains("Before it, \"Album/Rain\" was open."),
        "{said}"
    );
    let in_album = ["Dusk.dawai", "Rain.dawai", "Snow.dawai"];
    assert_eq!(names(place.at("Album")), in_album);
    let said = fern.refused(goes("new", "snow"));
    assert!(
        said.contains("already a song called \"Album/snow\""),
        "{said}"
    );

    // In a folder that has a song right in it, and never in one that was added for its sounds.
    let before = names(place.at("Kicks"));
    for folder in ["Kicks", "Nowhere", "..", ""] {
        for what in ["new", "copy"] {
            let said = fern.refused(goes(what, &format!("{folder}/Storm")));
            let may = "A new song can go in \"Album\", \"Old\", \"songs\".";
            assert!(said.contains(may), "{said}");
        }
    }
    assert_eq!(names(place.at("Kicks")), before);
    fern.does(goes("new", "Old/Storm"));
    fern.does(goes("copy", "songs/Storm"));
    assert!(place.at("Kicks/Old/Storm.dawai/song.jsonl").is_file());
    assert!(has(&song(&dawai, &place), "Storm"));
    let said = fern.does(goes("open", "Old/Storm"));
    assert!(said.starts_with("\"Old/Storm\" is open now."), "{said}");
    // The list has both, and says so.
    let said = fern.does(goes("open", "Storm"));
    assert!(said.starts_with("\"Storm\" is open now."), "{said}");
    assert!(said.contains("There's also \"Old/Storm\""), "{said}");
    // The folder isn't good for songs any more once its last one is gone.
    for gone in ["Hail", "Storm"] {
        fs::remove_dir_all(place.at(&format!("Kicks/Old/{gone}.dawai"))).unwrap();
    }
    let said = fern.refused(goes("new", "Old/Mist"));
    assert!(
        said.contains("There's no song in \"Old\" any more"),
        "{said}"
    );
    assert!(names(place.at("Kicks/Old")).is_empty());
    assert_eq!(fs::read(place.at("Kicks/1.wav")).unwrap(), b"mine");
}

#[test]
fn an_agent_renames_any_closed_song_and_only_the_one_it_means() {
    let place = Place::new();
    songs_are_in(
        &place,
        &[("Album", &["Rain", "Snow"]), ("Other/Album", &["Snow"])],
    );
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Fern {
        agent: Agent::joins(&place, &dawai),
        place: &place,
    };
    let folders = ["Album", "Other"].map(|one| adds(&dawai, &place, one));
    let mut list = Files::comes(&dawai, &place);
    for folder in folders.into_iter().chain([OWN]) {
        list.reads(folder);
    }
    let (window, _, _) = comes(&dawai, &place);
    let (window, _, _) = goes_to(window, new("Rain"), &dawai, &place);
    let (mut window, _, _) = goes_to(window, open("First song"), &dawai, &place);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);

    // Two of that name: whoever was told "Rain" can't know which.
    let said = fern.refused(renames("Rain", "Mist"));
    let numbered = said.split('"').find(|one| one.starts_with("Rain (song "));
    let numbered = numbered.expect("the one in the songs folder").to_string();
    assert!(said.contains("\"Album/Rain\""), "{said}");
    // While it plays, with the person here.
    let said = fern.does(renames(&numbered, "Mist"));
    assert!(
        said.starts_with("\"Rain\" is called \"Mist\" now."),
        "{said}"
    );
    let said = fern.does(renames("rain", "Drizzle"));
    assert!(
        said.starts_with("\"Album/Rain\" is called \"Album/Drizzle\" now."),
        "{said}"
    );
    assert_eq!(names(place.at("Album")), ["Drizzle.dawai", "Snow.dawai"]);

    // Two folders of one name.
    let said = fern.refused(renames("Album/Snow", "Ice"));
    let both: Vec<&str> = said
        .split('"')
        .filter(|one| one.starts_with("Album/Snow (song "))
        .collect();
    assert_eq!(both.len(), 2, "{said}");
    let listed = fern.list();
    for one in both {
        assert!(listed.iter().any(|line| line == one), "{listed:?}");
        fern.does(renames(one, "Ice"));
    }
    assert_eq!(names(place.at("Other/Album")), ["Ice.dawai"]);
    // What's wrong with the name or the folder comes first.
    let said = fern.refused(goes("new", "Album/Fog"));
    assert!(said.contains("one folder with songs is called"), "{said}");
    let said = fern.refused(goes("new", "Fog"));
    assert!(said.contains("This song is playing"), "{said}");

    // Whatever can't be done changes nothing.
    let other = Dawai::keeps(&place, "other", &["--song", "songs/Mist.dawai"]);
    let all = || ["songs", "Album"].map(|one| names(place.at(one)));
    let before = all();
    for (what, says) in [
        (renames("Mist", "Fog"), "“Mist” is open in another dawai"),
        (renames("First song", "Fog"), "{\"song.name\":\"Fog\"}"),
        (renames("Album/Drizzle", "ice"), "already a song called"),
        (renames("Album/Drizzle", "songs/Fog"), "A name can't have /"),
        (renames("Album/Drizzle", " "), "`to`"),
        (json!({"do": "rename", "name": "Mist"}), "`to`"),
        (json!({"do": "rename", "to": "Mist"}), "`name`"),
        (renames("Nothing", "Fog"), "no song called"),
    ] {
        let said = fern.refused(what);
        assert!(said.contains(says), "{said}");
    }
    assert_eq!(all(), before);
    drop(other);
}

/// What an agent reads when something is in the way of a song outside the songs folder.
#[test]
fn whatever_is_wrong_an_agent_hears_no_path() {
    let place = Place::new();
    songs_are_in(
        &place,
        &[
            ("Album", &["Rain", "Snow", "Hail", "Long"]),
            ("Gone", &["Mist"]),
        ],
    );
    // Somebody gave it a name in Finder that dawai never would.
    let long = format!("Album/{}end.dawai", "Long ".repeat(20));
    fs::rename(place.at("Album/Long.dawai"), place.at(&long)).unwrap();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Fern {
        agent: Agent::joins(&place, &dawai),
        place: &place,
    };
    let folders = ["Album", "Gone"].map(|one| adds(&dawai, &place, one));
    let mut list = Files::comes(&dawai, &place);
    for folder in folders {
        list.reads(folder);
    }
    let other = Dawai::keeps(&place, "other", &["--song", "Album/Rain.dawai"]);
    fs::write(place.at("Album/Snow.dawai/song.jsonl"), "nonsense").unwrap();
    fs::remove_dir_all(place.at("Album/Hail.dawai")).unwrap();
    fs::rename(place.at("Gone"), place.at("Away")).unwrap();
    symlink(place.at("Away"), place.at("Gone")).unwrap();
    for (name, says) in [
        ("Album/Rain", "“Rain” is open in another dawai"),
        ("Album/Snow", "“Snow” is damaged"),
        ("Album/Hail", "“Hail” can't be found"),
        ("Gone/Mist", "“Mist” can't be found"),
    ] {
        let said = fern.refused(goes("open", name));
        assert!(said.contains(says), "{said}");
    }
    for name in ["Album/Hail", "Gone/Mist"] {
        fern.refused(renames(name, "Fog"));
    }
    fern.refused(goes("new", "Gone/Fog"));
    assert_eq!(names(place.at("Away")), ["Mist.dawai"]);

    // A name that the list cuts short can be passed back as it stands.
    let all = fern.list();
    let cut = all.iter().find(|one| one.contains("Long Long"));
    let cut = cut.expect("it's there");
    assert!(cut.ends_with('…'), "{cut}");
    fern.does(goes("open", cut));
    // Beside the open one Hail is gone, because that folder is looked in itself.
    assert!(!fern.list().contains(&"Album/Hail".to_string()));
    drop(other);
}
