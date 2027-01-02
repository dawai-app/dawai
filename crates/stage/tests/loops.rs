//! Looping some bars, in examples: at 120 beats a minute in 4/4, a bar is 3,840 ticks, two seconds and 96,000 samples.
use common::{all_nodes, by};
use song::{Id, Kind, Part, Song, Step};
use stage::{Act, Ask, Asked, Landed, Loops, NextBar, Refused, Stage, Told, When};
use time::{Next, Ticks};

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

/// It plays, from the start of this bar.
fn playing(bar: i64) -> Stage {
    let mut stage = Stage::new(Song::new(all_nodes()), 48_000.0);
    stage.jump(start(bar));
    stage.play();
    stage
}

fn start(bar: i64) -> Ticks {
    Ticks((bar - 1) * BAR)
}

/// These bars, with both of them in it.
fn bars(first: i64, last: i64) -> Loops {
    let (from, to) = (start(first), start(last + 1));
    Loops::These { from, to }
}

fn person() -> Ask {
    Ask::person(by("person"))
}

fn agent(when: When) -> Ask {
    Ask::agent(by("agent")).at(when)
}

fn cue(stage: &mut Stage, act: Act, ask: Ask) -> Asked {
    stage.cue("a cue", vec![act], ask).unwrap()
}

fn loops(stage: &mut Stage, what: Loops, ask: Ask) -> Asked {
    cue(stage, Act::Loop(what), ask)
}

/// Another level, which is an edit like any other.
fn edit(stage: &mut Stage, ask: Ask) -> Asked {
    let level = stage.song().records().own_node(Id::MAIN, Part::Level);
    let new = -1.0 - stage.song().since(0).count() as f64;
    let step = Step::set(level.unwrap(), "set.level", new);
    stage.edit(vec![step], ask).unwrap().unwrap()
}

fn signature(stage: &mut Stage, top: i64, bottom: i64, ask: Ask) -> Asked {
    let id = stage.sound().of(Kind::Signature).next().unwrap().0;
    let steps = vec![Step::set(id, "top", top), Step::set(id, "bottom", bottom)];
    stage.edit(steps, ask).unwrap().unwrap()
}

/// In bars from 1, and how many samples have been played.
fn now(stage: &Stage) -> (f64, i64) {
    let now = stage.now();
    (1.0 + now.song.0 as f64 / BAR as f64, now.sample)
}

fn is_on(stage: &Stage) -> bool {
    stage.looping().is_some_and(|now| now.is_on)
}

/// The place in the song and the sample that something lands on, if it's waiting and has one.
fn lands(stage: &Stage, asked: &Asked) -> Option<(i64, i64)> {
    let all = stage.waiting();
    let line = all.iter().find(|line| line.number == asked.number);
    line.unwrap().lands.map(|at| (at.song.0, at.sample))
}

fn is_waiting(stage: &Stage, asked: &Asked) -> bool {
    stage
        .waiting()
        .iter()
        .any(|line| line.number == asked.number)
}

#[test]
fn it_starts_at_once_with_the_song_in_it_and_otherwise_goes_there_on_the_next_bar() {
    let mut stage = playing(2);
    stage.play_to(100);
    let inside = loops(&mut stage, bars(2, 3), person()).landed.unwrap();
    assert!(inside.goes_round && inside.turn.is_none());
    assert_eq!(now(&stage).1, 100);
    // Two bars and then back, on the exact sample.
    stage.play_to(2 * SAMPLES);
    assert_eq!(now(&stage), (2.0, 2 * SAMPLES));

    let outside = loops(&mut stage, bars(5, 6), person());
    assert!(outside.landed.unwrap().turn.is_some(), "it's on a bar line");
    assert_eq!(now(&stage), (5.0, 2 * SAMPLES));
    let mut stage = playing(2);
    stage.play_to(100);
    let outside = loops(&mut stage, bars(5, 6), person());
    assert_eq!(lands(&stage, &outside), Some((2 * BAR, SAMPLES)));
    assert!(stage.looping().is_none(), "it's only waiting");
    let landed = stage.play_to(SAMPLES + 1);
    assert_eq!(landed[0].turn.unwrap().at, start(5));
    assert!(is_on(&stage));
    // An agent's is for the next bar wherever the song is, and this one goes on until then.
    stage.play_to(SAMPLES + 200);
    let next = loops(&mut stage, bars(5, 5), agent(When::Bar));
    let landed = stage.play_to(2 * SAMPLES + 1);
    assert_eq!(landed[0].cues, [next.number]);
    assert_eq!(now(&stage).0.floor(), 5.0);
}

