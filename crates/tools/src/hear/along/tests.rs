use super::*;
use crate::names::Names;
use crate::test_song::{Made, quarters, small};

/// Where bar `n` of 4/4 begins.
fn bar(n: i64) -> Ticks {
    Ticks::from_quarters(4.0 * (n - 1) as f64)
}

fn section(made: &mut Made, name: &str, at: f64) {
    made.make(Kind::Section, [("name", name.into()), ("at", quarters(at))]);
}

/// The lines for these bars, as if every stretch had been silent, and where the stretches end.
fn lines(made: &Made, tracks: &[(Id, &str)], first: i64, last: i64) -> (Vec<String>, Vec<Ticks>) {
    let records = made.song().records();
    let names = Names::new(records);
    let cut = stretches(
        records,
        names.bars(),
        tracks,
        false,
        (bar(first), bar(last + 1)),
        (first, last),
    );
    let ends = cut.ends();
    let mut silent = Meter::new(48_000).unwrap();
    silent.add(&[[0.0; 2]; 100]);
    let silent = Measured {
        numbers: silent.finish(),
        is_short: false,
    };
    let said = says(&cut, &vec![silent; ends.len()]);
    let said = said.strip_prefix("\n\nAlong the bars:\n").unwrap_or(&said);
    (said.lines().map(String::from).collect(), ends)
}

#[test]
fn a_stretch_for_each_section_cut_at_the_bars_asked_for() {
    let mut song = small();
    // "Verse" is there already, at bar 5. "Hit" starts on the third beat of bar 9.
    section(&mut song.made, "Hit", 34.0);
    section(&mut song.made, "Outro", 48.0);
    let pads = (song.made.song().records().of(Kind::Track))
        .map(|(id, _)| id)
        .find(|id| song.made.song().records().name(*id) == Some("Pads"))
        .unwrap();
    let tracks = [(song.bass, "Bass"), (pads, "Pads")];
    let (said, ends) = lines(&song.made, &tracks, 2, 16);
    // The bass has one clip, over bars 1-8. The grid's clip doesn't count.
    assert_eq!(
        said,
        [
            "2-4: silent. Clips of Bass",
            "5-9, Verse: silent. Clips of Bass",
            "9|3-12, Hit: silent. No clips",
            "13-16, Outro: silent. No clips",
        ]
    );
    let off = Ticks::from_quarters(34.0);
    assert_eq!(ends, [bar(5), off, bar(13), bar(17)]);
    // The section the bars begin in names the first.
    let (said, _) = lines(&song.made, &tracks, 6, 10);
    assert_eq!(said[0], "6-9, Verse: silent. Clips of Bass");
    // One stretch says nothing, and nor do bars that end before the next section.
    for (first, last) in [(5, 8), (2, 4), (13, 20)] {
        assert_eq!(lines(&song.made, &tracks, first, last).1, []);
    }
}

#[test]
fn without_sections_it_is_every_8_bars_or_more_until_it_fits() {
    let made = Made::new();
    let (said, ends) = lines(&made, &[], 3, 21);
    assert_eq!(
        said,
        [
            "3-10: silent. No clips",
            "11-18: silent. No clips",
            "19-21: silent. No clips"
        ]
    );
    assert_eq!(ends, [bar(11), bar(19), bar(22)]);
    // 25 lines of 8 are one too many.
    assert_eq!(lines(&made, &[], 1, 192).0.len(), 24);
    let (said, _) = lines(&made, &[], 1, 193);
    assert_eq!((said.len(), &said[0][..5]), (13, "1-16:"));
    assert_eq!(lines(&made, &[], 1, 8).1, []);
}

#[test]
fn more_sections_than_fit_are_counted() {
    let mut made = Made::new();
    for n in 0..30 {
        section(&mut made, &format!("Part {}", n + 1), f64::from(n) * 32.0);
    }
    let (said, ends) = lines(&made, &[], 1, 240);
    assert_eq!(said.len(), 25);
    assert_eq!(said[23], "185-192, Part 24: silent. No clips");
    assert_eq!(
        said[24],
        "6 more sections don't fit here, from Part 25 at bar 193 on. Ask for those bars."
    );
    assert_eq!(ends.len(), 24);
    assert_eq!(ends[23], bar(193));
    let (said, _) = lines(&made, &[], 1, 200);
    assert_eq!(
        said[24],
        "1 more section doesn't fit here, from Part 25 at bar 193 on. Ask for those bars."
    );
}

#[test]
fn many_tracks_are_counted_and_all_of_them_said_in_a_word() {
    let names = |n: usize| (1..=n).map(|n| format!("T{n}")).collect::<Vec<_>>();
    assert_eq!(clips_of(names(2), Some(9)), "Clips of T1 and T2");
    assert_eq!(
        clips_of(names(6), Some(9)),
        "Clips of T1, T2, T3, T4, T5 and T6"
    );
    assert_eq!(
        clips_of(names(8), Some(9)),
        "Clips of T1, T2, T3 and 5 more"
    );
    assert_eq!(clips_of(names(8), Some(8)), "Clips of every track");
    assert_eq!(clips_of(names(1), Some(1)), "Clips of T1");
    // Those named in `what` are never every track.
    assert_eq!(clips_of(names(2), None), "Clips of T1 and T2");
    assert_eq!(clips_of(names(8), None), "Clips of T1, T2, T3 and 5 more");
}

#[test]
fn long_names_are_cut() {
    let mut song = small();
    let long = "a".repeat(200);
    section(&mut song.made, &long, 32.0);
    let (said, _) = lines(&song.made, &[(song.bass, &long)], 1, 16);
    let cut = format!("{}…", "a".repeat(39));
    assert_eq!(said[2], format!("9-16, {cut}: silent. No clips"));
    assert!(said[0].ends_with(&format!(" Clips of {cut}")), "{said:?}");
}
