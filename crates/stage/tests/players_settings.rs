//! Settings that players on clips move, with the program's own nodes.
use common::{by, finds, movers::*};
use nodes as _;
use players::{Gave, Moves, Note, Point, Setting, Then};
use song::{Step, Value, Who};
use stage::{
    Act, Ask, IsSet, Landed, LoopPlays, Loops, Mover, PlayerIs, PlayersSetting, Taker, Told, When,
};
use time::Ticks;

mod common;

#[test]
fn a_player_moves_a_setting_and_late_or_stopped_it_stays_until_its_given_back() {
    let mut t = tried(false);
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let line = vec![
        point(0.0, 500.0, Then::Line),
        point(2.0, 1_000.0, Then::Hold),
    ];
    let gives = |_, n| match n {
        1 => cutoff(500.0),
        2 => Some(Ok(sets("Filter.cutoff", Moves::Along(line.clone())))),
        3 => None, // late
        _ => cutoff(300.0),
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    let (player, who) = (t.players[0], Who::new("a1"));
    assert_eq!(t.mover(), Some(Mover::Player { player, who }));
    t.plays_on(1.25, gives);
    assert!((600.0..900.0).contains(&t.is()), "{}", t.is());
    t.plays_on(1.75, gives);
    assert_eq!(t.is(), 1_000.0);
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (1_000.0, Some(0)));
    t.plays_on(3.5, gives);
    assert_eq!(t.is(), 300.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(4.5, gives);
    assert_eq!((t.is(), t.has()), (300.0, None));
    let line = &t.stage.settings()[0].line;
    assert!(matches!(line.by, Taker::Left { .. }), "{line:?}");
    assert_eq!(line.who, Who::new("a1"));
    t.cue(vec![t.gives_back()]);
    t.plays_on(4.6, gives);
    assert_eq!(t.is(), 200.0);
    assert!(t.stage.settings().is_empty());
}

#[test]
fn one_that_only_moves_settings_lets_no_written_note_go() {
    let mut t = tried(false);
    let gives = |_, n| match n {
        3 => None,
        n => cutoff(300.0 + n as f64),
    };
    t.cue(vec![t.starts(0)]);
    let mut landed = t.plays_on(4.5, gives);
    assert_eq!(t.is(), 305.0);
    t.cue(vec![t.ends(0)]);
    landed.extend(t.plays_on(5.0, gives));
    let lets_go = |l: &Landed| !l.afresh.is_empty() || !l.loops.is_empty();
    assert!(!landed.iter().any(lets_go), "{landed:?}");
    let performed = t.stage.performed(Ticks(0));
    let by = performed.players.get(&t.tracks[0]);
    assert!(by.is_none_or(|by| by.given.is_none() && by.over.0 < 0));
}

#[test]
fn a_hand_takes_it_and_only_an_undo_or_a_new_start_gives_it_to_the_player_again() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let edit = t.turns(900.0);
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (900.0, None));
    let by = Who::new("p1");
    assert_eq!(t.how(0), [PlayersSetting::Held { by }]);
    let undo = t.undoes(edit);
    t.plays_on(2.6, gives);
    assert_eq!(t.is(), 500.0);
    assert_eq!(t.how(0), [PlayersSetting::Heard]);
    t.undoes(undo);
    t.plays_on(3.5, gives);
    assert_eq!(t.is(), 900.0);
    // Given back it goes to its automation, and not to the player, however many loops that still gives.
    t.cue(vec![t.gives_back()]);
    t.plays_on(5.5, gives);
    assert_eq!(t.is(), 200.0);
    let by = Who::new("a1");
    assert_eq!(t.how(0), [PlayersSetting::GivenBack { by }]);
    t.cue(vec![t.starts(0)]);
    t.plays_on(6.5, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
}

/// It begins before the player gives anything, so there's nothing of the player's under it.
#[test]
fn a_hand_that_was_there_first_keeps_it_when_it_lets_go() {
    let mut t = tried(false);
    let who = Who::new("p1");
    t.stage.turns(t.filter, "cutoff", 700.0.into(), &who);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    assert_eq!(t.is(), 700.0);
    t.edits(Step::set(t.filter, "set.cutoff", 800.0));
    t.plays_on(2.5, |_, _| cutoff(500.0));
    assert_eq!((t.is(), t.has()), (800.0, None));
}