#[test]
fn a_jump_leaves_it_on_wherever_it_goes() {
    let mut stage = playing(1);
    loops(&mut stage, bars(1, 4), person());
    stage.play_to(100);
    let to = |bar| Act::Play {
        from: Some(start(bar)),
    };
    let away = cue(&mut stage, to(9), agent(When::Bar));
    assert!(is_on(&stage));
    // Taken back, it stays on.
    stage.cancel(away.number, by("agent")).unwrap();
    stage.play_to(4 * SAMPLES);
    assert_eq!(now(&stage).0, 1.0);
    // Inside it stays on, and one that's for just when the song goes back wins.
    stage.play_to(7 * SAMPLES + 100);
    cue(&mut stage, to(3), agent(When::Bar));
    stage.play_to(8 * SAMPLES + 1);
    assert_eq!(now(&stage).0.floor(), 3.0);
    assert!(is_on(&stage));
    stage.play_to(10 * SAMPLES);
    assert_eq!(now(&stage).0, 1.0);
    // Past it the song plays on, and doesn't go round.
    cue(&mut stage, to(9), agent(When::Beat));
    let kept = stage.looping().unwrap();
    assert!(kept.is_on && stage.goes_round_now().is_none());
    assert_eq!(stage.course().goes_round(), None);
    stage.play_to(20 * SAMPLES + 100);
    assert_eq!(now(&stage).0.floor(), 19.0);
    // Asked for once more, it's a jump on the next bar line.
    loops(&mut stage, bars(1, 4), person());
    stage.play_to(21 * SAMPLES);
    assert_eq!(now(&stage).0, 20.0);
    stage.play_to(21 * SAMPLES + 1);
    assert_eq!(now(&stage).0.floor(), 1.0);
}

/// The moment `loop` goes by what goes round now, and not by bars that the song only plays towards.
#[test]
fn a_loop_that_the_song_still_comes_to_doesnt_count_for_the_moment_loop() {
    let mut stage = playing(6);
    loops(&mut stage, bars(6, 7), person());
    stage.jump(start(3));
    stage.play_to(100);
    // So it's the next of every four bars.
    let top = edit(&mut stage, agent(When::Loop));
    assert_eq!(lands(&stage, &top), Some((start(5).0, 2 * SAMPLES)));
    stage.play_to(3 * SAMPLES + 100);
    let top = edit(&mut stage, agent(When::Loop));
    assert_eq!(lands(&stage, &top), Some((start(6).0, 5 * SAMPLES)));
}

#[test]
fn from_before_it_the_song_plays_into_it_and_goes_round() {
    let mut stage = playing(5);
    loops(&mut stage, bars(5, 6), person());
    stage.jump(start(3));
    assert!(is_on(&stage) && stage.goes_round_now().is_none());
    // Nothing goes round yet, so this is for the next of every four bars.
    stage.play_to(100);
    let top = edit(&mut stage, agent(When::Loop));
    assert_eq!(lands(&stage, &top), Some((start(5).0, 2 * SAMPLES)));
    // What the song never comes to has no moment, and the bars that come are those of the loop.
    let after = edit(&mut stage, agent(When::AtBar(9)));
    assert_eq!(lands(&stage, &after), None);
    let bars: Vec<i64> = next(&stage, 5).iter().map(|bar| bar.0).collect();
    assert_eq!(bars, [4, 5, 6, 5, 6]);
    stage.play_to(4 * SAMPLES);
    assert_eq!(now(&stage), (5.0, 4 * SAMPLES));
    assert!(stage.goes_round_now().is_some());
    // Paused and played before it, it's the same.
    stage.pause();
    stage.jump(start(4));
    stage.play();
    stage.play_to(7 * SAMPLES);
    assert_eq!(now(&stage), (5.0, 7 * SAMPLES));
}

