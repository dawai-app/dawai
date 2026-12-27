//! Recording where something else happens too: another line, a typed value, bars that move, an undo.
use super::*;

/// A knob that's held goes on into the clip's own line and out of it again. One that was let go doesn't.
#[test]
fn a_held_knob_goes_on_into_another_line() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    let [first, second] = [2, 5].map(|bar| {
        let to = ClipAt::Song {
            track: t.track,
            at: Ticks((bar - 1) * BAR),
            long: Some(Ticks(BAR)),
        };
        t.clip(to, BAR, Some(6_000.0))
    });
    t.loops(1, 6);
    t.stage.play();
    t.records();
    t.to(2 * BEAT);
    t.hears_with(2 * BAR + BEAT, |now| Some(sweep((now - 2 * BEAT) / 2)));
    t.lets_go();
    let heard = t.heard.clone();
    t.to(4 * BAR + 1);
    assert!(!t.is_written());
    let held = t.is();
    t.to(5 * BAR + BEAT);
    assert_near(t.is(), held, "past the other clip");
    t.to(6 * BAR);
    t.hears(8 * BAR + BEAT);
    assert_same(&t.heard, &heard, (2 * BEAT, 2 * BAR + BEAT));
    let recorded = t.over();
    let songs = [(2 * BEAT, BAR), (2 * BAR, 4 * BAR)];
    assert_eq!(stretches(&recorded, None), songs);
    assert_eq!(stretches(&recorded, Some(first)), [(0, BAR)]);
    assert_eq!(stretches(&recorded, Some(second)), []);
}

#[test]
fn a_typed_value_is_a_turn_that_is_let_go_at_once() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.loops(1, 2);
    t.stage.play();
    let typed = [Step::set(t.filter, "set.cutoff", 3_000.0)];
    assert!(t.stage.records_an_edit(&typed, &by("p1")).is_none());
    t.records();
    t.to(BAR);
    let asked = t.stage.records_an_edit(&typed, &by("p1")).unwrap();
    let number = asked.unwrap().number;
    let mut facts = t.stage.song().change(number).unwrap().facts.iter();
    assert!(facts.any(|fact| fact.id().kind() == Kind::Point));
    // It isn't over on its own tick.
    assert!(t.is_written());
    assert_eq!(t.comes_back(), Some(Some(3 * BAR)));
    t.hears(3 * BAR);
    t.to(3 * BAR + 1);
    for (at, is) in &t.heard {
        assert_near(*is, 3_000.0, &format!("at {at}"));
    }
    assert!(!t.is_written());
    assert_eq!(t.stored(), 1_000.0);
    // Anything more than that stays an edit.
    let name = Step::set(t.filter, "name", "Low");
    let more = [typed[0].clone(), name];
    assert!(t.stage.records_an_edit(&more, &by("p1")).is_none());
}

/// `behind`: the bars go in before those that go round. Otherwise nothing goes round, and they go in further on.
#[test]
fn bars_that_go_in_elsewhere_leave_the_knob_where_it_is() {
    for behind in [true, false] {
        let mut t = tried();
        t.has_line(&[(0, 700.0), (14 * BAR, 900.0)]);
        if behind {
            t.loops(5, 8);
        }
        t.stage.jump(Ticks(4 * BAR));
        t.stage.play();
        t.records();
        t.to(BAR);
        t.turns(300.0);
        t.to(BAR + 100);
        t.lets_go();
        t.to(BAR + BEAT);
        // It waits for the next bar to be heard, but the song has it already.
        let at = Ticks(if behind { BAR } else { 11 * BAR });
        t.edits(Ask::agent(by("a1")), |draft| {
            draft.insert_bars(at, Ticks(2 * BAR), &[]).unwrap();
        });
        t.stage.writes_recording(&by("p1")).unwrap();
        t.to(2 * BAR + BEAT);
        assert_near(t.is(), 300.0, "after the bars went in");
        assert!(t.is_written());
        assert_eq!(t.comes_back(), Some(behind.then_some(5 * BAR)));
        let place = 5 * BAR + if behind { 2 * BAR } else { 0 };
        let wrote = [(place, place + BAR + BEAT)];
        assert_eq!(stretches(&t.over(), None), wrote, "behind: {behind}");
    }
}

/// Other music is under the song after this.
#[test]
fn bars_that_move_the_music_away_are_a_jump() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.stage.jump(Ticks(4 * BAR));
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(BAR + 100);
    t.lets_go();
    t.edits(Ask::person(by("p1")), |draft| {
        draft.insert_bars(Ticks(BAR), Ticks(2 * BAR), &[]).unwrap();
    });
    assert!(!t.is_written());
    assert_near(t.is(), 700.0, "another bar plays");
    t.writes();
    assert_eq!(stretches(&t.over(), None), [(7 * BAR, 7 * BAR + 100)]);
}

/// When the last window goes is dawai's to know.
#[test]
fn undoing_what_was_recorded_turns_it_off() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(BAR + BEAT);
    t.lets_go();
    let number = t.stage.song().since(0).last().unwrap().number;
    let before = t.stage.song().since(0).count();
    let undo = t.stage.undo(number, Ask::agent(by("a1"))).unwrap().number;
    assert_eq!(t.stage.recording(), None);
    t.to(3 * BAR);
    assert_near(t.is(), 700.0, "undone");
    assert_eq!(t.stage.song().since(0).count(), before + 1);
    t.stage.undo(undo, Ask::person(by("p1"))).unwrap();
    assert_eq!(t.stage.recording(), None);
}