#[test]
fn after_a_jump_by_hand_it_stays_until_the_next_loop_is_ready_and_slides_from_there() {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    t.stage.jump(Ticks(5 * BAR + BAR / 2));
    t.plays_on(1.6, |_, _| None);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    t.stage.jump(Ticks(6 * BAR + BAR / 4));
    let landed = t.plays_on(1.7, |_, _| cutoff(900.0));
    let settings = landed.iter().flat_map(|l| &l.settings);
    assert_eq!(settings.count(), 1, "one plan for it");
    assert_eq!(t.is(), 900.0);
    let performed = t.stage.performed(Ticks(0));
    let IsSet::Loop { before, .. } = &performed.settings[&t.filter]["cutoff"] else {
        panic!("{:?}", performed.settings);
    };
    assert_eq!(before.number().map(f64::round), Some(500.0));
}

/// As sessions 9992 and 49807 found. The stage went on as if the player's loop still played, until the clip came round again.
#[test]
fn its_loop_ends_where_the_song_goes_back_to_before_the_clip() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[0], "at", time(2 * BAR)));
    t.edits(Step::set(t.clips[0], "loop", time(2 * BAR)));
    // The song goes to the first of these two bars at once, and the clip begins in the second.
    let bars = Loops::These {
        from: Ticks(BAR),
        to: Ticks(3 * BAR),
    };
    t.cue(vec![Act::Loop(bars), t.starts(0)]);
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let line = vec![
        point(0.0, 500.0, Then::Line),
        point(8.0, 1_000.0, Then::Hold),
    ];
    let gives = |_, _| Some(Ok(sets("Filter.cutoff", Moves::Along(line.clone()))));
    let is_in_a_loop = |t: &Tried| match t.stage.player(t.players[0]) {
        PlayerIs::Running { in_loop, .. } => in_loop.is_some(),
        other => panic!("{other:?}"),
    };
    t.plays_on(1.9, gives);
    assert!(is_in_a_loop(&t));
    // Halfway through its loop the song goes back to before the clip.
    t.plays_on(2.6, gives);
    assert!(!is_in_a_loop(&t));
    // A cutoff slides evenly in pitch: half an octave above 500 Hz.
    assert_eq!(t.is(), 707.0);
    t.plays_on(3.1, gives);
    assert!(is_in_a_loop(&t));
    assert!((500.0..=530.0).contains(&t.is()), "{}", t.is());
}