/// Another signature, or one and back, moves the loop's bars. The song is elsewhere, and stays there.
#[test]
fn bars_that_change_leave_the_loop_on_and_a_song_outside_it_alone() {
    for bar in [2, 12] {
        let mut stage = playing(5);
        loops(&mut stage, bars(5, 8), person());
        stage.jump(start(bar));
        stage.play_to(100);
        let song = stage.now().song;
        signature(&mut stage, 7, 8, person());
        assert_eq!((stage.now().song, stage.waiting()), (song, vec![]));
        assert!(is_on(&stage));
        let kept = stage.looping().unwrap();
        assert_eq!(stage.course().round(), Some((kept.from, kept.to)));
        assert_eq!(stage.course().goes_round().is_some(), bar == 2);
    }
}

#[test]
fn a_loop_and_a_play_in_one_cue_go_together() {
    let play = |bar: Option<i64>| Act::Play {
        from: bar.map(start),
    };
    let paused = |bar| {
        let mut stage = playing(bar);
        stage.pause();
        stage
    };
    // Without a place it begins at the loop's start, wherever the song stood and whichever is named first.
    for stands in [2, 6, 20] {
        for turned_round in [false, true] {
            let mut acts = vec![Act::Loop(bars(5, 8)), play(None)];
            if turned_round {
                acts.reverse();
            }
            let mut stage = paused(stands);
            stage.cue("both", acts, agent(When::Bar)).unwrap();
            assert!(stage.is_playing() && stage.goes_round_now().is_some());
            assert_eq!(now(&stage).0, 5.0);
        }
    }
    // With one before the loop it plays into it.
    let acts = vec![play(Some(4)), Act::Loop(bars(5, 5))];
    let mut stage = paused(20);
    stage.cue("both", acts, agent(When::Bar)).unwrap();
    assert_eq!(now(&stage).0, 4.0);
    stage.play_to(3 * SAMPLES);
    assert_eq!(now(&stage).0, 5.0);
}

#[test]
fn an_end_moved_past_the_song_is_a_jump_and_the_old_loop_goes_on_until_then() {
    let mut stage = playing(3);
    loops(&mut stage, bars(1, 4), person());
    stage.play_to(SAMPLES + 100);
    // It's in bar 4, which goes out of it. The next bar line is where the old one goes back.
    let shorter = loops(&mut stage, bars(1, 3), person());
    assert_eq!(lands(&stage, &shorter), Some((0, 2 * SAMPLES)));
    assert_eq!(stage.looping().unwrap().to, start(5));
    // Longer again before that: it takes the other's place, and nothing jumps.
    let longer = loops(&mut stage, bars(1, 6), person());
    let landed = longer.landed.unwrap();
    assert!(landed.goes_round && landed.turn.is_none());
    assert!(!is_waiting(&stage, &shorter));
    stage.play_to(4 * SAMPLES);
    assert_eq!(now(&stage).0, 1.0);
}

#[test]
fn turned_off_the_song_plays_on_also_from_right_where_it_would_go_back() {
    for when in [When::Now, When::Bar] {
        let mut stage = playing(1);
        loops(&mut stage, bars(1, 2), person());
        stage.play_to(SAMPLES + 100);
        let level = edit(&mut stage, agent(When::Bar));
        assert_eq!(lands(&stage, &level), Some((0, 2 * SAMPLES)));
        let off = loops(&mut stage, Loops::Off, agent(when));
        // So that's where both land, and not where it would have gone back to.
        let there = Some((start(3).0, 2 * SAMPLES));
        assert_eq!(lands(&stage, &level), there, "{when}");
        if when == When::Bar {
            assert_eq!(lands(&stage, &off), there);
        }
        let landed = stage.play_to(3 * SAMPLES);
        assert_eq!(landed[0].at.song, start(3), "{when}");
        assert_eq!(now(&stage), (4.0, 3 * SAMPLES), "{when}");
        let kept = stage.looping().unwrap();
        assert!(!kept.is_on && kept.switched_by == Some(by("agent").who));
    }
}

