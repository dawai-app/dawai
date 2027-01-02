//! Where Play begins. "The play marker" in plan/core.md has the rules. How it goes along with bars is in moved_bars.rs, and
//! sessions.rs presses Play there among everything else.
//!
//! The song here ends after eight bars, where its two clips do.
use common::{by, movers::*};
use nodes as _;
use song::{ClipAt, Id, NewClip, RowAt};
use stage::{Act, Ask, Loops, OnTrack, Press, Stage, When};
use time::Ticks;

mod common;

fn person() -> Ask {
    Ask::person(by("p1"))
}

fn start(bar: i64) -> Ticks {
    Ticks((bar - 1) * BAR)
}

fn bars(first: i64, last: i64) -> Act {
    let (from, to) = (start(first), start(last + 1));
    Act::Loop(Loops::These { from, to })
}

fn in_the_grid(t: &mut Tried, which: usize, long: i64) -> Id {
    let (track, row) = (t.tracks[which], RowAt::New(format!("Row {which}")));
    let clip = NewClip {
        name: "Round".into(),
        repeats: Ticks(long * BAR),
        from: Ticks(0),
        notes: vec![],
        curves: vec![],
        signature: None,
        to: ClipAt::Grid { track, row },
    };
    let (clip, steps) = t.stage.make_steps(|song| {
        let mut draft = song.draft();
        let clip = draft.put_clip(clip).unwrap().clip;
        (clip, draft.steps().to_vec())
    });
    t.stage.edit(steps, person()).unwrap();
    clip
}

/// A person presses Play, which begins at the marker, or goes on.
fn presses_play(stage: &mut Stage, goes_on: bool) {
    stage.is_pressed(by("p1"), Press::Play);
    if !goes_on {
        stage.goes_to_the_marker(&by("p1").who);
    }
    stage.play();
    while stage.land_whats_due_here().is_some() {}
    stage.press_is_over();
}

/// Since when each launched clip plays, and who did that.
fn launched(stage: &Stage) -> Vec<(Id, Ticks, String)> {
    let all = stage.tracks().into_iter();
    all.filter_map(|line| match line.plays {
        OnTrack::Clip { clip, since, by } => Some((clip, since, by.to_string())),
        _ => None,
    })
    .collect()
}

#[test]
fn play_begins_at_the_marker_and_going_on_where_it_stopped() {
    let mut t = tried(false);
    assert_eq!(t.stage.play_marker(), Ticks(0));
    t.stage.play_to(SAMPLES / 2);
    let before = t.stage.now();
    t.stage.moves_the_play_marker(start(4));
    assert_eq!(t.stage.now(), before, "the song plays on where it is");
    t.stage.play_to(SAMPLES);
    assert_eq!(t.stage.now().song, start(2));
    t.stage.pause();
    presses_play(&mut t.stage, true);
    assert_eq!(t.stage.now().song, start(2));
    t.stage.pause();
    let played = t.stage.now().running;
    presses_play(&mut t.stage, false);
    let now = t.stage.now();
    assert_eq!((now.song, now.running), (start(4), played));
    // An agent's too, and with a place it begins there and leaves the marker alone.
    t.stage.pause();
    t.cue(vec![Act::Play {
        from: Some(start(6)),
    }]);
    assert_eq!(t.stage.now().song, start(6));
    // While it plays, one without a place does nothing.
    t.cue(vec![Act::Play { from: None }]);
    assert_eq!(t.stage.now().song, start(6));
    t.stage.pause();
    t.cue(vec![Act::Play { from: None }]);
    assert_eq!(t.stage.now().song, start(4));
    assert_eq!(t.stage.play_marker(), start(4));
}