/// It came into the bars that go round while it was held, so where they begin counts as a place. Or what was just recorded would be
/// written over the next time round.
#[test]
fn a_sweep_into_a_loop_comes_round_too() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(2 * BAR);
    t.loops(3, 4);
    t.hears_with(3 * BAR, |now| Some(sweep(now - 2 * BAR)));
    t.lets_go();
    assert_eq!(t.comes_back(), Some(Some(4 * BAR)));
    let heard = t.heard.clone();
    t.to(4 * BAR);
    t.hears(5 * BAR);
    assert_same(&t.heard, &heard, (2 * BAR, 3 * BAR));
}

/// What was let go before the drag stays as it was.
#[test]
fn a_given_up_drag_is_as_if_it_had_never_been() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    t.loops(1, 2);
    t.stage.play();
    t.records();
    t.to(BEAT);
    t.turns(300.0);
    t.to(2 * BEAT);
    t.lets_go();
    t.to(BAR);
    t.turns(5_000.0);
    t.to(BAR + BEAT);
    t.stage.gives_up(t.filter, "cutoff");
    assert_near(t.is(), 300.0, "given up");
    assert!(t.is_written());
    assert_eq!(t.comes_back(), Some(Some(2 * BAR + BEAT)));
    let line = t.stage.settings().pop().unwrap().line;
    assert!(matches!(line.by, Taker::Hand { on: None, .. }));
}

/// Its clip is still heard, but the song has it no more. The other knob is written all the same.
#[test]
fn a_clip_on_its_way_out_takes_no_other_knob_with_it() {
    let mut t = tried();
    let row = RowAt::New("Row 1".into());
    let track = t.track;
    let clip = t.clip(ClipAt::Grid { track, row }, 3 * BAR, None);
    let mut levels = t.song().of(Kind::Node).filter_map(|(node, record)| {
        let is_other = t.song().track_of(node) != Some(track);
        let is = record.get("is").and_then(Value::text);
        (is_other && is == Some("level")).then_some(node)
    });
    let level = levels.next().unwrap();
    drop(levels);
    t.stage.play();
    t.does(Act::Launch { clip });
    t.records();
    t.to(BAR);
    t.turns(300.0);
    let who = by("p1").who;
    assert!(t.stage.turns(level, "level", (-12.0).into(), &who));
    t.to(BAR + BEAT);
    let removes = vec![Step::Remove(clip)];
    let removed = t.stage.edit(removes, Ask::agent(by("a1")).at(When::Bar));
    assert!(removed.unwrap().unwrap().waiting.is_some());
    let went = t
        .stage
        .lets_go_recording(&[(t.filter, "cutoff".into())], &by("p1"));
    assert_eq!((went.unwrap().held, t.is()), (vec![], 300.0));
    // A typed value would be nowhere, so it's an ordinary edit.
    let typed = [Step::set(t.filter, "set.cutoff", 3_000.0)];
    assert!(t.stage.records_an_edit(&typed, &by("p1")).is_none());
    let level = t
        .stage
        .lets_go_recording(&[(level, "level".into())], &by("p1"));
    assert_eq!(level.unwrap().held.len(), 1);
    let recorded = t.over();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].setting, "level");
}

/// What it wrote before the clip began is in the song, and stays there until the undo. The rest is as if it had never been.
#[test]
fn a_drag_given_up_past_a_clips_edge_leaves_what_it_had_written() {
    let mut t = tried();
    t.has_line(&[(0, 700.0)]);
    let to = ClipAt::Song {
        track: t.track,
        at: Ticks(2 * BAR),
        long: Some(Ticks(BAR)),
    };
    let clip = t.clip(to, BAR, Some(6_000.0));
    t.stage.play();
    t.records();
    t.to(BAR);
    t.turns(300.0);
    t.to(2 * BAR + BEAT);
    assert_near(t.is(), 300.0, "held into the clip");
    t.stage.gives_up(t.filter, "cutoff");
    assert_near(t.is(), 6_000.0, "the clip's line has it back");
    assert!(!t.is_written());
    assert_eq!(t.comes_back(), None);
    let recorded = t.over();
    assert_eq!(stretches(&recorded, None), [(BAR, 2 * BAR)]);
    assert_eq!(stretches(&recorded, Some(clip)), []);
    t.stage.jump(Ticks(BAR));
    t.to(2 * BAR + BEAT + 1);
    assert_near(t.is(), 300.0, "what it had written");
    let number = t.stage.song().since(0).last().unwrap().number;
    let undo = Ask::person(by("p1")).at(When::Now);
    t.stage.undo(number, undo).unwrap();
    assert_near(t.is(), 700.0, "undone");
}

/// They aren't in what was recorded, and those in the middle of it are.
#[test]
fn bars_put_in_right_after_a_stretch_dont_lengthen_it() {
    for (at, until) in [(3 * BAR, 3 * BAR), (2 * BAR, 5 * BAR)] {
        let mut t = tried();
        t.has_line(&[(0, 700.0)]);
        t.stage.play();
        t.records();
        t.to(BAR);
        t.turns(300.0);
        t.to(2 * BAR);
        t.lets_go();
        t.to(3 * BAR);
        t.stage.jump(Ticks(8 * BAR));
        t.writes();
        t.to(3 * BAR + BEAT);
        t.edits(Ask::person(by("p1")), |draft| {
            draft.insert_bars(Ticks(at), Ticks(2 * BAR), &[]).unwrap();
        });
        assert_eq!(stretches(&t.over(), None), [(BAR, until)], "at {at}");
    }
}
