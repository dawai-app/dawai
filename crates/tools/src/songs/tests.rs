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
    let both = at("RAIN").unwrap_err();
    assert!(both.for_a_person().contains("“Rain” and “rain”"));
    assert!(both.for_agents().wrong.contains("\"Rain\" and \"rain\""));
    assert!(at("Hail").is_err());
}

/// The words are the chief designer's (#1003).
#[test]
fn a_person_reads_only_whats_wrong() {
    let about = |name: &str| No::Name(check_name(name).unwrap_err());
    let cant = |why: &str, said: Option<&str>| {
        No::Cant(Cant {
            why: why.into(),
            said: said.map(String::from),
        })
    };
    let full = || No::NotSaved("the disk is full.".into());
    for (no, says) in [
        (No::NoName, "Give it a name."),
        (
            No::Taken("Rain 2".into()),
            "There's already a song called “Rain 2”.",
        ),
        (about("a/b"), "A name can't have /, \\ or : in it."),
        (
            full(),
            "This song can't be saved now, so it stays open. The disk is full.",
        ),
        (
            cant("line 3", Some("“Rain” is damaged.")),
            "“Rain” is damaged.",
        ),
        (
            cant("dawai was started with one song", None),
            "dawai was started with one song.",
        ),
        (
            No::OnlyMade {
                made: "Rain 2".into(),
                open: "First song".into(),
                no: Box::new(full()),
            },
            "“Rain 2” is made, but it isn't open. “First song” can't be saved now, so it stays open. The disk is full.",
        ),
    ] {
        assert_eq!(no.for_a_person(), says);
    }
}