#[test]
fn the_bars_are_worked_out_from_the_place_that_was_chosen() {
    let mut stage = playing(5);
    loops(&mut stage, bars(5, 8), person());
    let first = stage.looping().unwrap();
    // In 7/8, bar 5 begins earlier and the last one ends later.
    signature(&mut stage, 7, 8, person());
    let seven = stage.looping().unwrap();
    assert!(seven.from < first.from && seven.to > first.to, "{seven:?}");
    assert_eq!((seven.from.0 % 3_360, seven.to.0 % 3_360), (0, 0));
    assert!(seven.to.0 - first.to.0 < 3_360 && first.from.0 - seven.from.0 < 3_360);
    signature(&mut stage, 4, 4, person());
    assert_eq!(stage.looping().unwrap(), first, "never a wider one");
    assert!(is_on(&stage));
}

/// Asked for again from another place in the same bars, the newest place is what counts when the bars change.
#[test]
fn the_same_bars_chosen_again_follow_the_newest_place() {
    let within = Loops::These {
        from: Ticks(start(5).0 + 3_000),
        to: Ticks(start(8).0 + 100),
    };
    let after = |asked: &[Loops]| {
        let mut stage = playing(5);
        for what in asked {
            loops(&mut stage, *what, person());
        }
        signature(&mut stage, 1, 4, person());
        stage.looping().unwrap()
    };
    let only = after(&[bars(5, 8)]);
    assert_ne!(only, after(&[within]));
    assert_eq!(after(&[within, bars(5, 8)]), only);
}

/// Back in 4/4 the song is past the last bar, so it goes to the first by a cue like any other.
#[test]
fn if_its_bars_move_away_the_song_goes_there_on_the_next_bar() {
    let there = |stage: &mut Stage| {
        loops(stage, bars(5, 8), person());
        signature(stage, 7, 8, person());
        let to = stage.looping().unwrap().to;
        stage.jump(Ticks(to.0 - 10));
        signature(stage, 4, 4, person());
    };
    let mut stage = playing(5);
    there(&mut stage);
    let [line] = &stage.waiting()[..] else {
        panic!("{:?}", stage.waiting());
    };
    assert_eq!(
        (&line.title[..], line.who.id()),
        ("loop bars 5-8", "person")
    );
    let mut taken_back = stage.clone();
    stage.play_to(line.lands.unwrap().sample + 1);
    assert_eq!(now(&stage).0.floor(), 5.0);
    assert!(is_on(&stage));
    // Taken back, the song plays on.
    let landed = taken_back.cancel(line.number, by("person")).unwrap().landed;
    assert!(landed.unwrap().goes_round);
    assert!(is_on(&taken_back), "nobody turned it off");
    taken_back.play_to(4 * SAMPLES);
    assert!(now(&taken_back).0 > 12.0);
    // While it's paused nothing takes it there.
    let mut paused = playing(5);
    paused.pause();
    there(&mut paused);
    assert!(now(&paused).0 > 9.0 && is_on(&paused));
    assert_eq!(paused.waiting(), []);
}

/// Bars 5 to 8 should go round, and have moved away from under the song. `also` comes just before they do.
fn outside(also: impl Fn(&mut Stage)) -> Stage {
    let mut stage = playing(5);
    loops(&mut stage, bars(5, 8), person());
    signature(&mut stage, 7, 8, person());
    let to = stage.looping().unwrap().to;
    stage.jump(Ticks(to.0 - 10));
    also(&mut stage);
    signature(&mut stage, 4, 4, person());
    stage
}

/// The number of the cue that takes the song to them, and whether it does.
fn goes_there(stage: &Stage) -> Option<u64> {
    let all = stage.waiting();
    let mut own = all.iter().filter(|line| line.title == "loop bars 5-8");
    let number = own.next().map(|line| line.number);
    assert_eq!(own.next(), None);
    // The next bar line is a bar away at most.
    let mut stage = stage.clone();
    stage.play_to(stage.now().sample + SAMPLES);
    assert_eq!(number.is_some(), now(&stage).0.floor() == 5.0);
    number
}

