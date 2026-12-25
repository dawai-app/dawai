//! A `curve` with `bars`: new points for some bars, and nothing changed outside them.
use super::*;

const CUTOFF: &str = "bass/filter.cutoff";

/// The points as `look` shows them, one a line.
fn shown(desk: &mut Desk) -> Vec<String> {
    let all = desk.call("Juniper", look, json!({"at": [CUTOFF]}));
    let all = all.unwrap().replace('\u{a0}', " ");
    let points = all.lines().filter(|line| line.contains('|'));
    let points = points.filter(|line| line.ends_with(" line") || line.ends_with(" hold"));
    points.map(str::to_string).collect()
}

fn part(bars: &str, are: &str) -> Json {
    json!({"curve": CUTOFF, "bars": bars, "are": are})
}

/// Its line in the song at the start of a bar, from the points `look` shows: what's there, or what the line is between.
fn at_bar(points: &[String], bar: u32) -> String {
    let number = |line: &str| line.split('|').next().unwrap().parse::<u32>().unwrap();
    let before = points.iter().rfind(|line| number(line) < bar);
    let after = points.iter().find(|line| number(line) >= bar);
    format!("{before:?} {after:?}")
}

#[test]
fn some_bars_are_written_and_the_rest_stays() {
    let mut desk = Desk::new();
    desk.does(bass());
    let whole = "1|1 400 Hz hold\n9|1 500 Hz hold\n20|1 2 kHz hold\n33|1 900 Hz hold";
    desk.does(json!([{"curve": CUTOFF, "are": whole}]));
    let before = shown(&mut desk);
    let says = desk.does(json!([part("17-24", "17|1 500 Hz\n25|1 3 kHz")]));
    assert_eq!(
        says,
        "Bass/Filter.cutoff in the song, bars 17-24: 1 point → 2. Just before, it's 500 Hz, and at 25|1 it goes on from 2 kHz, as before"
    );
    let after = shown(&mut desk);
    // Every point outside is still there.
    for line in before.iter().filter(|line| !line.starts_with("20|")) {
        assert!(after.contains(line), "{line}: {after:?}");
    }
    assert!(after.contains(&"25|1 2 kHz hold".to_string()), "{after:?}");
    assert_eq!(at_bar(&before, 9), at_bar(&after, 9));
    // What `look` shows writes back and changes nothing: all of it, and only those bars.
    let records = desk.records().clone();
    desk.does(json!([{"curve": CUTOFF, "are": after.join("\n")}]));
    assert!(records == *desk.records());
    let in_them = after.iter().filter(|line| {
        let bar: u32 = line.split('|').next().unwrap().parse().unwrap();
        (17..=24).contains(&bar)
    });
    let in_them: Vec<&str> = in_them.map(String::as_str).collect();
    let says = desk.does(json!([part("17-24", &in_them.join("\n"))]));
    assert_eq!(
        says,
        "Bass/Filter.cutoff had just those points in bars 17-24 already"
    );
    assert!(records == *desk.records());
    // Empty: what's right before goes on through them.
    let says = desk.does(json!([part("17-24", "")]));
    assert!(
        says.starts_with("Bass/Filter.cutoff in the song, bars 17-24: "),
        "{says}"
    );
    assert!(
        says.ends_with(
            " → 0. Just before, it's 500 Hz, and at 25|1 it goes on from 2 kHz, as before"
        ),
        "{says}"
    );
    assert!(!shown(&mut desk).iter().any(|line| line.starts_with("17|")));
}

#[test]
fn with_no_curve_before_the_reply_says_what_holds_outside() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(json!([part("1-8", "")]));
    assert_eq!(
        says,
        "Bass/Filter.cutoff had no curve in the song already. It's 300 Hz"
    );
    // Two steps for different bars in one edit both count. The first reply is about a curve the second drew on too.
    let says = desk.does(json!([
        part("1-4", "1|1 400 Hz\n3|1 1 kHz"),
        part("9-12", "9|1 2 kHz"),
    ]));
    assert_eq!(
        says,
        "Bass/Filter.cutoff in the song, bars 1-4: 0 points → 2. At 5|1 it goes on from 300 Hz, as before. It had no curve before, so wherever you drew nothing the curve now keeps it at 300 Hz, whatever you set\nBass/Filter.cutoff in the song, bars 9-12: 0 points → 1. Just before, it's 300 Hz, and at 13|1 it goes on from 300 Hz, as before"
    );
    let points = shown(&mut desk);
    for line in ["1|1 400 Hz line", "9|1 2 kHz hold"] {
        assert!(points.contains(&line.to_string()), "{points:?}");
    }
}

#[test]
fn a_clips_bars_are_its_own() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"curve": CUTOFF, "are": "1|1 900 Hz"}]));
    let says = desk.does(json!([
        {"curve": CUTOFF, "in": "bass/line", "bars": "2-3", "are": "2|1 500 Hz\n3|1 1 kHz\n4|1 3 kHz"}
    ]));
    assert_eq!(
        says,
        "Bass/Filter.cutoff in Bass/Line, bars 2-3: 0 points → 3. Just before, it's 300 Hz, and at 4|1 it goes on from 300 Hz, as before. It had no curve before, so wherever you drew nothing the curve now keeps it at 300 Hz, whatever you set. 1 of them is after its loop ends. While Bass/Line plays, this is heard instead of the curve in the song"
    );
    let no = desk.refuses(json!([
        {"curve": CUTOFF, "in": "bass/line", "bars": "2", "are": "3|2 1 kHz"}
    ]));
    assert_eq!(
        no,
        "\"3|2 1 kHz\" isn't in bar 2. Bars count from the clip's start. Change \"bars\", or leave it out to write the whole curve. Nothing was changed."
    );
}

#[test]
fn a_point_outside_the_bars_is_refused() {
    let mut desk = Desk::new();
    desk.does(bass());
    for (bars, are, says) in [
        (
            "17-24",
            "17|1 500 Hz\n26|1 3 kHz",
            "\"26|1 3 kHz\" isn't in bars 17-24. Change \"bars\", or leave it out to write the whole curve",
        ),
        (
            "17-24",
            "16|4 500 Hz",
            "\"16|4 500 Hz\" isn't in bars 17-24",
        ),
        ("17-", "17|1 500 Hz", "\"17-\" isn't a stretch of bars"),
    ] {
        let no = desk.refuses(json!([part(bars, are)]));
        assert!(no.starts_with(says), "{no}");
    }
}
