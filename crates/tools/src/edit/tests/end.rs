//! The song's end: set, read and taken away, and what's said of clips after it.
use super::*;

const ONE: &str = "It's after the song's end, so it isn't heard";

#[test]
fn it_is_set_read_and_taken_away() {
    let mut desk = desk();
    let head = |desk: &mut Pretend| desk.call(look, json!({})).unwrap();
    let last = "Its last clip ends at 9|1";
    let says = head(&mut desk);
    assert!(says.contains(last) && !says.contains("Its end"), "{says}");
    for (end, says) in [
        ("65|1", "Its end is set at 65|1. "),
        (
            "5|1",
            "Its end is set at 5|1, and nothing on the timeline is heard after that. ",
        ),
    ] {
        desk.does(json!([{"set": {"song.end": end}}]));
        let head = head(&mut desk);
        assert!(head.contains(&format!("{says}{last}")), "{head}");
    }
    let says = desk.look("song");
    assert!(says.contains("with its end set at 5|1"), "{says}");
    let no = desk.refuses(json!([{"set": {"song.end": "1|1"}}]));
    assert!(no.contains("It has to be after the song's start"), "{no}");
    desk.does(json!([{"set": {"song.end": "none"}}]));
    let says = head(&mut desk);
    assert!(says.contains(last) && !says.contains("Its end"), "{says}");
}

#[test]
fn who_puts_a_clip_after_it_is_told() {
    let mut desk = desk();
    desk.does(json!([{"set": {"song.end": "9|1"}}]));
    let clip = |name: &str, at: &str| json!({"add": "clip", "to": "pads", "name": name, "at": at, "loop": "1 bar", "notes": "1|1 C3 1"});
    let says = desk.does(json!([clip("Last", "8|1")]));
    assert!(!says.contains("song's end"), "{says}");
    let says = desk.does(json!([clip("Late", "9|1")]));
    assert!(says.contains(&format!("Pads/Late: {ONE}")), "{says}");
    let says = desk.does(json!([clip("One", "11|1"), clip("Two", "12|1")]));
    assert!(
        says.contains("Pads/One and Pads/Two are after the song's end, so they aren't heard"),
        "{says}"
    );
    let says = desk.does(json!([{"set": {"pads/last.at": "14|1"}}]));
    assert!(says.contains(&format!("Pads/Last: {ONE}")), "{says}");
    let says = desk.does(json!([{"set": {"pads/last.at": "8|1"}}]));
    assert!(!says.contains("song's end"), "{says}");
    // What only went along with bars was after it before too.
    let says = desk.does(json!([{"add": "bars", "at": "3|1", "for": "1 bar"}]));
    assert!(!says.contains("song's end"), "{says}");
    let end = desk.song.made.song().records().set_end();
    assert_eq!(end, Some(time::Ticks::from_quarters(36.0)));
}