/// #1162, as sessions 30259 and 3026338 had it. What waits for a later bar changes nothing about where the song goes now.
#[test]
fn whatever_waits_for_later_the_song_goes_to_the_bars_that_moved() {
    let far = |stage: &mut Stage| loops(stage, bars(20, 21), agent(When::AtBar(30)));
    let off = |stage: &mut Stage| loops(stage, Loops::Off, agent(When::AtBar(30)));
    // It was waiting before they moved, or is asked for after that.
    let before = outside(|stage| drop(far(stage)));
    let mut after = outside(|_| ());
    far(&mut after);
    for stage in [&before, &after] {
        assert!(goes_there(stage).is_some());
        assert_eq!(stage.waiting().len(), 2);
        // An "off" for later takes only the later one out.
        let mut stage = stage.clone();
        off(&mut stage);
        assert!(goes_there(&stage).is_some());
    }
    let there_already = outside(|stage| drop(off(stage)));
    assert!(goes_there(&there_already).is_some());
}

#[test]
fn taking_back_the_cue_for_the_bars_that_moved_leaves_the_song_where_it_is() {
    let mut stage = outside(|_| ());
    let own = goes_there(&stage).unwrap();
    // A person's for the same bar line takes its place, and it comes again when that's taken back.
    let other = loops(&mut stage, bars(20, 21), person().at(When::Bar));
    assert_eq!(goes_there(&stage), None);
    stage.cancel(other.number, by("person")).unwrap();
    let again = goes_there(&stage).unwrap();
    assert!(again > own && is_on(&stage));
    // Taken back itself, it doesn't come again, and what waits for later stays.
    let far = loops(&mut stage, bars(20, 21), agent(When::AtBar(30)));
    stage.cancel(again, by("person")).unwrap();
    assert!(is_on(&stage));
    let numbers: Vec<u64> = stage.waiting().iter().map(|line| line.number).collect();
    assert_eq!(numbers, [far.number]);
    let edited = edit(&mut stage, person());
    assert!(edited.landed.is_some());
    assert_eq!(goes_there(&stage), None);
}

/// In a pause too: another loop was to start by the bar line, and is taken back before the song plays on.
#[test]
fn what_is_taken_back_in_a_pause_leaves_the_song_going_to_the_bars_that_moved() {
    let mut cancelled = outside(|_| ());
    let other = loops(&mut cancelled, bars(20, 21), person().at(When::Bar));
    cancelled.pause();
    cancelled.cancel(other.number, by("person")).unwrap();
    let mut stopped = outside(|stage| drop(loops(stage, bars(20, 21), agent(When::Bar))));
    assert_eq!(goes_there(&stopped), None);
    stopped.pause();
    stopped.stop_agents(by("person")).unwrap();
    for mut stage in [cancelled, stopped] {
        stage.play();
        assert!(goes_there(&stage).is_some() && is_on(&stage));
    }
}

/// What would take the song back in goes with the loop, and with whoever takes the song elsewhere.
#[test]
fn once_the_loop_is_off_or_the_song_elsewhere_nothing_takes_it_back() {
    let mut outside = playing(5);
    loops(&mut outside, bars(5, 8), person());
    signature(&mut outside, 7, 8, person());
    let to = outside.looping().unwrap().to;
    outside.jump(Ticks(to.0 - 10));
    signature(&mut outside, 4, 4, person());
    let back = outside.waiting()[0].lands.unwrap();
    let turned_off: [fn(&mut Stage); 3] = [
        |stage| {
            loops(stage, Loops::Off, person());
        },
        |stage| stage.jump(start(20)),
        // It lands together with the one that would go back.
        |stage| {
            let from = Some(start(20));
            cue(stage, Act::Play { from }, agent(When::Bar));
        },
    ];
    for (n, off) in turned_off.into_iter().enumerate() {
        let mut stage = outside.clone();
        off(&mut stage);
        stage.play_to(back.sample + 2 * SAMPLES);
        assert!(is_on(&stage) == (n > 0) && stage.waiting().is_empty());
        assert!(now(&stage).0 > 9.0, "{n}: {:?}", now(&stage));
    }
}