#[test]
fn the_one_started_last_is_heard_also_while_its_late_and_the_other_once_it_stops() {
    let mut t = tried(false);
    let gives = |which: usize, n| match (which, n) {
        (1, 2) => None,
        _ => cutoff([300.0, 600.0][which]),
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    t.cue(vec![t.starts(1)]);
    t.plays_on(0.7, gives);
    assert_eq!((t.is(), t.has()), (600.0, Some(1)));
    assert_eq!(t.how(0), [PlayersSetting::Other(t.players[1])]);
    // New code doesn't make the first one newer.
    t.edits(Step::set(t.players[0], "code", "// 0, better"));
    t.plays_on(2.5, gives);
    assert_eq!((t.is(), t.has()), (600.0, Some(1)));
    t.cue(vec![t.ends(1)]);
    t.plays_on(2.6, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
    t.cue(vec![t.starts(1)]);
    t.plays_on(2.8, gives);
    assert_eq!(t.has(), Some(1));
    t.cue(vec![t.starts(0)]);
    t.plays_on(3.0, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
}

#[test]
fn a_launch_gives_back_what_the_clip_automates_and_its_own_player_keeps_it() {
    let mut t = tried(true);
    let gives = |which: usize, _| cutoff([300.0, 600.0][which]);
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, gives);
    t.cue(vec![t.starts(1)]);
    t.plays_on(1.5, gives);
    assert_eq!(t.has(), Some(1));
    let clip = t.clips[0];
    t.cue(vec![Act::Launch { clip }]);
    t.plays_on(3.5, gives);
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
    let how = t.how(1);
    assert!(
        matches!(how[..], [PlayersSetting::GivenBack { .. }]),
        "{how:?}"
    );
    // Without its own player, the automation of the clip is heard.
    t.cue(vec![t.ends(0), t.gives_back()]);
    t.plays_on(4.0, gives);
    assert!(t.is() <= 200.0, "{}", t.is());
}

#[test]
fn a_name_stays_what_it_was_found_as_until_there_is_new_code() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let renamed = t.edits(Step::set(t.filter, "name", "Low"));
    t.plays_on(3.5, gives);
    assert_eq!((t.runs(0), t.is()), (true, 500.0));
    t.undoes(renamed);
    // Without the node, it goes on with the rest.
    let gone = t.edits(Step::Remove(t.filter));
    t.plays_on(4.5, gives);
    assert!(t.runs(0));
    t.undoes(gone);
    t.plays_on(5.7, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    t.edits(Step::set(t.filter, "name", "Low"));
    t.edits(Step::set(t.players[0], "code", "// 0, better"));
    t.plays_on(7.5, gives);
    assert_eq!(t.failed(0), "There's no Filter.cutoff");
}

/// The first loop of new code is asked for before an edit that lands with it, such as one that makes the node.
#[test]
fn names_that_arent_heard_yet_are_found_in_the_song() {
    let mut t = tried(false);
    t.plays_on(0.1, |_, _| None);
    let ask = Ask::agent(by("a1")).at(When::Bar);
    let rename = vec![Step::set(t.filter, "name", "Low")];
    t.stage.edit(rename, ask).unwrap();
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.5, |_, _| Some(Ok(sets("Low.cutoff", to(500.0)))));
    assert_eq!(t.is(), 500.0);
}

#[test]
fn a_value_past_the_range_becomes_its_end_and_what_makes_no_sense_is_an_error() {
    let text = |text: &str| Moves::To(Setting::Text(text.into()));
    let tries = |name: &str, moves: Moves| {
        let mut t = tried(false);
        t.cue(vec![t.starts(0)]);
        t.plays_on(0.5, |_, _| Some(Ok(sets(name, moves.clone()))));
        t
    };
    let t = tries("Filter.cutoff", text("1.2 kHz"));
    assert_eq!(t.is(), 1_200.0);
    let t = tries("Filter.kind", text("High"));
    let kind = t.stage.is_stored_at(t.filter, "kind");
    assert_eq!(kind, Some("High".into()));

    let t = tries("Filter.cutoff", to(1e9));
    assert_eq!(t.is(), 20_000.0);
    let PlayerIs::Running {
        in_loop: Some(one), ..
    } = t.stage.player(t.players[0])
    else {
        panic!("it doesn't run");
    };
    assert!(matches!(one.plays, LoopPlays::Given(_)));
    let [right] = &one.put_right[..] else {
        panic!("{:?}", one.put_right);
    };
    assert_eq!(right.gave, "1000000000");
    assert_eq!(right.is, 20_000.0.into());

    let mut t = tries("Filter.cutoff", text("400 Bananas"));
    let why = t.failed(0);
    assert!(why.contains("\"400 Bananas\""), "{why}");
    let mut told = t.stage.take_news().into_iter();
    assert!(told.any(|news| matches!(news.what, Told::PlayerDidntStart { .. })));

    // Two names can be the same setting. Here it's the same name twice.
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    let mut twice = sets("Filter.cutoff", to(1.0));
    twice.set.push(("Filter.cutoff".into(), to(2.0)));
    t.plays_on(0.5, |_, _| Some(Ok(twice.clone())));
    assert!(t.failed(0).contains("are the same setting"));
}

/// What a player gives for notes doesn't come and go with what it gives for settings.
#[test]
fn notes_and_settings_are_given_apart() {
    let mut t = tried(false);
    let note = Note {
        at: 0.0,
        pitch: 60.0,
        length: 1.0,
        velocity: 90.0,
    };
    let gives = |_, n| {
        let set = match n {
            3 => vec![],
            _ => vec![("Filter.cutoff".to_string(), to(500.0))],
        };
        let notes = matches!(n, 2 | 3).then(|| vec![note.clone()]);
        Some(Ok(Gave {
            notes,
            set,
            ..Gave::default()
        }))
    };
    let given = |t: &Tried| {
        let performed = t.stage.performed(Ticks(0));
        let by = performed.players.get(&t.tracks[0]);
        by.is_some_and(|by| by.given.is_some())
    };
    t.cue(vec![t.starts(0)]);
    for (bars, notes, has) in [
        (0.5, false, Some(0)),
        (1.5, true, Some(0)),
        (2.5, true, None),
        (3.5, false, Some(0)),
    ] {
        t.plays_on(bars, gives);
        let is = (given(&t), t.has(), t.is());
        assert_eq!(is, (notes, has, 500.0), "after {bars} bars");
    }
}

/// Nothing lands then, so nothing else would ask who has it now.
#[test]
fn a_turn_that_still_waits_can_be_undone_and_the_player_has_it_again_at_once() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let who = Who::new("p1");
    t.stage.turns(t.filter, "cutoff", 900.0.into(), &who);
    let step = Step::set(t.filter, "set.cutoff", 900.0);
    let ask = Ask::person(by("p1")).at(When::Bar);
    let edit = t.stage.edit(vec![step], ask).unwrap().unwrap();
    assert!(edit.waiting.is_some());
    t.plays_on(1.6, gives);
    assert_eq!(t.is(), 900.0);
    t.undoes(edit.number);
    assert_eq!((t.has(), t.how(0)), (Some(0), vec![PlayersSetting::Heard]));
    assert!(t.stage.loops_moved().is_some(), "and there's a plan for it");
}

