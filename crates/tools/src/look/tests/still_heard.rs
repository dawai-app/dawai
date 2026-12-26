//! What a change removes at a later bar is still heard until then, and `look` says so.
use super::*;

/// Playing, half a second in.
fn playing() -> Desk {
    let mut desk = desk();
    desk.playing = true;
    desk.song.made.stage.play();
    desk.song.made.stage.play_to(24_000);
    desk
}

impl Desk {
    /// Fern's removal of this waits for bar 9. It's the change's number.
    fn is_removed_later(&mut self, what: Id) -> u64 {
        let ask = Ask::agent(by("Fern")).at(When::AtBar(9));
        let asked = self.song.made.stage.edit(vec![Step::Remove(what)], ask);
        let asked = asked.unwrap().unwrap();
        assert!(asked.waiting.is_some());
        asked.number
    }
}

#[test]
fn a_track_is_said_to_be_heard_until_its_removal_lands() {
    let mut desk = playing();
    let bass = desk.song.bass;
    let number = desk.is_removed_later(bass);
    let line = format!("Bass is still there, until Fern's #{number} removes it at 9|1.");
    let outline = desk.look(&[]);
    assert!(outline.lines().any(|one| one == line), "{outline}");

    let takes = "Until then `cue` still takes its name for `stop`, `solo`, `unsolo`, `back` and `automation_on`.";
    assert_eq!(desk.look(&["bass"]), format!("{line} {takes}"));
    assert_eq!(desk.look(&[&bass.to_string()]), format!("{line} {takes}"));
    let cutoff = desk.look(&["bass/filter.cutoff"]);
    assert_eq!(
        cutoff,
        format!(
            "Bass/Filter.cutoff is still there, until Fern's #{number} removes it at 9|1. Until then `cue` still takes its name for `back` or `automation_on`, and for `stop` to end a ramp."
        )
    );
    // It can't be launched, and what was never there isn't heard.
    for name in ["bass/idea", "tuba"] {
        let no = desk.ask(&[name], None).unwrap_err().to_string();
        assert!(!no.contains("still there"), "{no}");
    }

    desk.song.made.stage.play_to(48_000 * 20);
    let no = desk.ask(&["bass"], None).unwrap_err().to_string();
    assert!(no.starts_with("There's nothing called \"bass\""), "{no}");
    let outline = desk.look(&[]);
    assert!(!outline.contains("still there"), "{outline}");
}

#[test]
fn a_node_that_goes_by_itself_is_said_too() {
    let mut desk = playing();
    let filter = desk.song.filter;
    let number = desk.is_removed_later(filter);
    let line = format!("Bass/Filter is still there, until Fern's #{number} removes it at 9|1.");
    let outline = desk.look(&[]);
    assert!(outline.lines().any(|one| one == line), "{outline}");
    assert_eq!(
        desk.look(&["bass/filter"]),
        format!(
            "{line} Until then `cue` still takes the names of its settings for `back` and `automation_on`, and for `stop` to end a ramp."
        )
    );
}

#[test]
fn a_new_thing_with_the_name_is_the_one_thats_read() {
    let mut desk = playing();
    let old = desk.song.bass;
    desk.is_removed_later(old);
    desk.song.made.track("Bass", 4.0);
    let read = desk.look(&["bass"]);
    assert!(!read.contains("still there"), "{read}");
    let read = desk.look(&[&old.to_string()]);
    assert!(read.contains("is still there, until Fern's #"), "{read}");
}

#[test]
fn what_is_stopped_while_it_goes_keeps_its_name() {
    let mut desk = playing();
    let bass = desk.song.bass;
    desk.is_removed_later(bass);
    let stage = &mut desk.song.made.stage;
    let stop = vec![stage::Act::Silence { track: bass }];
    stage
        .cue("stop Bass", stop, Ask::agent(by("Fern")).at(When::Now))
        .unwrap();
    let outline = desk.look(&[]);
    let line = "Bass doesn't play the timeline now.";
    assert!(outline.lines().any(|one| one == line), "{outline}");
}

#[test]
fn a_node_that_failed_can_still_be_restarted() {
    let mut desk = playing();
    let filter = desk.song.filter;
    let ask = Ask::agent(by("me")).at(When::AtBar(9));
    let asked = desk.song.made.stage.edit(vec![Step::Remove(filter)], ask);
    let number = asked.unwrap().unwrap().number;
    let made = &desk.song.made;
    let failed = [crate::Failed {
        node: filter,
        why: crate::WhyFailed::Stopped,
    }];
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        stage: &made.stage,
        is_playing: true,
        is_silent: false,
        volume: None,
        would_be_heard: false,
        while_playing: true,
        failed: &failed,
        not_loaded: &[],
        chosen: None,
        at: made.stage.now().song,
        heard_up_to: made.stage.now().running,
        unheard: &[],
        here: &[],
        name_of: &|_| "me (you)".into(),
    };
    let asked = Asked {
        at: vec!["bass/filter".into()],
        ..Asked::default()
    };
    let said = read(&room, &who("me"), &mut desk.seen, &asked).unwrap();
    assert_eq!(
        said,
        format!(
            "Bass/Filter is still there, until your #{number} removes it at 9|1. Until then `cue` still takes the names of its settings for `back` and `automation_on`, and for `stop` to end a ramp, and its own name for `restart`."
        )
    );
}

/// What's in a track that goes isn't named: not its nodes, nor a player on its clip.
#[test]
fn only_what_goes_itself_is_named() {
    let mut desk = playing();
    let (bass, idea) = (desk.song.bass, desk.song.idea);
    let gaps = [
        ("name", "gaps".into()),
        ("on", idea.into()),
        ("code", "function loop({notes}) { return notes }".into()),
        ("seed", 1i64.into()),
        ("by", "Juniper".into()),
    ];
    desk.song.made.make(Kind::Player, gaps);
    let number = desk.is_removed_later(bass);
    let outline = desk.look(&[]);
    let lines: Vec<&str> = outline
        .lines()
        .filter(|one| one.contains("still there"))
        .collect();
    let line = format!("Bass is still there, until Fern's #{number} removes it at 9|1.");
    assert_eq!(lines, [line]);
}
