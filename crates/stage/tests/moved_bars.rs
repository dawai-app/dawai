//! What becomes of the loop, and of the song's place in it, when bars are put into the whole song or taken out of it. At 120 beats
//! a minute in 4/4, a bar is 3,840 ticks and 96,000 samples. Every bar has a clip of its own, so what plays can be named.
use common::{all_nodes, by};
use song::random::Dice;
use song::{AddTrack, ClipAt, Kind, NewClip, Part, Song, Step};
use stage::{Act, Ask, Asked, Loops, Stage, When};
use time::{Next, Ticks};

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;
const BARS: i64 = 24;

fn start(bar: i64) -> Ticks {
    Ticks((bar - 1) * BAR)
}

/// The clip of bar 7 is called 7.
fn a_song() -> Song {
    let mut song = Song::new(all_nodes());
    let mut draft = song.draft();
    let track = AddTrack {
        name: "Drums".into(),
        colour: None,
        after: None,
    };
    let track = draft.add_track(track).unwrap();
    for bar in 1..=BARS {
        let to = ClipAt::Song {
            track,
            at: start(bar),
            long: None,
        };
        let clip = NewClip {
            name: bar.to_string(),
            repeats: Ticks(BAR),
            from: Ticks(0),
            notes: vec![],
            curves: vec![],
            signature: None,
            to,
        };
        draft.put_clip(clip).unwrap();
    }
    let steps = draft.done().0;
    song.edit(steps, by("person")).unwrap();
    song
}

/// It goes round these bars and plays, from so many ticks into this one.
fn looping(first: i64, last: i64, bar: i64, into: i64) -> Stage {
    let mut stage = Stage::new(a_song(), 48_000.0);
    loops(&mut stage, bars(first, last));
    stage.jump(Ticks(start(bar).0 + into));
    stage.play();
    stage
}

/// These bars, with both of them in it.
fn bars(first: i64, last: i64) -> Loops {
    let (from, to) = (start(first), start(last + 1));
    Loops::These { from, to }
}

fn loops(stage: &mut Stage, what: Loops) {
    let ask = person().at(When::Now);
    stage.cue("loop", vec![Act::Loop(what)], ask).unwrap();
}

fn person() -> Ask {
    Ask::person(by("person"))
}

fn agent(when: When) -> Ask {
    Ask::agent(by("agent")).at(when)
}

/// So many bars go in before this one, or out from it on if that's below zero.
fn moves(stage: &mut Stage, bar: i64, count: i64, ask: Ask) -> Asked {
    let (at, long) = (start(bar), Ticks(count.abs() * BAR));
    let (steps, moved_bars) = stage.make_steps(|song| {
        let mut draft = song.draft();
        match count > 0 {
            true => draft.insert_bars(at, long, &[]).unwrap(),
            false => draft.remove_bars(at, Ticks(at.0 + long.0), &[]).unwrap(),
        }
        let (steps, outcome) = draft.done();
        (steps, outcome.moved_bars)
    });
    let ask = Ask { moved_bars, ..ask };
    stage.edit(steps, ask).unwrap().unwrap()
}

/// The first bar of the loop, the last, and whether it's on.
fn is_looping(stage: &Stage) -> Option<(i64, i64, bool)> {
    let now = stage.looping()?;
    assert!(now.from.0 % BAR == 0 && now.to.0 % BAR == 0);
    if now.is_on {
        let round = Some((now.from, now.to));
        let goes_there = stage.waiting().iter().any(|line| line.is_cue);
        assert!(stage.course().goes_round() == round || goes_there);
    }
    Some((now.from.0 / BAR + 1, now.to.0 / BAR, now.is_on))
}

/// The bar it's in, by its number.
fn is_in(stage: &Stage) -> i64 {
    stage.now().song.0 / BAR + 1
}

