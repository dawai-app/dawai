use super::*;
use crate::folder;
use crate::library::tests::Place;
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
    for name in ["Rain", "Tape/Hail"] {
        fs::create_dir_all(at(name).parent().unwrap()).unwrap();
        let made = saving::make_from(&at(name), Song::new(translator::nodes())).unwrap();
        made.saver.close(&made.song).unwrap();
    }
    let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
    let shelf = Shelf::new(Some(place.sounds()), at("Tape/Hail"), &own, 0);
    let songs = ForAgents::new(shelf.there("Hail", None), None, "Fern");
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
