//! A macro that's connected to the tempo.
use super::*;

#[test]
fn a_macro_is_connected_to_the_tempo_and_taken_off() {
    let mut desk = desk();
    let on = |by: &str| json!([{"connect": "energy", "to": "song.tempo", "by": by}]);
    let says = desk.does(on("-20 bpm"));
    let line =
        "Connected Energy to song.tempo, -20 bpm at full. The tempo follows when it's next turned";
    assert_eq!(says, line);
    let text = no_ids(&desk.look("macros"));
    let line = "moves Bass/Filter.cutoff +12 st, song.tempo -20 bpm";
    assert!(text.contains(line), "{text}");
    let said = desk.call(edit, json!({"steps": on("-20")})).unwrap();
    let line = "Energy was already connected to song.tempo like that";
    assert!(said.contains(line), "{said}");

    // What moves it by itself doesn't move the tempo, and that's said.
    desk.does(json!([{"curve": "energy", "are": "1|1 0 %\n5|1 100 %"}]));
    let says = desk.does(on("+7.5 bpm"));
    let line = "Energy moves song.tempo +7.5 bpm at full. It was -20 bpm. Only a turn or a ramp of it moves the tempo, and its automation doesn't";
    assert_eq!(says, line);

    // With nothing else to move, it still moves the tempo.
    let says = desk.does(json!([{"disconnect": "energy", "from": "bass/filter.cutoff"}]));
    assert!(!says.contains("moves nothing"), "{says}");
    let to = json!([{"connect": "energy", "to": "bass/filter.cutoff", "by": "+12 st"}]);
    desk.does(to);

    let off = json!([{"disconnect": "energy", "from": "song.tempo"}]);
    let says = desk.does(off.clone());
    assert_eq!(says, "Disconnected Energy from song.tempo");
    let no = desk.refuses(off);
    let wrong = "Energy isn't connected to song.tempo. It goes to Bass/Filter.cutoff.";
    assert!(no.starts_with(wrong), "{no}");
}

#[test]
fn only_a_macro_moves_the_tempo() {
    let mut desk = desk();
    let to = |from: &str, by: Json| json!([{"connect": from, "to": "song.tempo", "by": by}]);
    for from in ["bass", "bass/filter"] {
        let no = desk.refuses(to(from, json!("-20 bpm")));
        assert!(
            no.contains("can't move the tempo. Only a macro can, never an LFO"),
            "{no}"
        );
    }
    for (by, wrong) in [
        ("lots", "\"lots\" can't be how far the tempo moves"),
        ("-400 bpm", "\"-400 bpm\" is too far for the tempo"),
    ] {
        let no = desk.refuses(to("energy", json!(by)));
        assert!(no.starts_with(wrong), "{no}");
    }
}
