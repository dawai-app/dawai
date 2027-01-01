//! Loops, as an agent asks for them. A bar is two seconds, and the song is half a second into the first.
use super::*;

fn loops(what: Value) -> Value {
    json!({"do": [{"loop": what}]})
}

fn now(what: Value) -> Value {
    json!({"do": [{"loop": what}], "when": "now"})
}

impl Pretend {
    fn plays_to(&mut self, bars: f64) {
        self.song.made.stage.play_to((bars * 96_000.0) as i64);
    }

    fn ferns(&mut self, bars: (i64, i64), when: When) -> u64 {
        let ticks = |bar: i64| time::Ticks((bar - 1) * 3840);
        let loops = stage::Loops::These {
            from: ticks(bars.0),
            to: ticks(bars.1 + 1),
        };
        let title = self.stage().title_of(loops);
        let ask = Ask::agent(by("Fern")).at(when);
        self.cue(&title, vec![Act::Loop(loops)], ask)
            .unwrap()
            .number
    }

    fn hears(&mut self) -> String {
        let fields = Map::new();
        news(&mut Call {
            by: &who("me"),
            name: "Juniper",
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        })
    }

    fn goes_round(&self) -> bool {
        self.stage().looping().is_some_and(|now| now.is_on)
    }
}

/// What counts is where the song is when it lands.
#[test]
fn it_says_whether_the_song_jumps() {
    let mut song = playing();
    let said = song.cues(loops(json!("bars 2-3")));
    assert_eq!(
        after_number(&said),
        "lands at bar 2, in 1.5 s: loop bars 2-3. The song is in them then, so it doesn't jump."
    );
    song.plays_to(1.5);
    assert!(song.goes_round());
    let said = song.cues(loops(json!("bar 7")));
    assert_eq!(
        after_number(&said),
        "lands at bar 3, in 1 s: loop bar 7. The song jumps to bar 7 then. Bars 2-3 go round until then."
    );
    song.plays_to(2.5);
    assert_eq!(song.playback().at.0, 6 * 3840 + 1920);
}

#[test]
fn bars_can_be_written_in_several_ways() {
    for (what, title) in [
        (json!("bars 2-3"), "loop bars 2-3"),
        (json!("2-3"), "loop bars 2-3"),
        (json!("2 – 3"), "loop bars 2-3"),
        (json!("bar 2"), "loop bar 2"),
        (json!("2"), "loop bar 2"),
        (json!(2), "loop bar 2"),
    ] {
        let mut song = playing();
        song.cues(loops(what.clone()));
        assert_eq!(song.stage().waiting()[0].title, title, "{what}");
    }
}

#[test]
fn while_nothing_plays_it_is_done_at_once() {
    let mut song = paused();
    let said = song.cues(loops(json!("bars 1-2")));
    assert_eq!(
        after_number(&said),
        "is done: loop bars 1-2. They go round once the song plays."
    );
    // Nothing moves.
    let said = song.cues(loops(json!("bars 5-6")));
    assert_eq!(
        after_number(&said),
        "is done: loop bars 5-6. They go round once the song plays."
    );
    let said = song.cues(json!({"do": [{"loop": "bar 3"}, {"play": true}]}));
    assert_eq!(
        after_number(&said),
        format!("is done. It plays from 3|1, and bar 3 goes round. {HEARD}")
    );
}

#[test]
fn while_nothing_plays_it_goes_by_where_play_would_begin() {
    let goes = "They go round once the song plays.";
    // The song stands at 1|1 in each, and ends after bar 8.
    for (marker, bars, says) in [
        (3, "bars 3-4", goes),
        (3, "bars 5-6", goes),
        (
            5,
            "bars 1-2",
            "Play begins at 5|1, past them. Play it from bar 1 to hear them.",
        ),
        // The song ends first, so Play never comes there.
        (
            1,
            "bars 12-13",
            "The song stands at 1|1, outside them. Play it from bar 12 to hear them.",
        ),
    ] {
        let mut song = paused();
        let marker = time::Ticks((marker - 1) * 3840);
        song.song.made.stage.moves_the_play_marker(marker);
        let said = song.cues(loops(json!(bars)));
        assert_eq!(
            after_number(&said),
            format!("is done: loop {bars}. {says}"),
            "{bars}"
        );
    }
}

