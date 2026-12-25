//! Sound that goes round through a Delay, in what `edit` says of it.
use super::*;

/// The bass goes through a Delay and then a Filter.
fn with_a_way() -> Pretend {
    let mut desk = desk();
    desk.does(json!([
        {"add": "node", "is": "delay", "name": "Echo", "to": "bass"},
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass"},
    ]));
    desk
}

fn last_line(says: &str) -> String {
    says.lines().last().unwrap().trim().to_string()
}

#[test]
fn closing_a_way_round_says_how_it_goes_and_how_often() {
    let mut desk = with_a_way();
    let back = json!([{"connect": "bass/tone", "to": "bass/echo"}]);
    let says = desk.does(back.clone());
    assert!(
        says.contains("The sound now feeds back: Echo > Tone > Echo, once every 4 ms"),
        "{says}"
    );
    // `look` ends the line where it has been.
    assert!(says.contains("back to Echo"), "{says}");
}

#[test]
fn what_is_late_on_the_way_can_make_it_longer_than_the_delay() {
    for (time, line) in [
        ("4 ms", "once every 4 ms"),
        (
            "1 ms",
            "once every 4 ms. It can't be 1 ms, because Lid is 3 ms late",
        ),
    ] {
        let mut desk = with_a_way();
        let says = desk.does(json!([
            {"add": "node", "is": "limiter", "name": "Lid", "to": "bass"},
            {"set": "bass/echo.time", "to": time},
            {"connect": "bass/lid", "to": "bass/echo"},
        ]));
        let line = format!("The sound now feeds back: Echo > Tone > Lid > Echo, {line}");
        assert!(says.lines().any(|one| one.trim() == line), "{says}");
    }
}

#[test]
fn a_way_round_through_a_delay_that_is_off_waits_for_it() {
    let mut desk = with_a_way();
    let says = desk.does(json!([
        {"set": "bass/echo.on", "to": "off"},
        {"connect": "bass/tone", "to": "bass/echo"},
    ]));
    let line = "Echo is off, so it doesn't feed back yet: Echo > Tone > Echo";
    assert_eq!(last_line(&says), line, "{says}");
    let says = desk.does(json!([{"set": "bass/echo.on", "to": "on"}]));
    let line = "The sound now feeds back: Echo > Tone > Echo, once every 4 ms";
    assert_eq!(last_line(&says), line, "{says}");
    // It's only news when it begins.
    let says = desk.does(json!([{"set": "bass/echo.time", "to": "20 ms"}]));
    assert!(!says.contains("feeds back"), "{says}");
}

#[test]
fn a_way_round_without_a_delay_is_refused_with_the_way_out() {
    let mut desk = desk();
    let steps = json!([
        {"add": "node", "is": "filter", "name": "One", "to": "bass"},
        {"add": "node", "is": "filter", "name": "Two", "to": "bass"},
        {"connect": "bass/two", "to": "bass/one"},
    ]);
    assert_eq!(
        desk.refuses(steps),
        "This would feed back into itself: Bass/Two > Bass/One > Bass/Two. Put a Delay on the way round, or leave out one of \
         these connections. Nothing was changed."
    );
}

/// The song is played from a few seconds before the bars that are heard, and what goes round can be from before that.
#[test]
fn hearing_later_bars_says_what_feeds_back() {
    let mut desk = with_a_way();
    let says = |desk: &Pretend, from, heard: &[Id], all| {
        let records = desk.song.made.song().records();
        crate::feeds_back::heard_from_later(records, heard, from, 17, all)
    };
    assert_eq!(says(&desk, 30.0, &[], true), "");
    desk.does(json!([{"connect": "bass/tone", "to": "bass/echo"}]));
    let bass = desk.song.bass;
    let line = "\n\nBass feeds back, so this can differ from the whole song: it was started a few seconds before bar 17.";
    assert_eq!(says(&desk, 30.0, &[], true), line);
    assert_eq!(says(&desk, 30.0, &[bass], false), line);
    assert_eq!(says(&desk, 30.0, &[desk.song.row], false), "");
    assert_eq!(says(&desk, 3.0, &[bass], true), "");
}
