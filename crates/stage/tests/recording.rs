//! What a person sets a knob to while the song plays is written into a line, and heard the next time round. With the program's own
//! nodes: at 120 beats a minute in 4/4, a bar is 3,840 ticks, and a tick is 25 samples.
use nodes as _;
use song::{ClipAt, Kind, RowAt, Step, Value};
use stage::{Act, Ask, Long, Taker, When};
use time::Ticks;
use tried::*;

#[path = "recording/edges.rs"]
mod edges;
#[path = "recording/tried.rs"]
mod tried;

#[test]
fn two_sweeps_in_a_loop_are_both_there_the_next_time_round() {
    let mut t = tried();
    t.has_line(&[(0, 700.0), (3 * BAR, 3_000.0)]);
    let before = t.song().clone();
    t.loops(1, 4);
    t.stage.play();
    t.records();
    let (round, first, second) = (4 * BAR, 2 * BEAT, 2 * BAR);
    t.hears(first);
    // Still held as it comes round, and a beat further.
    t.hears_with(round + BEAT, |now| Some(sweep((now - first) / 4)));
    t.lets_go();
    let first_time = t.heard.clone();
    assert_eq!(t.comes_back(), Some(Some(round + first)));
    let held = t.is();
    t.hears(round + first);
    assert_near(t.is(), held, "until its place");
    t.to(round + first + 1);
    assert!(!t.is_written());
    assert_eq!(t.comes_back(), None);
    t.hears(round + second);
    // The first sweep, up to where the second one is taken.
    assert_same(&t.heard, &first_time, (first, second));
    t.hears_with(round + second + BAR, |now| {
        Some(5_000.0 - (now % BAR) as f64)
    });
    t.lets_go();
    let second_time = t.heard.clone();
    t.hears(2 * round + second + BAR);
    assert_same(&t.heard, &first_time, (first, second));
    assert_same(&t.heard, &second_time, (second, second + BAR));
    let recorded = t.over();
    assert_eq!(stretches(&recorded, None), [(0, round)]);
    assert!(!recorded[0].is_first);
    // And once more with nobody there: all of it is in the song.
    let last = t.heard.clone();
    t.hears(3 * round + second + BAR);
    assert_same(&t.heard, &last, (0, round));
    assert_eq!(t.stage.settings(), []);

    let group = t.stage.song().since(0).filter(|one| one.group.is_some());
    let number = group.last().unwrap().number;
    t.stage.undo(number, Ask::person(by("p1"))).unwrap();
    assert!(*t.song() == before);
}

#[test]
fn one_undo_ends_the_hold_too() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    let before = t.song().clone();
    t.loops(1, 4);
    t.stage.play();
    t.records();
    t.to(BAR);
    t.hears_with(2 * BAR, |now| Some(sweep(now - BAR)));
    t.lets_go();
    t.over();
    t.to(2 * BAR + BEAT);
    let number = t.stage.song().since(0).last().unwrap().number;
    let undo = t.stage.undo(number, Ask::person(by("p1"))).unwrap().number;
    assert!(*t.song() == before);
    assert_eq!((t.comes_back(), t.stage.settings()), (None, vec![]));
    assert_near(t.is(), 700.0, "undone");
    // A redo brings back the hold, and it still goes back to its line at its place.
    t.stage.undo(undo, Ask::person(by("p1"))).unwrap();
    assert_near(t.is(), sweep(BAR - STEP), "done again");
    assert_eq!(t.comes_back(), Some(Some(5 * BAR)));
}

#[test]
fn a_line_that_was_off_comes_back_only_at_its_place() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.loops(1, 4);
    t.stage.play();
    t.to(100);
    // A hand has turned it off before.
    let typed = Step::set(t.filter, "set.cutoff", 4_000.0);
    t.stage.edit(vec![typed], Ask::person(by("p1"))).unwrap();
    assert_near(t.is(), 4_000.0, "off");
    t.records();
    t.to(2 * BEAT);
    t.hears_with(BAR, |now| Some(sweep(now - 2 * BEAT)));
    t.lets_go();
    let held = t.is();
    t.to(BAR + 200);
    assert_eq!(stretches(&t.over(), None), [(2 * BEAT, BAR + 200)]);
    // The music runs on, and nothing jumps until there.
    let place = 4 * BAR + 2 * BEAT;
    while t.now() < place - 1 {
        t.to((t.now() + 119).min(place - 1));
        assert_near(t.is(), held, "waiting");
        assert_eq!(t.comes_back(), Some(Some(place)));
    }
    t.to(place + 1);
    assert_near(t.is(), sweep(0), "at its place");
    assert_eq!(t.stage.settings(), []);
    // What nobody recorded is as it was, and so is what's stored.
    t.to(6 * BAR);
    assert_near(t.is(), 700.0, "the old line");
    assert_eq!(t.stored(), 4_000.0);
}

