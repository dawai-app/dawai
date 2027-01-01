use std::path::PathBuf;

use super::*;

fn all(names: &[&str]) -> Vec<Listed> {
    let each = names.iter().map(|name| Listed {
        name: name.to_string(),
        own: name.to_string(),
        at: PathBuf::from(name),
        is_open: false,
    });
    each.collect()
}

#[test]
fn the_open_song_is_always_in_the_list() {
    // Each as long as a name can be.
    let names: Vec<String> = (0..200).map(|n| format!("{n:é>80}")).collect();
    let mut songs = all(&names.iter().map(String::as_str).collect::<Vec<_>>());
    songs[199].is_open = true;
    let said = in_lines(&songs);
    assert!(
        said.contains(&format!("\n{} (open)\nAnd 125 more. ", names[199])),
        "{said}"
    );
    assert!(said.chars().count() < crate::MOST);
    let few = in_lines(&all(&["Rain", "Snow"]));
    assert_eq!(few, "Songs:\nRain\nSnow");
}