/// Its loop is in the middle of a line, and it doesn't go on along that when the song went elsewhere.
#[test]
fn after_a_jump_a_line_stops_where_it_was() {
    let mut t = tried(false);
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let line = vec![
        point(0.0, 500.0, Then::Line),
        point(4.0, 1_000.0, Then::Hold),
    ];
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, n| match n {
        1 | 2 => Some(Ok(sets("Filter.cutoff", Moves::Along(line.clone())))),
        _ => None,
    });
    let was = t.is();
    assert!((600.0..900.0).contains(&was), "{was}");
    t.stage.jump(Ticks(5 * BAR + BAR / 4));
    t.plays_on(1.8, |_, _| None);
    assert_eq!((t.is(), t.has()), (was, Some(0)));
}

/// It slides from there, and not from where its loop began.
#[test]
fn a_player_that_gets_it_back_in_the_same_loop_begins_where_the_hand_was() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.3, gives);
    let edit = t.turns(900.0);
    t.plays_on(1.5, gives);
    t.undoes(edit);
    t.plays_on(1.6, gives);
    assert_eq!((t.is(), t.has()), (500.0, Some(0)));
    let performed = t.stage.performed(Ticks(0));
    let IsSet::Loop { before, .. } = &performed.settings[&t.filter]["cutoff"] else {
        panic!("{:?}", performed.settings);
    };
    assert_eq!(before.number().map(f64::round), Some(900.0));
}

#[test]
fn a_launch_also_counts_for_its_player_that_has_no_loop_yet() {
    let mut t = tried(true);
    t.cue(vec![t.starts(0)]);
    // Its code is still busy with the first loop.
    let [(first, _)] = &t.stage.loops_to_run()[..] else {
        panic!("one loop to run");
    };
    let first = *first;
    t.cue(vec![t.starts(1)]);
    t.plays_on(0.2, |_, _| cutoff(600.0));
    assert_eq!(t.has(), Some(1));
    let clip = t.clips[0];
    t.cue(vec![Act::Launch { clip }]);
    t.stage.loop_came(first, cutoff(300.0).unwrap(), &finds);
    t.plays_on(2.5, |which, _| cutoff([300.0, 600.0][which]));
    assert_eq!((t.is(), t.has()), (300.0, Some(0)));
}

/// The player isn't there any more when the hand's turn is undone, so it's where the hand took it.
#[test]
fn an_undone_turn_leaves_it_where_a_player_that_has_stopped_had_it() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let edit = t.turns(900.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(2.5, gives);
    assert_eq!(t.is(), 900.0);
    t.undoes(edit);
    t.plays_on(2.6, gives);
    assert_eq!((t.is(), t.has()), (500.0, None));
}

fn amount(value: f64) -> Went {
    Some(Ok(sets("Both.amount", to(value))))
}

/// 90 % would become 36 dB, the end of the range.
/// The loop with 90 % is asked for before the swap and heard after it, and so are the ones that come later.
#[test]
fn a_number_is_never_heard_in_another_unit_until_there_is_new_code_or_a_new_start() {
    for is_new_code in [true, false] {
        let (mut t, node) = with_a("multiply");
        let gives = |_, _| amount(90.0);
        let is = |t: &Tried| t.stage.is_stored_at(node, "amount").unwrap();
        t.cue(vec![t.starts(0)]);
        t.plays_on(1.95, gives);
        assert_eq!((is(&t), t.has()), (90.0.into(), Some(0)));
        t.edits(Step::set(node, "is", "drive"));
        let stored = t.stage.sound().value(node, "set.amount").unwrap();
        for bars in [2.05, 2.5, 3.5, 4.5] {
            t.plays_on(bars, gives);
            assert_eq!((is(&t), t.has()), (stored.clone(), None), "at {bars}");
            assert_eq!(t.how(0), [PlayersSetting::IsGone]);
        }
        match is_new_code {
            true => drop(t.edits(Step::set(t.players[0], "code", "// 0, in dB"))),
            false => t.cue(vec![t.starts(0)]),
        }
        let gives = |_, _| amount(20.0);
        t.plays_on(6.5, gives);
        assert_eq!((is(&t), t.has()), (20.0.into(), Some(0)));
        assert_eq!(t.how(0), [PlayersSetting::Heard]);
    }
}

