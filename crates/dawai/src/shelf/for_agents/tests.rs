use super::*;
use crate::folder;
use crate::library::tests::Place;
use crate::owner::Back;
use crate::shelf::Shelf;
use song::Song;
use song::saving;

/// A folder that a disk has hung on since long ago.
fn hangs(folder: &Path) {
    let since = Instant::now().checked_sub(WAITS * 2).unwrap();
    lock(&LOOKS).insert(folder.into(), since);
}

/// The list is what an agent has to go to another song with, such as when the open one's disk is gone.
#[test]
fn a_disk_that_hangs_is_told_and_the_rest_is_listed() {
    let place = Place::new();
    let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
    let [_, hail] = ["Rain", "Tape/Hail"].map(|name| {
        fs::create_dir_all(at(name).parent().unwrap()).unwrap();
        let made = saving::make_from(&at(name), Song::new(translator::nodes())).unwrap();
        made.saver.close(&made.song).unwrap();
        made.place
    });
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    let shelf = Shelf::new(Some(place.sounds()), hail, &own, 0);
    let songs = ForAgents::new(
        shelf.there("Hail"),
        None,
        (&song::Who::new("a1"), "Fern"),
        (Back::to_nobody(), 0),
    );
    let names = || {
        let (all, missing) = songs.finds();
        let names: Vec<String> = all.into_iter().map(|one| one.name).collect();
        (names, missing)
    };
    let both = ["Rain", "Tape/Hail"].map(String::from).to_vec();
    assert_eq!(names(), (both, vec![]));

    let hung = |folder: &str| Missing {
        folder: folder.into(),
        is: FolderIs::NotAnswering,
        is_looked_in: true,
    };
    let tape = place.sounds().join("Tape");
    hangs(&tape);
    let (all, missing) = names();
    assert_eq!((all.len(), missing), (2, vec![hung("Tape")]));
    lock(&LOOKS).remove(&tape);
    hangs(&place.sounds());
    let (all, missing) = names();
    assert_eq!(all, ["Tape/Hail"]);
    assert_eq!(missing, [hung("Sounds")]);
    lock(&LOOKS).remove(&place.sounds());
    assert_eq!(names().0.len(), 2);

    // One that's gone isn't the same as an empty one.
    fs::rename(&tape, place.sounds().join("Away")).unwrap();
    let gone = Missing {
        is: FolderIs::Gone,
        ..hung("Tape")
    };
    assert_eq!(
        names(),
        (["Rain", "Tape/Hail"].map(String::from).to_vec(), vec![gone])
    );
}

/// Somebody has just moved the open song in Finder, and dawai hasn't saved or read anything since.
#[test]
fn a_new_song_goes_beside_the_open_one_where_that_is_now() {
    let place = Place::new();
    let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
    let open = saving::make_from(&at("Rain"), Song::new(translator::nodes())).unwrap();
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
    shelf.keeps_up(Arc::default());
    let songs = ForAgents::new(
        shelf.there("Rain"),
        None,
        (&song::Who::new("a1"), "Fern"),
        (Back::to_nobody(), 0),
    );
    for folder in ["Album", "Tape", ".Trash"] {
        fs::create_dir(place.sounds().join(folder)).unwrap();
    }

    fs::rename(at("Rain"), at("Album/Rain")).unwrap();
    let called = songs.may_make("Fog", &[]);
    assert!(matches!(called, Ok(name) if name == "Album/Fog"));
    fs::rename(at("Album/Rain"), at("Tape/Rain")).unwrap();
    assert!(songs.makes("Fog").is_ok());
    assert!(at("Tape/Fog").is_dir() && !at("Album/Fog").exists() && !at("Fog").exists());
    let all = songs.finds().0.into_iter().map(|one| one.name);
    assert_eq!(all.collect::<Vec<_>>(), ["Tape/Fog", "Tape/Rain"]);

    // A disk that hangs only refuses this. It's told at once if it has hung since before.
    let tape = place.sounds().join("Tape");
    hangs(&tape);
    let no = songs.may_make("Mist", &[]).map(drop);
    let says = "the disk that the open song is on isn't answering";
    assert!(matches!(no, Err(No::Cant(cant)) if cant.why == says));
    lock(&LOOKS).remove(&tape);

    // In the Bin it's nowhere.
    fs::rename(at("Tape/Rain"), at(".Trash/Rain")).unwrap();
    for name in ["Mist", "Tape/Mist"] {
        for no in [
            songs.may_make(name, &[]).map(drop),
            songs.makes(name).map(drop),
        ] {
            let why = match no {
                Err(No::Cant(cant)) => cant.why,
                _ => panic!("{name} is made"),
            };
            assert_eq!(why, "the song's folder isn't in “Tape” any more");
        }
    }
    for folder in ["Mist", "Album/Mist", "Tape/Mist", ".Trash/Mist"] {
        assert!(!at(folder).exists(), "{folder}");
    }
}