#[test]
fn launched_clips_begin_at_their_top_with_play_and_go_on_with_the_other() {
    let mut t = tried(false);
    let [one, two] = [(0, 3), (1, 4)].map(|(which, long)| in_the_grid(&mut t, which, long));
    t.cue(vec![Act::Launch { clip: one }]);
    t.stage.play_to(SAMPLES);
    t.cue(vec![Act::Launch { clip: two }]);
    t.stage.play_to(5 * SAMPLES / 2);
    let were = launched(&t.stage);
    assert_eq!(were[0], (one, Ticks(0), "a1".into()));
    assert_eq!(were[1], (two, Ticks(BAR), "a1".into()));

    t.stage.pause();
    presses_play(&mut t.stage, true);
    assert_eq!(launched(&t.stage), were, "they go on where they were");
    t.stage.pause();
    t.stage.moves_the_play_marker(start(3));
    let before = t.stage.log_since(0).last().unwrap().number;
    presses_play(&mut t.stage, false);
    let now = t.stage.now();
    assert_eq!((now.song, now.running), (start(3), Ticks(5 * BAR / 2)));
    let anew = |who: &str| [one, two].map(|clip| (clip, now.running, who.to_string()));
    assert_eq!(launched(&t.stage), anew("p1"));
    // Whoever makes the plans is told that both begin afresh, once, and the log has it all in the one press.
    let told = t.stage.loops_moved().unwrap();
    assert_eq!(told.afresh, t.tracks);
    assert_eq!(t.stage.loops_moved(), None);
    assert_eq!(t.stage.log_since(before).count(), 1);

    // An agent's, right there again. Its launch in the same cue begins with the rest.
    t.stage.pause();
    let play = vec![Act::Launch { clip: one }, Act::Play { from: None }];
    let ask = Ask::agent(by("a1")).at(When::Now);
    let asked = t.stage.cue("play", play, ask).unwrap();
    assert_eq!(asked.landed.unwrap().afresh, t.tracks);
    assert_eq!(launched(&t.stage), anew("a1"));
    // With a place they stay in step with what they played.
    t.stage.play_to(4 * SAMPLES);
    t.stage.pause();
    t.cue(vec![Act::Play {
        from: Some(start(1)),
    }]);
    assert_eq!(launched(&t.stage), anew("a1"));
}

#[test]
fn a_marker_at_the_end_or_after_it_begins_the_song_at_its_start() {
    let mut t = tried(false);
    t.stage.play_to(20 * SAMPLES);
    assert_eq!(
        (t.stage.is_playing(), t.stage.now().song),
        (false, start(9))
    );
    // It would stop right there again, so going on is Play.
    t.stage.moves_the_play_marker(start(5));
    presses_play(&mut t.stage, true);
    assert_eq!(t.stage.now().song, start(5));
    for bar in [9, 30] {
        t.stage.pause();
        t.stage.moves_the_play_marker(start(bar));
        assert_eq!(t.stage.play_begins_at(), Ticks(0));
        presses_play(&mut t.stage, false);
        assert_eq!(t.stage.now().song, Ticks(0));
        assert_eq!(t.stage.play_marker(), start(bar), "it stays there");
    }
    // Unless something keeps it going there: bars that go round, or a launched clip.
    t.stage.pause();
    t.stage.cue("loop", vec![bars(30, 31)], person()).unwrap();
    presses_play(&mut t.stage, false);
    assert_eq!(t.stage.now().song, start(30));
    t.stage.pause();
    let clip = in_the_grid(&mut t, 0, 1);
    let off = vec![Act::Loop(Loops::Remove), Act::Launch { clip }];
    t.stage.cue("off", off, person()).unwrap();
    presses_play(&mut t.stage, false);
    assert_eq!(t.stage.now().song, start(30));
    assert!(t.stage.is_playing());
}

#[test]
fn a_persons_loop_takes_the_marker_along_and_nothing_else_does() {
    let mut t = tried(false);
    t.stage.pause();
    t.cue(vec![bars(3, 4)]);
    assert_eq!(t.stage.play_marker(), Ticks(0), "an agent's");
    // Without a place, a loop and a Play in one cue begin with the loop.
    t.cue(vec![Act::Play { from: None }, bars(5, 6)]);
    assert_eq!(t.stage.now().song, start(5));
    assert_eq!(t.stage.play_marker(), Ticks(0));
    t.stage.pause();
    let mut asks = |act: Act| {
        t.stage.cue("loop", vec![act], person()).unwrap();
        (t.stage.play_marker(), t.stage.now().song)
    };
    assert_eq!(asks(bars(2, 3)), (start(2), start(5)));
    for loops in [Loops::Off, Loops::On, Loops::Remove] {
        assert_eq!(asks(Act::Loop(loops)), (start(2), start(5)));
    }
    // At once while the song plays, also if the loop itself waits for the next bar line.
    t.stage.play();
    t.stage.play_to(t.stage.played() + 100);
    let asked = t.stage.cue("loop", vec![bars(7, 7)], person()).unwrap();
    assert!(asked.waiting.is_some());
    assert_eq!(t.stage.play_marker(), start(7));
}

/// The next bars in a pause are those that Play would give.
#[test]
fn the_next_bars_in_a_pause_are_from_the_marker() {
    let mut t = tried(false);
    t.stage.play_to(100);
    t.stage.pause();
    t.stage.moves_the_play_marker(start(6));
    let next = |t: &Tried| -> Vec<i64> {
        let all = t.stage.next_bars(3).into_iter();
        all.map(|bar| bar.bar).collect()
    };
    assert_eq!(next(&t), [6, 7, 8]);
    t.stage.moves_the_play_marker(start(20));
    assert_eq!(next(&t), [1, 2, 3]);
}