/// The stage makes a cue itself on the way, and it's the same one each time.
#[test]
fn looking_ahead_to_where_its_bars_move_away_gives_no_numbers_out() {
    let mut stage = playing(5);
    loops(&mut stage, bars(5, 8), person());
    signature(&mut stage, 7, 8, person());
    let to = stage.looping().unwrap().to;
    stage.jump(Ticks(to.0 - 960));
    signature(&mut stage, 4, 4, agent(When::Beat));
    let until = stage.now().sample + 3 * SAMPLES;
    let first = stage.coming(until);
    assert!(first.iter().any(|landed| !landed.cues.is_empty()));
    assert_eq!(stage.coming(until), first);
    assert_eq!(stage.play_to(until), first);
}

#[test]
fn a_bar_inside_that_has_gone_by_comes_round_again() {
    let mut stage = playing(1);
    loops(&mut stage, bars(1, 4), person());
    stage.play_to(2 * SAMPLES + 100);
    let inside = edit(&mut stage, agent(When::AtBar(2)));
    let ahead = edit(&mut stage, agent(When::AtBar(4)));
    let outside = edit(&mut stage, agent(When::AtBar(9)));
    assert_eq!(lands(&stage, &inside), Some((BAR, 5 * SAMPLES)));
    assert_eq!(lands(&stage, &ahead), Some((3 * BAR, 3 * SAMPLES)));
    assert_eq!(lands(&stage, &outside), None);
    // One before the loop won't come, so it's refused as ever.
    let mut later = playing(5);
    loops(&mut later, bars(5, 6), person());
    let level = later.sound().own_node(Id::MAIN, Part::Level).unwrap();
    let steps = vec![Step::set(level, "set.level", -1.0)];
    let refused = later.edit(steps, agent(When::AtBar(2))).unwrap_err();
    assert!(refused.to_string().contains("gone by"), "{refused}");

    // Off again before that: it has gone by for good, and whoever asked is told.
    stage.take_news();
    loops(&mut stage, Loops::Off, person());
    assert_eq!(lands(&stage, &inside), Some((3 * BAR, 3 * SAMPLES)));
    assert_eq!(lands(&stage, &outside), Some((8 * BAR, 8 * SAMPLES)));
    let told = stage.take_news();
    let told = told.iter().find(|news| news.number == inside.number);
    let to = stage
        .waiting()
        .iter()
        .find(|w| w.number == inside.number)
        .unwrap()
        .lands;
    assert_eq!(told.unwrap().what, Told::WentBy { bar: 2, to });
    // On again, it stays the next bar.
    loops(&mut stage, Loops::On, person());
    assert_eq!(lands(&stage, &inside), Some((3 * BAR, 3 * SAMPLES)));
    let landed = stage.play_to(20 * SAMPLES);
    let landed: Vec<u64> = landed.into_iter().flat_map(|l| l.edits).collect();
    assert_eq!(landed, [inside.number, ahead.number]);
}

#[test]
fn a_newer_one_takes_the_place_of_one_that_waits() {
    let mut stage = playing(1);
    stage.play_to(100);
    let first = loops(&mut stage, bars(5, 8), agent(When::Bar));
    let other = Ask::agent(by("other")).at(When::FourBars);
    let second = loops(&mut stage, bars(9, 9), other);
    assert!(!is_waiting(&stage, &first));
    let news = stage.take_news();
    let bars_9 = Some("bar 9".to_string());
    let by_other = |bars| Told::OtherLoop {
        by: by("other").who,
        bars,
    };
    assert_eq!((news[0].to.id(), news[0].number), ("agent", first.number));
    assert_eq!(news[0].what, by_other(bars_9));
    // Turning it off later than that leaves it: that's a loop for a while.
    let off = loops(&mut stage, Loops::Off, agent(When::AtBar(9)));
    assert!(is_waiting(&stage, &second) && is_waiting(&stage, &off));
    // At the same moment it doesn't.
    let other = Ask::agent(by("other")).at(When::FourBars);
    loops(&mut stage, Loops::Off, other);
    assert!(!is_waiting(&stage, &second) && !is_waiting(&stage, &off));
    let news = stage.take_news();
    assert_eq!(news.last().unwrap().what, by_other(None));
}

