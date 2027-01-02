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

/// The open one has a name that its folder gets later, and in Finder another got it first.
#[test]
fn one_that_has_the_open_ones_name_can_be_opened() {
    let mut songs = all(&["Rain", "Rain"]);
    songs[0].is_open = true;
    assert!(!named(&songs, "Rain").unwrap().is_open);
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
