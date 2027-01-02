use super::*;

const MINUTE: i64 = 60_000;

fn one(number: u64, name: Option<&str>, minutes_ago: i64) -> One {
    One {
        number,
        name: name.map(String::from),
        date: Some(-minutes_ago * MINUTE),
        who: Some("Moss".into()),
        cant: None,
    }
}

#[test]
fn a_name_is_found_whatever_its_capitals_and_digits_are_a_number() {
    let all = [(4, "Warm bass"), (3, "Before the drop"), (2, "warm BASS")];
    assert_eq!(of_that_name(all.into_iter(), "before THE drop"), Ok(3));
    let said = |typed| {
        of_that_name(all.into_iter(), typed)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        said("Warm Bass"),
        "Versions 4 and 2 are called \"Warm Bass\". Pass the number of the one you mean. {\"do\": \"open version\"} without `name` lists them, with who made each and when."
    );
    assert_eq!(
        said("Louder"),
        "This song has no version \"Louder\". {\"do\": \"open version\"} without `name` lists them."
    );
    assert!(is_a_number("2024") && !is_a_number("2 b") && !is_a_number("-2"));
}

#[test]
fn the_list_says_who_when_and_which_it_is_on() {
    let mut all = vec![
        one(4, Some("Warm bass"), 0),
        one(3, None, 1),
        one(2, None, 150),
        one(1, Some("First"), 3_000),
    ];
    all[2].cant = Some(CantUse::Damaged);
    let said = list(&all, Some((3, true)), 0);
    assert_eq!(
        said,
        "Versions of this song, newest first:\n\
        4 \"Warm bass\", just now, by Moss\n\
        3, 1 minute ago, by Moss (the song is on it, changed since)\n\
        2, 2 hours ago, by Moss (damaged, can't be opened)\n\
        1 \"First\", 2 days ago, by Moss"
    );
    assert_eq!(
        list(&[], None, 0),
        "This song has no versions yet. {\"do\": \"version\"} makes one."
    );
}

#[test]
fn a_long_list_fits_in_a_reply_and_says_how_many_more_there_are() {
    let all =
        |name: Option<&str>| -> Vec<One> { (1..=130).rev().map(|n| one(n, name, 1)).collect() };
    let said = list(&all(None), Some((7, false)), 0);
    assert!(said.contains("\n31, 1 minute ago"), "{said}");
    let end = "\nAnd 30 older. Those open by their number too.\nThe song is on 7, one of those.";
    assert!(said.ends_with(end), "{said}");

    let long = "é".repeat(80);
    let said = list(&all(Some(&long)), Some((130, false)), 0);
    assert!(
        said.chars().count() < crate::MOST,
        "{}",
        said.chars().count()
    );
    assert!(said.contains(" older. Those open by their number too."));
    assert!(!said.contains("one of those"), "{said}");
}

#[test]
fn what_cant_be_opened_says_why() {
    let read = |why| cant_read(2, why).to_string();
    for (said, says) in [
        (read(CantVersion::NotThere), "This song has no version 2. "),
        (
            read(CantVersion::Cant(CantUse::Damaged)),
            "Version 2 can't be opened: its file is damaged. The song is as it was. Open another one: ",
        ),
        (
            read(CantVersion::Cant(CantUse::Newer)),
            "Version 2 can't be opened: it's from a newer dawai. The song is as it was. ",
        ),
        (
            cant_keep(CantVersion::DiskFull).to_string(),
            "No version was opened, because the song as it is now couldn't be kept in one first: the disk is full. The song is as it was. Tell the person: they need to make room.",
        ),
        (
            same_already(2, Some("Warm bass")),
            "The song is the same as version 2, \"Warm bass\", already, so nothing was opened.",
        ),
    ] {
        assert!(said.starts_with(says), "{said}");
    }
}