#[test]
fn once_the_first_node_is_back_the_player_is_heard_again() {
    let (mut t, node) = with_a("multiply");
    let gives = |_, _| amount(90.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let swap = t.edits(Step::set(node, "is", "drive"));
    t.plays_on(3.5, gives);
    assert_eq!(t.has(), None);
    t.undoes(swap);
    t.plays_on(5.5, gives);
    let is = t.stage.is_stored_at(node, "amount");
    assert_eq!((is, t.has()), (Some(90.0.into()), Some(0)));
}

/// Its first loop is asked for while the old node still sounds.
#[test]
fn new_code_that_comes_with_a_swap_is_read_for_the_new_node() {
    let (mut t, node) = with_a("multiply");
    let percent = |_, _| amount(90.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, percent);
    let ask = Ask::person(by("p1")).at(When::AtBar(5));
    let steps = vec![
        Step::set(node, "is", "drive"),
        Step::set(t.players[0], "code", "// 0, in dB"),
    ];
    t.stage.edit(steps, ask).unwrap();
    // The fifth bar's loop is the fifth.
    let gives = |_, n| amount(if n < 5 { 90.0 } else { 20.0 });
    let is = |t: &Tried| t.stage.is_stored_at(node, "amount").unwrap();
    t.plays_on(3.9, gives);
    assert_eq!(is(&t), 90.0.into());
    for bars in [4.1, 5.5, 6.5] {
        t.plays_on(bars, gives);
        assert_eq!((is(&t), t.has()), (20.0.into(), Some(0)), "at {bars}");
    }
}

#[test]
fn a_choice_that_the_new_node_lacks_doesnt_stop_the_player() {
    let (mut t, node) = with_a("filter");
    let gives = |_, _| {
        let mut gave = sets("Both.kind", Moves::To(Setting::Text("High".into())));
        gave.notes = Some(vec![]);
        Some(Ok(gave))
    };
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let is = |t: &Tried| t.stage.is_stored_at(node, "kind").unwrap();
    assert_eq!(is(&t), "High".into());
    t.edits(Step::set(node, "is", "noise"));
    t.plays_on(4.5, gives);
    assert_eq!((is(&t), t.has(), t.runs(0)), ("White".into(), None, true));
    let tracks = t.stage.performed(Ticks(0)).players;
    assert!(tracks[&t.tracks[0]].given.is_some(), "its notes play on");
}

/// The first turn was undone, so the player had it when the hand came again.
#[test]
fn a_second_turn_that_is_undone_leaves_it_where_the_player_had_it_then() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let first = t.turns(900.0);
    t.plays_on(1.6, gives);
    t.undoes(first);
    t.plays_on(1.8, gives);
    let second = t.turns(3_000.0);
    t.cue(vec![t.ends(0)]);
    t.plays_on(2.5, gives);
    assert_eq!(t.is(), 3_000.0);
    t.undoes(second);
    t.plays_on(2.7, gives);
    assert_eq!((t.is(), t.has()), (500.0, None));
}

#[test]
fn a_player_that_someone_else_starts_again_moves_its_settings_for_them() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    let ask = Ask::agent(by("a2")).at(When::Now);
    t.stage.cue("it", vec![t.starts(0)], ask).unwrap();
    t.plays_on(3.5, gives);
    let (player, who) = (t.players[0], Who::new("a2"));
    assert_eq!(t.mover(), Some(Mover::Player { player, who }));
}

/// What a player gave for this node is heard, and then the node is swapped. Gives what's heard before and after, and how it is.
fn swapped(
    [was, is]: [&'static str; 2],
    setting: &str,
    gave: Setting,
) -> ([Option<Value>; 2], PlayersSetting) {
    let (mut t, node) = with_a(was);
    let name = format!("Both.{setting}");
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| Some(Ok(sets(&name, Moves::To(gave.clone())))));
    let before = t.stage.is_stored_at(node, setting);
    t.edits(Step::set(node, "is", is));
    t.plays_on(1.7, |_, _| None);
    let after = t.stage.is_stored_at(node, setting);
    let how = t.how(0);
    ([before, after], how[0].clone())
}