#[test]
fn a_first_line_keeps_the_old_value_before_it_and_the_last_one_after() {
    let mut t = tried();
    t.stage.play();
    t.records();
    t.to(BAR);
    // It rests for a while, and that's no slope.
    t.turns(300.0);
    t.to(2 * BAR);
    t.turns(5_000.0);
    t.to(2 * BAR + 100);
    t.lets_go();
    let recorded = t.over();
    assert!(recorded[0].is_first);
    assert_eq!(stretches(&recorded, None), [(BAR, 2 * BAR + 100)]);
    assert_eq!(t.stored(), 1_000.0);
    t.stage.jump(Ticks(0));
    let began = t.now();
    for (at, value) in [
        (0, 1_000.0),
        (BAR - 2, 1_000.0),
        (BAR, 300.0),
        (2 * BAR - 200, 300.0),
        (2 * BAR, 5_000.0),
        (9 * BAR, 5_000.0),
    ] {
        t.to(began + at);
        assert_near(t.is(), value, &format!("at {at}"));
    }
}

#[test]
fn a_ramp_or_a_jump_ends_it() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(BAR + BEAT);
    t.lets_go();
    t.to(BAR + 2 * BEAT);
    let ramp = Act::Ramp {
        node: t.filter,
        setting: "cutoff".into(),
        to: 2_000.0,
        over: Long::Ticks(Ticks(BEAT)),
    };
    t.does(ramp);
    assert!(!t.is_written());
    t.to(2 * BAR);
    assert_near(t.is(), 2_000.0, "the ramp has it");
    assert_eq!(t.comes_back(), None);

    // Taken again, let go, and then somebody jumps: its line plays from there.
    t.turns(400.0);
    t.to(2 * BAR + BEAT);
    t.lets_go();
    assert!(t.is_written());
    t.to(2 * BAR + 2 * BEAT);
    t.stage.jump(Ticks(BAR + 100));
    assert!(!t.is_written());
    assert_near(t.is(), 300.0, "after the jump");
    t.writes();
    let ends = [(BAR, BAR + 2 * BEAT), (2 * BAR, 2 * BAR + 2 * BEAT)];
    assert_eq!(stretches(&t.over(), None), ends);
}

#[test]
fn a_pause_ends_it_unless_the_knob_is_held() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(BAR + BEAT);
    t.stage.pause();
    assert!(!t.is_written());
    t.writes();
    t.stage.play();
    assert!(t.is_written());
    t.to(BAR + 2 * BEAT);
    t.lets_go();
    t.stage.pause();
    assert!(!t.is_written());
    assert_near(t.is(), 300.0, "paused");
    t.stage.play();
    assert_near(t.is(), 700.0, "its line plays");
    assert_eq!(stretches(&t.over(), None), [(BAR, BAR + 2 * BEAT)]);
}

#[test]
fn in_a_launched_clip_places_are_the_clips_own() {
    let mut t = tried();
    let row = RowAt::New("Row 1".into());
    let track = t.track;
    let clip = t.clip(ClipAt::Grid { track, row }, 3 * BAR, None);
    t.loops(1, 4);
    t.stage.play();
    t.to(BAR);
    t.does(Act::Launch { clip });
    t.records();
    t.to(2 * BAR);
    t.hears_with(3 * BAR, |now| Some(sweep(now - 2 * BAR)));
    t.lets_go();
    // The clip comes round after three bars, and the song after four.
    let place = 5 * BAR;
    assert_eq!(t.comes_back(), Some(Some(place)));
    for into in (0..BAR).step_by(STEP as usize) {
        t.to(place + into + 1);
        assert_near(t.is(), sweep(into), &format!("{into} into it"));
    }
    let recorded = t.over();
    assert_eq!(stretches(&recorded, Some(clip)), [(0, 3 * BAR)]);
    assert_eq!((recorded.len(), recorded[0].is_first), (1, true));
}

/// Whatever is looked at ahead, such as for players, is what comes.
#[test]
fn looking_ahead_finds_it_where_it_will_be() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.loops(1, 2);
    t.stage.play();
    t.records();
    t.to(BEAT);
    t.turns(300.0);
    t.to(2 * BEAT);
    t.lets_go();
    let to = 3 * BAR * 25;
    let coming = t.stage.coming(to);
    assert_eq!(coming.len(), 1);
    assert_eq!(coming[0].at.running, Ticks(2 * BAR + BEAT));
    assert_eq!(coming[0].settings, [t.cutoff()]);
    assert!(t.is_written());
    assert_eq!(t.stage.play_to(to), coming);
    assert!(!t.is_written());
}
