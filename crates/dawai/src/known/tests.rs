use super::*;

fn known() -> Known {
    Known {
        home: Some("/home".into()),
        songs: Some("/songs".into()),
        own: "/data".into(),
        all: Mutex::default(),
        kept: Mutex::new(None),
        hears: OnceLock::new(),
    }
}

fn names(known: &Known, open: usize) -> Vec<String> {
    let (songs, _) = known.recent(open, "Open");
    let each = songs.into_iter();
    each.map(|one| format!("{} {}", one.number, one.name))
        .collect()
}

#[test]
fn a_song_keeps_its_number_and_the_newest_ten_are_listed() {
    let known = known();
    for n in 0..12 {
        let at = format!("/songs/{n}.dawai");
        assert_eq!(known.opens(Path::new(&at), None), n);
    }
    // One that's found again takes the other's place.
    assert_eq!(known.opens(Path::new("/album/5.dawai"), Some(5)), 12);
    assert_eq!(known.opens(Path::new("/songs/3.dawai"), None), 3);
    let now = [
        "4 Open", "13 5", "12 11", "11 10", "10 9", "9 8", "8 7", "7 6", "5 4", "3 2",
    ];
    assert_eq!(names(&known, 3), now);
    let text = known.all().text();
    let again = All::read(text.as_bytes(), Path::new("/home")).unwrap();
    assert_eq!(again.text(), text);
    assert_eq!(again.newest.len(), MOST);
}

#[test]
fn one_that_moves_to_where_another_was_is_still_itself() {
    let known = known();
    let rain = Path::new("/songs/Rain.dawai");
    let snow = Path::new("/songs/Snow.dawai");
    known.opens(rain, None);
    known.opens(snow, None);
    known.moved(snow, rain);
    assert_eq!(names(&known, 7), ["2 Rain"]);
    let is_gone = |number| known.song(number).unwrap().1.is_gone;
    assert!(is_gone(1) && !is_gone(2));
    // And what's there from then on is the one that moved.
    assert_eq!(known.opens(rain, None), 1);
}

#[test]
fn agents_can_tell_two_of_one_name_apart_without_a_path() {
    let known = known();
    for at in [
        "/songs/Rain.dawai",
        "/a/Album/Rain.dawai",
        "/b/Album/Rain.dawai",
        "/b/Album/Hail.dawai",
    ] {
        known.opens(Path::new(at), None);
    }
    let called = |place| known.called(place, 9, "");
    assert_eq!(called(0), "Rain");
    assert_eq!(called(1), "Album/Rain (song 2)");
    assert_eq!(called(2), "Album/Rain (song 3)");
    assert_eq!(called(3), "Album/Hail");
    assert_eq!(known.called(3, 3, "Snow"), "Album/Snow");
}

#[test]
fn what_makes_no_sense_isnt_a_list() {
    let read = |text: &str| All::read(text.as_bytes(), Path::new("/home"));
    for wrong in [
        "nonsense",
        "{}",
        r#"{"songs": ["Rain.dawai"]}"#,
        r#"{"songs": [], "save_in": 3}"#,
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
    assert!(read(r#"{"songs": []}"#).is_ok());
}

#[test]
fn agents_hear_no_more_of_one_in_the_bin() {
    let known = known();
    let [rain, snow] = ["rain", "snow"].map(|name| PathBuf::from(format!("/album/{name}.dawai")));
    let both = known.numbers([rain, snow.clone()]);
    let names = || {
        let listed = known.listed(&both, usize::MAX, "").into_iter();
        listed.map(|one| one.name).collect::<Vec<_>>()
    };
    assert_eq!(names(), ["album/rain", "album/snow"]);
    known.binned(1, &snow);
    assert_eq!(names(), ["album/rain"]);
    // It may be told that this one was open before.
    assert_eq!(known.called(1, usize::MAX, ""), "album/snow");
}