#[test]
fn off_and_remove_let_the_song_go_on() {
    let mut song = playing();
    song.cues(now(json!("bars 1-4")));
    let said = song.cues(loops(json!("off")));
    assert_eq!(
        after_number(&said),
        "lands at bar 2, in 1.5 s: stop looping bars 1-4. The song then goes on past bar 4."
    );
    song.plays_to(1.5);
    assert!(!song.goes_round() && song.stage().looping().is_some());
    song.cues(now(json!("on")));
    assert!(song.goes_round());
    let said = song.cues(now(json!("remove")));
    assert_eq!(
        after_number(&said),
        "is done: remove the loop. The song goes on past bar 4."
    );
    assert_eq!(song.stage().looping(), None);
}

#[test]
fn what_is_so_already_is_said() {
    let nothing = "Nothing is looping, so nothing was done.";
    assert_eq!(playing().cues(loops(json!("off"))), nothing);
    assert_eq!(playing().cues(loops(json!("remove"))), nothing);
    let mut song = playing();
    song.cues(now(json!("bars 1-4")));
    let already = "Bars 1-4 go round already, so nothing was done.";
    assert_eq!(song.cues(loops(json!("1-4"))), already);
    assert_eq!(song.cues(loops(json!("on"))), already);
    // While it's off, taking it away is something.
    song.cues(now(json!("off")));
    assert!(song.cues(now(json!("remove"))).contains("is done"));
}

#[test]
fn a_jump_outside_leaves_it_on() {
    let mut song = playing();
    song.cues(now(json!("bars 1-4")));
    let said = song.cues(json!({"do": [{"play": "3|1"}]}));
    assert!(!said.contains("looping"), "{said}");
    let mut song = playing();
    // Its clip ends right there, and the song plays on.
    let end = quarters(4_000.0);
    song.song.made.set(Id::SONG, "end", end, "Robin");
    song.cues(now(json!("bars 1-4")));
    let said = song.cues(json!({"do": [{"play": "7|1"}]}));
    assert_eq!(
        after_number(&said),
        "lands at bar 2, in 1.5 s: play from 7|1. The loop of bars 1-4 stays on, but the song is past them then."
    );
    let said = song.cues(json!({"do": [{"play": "7|1"}], "when": "now"}));
    assert_eq!(
        after_number(&said),
        "is done. It plays from 7|1. The loop of bars 1-4 stays on, but the song is past them."
    );
    assert!(song.goes_round());
    // Asked for again, the song goes there. It's right on a bar line, so that's now.
    let said = song.cues(loops(json!("bars 1-4")));
    assert!(said.contains("The song is at bar 1 now."), "{said}");
    // And from before the loop the song plays into it.
    song.cues(now(json!("bars 5-6")));
    let said = song.cues(json!({"do": [{"play": "3|1"}], "when": "now"}));
    assert_eq!(
        after_number(&said),
        "is done. It plays from 3|1. The song plays on into bars 5-6, and those go round."
    );
}

#[test]
fn a_newer_loop_takes_the_place_of_one_that_waits() {
    let mut song = playing();
    let ferns = song.ferns((5, 8), When::Bar);
    let said = song.cues(loops(json!("bars 1-4")));
    let ends = " Fern's loop of bars 5-8 was still waiting, and won't happen now.";
    assert!(said.ends_with(ends), "{said}");
    let mine = song.stage().waiting()[0].number;
    assert_ne!(mine, ferns);
    song.ferns((5, 6), When::Bar);
    assert_eq!(
        song.hears(),
        format!(
            "#{mine} won't happen: Fern chose bars 5-6 to loop instead. If you still want it, ask them first.\n\n"
        )
    );
    assert_eq!(song.hears(), "");
}