#[test]
fn for_the_same_moment_a_persons_wins() {
    let mut stage = playing(1);
    stage.play_to(100);
    let ours = loops(&mut stage, bars(9, 9), person());
    let theirs = vec![Act::Loop(bars(5, 8))];
    let refused = stage.cue("loop", theirs.clone(), agent(When::Bar));
    let (number, by) = (ours.number, by("person").who);
    assert_eq!(refused, Err(Refused::PersonsLoop { number, by }));
    assert!(is_waiting(&stage, &ours));
    // The other way round it takes its place.
    stage.cancel(number, common::by("person")).unwrap();
    let theirs = stage.cue("loop", theirs, agent(When::Bar)).unwrap();
    loops(&mut stage, bars(9, 9), person());
    assert!(!is_waiting(&stage, &theirs));
    assert_eq!(stage.take_news().last().unwrap().number, theirs.number);
}

#[test]
fn while_paused_it_happens_at_once_and_what_waits_goes_on_waiting() {
    let mut stage = playing(2);
    stage.play_to(100);
    let waits = loops(&mut stage, bars(5, 6), person());
    stage.pause();
    assert!(is_waiting(&stage, &waits) && stage.now().song < start(3));
    stage.play();
    assert_eq!(lands(&stage, &waits), Some((2 * BAR, SAMPLES)));
    stage.pause();
    // Another one doesn't wait, and the song stays where it stands.
    let stands = stage.now().song;
    let there = loops(&mut stage, bars(7, 8), person());
    assert!(there.landed.is_some() && !is_waiting(&stage, &waits));
    assert!(is_on(&stage) && stage.now().song == stands);
    loops(&mut stage, Loops::Off, person());
    loops(&mut stage, Loops::On, person());
    assert_eq!(stage.now().song, stands);
    stage.jump(start(9));
    assert!(is_on(&stage));
    stage.play();
    stage.play_to(100 + 3 * SAMPLES);
    assert_eq!(now(&stage).0.floor(), 12.0);
}

/// The stage is ahead of what's heard, so a pause goes back by a little: here to before the loop came on, and to just before the
/// song went back.
#[test]
fn a_pause_stands_where_it_was_heard_and_at_the_start_where_it_goes_back() {
    let mut stage = playing(2);
    stage.play_to(100);
    loops(&mut stage, bars(5, 6), person());
    stage.play_to(SAMPLES + 400);
    stage.pause();
    let heard = |tick: Ticks, running: i64| Next {
        tick,
        running: Ticks(running),
    };
    stage.was_heard_to(heard(Ticks(2 * BAR - 7), BAR - 7));
    assert_eq!(
        (stage.now().song, stage.now().running),
        (Ticks(2 * BAR - 7), Ticks(BAR - 7))
    );
    assert!(is_on(&stage));
    stage.jump(start(5));
    stage.play();
    stage.play_to(stage.played() + 2 * SAMPLES);
    stage.pause();
    stage.was_heard_to(heard(start(7), 3 * BAR - 7));
    assert_eq!(stage.now().song, start(5));
}

#[test]
fn what_cannot_go_round_is_refused() {
    let mut stage = playing(1);
    let mut why = |acts: Vec<Act>| stage.cue("loop", acts, person()).unwrap_err().to_string();
    let to = |bar| Act::Play {
        from: Some(start(bar)),
    };
    let words = [
        (
            vec![Act::Loop(Loops::On)],
            "There's no loop to turn on. Say which bars.",
        ),
        (
            vec![Act::Loop(bars(17, 20)), Act::Loop(Loops::Off)],
            "Only one part of the song can loop at a time. Leave one of them out.",
        ),
        (
            vec![Act::Loop(bars(17, 20)), to(33)],
            "Bar 33 is after bars 17-20, so the song would never come to them. Leave one of them out.",
        ),
    ];
    for (acts, words) in words {
        assert_eq!(why(acts), words);
    }
    let same = Loops::These {
        from: start(3),
        to: start(3),
    };
    assert!(why(vec![Act::Loop(same)]).contains("can't go round"));
    // Inside them it's one jump after the other, all at once.
    let both = vec![Act::Loop(bars(17, 20)), to(18)];
    stage.cue("loop", both, person().at(When::Now)).unwrap();
    assert_eq!(now(&stage).0, 18.0);
    assert!(is_on(&stage));
    // Turning off what isn't there does nothing.
    loops(&mut stage, Loops::Remove, person());
    let nothing: Landed = loops(&mut stage, Loops::Off, person()).landed.unwrap();
    assert!(!nothing.goes_round && stage.looping().is_none());
}

