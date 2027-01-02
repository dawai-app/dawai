use super::*;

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
fn a_new_name_is_one_that_no_other_song_has() {
    let others = ["Rain", "Snow"];
    for taken in ["Rain", "rAIN", "snow"] {
        let no = check_new_name(taken, others);
        assert_eq!(no, Err(No::Taken(taken.into())));
    }
    assert_eq!(check_new_name("Rain copy", others), Ok(()));
    assert_eq!(check_new_name(" ", others), Err(No::NoName));
    assert!(matches!(check_new_name("a/b", others), Err(No::Name(_))));
}

/// As an agent's list has them: the number of each, its folder and its name.
fn in_folders(songs: &[(u64, &str, &str)]) -> Vec<Listed> {
    let each = songs.iter().map(|(number, folder, name)| {
        let alike = songs.iter().filter(|one| (one.1, one.2) == (folder, name));
        Listed {
            name: match (*folder, alike.count()) {
                ("songs", _) => name.to_string(),
                (_, 1) => format!("{folder}/{name}"),
                _ => format!("{folder}/{name} (song {number})"),
            },
            at: PathBuf::new(),
            is_open: false,
            known_as: Some(KnownAs {
                number: *number,
                alone: name.to_string(),
                folder: folder.to_string(),
                is_recent: false,
            }),
        }
    });
    each.collect()
}

#[test]
fn a_song_in_a_folder_is_found_by_whatever_an_agent_read_or_was_told() {
    let songs = in_folders(&[
        (1, "songs", "Rain"),
        (2, "Album", "Rain"),
        (3, "Album", "Snow"),
        (4, "Tape", "Hail"),
        (5, "Tape", "Hail"),
        (6, "Tape", "Mist"),
        (7, "Album", "mist"),
    ]);
    let finds = |name: &str| {
        let number = |one: &Listed| one.known_as.as_ref().unwrap().number;
        named(&songs, name, &[]).map(|(one, others)| {
            let others: Vec<u64> = others.into_iter().map(number).collect();
            (number(one), others)
        })
    };
    for one in &songs {
        let number = one.known_as.as_ref().unwrap().number;
        assert_eq!(finds(&one.name).unwrap().0, number, "{}", one.name);
    }
    for (name, is, also) in [
        ("Rain", 1, vec![2]),
        ("rain", 1, vec![2]),
        ("Rain (song 1)", 1, vec![]),
        ("songs/Rain", 1, vec![]),
        ("album/RAIN", 2, vec![]),
        ("Snow", 3, vec![]),
        ("Hail (song 5)", 5, vec![]),
        ("Mist", 6, vec![7]),
        ("Album/Snow\u{200b} ", 3, vec![]),
    ] {
        assert_eq!(finds(name), Ok((is, also)), "{name}");
    }
    for name in ["Hail", "Tape/Hail"] {
        let both = ["Tape/Hail (song 4)", "Tape/Hail (song 5)"];
        assert_eq!(finds(name), Err(No::Several(both.map(String::from).into())));
    }
    let both = finds("MIST").unwrap_err().for_agents().wrong;
    assert!(both.contains("\"Tape/Mist\" and \"Album/mist\""), "{both}");
    for name in ["Storm", "Snow (song 2)", "songs/Snow", "/Snow", ""] {
        assert!(matches!(finds(name), Err(No::NoSong(..))), "{name}");
    }
}

#[test]
fn whats_missing_is_told_and_what_the_person_can_do() {
    use crate::FolderIs::{NotAnswering, NotRead};
    let missing = |folder: &str, is| Missing {
        folder: folder.into(),
        is,
        is_looked_in: false,
    };
    let few = [missing("Music", NotRead), missing("Tape", NotAnswering)];
    let no = No::NoSong("Rain".into(), few.into()).for_agents();
    let said = "There's no song called \"Rain\". \"Music\" isn't read yet, so songs in it may be missing. Only the person \
                can have it read: by opening it under Folders in the browser of dawai's window. Songs in \"Tape\" may be \
                missing: its disk isn't answering. {\"do\": \"list\"} has the names of all others.";
    assert_eq!(no.to_string(), said);
    let gone = Missing {
        is_looked_in: true,
        ..missing("Tape", crate::FolderIs::Gone)
    };
    let says = "Songs in \"Tape\" may be missing: it isn't there now";
    assert_eq!(missing_lines(&[gone]), [says]);
    let long = "é".repeat(200);
    let many: Vec<Missing> = [NotRead, NotAnswering]
        .into_iter()
        .flat_map(|is| (0..50).map(move |_| is))
        .map(|is| missing(&long, is))
        .collect();
    let lines = missing_lines(&many);
    assert!(
        lines[0].contains(" and 47 more aren't read yet"),
        "{lines:?}"
    );
    assert!(lines.concat().chars().count() < 1_500);
}

/// The open one has a name that its folder gets later, and in Finder another got it first.
#[test]
fn one_that_has_the_open_ones_name_can_be_opened() {
    let mut songs = all(&["Rain", "Rain"]);
    songs[0].is_open = true;
    assert!(!named(&songs, "Rain", &[]).unwrap().0.is_open);
}

#[test]
fn capitals_only_matter_between_two() {
    let songs = all(&["Rain", "rain", "Snow"]);
    let at = |name: &str| named(&songs, name, &[]).map(|(one, _)| one.name.as_str());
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
            because: None,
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

/// Tells which thread let go of it.
struct Held(std::sync::mpsc::Sender<std::thread::ThreadId>);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.send(std::thread::current().id());
    }
}

/// Its turns are refused before they begin, on another thread, as the song's is.
struct Refused;

impl Asks for Refused {
    fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        std::thread::spawn(move || drop(run)).join().unwrap();
        Err(Refusal::new("That took too long", ""))
    }

    fn goes_on(&self) -> Result<(), Refusal> {
        Ok(())
    }

    fn until(&self) -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    fn may(_: &Call) -> Result<Vec<String>, Refusal> {
        Ok(vec![])
    }
}

/// It waits for the disk, which would hold up everyone's edits and every window.
#[test]
fn a_song_that_came_too_late_isnt_closed_on_the_songs_thread() {
    let (tell, told) = std::sync::mpsc::channel();
    let other = Other {
        notes: vec![],
        made_after: None,
        song: Box::new(Held(tell)),
    };
    assert!(swap(&Refused, other, Which::Open).is_err());
    let here = std::thread::current().id();
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [here]);
}