#[test]
fn a_persons_loop_for_the_same_moment_stays() {
    let mut song = playing();
    let ticks = |bar: i64| time::Ticks((bar - 1) * 3840);
    let (from, to) = (ticks(5), ticks(9));
    let act = Act::Loop(stage::Loops::These { from, to });
    let ask = Ask::person(by("Fern")).at(When::Bar);
    song.cue("loop bars 5-8", vec![act], ask).unwrap();
    let said = song.cues(loops(json!("bars 1-4")));
    let says = "Fern's loop of bars 5-8 is for the same moment, so this one won't happen. ";
    assert!(said.starts_with(says), "{said}");
    assert_eq!(song.waits(), 1);
}

#[test]
fn what_waits_for_a_bar_says_whether_it_comes() {
    let mut song = playing();
    song.cues(now(json!("bars 1-4")));
    song.plays_to(2.5);
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}], "when": "bar 33"}));
    assert_eq!(
        after_number(&said),
        "waits for bar 33. The song doesn't get there while bars 1-4 loop: launch Bass/Idea."
    );
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}], "when": "bar 2"}));
    assert_eq!(
        after_number(&said),
        "lands at bar 2 the next time round, in 5 s: launch Bass/Idea."
    );
    let number = song
        .stage()
        .waiting()
        .iter()
        .map(|one| one.number)
        .max()
        .unwrap();
    song.cues(now(json!("off")));
    assert_eq!(
        song.hears(),
        format!(
            "#{number} was for bar 2, which has gone by and doesn't come round any more. It lands at bar 4, in 1 s.\n\n"
        )
    );
}

#[test]
fn what_cant_loop_is_refused() {
    let such = "{\"loop\": \"bars 17-20\"}";
    for (what, says) in [
        (
            json!("on"),
            format!("There's no loop to turn on. Say which bars: {such}."),
        ),
        (
            json!("20-17"),
            format!("Bars 20-17 are the wrong way round. Use {such}."),
        ),
        (
            json!("17|3-19"),
            format!("A loop is made of whole bars. Use {such}."),
        ),
        (
            json!("bass/idea"),
            format!("`loop` takes bars of the song, \"off\", \"on\" or \"remove\". Use {such}."),
        ),
        (
            json!(true),
            format!("`loop` takes bars of the song, \"off\", \"on\" or \"remove\". Use {such}."),
        ),
    ] {
        let mut song = playing();
        assert_eq!(song.cues(loops(what.clone())), says, "{what}");
        assert_eq!(song.waits(), 0, "{what}");
    }
    for (fields, says) in [
        (
            json!([{"loop": "bars 17-20"}, {"play": "33|1"}]),
            "Bar 33 is after bars 17-20, so the song would never come to them. Leave one of them out.",
        ),
        (
            json!([{"loop": "bars 17-20"}, {"loop": "off"}]),
            "Only one part of the song can loop at a time. Leave one of them out.",
        ),
    ] {
        let mut song = playing();
        assert_eq!(song.cues(json!({ "do": fields })), says);
        assert_eq!(song.waits(), 0);
    }
}

#[test]
fn what_waits_for_a_bar_after_the_end_says_that_the_song_ends_first() {
    let mut song = playing();
    let launch = |when: &str| json!({"do": [{"launch": "bass/idea"}], "when": when});
    let said = song.cues(launch("bar 33"));
    assert_eq!(
        after_number(&said),
        "waits for bar 33. The song ends before that, at bar 9: launch Bass/Idea."
    );
    // What's launched before the end keeps the song going.
    let said = song.cues(launch("bar 9"));
    assert!(
        after_number(&said).starts_with("lands at bar 9, in "),
        "{said}"
    );
    let said = song.cues(launch("bar 33"));
    assert!(
        after_number(&said).starts_with("lands at bar 33, in "),
        "{said}"
    );
}