/// Its number, the bar line it starts on as heard, and whether the song goes there, and only by what's waiting.
fn next(stage: &Stage, count: usize) -> Vec<(i64, i64, bool, bool)> {
    let line = |next: NextBar| {
        assert_eq!((next.running.0 % BAR, next.long.0), (0, BAR));
        (next.bar, next.running.0 / BAR, next.goes, next.waits)
    };
    stage.next_bars(count).into_iter().map(line).collect()
}

#[test]
fn the_next_bars_are_as_they_will_be_heard() {
    let mut stage = playing(1);
    let plain = |bar| (bar, bar - 1, false, false);
    assert_eq!(next(&stage, 3), [plain(1), plain(2), plain(3)]);
    loops(&mut stage, bars(1, 2), person());
    stage.play_to(100);
    let round = [plain(2), (1, 2, true, false), (2, 3, false, false)];
    assert_eq!(next(&stage, 3), round);
    // A loop, and then off again, both still to come.
    let other = loops(&mut stage, bars(5, 6), agent(When::Bar));
    loops(&mut stage, Loops::Off, agent(When::FourBars));
    // The second lands on the line where bars 1 and 2 would have gone back. By then the first goes round, and is off again. It
    // all comes just so.
    let waits = [
        (5, 1, true, true),
        (6, 2, false, false),
        (7, 3, false, false),
    ];
    assert_eq!(next(&stage, 3), waits);
    let mut plays = playing(1);
    loops(&mut plays, bars(1, 2), person());
    plays.play_to(100);
    loops(&mut plays, bars(5, 6), agent(When::Bar));
    loops(&mut plays, Loops::Off, agent(When::FourBars));
    for (bar, line, ..) in waits {
        plays.play_to(line * SAMPLES + 100);
        assert_eq!(now(&plays).0.floor(), bar as f64);
    }
    assert!(!is_on(&plays));
    stage.cancel(other.number, by("agent")).unwrap();
    // The song stops at the next beat that's a bar.
    cue(&mut stage, Act::Stop, agent(When::AtBar(2)));
    assert_eq!(next(&stage, 3), []);
}

/// The song goes to bar 10, where another one is due that goes on to bar 8. So bar 10 is never heard.
#[test]
fn the_next_bars_know_when_one_jump_leads_right_into_another() {
    let mut stage = playing(1);
    stage.play_to(100);
    let mut goes = |to, when| {
        let from = Some(start(to));
        cue(&mut stage, Act::Play { from }, agent(when));
    };
    goes(10, When::Bar);
    goes(8, When::AtBar(10));
    let bars: Vec<i64> = next(&stage, 3).iter().map(|bar| bar.0).collect();
    stage.play_to(SAMPLES + 100);
    assert_eq!(now(&stage).0.floor(), 8.0);
    assert_eq!(bars, [8, 9, 10]);
}

/// Ten hours, with the loop turned on and off and its ends moved: the clock is still on the exact sample.
#[test]
fn after_ten_hours_it_is_still_on_time() {
    let mut stage = playing(1);
    let mut bar = 1;
    for turn in 0..1_800 {
        let at = turn * 10 * SAMPLES;
        stage.play_to(at + 777);
        // Two bars from here on, with the song in the first. Ten bars are five times round.
        loops(&mut stage, bars(bar, bar + 1), person());
        stage.play_to(at + 9 * SAMPLES + 333);
        loops(&mut stage, Loops::Off, person());
        bar += 2;
        stage.play_to(at + 10 * SAMPLES);
        assert_eq!(now(&stage), (bar as f64, at + 10 * SAMPLES), "turn {turn}");
    }
}