/// The clip that sounds at this place, if there's one, and how far into it that is.
fn plays_at(stage: &Stage, at: Ticks) -> Option<(String, i64)> {
    let mut clips = stage.sound().of(Kind::Clip);
    let time = |clip, field| stage.sound().value(clip, field)?.time();
    clips.find_map(|(clip, _)| {
        let into = at.0 - time(clip, "at")?.0;
        let is_in = (0..time(clip, "for")?.0).contains(&into);
        let name = stage.sound().name(clip)?.to_string();
        is_in.then_some((name, into))
    })
}

fn plays(stage: &Stage) -> Option<(String, i64)> {
    plays_at(stage, stage.now().song)
}

/// The clips in the loop, one for each bar.
fn in_the_loop(stage: &Stage) -> Vec<Option<String>> {
    let Some((first, last, _)) = is_looping(stage) else {
        return vec![];
    };
    let clip = |bar| Some(plays_at(stage, start(bar))?.0);
    (first..=last).map(clip).collect()
}

#[test]
fn it_goes_along_as_the_song_does() {
    // Where bars go in or out, how many, and the loop after that. It was bars 5 to 8.
    for (bar, count, after) in [
        (1, 4, Some((9, 12))),
        (5, 4, Some((9, 12))),
        (6, 4, Some((5, 12))),
        (9, 4, Some((5, 8))),
        (12, 4, Some((5, 8))),
        (1, -4, Some((1, 4))),
        (1, -2, Some((3, 6))),
        (3, -4, Some((3, 4))),
        (6, -2, Some((5, 6))),
        (8, -4, Some((5, 7))),
        (9, -4, Some((5, 8))),
        (5, -4, None),
        (3, -10, None),
    ] {
        let mut stage = looping(5, 8, 5, 0);
        let asked = moves(&mut stage, bar, count, person());
        let after = after.map(|(first, last)| (first, last, true));
        assert_eq!(is_looping(&stage), after, "{count} at {bar}");
        // And back.
        stage.undo(asked.number, person()).unwrap();
        assert_eq!(is_looping(&stage), Some((5, 8, true)), "{count} at {bar}");
        stage.play_to(20 * SAMPLES);
        assert!((5..=8).contains(&is_in(&stage)));
    }
}

