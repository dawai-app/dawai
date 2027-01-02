use std::path::PathBuf;

use super::*;
use crate::{FolderIs, KnownAs};

fn all(names: &[&str]) -> Vec<Listed> {
    let each = names.iter().map(|name| Listed {
        name: name.to_string(),
        at: PathBuf::from(name),
        is_open: false,
        known_as: None,
    });
    each.collect()
}

#[test]
fn the_open_song_is_always_in_the_list() {
    // Each as long as a name can be.
    let names: Vec<String> = (0..200).map(|n| format!("{n:é>80}")).collect();
    let mut songs = all(&names.iter().map(String::as_str).collect::<Vec<_>>());
    songs[199].is_open = true;
    let said = in_lines(&songs, &[]);
    assert!(
        said.contains(&format!("\n{} (open)\nAnd 125 more. ", names[199])),
        "{said}"
    );
    assert!(said.chars().count() < crate::MOST);
    let few = in_lines(&all(&["Rain", "Snow"]), &[]);
    assert_eq!(few, "Songs:\nRain\nSnow");
}

/// They may be at the very end of a folder with hundreds.
#[test]
fn the_last_that_were_open_are_in_the_list_too() {
    let names: Vec<String> = (0..500).map(|n| format!("Album/{n:a>70}")).collect();
    let mut songs = all(&names.iter().map(String::as_str).collect::<Vec<_>>());
    for song in &mut songs[490..] {
        song.known_as = Some(KnownAs {
            number: 1,
            alone: "Rain".into(),
            folder: "Album".into(),
            is_recent: true,
        });
    }
    let missing = Missing {
        folder: "Tape".into(),
        is: FolderIs::NotRead,
        is_looked_in: false,
    };
    let said = in_lines(&songs, &[missing]);
    assert!(
        names[490..].iter().all(|name| said.contains(name)),
        "{said}"
    );
    assert!(said.contains(" more. `open` takes those"), "{said}");
    assert!(said.contains("\"Tape\" isn't read yet"), "{said}");
    assert!(said.chars().count() < crate::MOST);
}