#[test]
fn whole_numbers_and_choices_are_heard_and_a_swapped_node_never_gets_what_it_cant_have() {
    let four = Setting::Number(4.0);
    let ([before, _], _) = swapped(["phaser", "filter"], "dips", four);
    assert_eq!(before, Some(Value::Whole(4)));

    // The other node has other choices, and it plays its own.
    let high = Setting::Text("High".into());
    let ([before, after], how) = swapped(["filter", "noise"], "kind", high);
    assert_eq!(before, Some("High".into()));
    assert_eq!((after, how), (Some("White".into()), PlayersSetting::IsGone));

    // In the same unit it goes on, but never past the other's range.
    let most = Setting::Number(120.0);
    let ([before, after], how) = swapped(["echo", "phaser"], "feedback", most);
    assert_eq!(before, Some(120.0.into()));
    assert_eq!((after, how), (Some(90.0.into()), PlayersSetting::Heard));
}

/// Whoever takes an edit back doesn't expect the music to be different.
#[test]
fn new_code_that_is_cancelled_doesnt_make_the_player_look_its_names_up_again() {
    let mut t = tried(false);
    let gives = |_, _| cutoff(500.0);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, gives);
    t.edits(Step::set(t.filter, "name", "Low"));
    let ask = Ask::agent(by("a1")).at(When::AtBar(5));
    let step = Step::set(t.players[0], "code", "// 0, better");
    let edit = t.stage.edit(vec![step], ask).unwrap().unwrap();
    // The first loop with the new code is asked for before that.
    t.plays_on(3.9, gives);
    t.stage.cancel(edit.number, by("a1")).unwrap();
    t.plays_on(6.5, gives);
    assert_eq!((t.runs(0), t.is(), t.has()), (true, 500.0, Some(0)));
}

/// Not about settings, but it needs the same small song.
#[test]
fn a_clip_that_moves_to_another_track_takes_what_its_player_plays_with_it() {
    let mut t = tried(false);
    t.edits(Step::set(t.clips[1], "at", Ticks(100 * BAR)));
    t.cue(vec![t.starts(0)]);
    let answer = |_, _| {
        let note = Note {
            at: 3.0,
            pitch: 50.0,
            length: 0.5,
            velocity: 90.0,
        };
        let notes = Some(vec![note]);
        Some(Ok(Gave {
            notes,
            ..Gave::default()
        }))
    };
    let plays_on = |t: &Tried| {
        let all = t.stage.performed(Ticks(0)).players;
        let all = all.into_iter().filter(|(_, by)| by.given.is_some());
        all.map(|(track, _)| track).collect::<Vec<_>>()
    };
    t.plays_on(1.25, answer);
    assert_eq!(plays_on(&t), [t.tracks[0]]);
    t.edits(Step::set(t.clips[0], "in", t.tracks[1]));
    assert_eq!(plays_on(&t), [t.tracks[1]]);
}

#[test]
fn try_what_is_refused_while_its_removal_waits() {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    let (player, track, node, clip) = (t.players[0], t.tracks[0], t.filter, t.clips[0]);
    let later = || Ask::agent(by("a1")).at(When::AtBar(40));
    let ask = || Ask::person(by("p1")).at(When::Now);
    let removal = t.stage.edit(vec![Step::Remove(player)], later()).unwrap().unwrap();
    println!("TRY removal waits {} runs {}", removal.waiting.is_some(), t.runs(0));
    let said = t.stage.cue("stop", vec![Act::EndPlayer { player }], ask());
    println!("TRY stop the player: {:?} runs {}", said.map(|a| a.waiting.is_some()), t.runs(0));
    let removal = t.stage.edit(vec![Step::Remove(track)], later()).unwrap().unwrap();
    println!("TRY track's removal waits {}", removal.waiting.is_some());
    for act in [
        Act::Silence { track },
        Act::Solo { track },
        Act::Unsolo { track: Some(track) },
        Act::Back { track: Some(track) },
        Act::GiveBack { node, setting: "cutoff".into() },
        Act::Launch { clip },
    ] {
        let said = t.stage.cue("it", vec![act.clone()], ask());
        println!("TRY {act:?}: {:?}", said.map(|a| a.waiting.is_some()));
    }
}
