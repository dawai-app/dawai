use super::*;

fn all(names: &[&str]) -> Vec<Listed> {
    let each = names.iter().map(|name| Listed {
        name: name.to_string(),
        at: PathBuf::from(name),
        is_open: false,
    });
    each.collect()
}

#[test]
fn a_name_makes_one_file_in_one_folder() {
    for right in [
        "Rain",
        "Rain 2",
        "Drum & bass, 174",
        "Über.leben",
        &"é".repeat(80),
    ] {
        assert_eq!(check_name(right), Ok(()), "{right:?}");
    }
    let long = "a".repeat(81);
    let bytes = "🎵".repeat(51);
    for wrong in [
        "", "  ", ".", "..", "a/b", "a\\b", "a:b", ".a", "a.", " a", "a ", "a\tb", "a\0", &long,
        &bytes,
    ] {
        assert!(check_name(wrong).is_err(), "{wrong:?}");
    }
}

#[test]
fn capitals_only_matter_between_two() {
    let songs = all(&["Rain", "rain", "Snow"]);
    let at = |name: &str| named(&songs, name).map(|one| one.name.as_str());
    assert_eq!(at("rain"), Ok("rain"));
    assert_eq!(at("SNOW"), Ok("Snow"));
    assert!(
        at("RAIN")
            .unwrap_err()
            .wrong
            .contains("\"Rain\" and \"rain\"")
    );
    assert!(at("Hail").is_err());
}

#[test]
fn the_open_song_is_always_in_the_list() {
    let names: Vec<String> = (0..200).map(|n| format!("Song {n}")).collect();
    let mut songs = all(&names.iter().map(String::as_str).collect::<Vec<_>>());
    songs[199].is_open = true;
    let said = in_lines(&songs);
    assert!(said.contains("\nSong 199 (open)\nAnd 49 more. "), "{said}");
    assert!(said.len() < crate::MOST);
}