#[test]
fn it_moves_when_the_edit_lands_and_the_same_music_goes_on() {
    let mut stage = looping(5, 8, 6, 0);
    stage.play_to(100);
    let asked = moves(&mut stage, 1, 4, agent(When::Bar));
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
    let landed = stage.play_to(SAMPLES + 100);
    assert_eq!(landed[0].edits, [asked.number]);
    assert_eq!(landed[0].turn.unwrap().at, start(11));
    assert_eq!(is_looping(&stage), Some((9, 12, true)));
    assert_eq!(plays(&stage).unwrap().0, "7");
    // Round and round from there.
    for bar in ["8", "5", "6", "7", "8", "5"] {
        stage.play_to(stage.played() + SAMPLES);
        assert_eq!(plays(&stage).unwrap().0, bar);
    }
    // In the middle of a tick it stays on the same part of it, so what comes next comes on the same sample.
    stage.play_to(stage.played() + 12_345);
    let same = stage.clone();
    stage.undo(asked.number, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
    for ticks in [1, 777, 9_999] {
        let running = Ticks(stage.now().running.0 + ticks);
        let [now, before] = [&stage, &same].map(|each| {
            let (sample, song) = each.course().place_of(running, each.time_map());
            (sample, plays_at(each, song))
        });
        assert_eq!(now, before);
    }
}

#[test]
fn right_where_it_goes_back_it_begins_again() {
    // The agent's edit lands on the end of bar 8, where bar 5 comes next.
    for (bar, count) in [(1, 4), (5, 4), (6, 4), (1, -4), (6, -2), (8, -1)] {
        let mut stage = looping(5, 8, 8, 100);
        moves(&mut stage, bar, count, agent(When::Bar));
        let landed = stage.play_to(SAMPLES + 10_000);
        // All at once, and with no cue to take it there.
        assert!(landed.len() == 1 && landed[0].cues.is_empty());
        let first = is_looping(&stage).unwrap().0;
        assert_eq!(is_in(&stage), first, "{count} at {bar}");
        assert_eq!(plays(&stage).unwrap().0, "5");
    }
    // If all of it goes, what came after the loop is next.
    let mut stage = looping(5, 8, 8, 100);
    moves(&mut stage, 5, -4, agent(When::Bar));
    stage.play_to(SAMPLES + 10_000);
    assert_eq!((is_looping(&stage), is_in(&stage)), (None, 5));
    assert_eq!(plays(&stage).unwrap().0, "9");
}

#[test]
fn in_bars_that_go_it_keeps_its_number_as_long_as_that_is_in_the_loop() {
    let mut stage = looping(5, 8, 6, 100);
    moves(&mut stage, 6, -1, person());
    assert_eq!(plays(&stage), Some(("7".into(), 100)));
    // Bar 8 isn't in it any more, so it goes to the first on the next bar line.
    let mut stage = looping(5, 8, 8, 100);
    moves(&mut stage, 7, -2, person());
    assert_eq!(is_looping(&stage), Some((5, 6, true)));
    assert_eq!(plays(&stage), Some(("10".into(), 100)));
    stage.play_to(SAMPLES);
    assert_eq!(plays(&stage).unwrap().0, "5");
    // Standing still it stays there, and the loop stays on.
    let mut stage = looping(5, 8, 8, 100);
    stage.pause();
    moves(&mut stage, 7, -2, person());
    assert_eq!(stage.now().song, Ticks(start(8).0 + 100));
    assert!(stage.looping().unwrap().is_on && stage.waiting().is_empty());
}

#[test]
fn a_song_outside_the_loop_keeps_its_number_and_the_loop_stays_on() {
    // Where the song is, where bars go in or out, and the loop after that. It was bars 5 to 8.
    for (bar, at, count, first, last) in [
        (3, 1, 4, 9, 12),
        (14, 1, 4, 9, 12),
        (12, 6, 2, 5, 10),
        (12, 6, -2, 5, 6),
        (2, 4, 1, 6, 9),
    ] {
        let mut stage = looping(5, 8, 5, 0);
        stage.jump(Ticks(start(bar).0 + 100));
        let asked = moves(&mut stage, at, count, person());
        let landed = asked.landed.as_ref().unwrap();
        assert!(landed.turn.is_none() && stage.waiting().is_empty());
        for (first, last) in [(first, last), (5, 8)] {
            let now = stage.looping().unwrap();
            assert_eq!((now.from, now.to), (start(first), start(last + 1)));
            assert!(now.is_on);
            assert_eq!(stage.now().song, Ticks(start(bar).0 + 100));
            assert_eq!(stage.course().goes_round().is_some(), bar <= last);
            if (first, last) != (5, 8) {
                stage.undo(asked.number, person()).unwrap();
            }
        }
    }
}

#[test]
fn without_a_loop_that_is_on_the_song_keeps_its_number() {
    let mut stage = looping(5, 8, 6, 100);
    loops(&mut stage, Loops::Off);
    let asked = moves(&mut stage, 1, 4, person());
    assert_eq!(is_looping(&stage), Some((9, 12, false)));
    assert_eq!(is_in(&stage), 6);
    assert!(asked.landed.unwrap().turn.is_none());
    loops(&mut stage, Loops::Remove);
    moves(&mut stage, 1, 4, person());
    assert_eq!((is_looping(&stage), is_in(&stage)), (None, 6));
}

#[test]
fn an_undo_leaves_what_someone_has_chosen_since() {
    let mut stage = looping(5, 8, 5, 0);
    let gone = moves(&mut stage, 5, -4, person());
    loops(&mut stage, bars(2, 3));
    stage.undo(gone.number, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((2, 3, true)));
    // Nor does it come back after another was chosen and removed.
    let mut stage = looping(5, 8, 5, 0);
    let gone = moves(&mut stage, 5, -4, person());
    loops(&mut stage, bars(5, 5));
    loops(&mut stage, Loops::Remove);
    stage.undo(gone.number, person()).unwrap();
    assert_eq!(is_looping(&stage), None);
    // Theirs goes along with its music all the same: bars 7 and 8 were 9 and 10.
    let mut stage = looping(5, 8, 5, 0);
    let gone = moves(&mut stage, 6, -2, person());
    loops(&mut stage, bars(7, 8));
    stage.undo(gone.number, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((9, 10, true)));
    // Turned off since, it's still the one, and stays off.
    let mut stage = looping(5, 8, 5, 0);
    let less = moves(&mut stage, 5, -2, person());
    loops(&mut stage, Loops::Off);
    stage.undo(less.number, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((5, 8, false)));
}

#[test]
fn undo_and_redo_go_there_and_back_again() {
    let mut stage = looping(5, 8, 5, 0);
    let mut last = moves(&mut stage, 4, -3, person()).number;
    for _ in 0..3 {
        assert_eq!(is_looping(&stage), Some((4, 5, true)));
        last = stage.undo(last, person()).unwrap().number;
        assert_eq!(is_looping(&stage), Some((5, 8, true)));
        last = stage.undo(last, person()).unwrap().number;
    }
    // One gesture that's started again and again, and then undone.
    let mut stage = looping(5, 8, 5, 0);
    let group = || person().in_group("cut").again();
    let first = moves(&mut stage, 5, -4, group()).number;
    assert_eq!(is_looping(&stage), None);
    // These steps are made on the song without the group.
    let again = |stage: &mut Stage, count: i64| {
        let (steps, moved_bars) = stage.make_steps(|song| {
            let mut draft = song.draft_again(&by("person").who, "cut").unwrap();
            let until = start(5 + count);
            draft.remove_bars(start(5), until, &[]).unwrap();
            let (steps, outcome) = draft.done();
            (steps, outcome.moved_bars)
        });
        let ask = Ask {
            moved_bars,
            ..group()
        };
        stage.edit(steps, ask).unwrap().unwrap();
    };
    for (count, after) in [(2, Some((5, 6, true))), (4, None), (1, Some((5, 7, true)))] {
        again(&mut stage, count);
        assert_eq!(is_looping(&stage), after);
    }
    stage.undo(first, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
}

#[test]
fn an_undo_that_overtakes_its_edit_moves_nothing() {
    let mut stage = looping(5, 8, 5, 100);
    let waits = moves(&mut stage, 1, 4, agent(When::FourBars));
    assert!(waits.waiting.is_some());
    stage.undo(waits.number, person()).unwrap();
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
    stage.play_to(9 * SAMPLES);
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
    assert_eq!(stage.waiting(), []);
    assert_eq!(in_the_loop(&stage)[0], Some("5".into()));
}

#[test]
fn what_agents_have_waiting_stays_with_its_bar_number() {
    let mut stage = looping(5, 8, 5, 100);
    let ask = agent(When::AtBar(12));
    let number = stage.cue("stop", vec![Act::Stop], ask).unwrap().number;
    let lands = |stage: &Stage| {
        let all = stage.waiting();
        let line = all.iter().find(|line| line.number == number);
        line.expect("it still waits").lands.map(|at| at.song)
    };
    assert_eq!(lands(&stage), None);
    moves(&mut stage, 1, 4, person());
    assert_eq!(lands(&stage), Some(start(12)));
    // So does a loop that waits.
    let two = vec![Act::Loop(bars(2, 3))];
    let ask = agent(When::AtBar(11));
    stage.cue("loop", two.clone(), ask).unwrap();
    moves(&mut stage, 1, -4, person());
    assert!(stage.waiting().iter().any(|line| line.acts == two));
}

#[test]
fn a_pause_before_it_is_heard_stands_where_the_music_is_now() {
    let mut stage = looping(5, 8, 7, 0);
    stage.play_to(10_000);
    // The player had only got to here.
    let heard = stage.course().next(9_000, stage.time_map());
    let was = plays(&stage).unwrap().0;
    moves(&mut stage, 1, 4, person());
    stage.pause();
    stage.was_heard_to(heard);
    assert_eq!(plays(&stage).unwrap().0, was);
    assert_eq!(is_in(&stage), 11);
}

/// An agent takes back its edit before the bar line both are for. So nothing happens there.
#[test]
fn an_edit_and_its_undo_that_land_together_move_nothing() {
    for (bar, count) in [(1, 4), (6, -2), (7, -1), (5, -4), (5, -3), (6, 2)] {
        for into in [100, 2_000] {
            let mut stage = looping(5, 8, 6, into);
            let mut same = stage.clone();
            let asked = moves(&mut stage, bar, count, agent(When::Bar));
            stage.undo(asked.number, agent(When::Bar)).unwrap();
            for _ in 0..6 {
                stage.play_to(stage.played() + SAMPLES);
                same.play_to(same.played() + SAMPLES);
                assert_eq!(is_looping(&stage), is_looping(&same), "{count} at {bar}");
                assert_eq!(stage.now(), same.now(), "{count} at {bar}");
            }
        }
    }
}

/// Whoever plays the song stopped right where the bars moved. They may have been told of that, or not yet.
#[test]
fn a_pause_right_where_the_bars_move_stands_in_the_same_music() {
    for knows in [false, true] {
        let mut stage = looping(5, 8, 7, 0);
        stage.play_to(10_000);
        let before = stage.course().next(10_000, stage.time_map());
        let was = plays(&stage);
        moves(&mut stage, 1, 4, person());
        let after = stage.course().next(10_000, stage.time_map());
        assert_eq!(before.running, after.running);
        // The stage is ahead of what's heard.
        stage.play_to(12_000);
        stage.pause();
        stage.was_heard_to(if knows { after } else { before });
        assert_eq!((plays(&stage), is_in(&stage)), (was, 11), "{knows}");
    }
}

/// Bars go in at the loop's third bar when it has just begun again, and what's heard is still in its last bar.
#[test]
fn a_pause_goes_by_the_music_that_was_heard_and_not_by_where_the_stage_is() {
    let mut stage = looping(5, 8, 8, 0);
    stage.play_to(SAMPLES - 500);
    let heard = stage.course().next(SAMPLES - 500, stage.time_map());
    let was = plays(&stage);
    stage.play_to(SAMPLES + 500);
    assert_eq!(is_in(&stage), 5);
    moves(&mut stage, 7, 2, person());
    assert_eq!(is_in(&stage), 5);
    stage.pause();
    stage.was_heard_to(heard);
    assert_eq!((plays(&stage), is_in(&stage)), (was, 10));
}

/// As dawai says it: the place is the one that was chosen, and the running tick what was heard.
#[test]
fn a_pause_before_a_jump_is_heard_stands_where_it_was_to_go() {
    for jumps_first in [false, true] {
        let mut stage = looping(5, 8, 7, 0);
        stage.play_to(10_000);
        let heard = stage.course().next(9_000, stage.time_map());
        let to = start(if jumps_first { 6 } else { 10 });
        if jumps_first {
            stage.jump(to);
        }
        moves(&mut stage, 1, 4, person());
        if !jumps_first {
            stage.jump(to);
        }
        stage.play_to(11_000);
        stage.pause();
        stage.was_heard_to(Next { tick: to, ..heard });
        assert_eq!(stage.now().song, start(10), "{jumps_first}");
        assert_eq!(plays(&stage).unwrap().0, "6");
    }
}

/// Bars in and out, undone and redone, by a person and an agent. The loop has the same clips in the same order, but for what went
/// out, with nothing new but empty bars. And what plays goes on, if it's still there.
#[test]
fn the_music_stays() {
    let (mut moved, mut gone, mut longer, mut marked) = (0, 0, 0, 0);
    for seed in 0..60 {
        let mut dice = Dice::new(seed);
        let first = dice.whole(1, 12);
        let last = first + dice.whole(0, 5);
        let mut stage = looping(first, last, first, 0);
        let mut changes: Vec<u64> = vec![];
        // The play marker is where the loop begins, and goes the same way. At the song's start it stays.
        let mut goes_along = true;
        for _ in 0..12 {
            stage.play_to(stage.played() + dice.whole(0, 300_000));
            let (before, played) = (in_the_loop(&stage), plays(&stage));
            let ask = match dice.one_in(2) {
                true => person(),
                false => agent(When::Now),
            };
            match changes.last().copied().filter(|_| dice.one_in(3)) {
                Some(last) => changes.push(stage.undo(last, ask).unwrap().number),
                None => {
                    let sign = if dice.one_in(2) { 1 } else { -1 };
                    let (bar, count) = (dice.whole(1, 14), sign * dice.whole(1, 3));
                    changes.push(moves(&mut stage, bar, count, ask).number);
                }
            }
            goes_along &= stage.play_marker() != Ticks(0);
            if stage.waiting().iter().any(|line| line.is_cue) {
                // It's still on its way into its bars.
                stage.play_to(stage.played() + SAMPLES);
                continue;
            }
            let after = in_the_loop(&stage);
            let Some((first, last, _)) = is_looping(&stage) else {
                gone += 1;
                loops(&mut stage, bars(3, 6));
                goes_along = true;
                stage.play_to(stage.played() + SAMPLES);
                continue;
            };
            if goes_along {
                assert_eq!(stage.play_marker(), start(first), "{seed}");
                marked += 1;
            }
            assert!((first..=last).contains(&is_in(&stage)), "{seed}");
            let clips = |all: &[Option<String>]| -> Vec<String> {
                let there = all.iter().flatten();
                there.cloned().collect()
            };
            let (had, has) = (clips(&before), clips(&after));
            // One of the two has everything of the other, in the same order.
            let (less, more) = match had.len() <= has.len() {
                true => (&had, &has),
                false => (&has, &had),
            };
            let mut all = more.iter();
            let is_there = |clip: &String| all.any(|one| one == clip);
            assert!(less.iter().all(is_there), "{seed}: {before:?}, {after:?}");
            longer += u32::from(after.len() > before.len());
            if let Some((clip, into)) = played
                && has.contains(&clip)
            {
                assert_eq!(plays(&stage), Some((clip, into)), "{seed}");
                moved += 1;
            }
        }
    }
    let counts = (moved, gone, longer, marked);
    let is_enough = moved > 100 && gone > 5 && longer > 20 && marked > 100;
    assert!(is_enough, "{counts:?}");
}

/// A place that a person has chosen since isn't taken away by an undo, not even if the edit had moved the marker right there.
#[test]
fn an_undo_leaves_the_marker_where_a_person_has_put_it_since() {
    for puts in [false, true] {
        let mut stage = looping(5, 8, 5, 0);
        stage.moves_the_play_marker(start(7));
        let asked = moves(&mut stage, 6, -2, person());
        assert_eq!(stage.play_marker(), start(6), "its music is gone");
        if puts {
            stage.moves_the_play_marker(start(6));
        }
        stage.undo(asked.number, person()).unwrap();
        // The bar that was number 8 then is there now, and has its number back.
        let is = if puts { 8 } else { 7 };
        assert_eq!(stage.play_marker(), start(is), "{puts}");
    }
}

/// The bars from the marker on go out, and it's where they were. So it is once they're back.
#[test]
fn an_undo_leaves_the_marker_at_the_first_of_the_bars_it_brings_back() {
    let mut stage = looping(9, 12, 9, 0);
    stage.moves_the_play_marker(start(5));
    let mut last = moves(&mut stage, 5, -2, person()).number;
    assert_eq!(stage.play_marker(), start(5));
    for _ in 0..3 {
        last = stage.undo(last, person()).unwrap().number;
        assert_eq!(stage.play_marker(), start(5));
    }
}

/// Bars that agents were to put in, and that never went in, aren't taken out again by what undoes them. That lands because of a
/// level, which a person has changed since and changed back.
#[test]
fn bars_that_agents_never_put_in_dont_move_the_loop_when_theyre_stopped() {
    // The bars' edit by itself, or undone again by the agent while it waited.
    for undone in [false, true] {
        let mut stage = looping(5, 8, 6, 100);
        let track = stage.song().records().of(Kind::Clip).next().unwrap();
        let track = track.1.owner().unwrap();
        let level = stage.sound().own_node(track, Part::Level).unwrap();
        let sets = |stage: &mut Stage, to: f64, ask: Ask| {
            let step = Step::set(level, "set.level", to);
            stage.edit(vec![step], ask).unwrap().unwrap().number
        };
        let later = || agent(When::AtBar(8));
        let bars = moves(&mut stage, 3, 2, later()).number;
        if undone {
            stage.undo(bars, later()).unwrap();
        }
        let theirs = sets(&mut stage, -30.0, later());
        let mine = sets(&mut stage, -10.0, person());
        stage.undo(mine, person()).unwrap();
        let before = (is_looping(&stage), is_in(&stage), plays(&stage));
        assert_eq!(before.0, Some((5, 8, true)));

        let stopped = stage.stop_agents(by("person")).unwrap();
        let undo = stopped.undo.unwrap();
        let landed = stopped.landed.unwrap().edits;
        assert!(landed.contains(&theirs) && landed.contains(&undo));
        assert!(!landed.contains(&bars));
        let now = (is_looping(&stage), is_in(&stage), plays(&stage));
        assert_eq!(now, before, "nothing went in, so nothing goes out");

        // Undoing it all puts them in at their bar, once.
        let again = stage.undo(undo, person()).unwrap().number;
        let now = (is_looping(&stage), is_in(&stage), plays(&stage));
        assert_eq!(now, before, "it waits for its bar again");
        let at_its_bar = plays_at(&stage, start(8));
        let landed = stage.play_to_next(10_000_000).unwrap();
        assert_eq!(landed.edits, [again]);
        let (loops, song) = match undone {
            true => ((5, 8, true), 8),
            false => ((7, 10, true), 10),
        };
        assert_eq!((is_looping(&stage), is_in(&stage)), (Some(loops), song));
        assert_eq!(plays(&stage), at_its_bar);
        stage.undo(again, person()).unwrap();
        assert_eq!((is_looping(&stage), is_in(&stage)), (before.0, 8));
        assert_eq!(plays(&stage), at_its_bar);
    }
}

/// An agent was to take bars out again that had landed. That's cancelled, so they stay in, and so does the loop.
#[test]
fn bars_that_agents_didnt_get_to_take_out_stay_in_when_theyre_stopped() {
    let mut stage = looping(5, 8, 6, 100);
    let bars = moves(&mut stage, 3, 2, person()).number;
    let before = (is_looping(&stage), is_in(&stage), plays(&stage));
    assert_eq!(before.0, Some((7, 10, true)));
    stage.undo(bars, agent(When::AtBar(10))).unwrap();
    let undo = stage.stop_agents(by("person")).unwrap().undo;
    let now = (is_looping(&stage), is_in(&stage), plays(&stage));
    assert_eq!(now, before);
    let again = stage.undo(undo.unwrap(), person()).unwrap().number;
    assert_eq!(is_looping(&stage), before.0, "it waits for bar 10 again");
    let landed = stage.play_to_next(10_000_000).unwrap();
    assert_eq!(landed.edits, [again]);
    assert_eq!(is_looping(&stage), Some((5, 8, true)));
}
