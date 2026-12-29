//! A tempo that someone moves while the song plays. At 120 beats a minute in 4/4 a bar is 3,840 ticks, two seconds and 96,000
//! samples.
//!
//! `STAGE_SEED` is the first random session and `STAGE_SESSIONS` how many, as in `sessions.rs`.
use common::{all_nodes, by};
use nodes as _; // a ramp only begins on a real node
use song::random::Dice;
use song::{Id, Kind, Song, Step, Who};
use stage::{Act, Ask, IsSet, Long, Loops, News, SetBy, Stage, TEMPOS, TempoBy, Told, When};
use std::collections::BTreeMap;
use time::{Course, Ticks};

mod common;

const BAR: i64 = 3_840;
const RATE: f64 = 48_000.0;
/// The most samples that a hand's move or the way back takes, with the 10 ms it may have to wait.
const MOVED: i64 = 480 + 1_950;

/// And the way back where the song has another tempo just at its end: 126 ms from 400 to 20.
const BACK: i64 = 480 + 6_100;

fn hand() -> Who {
    Who::new("p1")
}

fn playing() -> Stage {
    let mut stage = Stage::new(Song::new(all_nodes()), RATE);
    stage.play();
    stage
}

/// Macros in the song itself, each with where it stands and how far it moves the tempo, if it does.
fn with_macros<const N: usize>(all: [(f64, Option<f64>); N]) -> (Stage, [Id; N]) {
    let mut song = Song::new(translator::nodes());
    let made = all.map(|(value, tempo)| {
        let id = song.new_id(Kind::Node);
        let fields = [
            ("in", Id::SONG.into()),
            ("is", "macro".into()),
            ("name", "Energy".into()),
            ("on", true.into()),
            ("set.value", value.into()),
        ];
        let tempo = tempo.map(|by| ("tempo", by.into()));
        let step = Step::make(id, fields.into_iter().chain(tempo));
        song.edit(vec![step], by("p1")).unwrap();
        id
    });
    let mut stage = Stage::new(song, RATE);
    stage.play();
    stage.play_to(100);
    (stage, made)
}

fn turns(stage: &mut Stage, node: Id, to: f64) {
    assert!(stage.turns(node, "value", to.into(), &hand()));
}

/// A person types it. It's no change if it was that already.
fn types(stage: &mut Stage, node: Id, to: f64) -> Option<u64> {
    let step = Step::set(node, "set.value", to);
    let asked = stage.edit(vec![step], Ask::person(by("p1"))).unwrap();
    asked.map(|asked| asked.number)
}

/// A beat at the slowest tempo here, and a hand's move.
fn a_beat_later(stage: &mut Stage) -> f64 {
    stage.play_to(stage.played() + 48_000 + MOVED);
    stage.tempo()
}

fn is_near(is: f64, should: f64) {
    assert!((is - should).abs() < 0.01, "{is} isn't {should}");
}

/// Another tempo of the song's own, from this tick on or from its start.
fn sets_tempo(stage: &mut Stage, at: Ticks, bpm: f64) {
    let is_there =
        |(_, tempo): &(Id, &song::Record)| tempo.get("at").and_then(|time| time.time()) == Some(at);
    let mut all = stage.song().records().of(Kind::Tempo);
    let there = all.find(is_there).map(|(id, _)| id);
    drop(all);
    let step = match there {
        Some(id) => Step::set(id, "bpm", bpm),
        None => {
            let id = stage.make_steps(|song| song.new_id(Kind::Tempo));
            let then = "hold";
            Step::make(
                id,
                [
                    ("at", song::Value::Time(at)),
                    ("bpm", bpm.into()),
                    ("then", then.into()),
                ],
            )
        }
    };
    stage.edit(vec![step], Ask::person(by("p1"))).unwrap();
}

/// How many bars the song goes on from here in so many seconds.
fn goes(stage: &mut Stage, seconds: i64) -> f64 {
    let from = stage.now().running.0;
    stage.play_to(stage.played() + seconds * RATE as i64);
    (stage.now().running.0 - from) as f64 / BAR as f64
}

#[test]
fn a_hand_glides_there_and_it_stays_until_its_given_back() {
    let mut stage = playing();
    stage.play_to(100);
    let entries = stage.log_since(0).count();
    stage.turns_the_tempo(60.0, &hand());
    assert_eq!(stage.tempo(), 120.0, "it's no step");
    stage.play_to(100 + 960);
    assert!((80.0..100.0).contains(&stage.tempo()), "{}", stage.tempo());
    stage.play_to(100 + MOVED);
    assert_eq!(stage.tempo(), 60.0);
    assert!((goes(&mut stage, 8) - 2.0).abs() < 0.001);
    stage.lets_go_of_the_tempo(&hand());
    let taken = stage.tempo_taken().unwrap();
    let by = TempoBy::Hand {
        to: 60.0,
        on: false,
    };
    assert_eq!((taken.by, &taken.who), (by, &hand()));

    // The song has another one since, which is only heard once it's given back.
    sets_tempo(&mut stage, Ticks(0), 200.0);
    assert_eq!(stage.tempo(), 60.0);
    assert!(stage.gives_the_tempo_back(&hand()));
    assert_eq!((stage.tempo(), stage.tempo_taken()), (60.0, None));
    stage.play_to(stage.played() + MOVED);
    assert_eq!(stage.tempo(), 200.0);
    assert!(!stage.course().is_moved());
    assert!(
        !stage.gives_the_tempo_back(&hand()),
        "there's nothing to give back"
    );
    // Only the edit has an entry in the log.
    assert_eq!(stage.log_since(0).count(), entries + 1);
}

#[test]
fn of_many_moves_the_newest_counts_and_none_is_closer_than_10_ms() {
    let mut stage = playing();
    let mut all = vec![];
    for i in 0..500 {
        stage.turns_the_tempo(120.0 + i as f64 / 10.0, &hand());
        stage.play_to(stage.played() + 48);
        all.extend(stage.take_moves(None));
    }
    let began: Vec<i64> = all.iter().map(Course::began).collect();
    assert!(
        began.windows(2).all(|two| two[1] - two[0] >= 480),
        "{began:?}"
    );
    assert!(all.len() >= 45, "only {} moves", all.len());
    stage.play_to(stage.played() + MOVED);
    assert_eq!(stage.tempo(), 169.9);

    // They're handed out in order, up to where whoever plays the song wants them.
    let mut stage = playing();
    for _ in 0..3 {
        stage.turns_the_tempo(90.0, &hand());
        stage.play_to(stage.played() + 1_000);
    }
    assert_eq!(stage.take_moves(Some(1_000)).len(), 1);
    assert_eq!(stage.take_moves(None).len(), 2);
    assert_eq!(stage.take_moves(None).len(), 0);
}

#[test]
fn it_stays_within_what_a_song_can_have() {
    let mut stage = playing();
    for (to, is) in [
        (0.0, TEMPOS.0),
        (-5.0, TEMPOS.0),
        (1e9, TEMPOS.1),
        (f64::NAN, TEMPOS.1),
    ] {
        stage.turns_the_tempo(to, &hand());
        stage.play_to(stage.played() + MOVED);
        assert_eq!(stage.tempo(), is);
    }
    assert!(!stage.ramps_the_tempo(f64::NAN, Long::Bars(1), &hand()));
    // And that's just what a song can have.
    let id = stage.song().records().of(Kind::Tempo).next().unwrap().0;
    for (bpm, fits) in [
        (TEMPOS.0, true),
        (TEMPOS.1, true),
        (19.9, false),
        (400.1, false),
    ] {
        let steps = vec![Step::set(id, "bpm", bpm)];
        let went = stage.edit(steps, Ask::person(by("p1")));
        assert_eq!(went.is_ok(), fits, "{bpm}");
    }
}

#[test]
fn a_ramp_is_there_on_its_line_wherever_the_song_goes() {
    let mut stage = playing();
    stage.play_to(100);
    assert!(stage.ramps_the_tempo(60.0, Long::Ticks(Ticks(4 * BAR)), &hand()));
    let ends = Ticks(stage.now().running.0 + 4 * BAR);
    let round = Act::Loop(Loops::These {
        from: Ticks(0),
        to: Ticks(BAR),
    });
    stage
        .cue("loop", vec![round], Ask::person(by("p1")))
        .unwrap();
    let (mut last, mut jumped) = (stage.tempo(), false);
    while stage.now().running < ends {
        if !jumped && stage.tempo() <= 100.0 {
            jumped = true;
            stage.pause();
            stage.play();
            stage.jump(Ticks(500));
        }
        let left = (ends.0 - stage.now().running.0) as f64 / (4 * BAR) as f64;
        assert!((stage.tempo() - 60.0 - 60.0 * left).abs() < 0.02, "{left}");
        assert!(stage.tempo() <= last);
        last = stage.tempo();
        stage.play_to(stage.played() + 500);
    }
    stage.play_to(stage.played() + 100);
    assert_eq!(stage.tempo(), 60.0);

    // Nobody ramps it out of a hand, but that hand can.
    stage.turns_the_tempo(80.0, &hand());
    assert!(!stage.ramps_the_tempo(90.0, Long::Bars(1), &Who::new("a1")));
    assert!(stage.ramps_the_tempo(90.0, Long::Bars(1), &hand()));
    stage.turns_the_tempo(80.0, &hand());
    stage.lets_go_of_the_tempo(&Who::new("p2"));
    assert!(!stage.ramps_the_tempo(90.0, Long::Bars(1), &Who::new("a1")));
    stage.lets_go_of_the_tempo(&hand());
    assert!(stage.ramps_the_tempo(90.0, Long::Bars(1), &Who::new("a1")));
}

/// A cue can say no bars at all, and a step would be heard in what rings.
#[test]
fn the_shortest_ramp_still_glides() {
    let mut stage = playing();
    stage.play_to(100);
    let mut last = stage.tempo();
    assert!(stage.ramps_the_tempo(60.0, Long::Ticks(Ticks(0)), &hand()));
    for _ in 0..MOVED {
        stage.play_to(stage.played() + 1);
        assert!((stage.tempo() - last).abs() < 0.1, "from {last}");
        last = stage.tempo();
    }
    assert_eq!(last, 60.0);
    let IsSet::Line { from, to } = stage.tempo_was_set().next().unwrap().is.clone() else {
        panic!("it's a line")
    };
    assert_eq!((from.1, to.1), (120.0, 60.0));
    assert!((50..70).contains(&(to.0.0 - from.0.0)), "{from:?} {to:?}");
}

/// The way back goes to the tempo the song has where it gets there, also if it goes elsewhere on the way.
#[test]
fn it_goes_back_to_the_tempo_that_the_song_has_there() {
    for jumps in [false, true] {
        let mut stage = playing();
        sets_tempo(&mut stage, Ticks(BAR), 90.0);
        sets_tempo(&mut stage, Ticks(2 * BAR), 180.0);
        stage.turns_the_tempo(140.0, &hand());
        stage.play_to(5_000);
        // So close before the bar that the glide gets over it.
        stage.jump(Ticks(BAR - 20));
        stage.gives_the_tempo_back(&hand());
        stage.play_to(stage.played() + 400);
        if jumps {
            stage.jump(Ticks(2 * BAR + 50));
        }
        let mut last = stage.tempo();
        let to = if jumps { 180.0 } else { 90.0 };
        for _ in 0..MOVED {
            stage.play_to(stage.played() + 1);
            assert!(
                (stage.tempo() - last).abs() < 0.1,
                "a step from {last} to {}",
                stage.tempo()
            );
            last = stage.tempo();
        }
        assert_eq!((last, stage.course().is_moved()), (to, false));
    }
}

/// Right before a slow stretch the way back takes no longer than elsewhere.
#[test]
fn the_way_back_takes_as_long_as_a_hands_move() {
    let mut stage = playing();
    sets_tempo(&mut stage, Ticks(0), 350.0);
    sets_tempo(&mut stage, Ticks(BAR), 40.0);
    stage.turns_the_tempo(350.0, &hand());
    stage.play_to(5_000);
    stage.jump(Ticks(BAR - 20));
    let from = stage.played();
    stage.gives_the_tempo_back(&hand());
    while stage.course().is_moved() {
        stage.play_to(stage.played() + 10);
    }
    let took = stage.played() - from;
    assert!((1_850..2_000).contains(&took), "{took} samples");
    assert_eq!(stage.tempo(), 40.0);
}

/// While the song stands still nobody hears a step, and the next Play begins with the tempo as it is.
#[test]
fn it_can_be_moved_and_given_back_while_the_song_stands_still() {
    let mut stage = playing();
    // Between two ticks, as nearly always.
    stage.play_to(10_007);
    stage.pause();
    for to in [70.0, 80.0, 60.0] {
        stage.turns_the_tempo(to, &hand());
        assert_eq!(stage.tempo(), to);
    }
    stage.play();
    assert_eq!(stage.tempo(), 60.0);
    assert!((goes(&mut stage, 8) - 2.0).abs() < 0.001);
    stage.pause();
    stage.gives_the_tempo_back(&hand());
    assert_eq!((stage.tempo(), stage.course().is_moved()), (120.0, false));
    // On its way back when it's paused, it's back.
    stage.play();
    stage.turns_the_tempo(60.0, &hand());
    stage.play_to(stage.played() + MOVED);
    stage.gives_the_tempo_back(&hand());
    stage.play_to(stage.played() + 500);
    stage.pause();
    stage.jump(Ticks(0));
    assert_eq!((stage.tempo(), stage.course().is_moved()), (120.0, false));
}

/// Sums put it a little before the tick then, now and again, and that's still no way to go.
#[test]
fn moved_while_it_stands_still_on_a_tick_its_there_at_once() {
    let mut stage = playing();
    sets_tempo(&mut stage, Ticks(0), 400.0);
    for n in 0..300 {
        stage.jump(Ticks(n * 97));
        // At 400 beats a minute two ticks are 15 samples.
        stage.play_to(stage.played() + 15 * (n + 1));
        stage.pause();
        stage.turns_the_tempo(355.0, &hand());
        assert_eq!(stage.tempo(), 355.0, "{n}");
        stage.gives_the_tempo_back(&hand());
        stage.play();
    }
}

#[test]
fn the_record_says_who_had_it_and_at_what() {
    let mut stage = playing();
    let agent = Who::new("a1");
    stage.play_to(24_000);
    stage.ramps_the_tempo(180.0, Long::Bars(1), &agent);
    stage.play_to(48_000);
    for to in [100.0, 110.0, 115.0] {
        stage.turns_the_tempo(to, &hand());
        stage.play_to(stage.played() + 4_800);
    }
    let last = stage.now().running;
    stage.gives_the_tempo_back(&hand());
    stage.play_to(100_000);
    let all: Vec<_> = stage.tempo_was_set().cloned().collect();
    let [ramp, hands] = &all[..] else {
        panic!("{all:#?}")
    };
    assert_eq!(
        (ramp.by, &ramp.who, ramp.from),
        (SetBy::Ramp, &agent, Ticks(960))
    );
    let line = IsSet::Line {
        from: (Ticks(960), 120.0),
        to: (Ticks(960 + BAR), 180.0),
    };
    assert_eq!((&ramp.is, ramp.until), (&line, Some(hands.from)));
    assert_eq!(
        (hands.by, &hands.who, hands.until),
        (SetBy::Hand, &hand(), Some(last))
    );
    assert_eq!(hands.places.len(), 2);
    assert_eq!(hands.is_at(hands.from), IsSet::Still(100.0.into()));
    assert_eq!(hands.is_at(last), IsSet::Still(115.0.into()));
}

#[test]
fn nobody_gives_it_back_under_another_hand() {
    let mut stage = playing();
    let other = Who::new("a1");
    stage.turns_the_tempo(60.0, &hand());
    assert!(!stage.gives_the_tempo_back(&other));
    stage.play_to(MOVED);
    assert_eq!((stage.tempo(), stage.course().is_moved()), (60.0, true));
    // It's nobody's once the hand is off, and a ramp never is.
    stage.lets_go_of_the_tempo(&hand());
    assert!(stage.gives_the_tempo_back(&other));
    stage.play_to(stage.played() + MOVED);
    assert_eq!((stage.tempo(), stage.course().is_moved()), (120.0, false));
    assert!(stage.ramps_the_tempo(90.0, Long::Bars(1), &other));
    assert!(stage.gives_the_tempo_back(&hand()));
}

/// A cue of an agent's, and its number.
fn cue(stage: &mut Stage, acts: Vec<Act>, when: When) -> u64 {
    let ask = Ask::agent(by("a1")).at(when);
    stage.cue("it", acts, ask).unwrap().number
}

fn ramp(to: f64, over: Long) -> Act {
    Act::RampTempo { to, over }
}

#[test]
fn a_cue_ramps_it_ends_that_where_it_is_and_gives_it_back() {
    let mut stage = playing();
    stage.play_to(100);
    let number = cue(&mut stage, vec![ramp(60.0, Long::Bars(2))], When::Bar);
    stage.play_to(96_000);
    assert_eq!((stage.tempo(), stage.tempo_taken()), (120.0, None));
    let landed = plays_until(&mut stage, 2 * BAR);
    // Nothing else is told of it: no track, no setting and no other place.
    let mut only = landed[0].clone();
    assert_eq!((landed.len(), only.at.running), (1, Ticks(BAR)));
    assert_eq!(std::mem::take(&mut only.cues), [number]);
    assert!(only.turn.is_none() && only.settings.is_empty() && only.afresh.is_empty());
    let ramps = TempoBy::Ramp {
        cue: Some(number),
        from: (Ticks(BAR), 120.0),
        to: (Ticks(3 * BAR), 60.0),
    };
    assert_eq!(stage.tempo_taken().unwrap().by, ramps);
    assert!((stage.tempo() - 90.0).abs() < 0.1, "{}", stage.tempo());

    let is = stage.tempo();
    cue(&mut stage, vec![Act::EndTempoRamp], When::Now);
    stage.play_to(stage.played() + 100_000);
    assert!((stage.tempo() - is).abs() < 1e-6, "{} {is}", stage.tempo());
    assert_eq!(stage.tempo_taken().unwrap().who, Who::new("a1"));
    // With no length it's there like a hand's move.
    cue(
        &mut stage,
        vec![ramp(180.0, Long::Ticks(Ticks(0)))],
        When::Now,
    );
    assert!(stage.tempo() < 91.0, "it's no step");
    stage.play_to(stage.played() + MOVED);
    assert_eq!(stage.tempo(), 180.0);
    cue(&mut stage, vec![Act::GiveTempoBack], When::Now);
    stage.play_to(stage.played() + MOVED);
    assert_eq!((stage.tempo(), stage.course().is_moved()), (120.0, false));

    for to in [19.9, 400.1, f64::NAN] {
        let ask = Ask::agent(by("a1"));
        assert!(stage.cue("it", vec![ramp(to, Long::Bars(1))], ask).is_err());
    }
}

/// Only a ramp waits for Play.
#[test]
fn a_cues_ramp_waits_for_play_and_a_way_back_does_not() {
    let mut stage = playing();
    stage.turns_the_tempo(60.0, &hand());
    stage.lets_go_of_the_tempo(&hand());
    stage.play_to(MOVED);
    stage.pause();
    cue(&mut stage, vec![ramp(90.0, Long::Bars(1))], When::Bar);
    assert_eq!((stage.waiting().len(), stage.tempo()), (1, 60.0));
    cue(&mut stage, vec![Act::GiveTempoBack], When::Bar);
    assert_eq!((stage.waiting().len(), stage.tempo()), (1, 120.0));
    stage.play();
    plays_until(&mut stage, 3 * BAR);
    assert_eq!(stage.tempo(), 90.0);
}

/// Whichever is written first. The ramp begins where the jump goes, and what gives the tempo back at that moment is nothing.
#[test]
fn a_ramp_and_a_jump_in_one_cue() {
    let jump = Act::Play {
        from: Some(Ticks(8 * BAR)),
    };
    let acts = [ramp(60.0, Long::Bars(2)), jump, Act::GiveTempoBack];
    let mut all = vec![];
    for order in [[0, 1, 2], [2, 1, 0]] {
        let mut stage = playing();
        sets_tempo(&mut stage, Ticks(8 * BAR), 200.0);
        stage.play_to(100);
        stage.turns_the_tempo(90.0, &Who::new("a1"));
        stage.lets_go_of_the_tempo(&Who::new("a1"));
        stage.play_to(100 + MOVED);
        let acts = order.map(|n| acts[n].clone()).to_vec();
        cue(&mut stage, acts, When::Bar);
        let landed = plays_until(&mut stage, BAR + 1);
        assert_eq!(landed[0].turn.unwrap().at, Ticks(8 * BAR));
        assert!((stage.tempo() - 90.0).abs() < 0.1, "{}", stage.tempo());
        let from = stage.now();
        plays_until(&mut stage, 2 * BAR);
        assert!((stage.tempo() - 75.0).abs() < 0.1, "{}", stage.tempo());
        plays_until(&mut stage, 3 * BAR + 100);
        assert_eq!(stage.tempo(), 60.0);
        all.push((from, stage.now()));
    }
    assert_eq!(all[0], all[1]);
}

/// Each is a cue of its own, and all land on one bar.
#[test]
fn of_two_cues_at_one_moment_the_last_asked_for_counts() {
    let to = |to| ramp(to, Long::Ticks(Ticks(0)));
    for (acts, is) in [
        (vec![to(60.0), Act::GiveTempoBack], 120.0),
        (vec![Act::GiveTempoBack, to(60.0)], 60.0),
        (vec![to(60.0), Act::EndTempoRamp], 90.0),
        (vec![Act::GiveTempoBack, Act::EndTempoRamp], 120.0),
        (vec![to(60.0), to(70.0)], 70.0),
    ] {
        let mut stage = playing();
        stage.turns_the_tempo(90.0, &hand());
        stage.lets_go_of_the_tempo(&hand());
        stage.play_to(100 + MOVED);
        for act in &acts {
            cue(&mut stage, vec![act.clone()], When::Bar);
        }
        plays_until(&mut stage, 2 * BAR);
        assert_eq!(stage.tempo(), is, "{acts:?}");
    }
}

#[test]
fn a_hand_takes_it_from_an_agents_ramp_and_from_all_that_waits() {
    let mut stage = playing();
    stage.play_to(100);
    let runs = cue(&mut stage, vec![ramp(60.0, Long::Bars(4))], When::Bar);
    plays_until(&mut stage, 3 * BAR + 100);
    let there = Ticks(12 * BAR);
    let acts = vec![Act::GiveTempoBack, Act::Play { from: Some(there) }];
    let waits = cue(&mut stage, acts, When::Bar);
    let only = cue(&mut stage, vec![ramp(200.0, Long::Bars(1))], When::Bar);
    stage.take_news();
    let here = stage.tempo();
    stage.turns_the_tempo(100.0, &hand());
    let to = |number, what| News {
        to: Who::new("a1"),
        number,
        what,
    };
    let taken = || Told::TempoTaken { by: hand() };
    let ended = Told::TempoRampTaken {
        by: hand(),
        here,
        there: 60.0,
    };
    let told = [to(waits, taken()), to(only, taken()), to(runs, ended)];
    assert_eq!(stage.take_news(), told);
    // Every move after that tells nobody anything, and nobody can ask for it until the hand is off.
    stage.turns_the_tempo(101.0, &hand());
    assert_eq!(stage.take_news(), []);
    for act in [
        ramp(60.0, Long::Bars(1)),
        Act::EndTempoRamp,
        Act::GiveTempoBack,
    ] {
        let ask = Ask::agent(by("a1"));
        assert!(stage.cue("it", vec![act], ask).is_err());
    }
    // The rest of the cue that waited still happens.
    let landed = plays_until(&mut stage, 5 * BAR);
    let cues: Vec<_> = landed.iter().flat_map(|one| one.cues.clone()).collect();
    assert_eq!((cues, landed[0].turn.unwrap().at), (vec![waits], there));
    assert_eq!(stage.tempo(), 101.0);
    stage.lets_go_of_the_tempo(&hand());
    cue(&mut stage, vec![Act::GiveTempoBack], When::Now);
    stage.play_to(stage.played() + BACK);
    assert_eq!(stage.tempo(), 120.0);
}

/// One thing that's done to both stages of a session.
fn does(stage: &mut Stage, dice: &mut Dice) {
    let tempo = dice.whole(15, 420) as f64 + dice.whole(0, 9) as f64 / 10.0;
    let at = Ticks(dice.whole(0, 6 * BAR));
    let who = Who::new(dice.pick(["p1", "p2", "a1"]).unwrap());
    // The sessions without one stay as they were.
    let mut nodes = stage.song().records().naming_of(Id::SONG, Kind::Node);
    let energy = nodes.next().filter(|_| dice.one_in(4));
    drop(nodes);
    if let Some(energy) = energy {
        let to = (dice.whole(0, 8) as f64 * 12.5).into();
        match dice.whole(1, 4) {
            1 => {
                types(stage, energy, dice.whole(0, 100) as f64);
            }
            2 => {
                let ramp = ramps_it(energy, dice);
                let _ = stage.cue("macro", vec![ramp], Ask::person(by("p1")).at(When::Now));
            }
            _ => {
                stage.turns(energy, "value", to, &who);
            }
        }
        return;
    }
    let ask = match dice.one_in(2) {
        true => Ask::person(by("p1")),
        false => Ask::agent(by("a1")).at(dice.pick([When::Bar, When::Beat, When::Now]).unwrap()),
    };
    match dice.whole(1, 24) {
        1..=9 => stage.turns_the_tempo(tempo, &who),
        10..=12 => {
            let over = dice
                .pick([Long::Bars(1), Long::Ticks(Ticks(at.0 / 4))])
                .unwrap();
            stage.ramps_the_tempo(tempo, over, &who);
        }
        13 | 14 => drop(stage.gives_the_tempo_back(&who)),
        15 => stage.lets_go_of_the_tempo(&who),
        16 => {
            stage.pause();
            if dice.one_in(2) {
                stage.turns_the_tempo(tempo, &who);
            }
            stage.play();
        }
        17 => stage.jump(at),
        18 => {
            let to = Ticks(at.0 + dice.whole(1, BAR));
            let loops = match dice.one_in(3) {
                true => Loops::Off,
                false => Loops::These { from: at, to },
            };
            // An agent's is refused while a person's bars go round.
            let _ = stage.cue("loop", vec![Act::Loop(loops)], ask);
        }
        19 => {
            let at = Ticks(dice.whole(0, 4) * BAR);
            sets_tempo(stage, at, tempo.clamp(20.0, 400.0));
        }
        20 => {
            let level = stage.song().records().own_node(Id::MAIN, song::Part::Level);
            let to = -(dice.whole(1, 200) as f64) / 10.0;
            let step = Step::set(level.unwrap(), "set.level", to);
            stage.edit(vec![step], ask).unwrap();
        }
        _ => {
            let mut acts = vec![moves_it(dice)];
            if dice.one_in(3) {
                acts.push(Act::Play { from: Some(at) });
            }
            if dice.one_in(4) {
                acts.push(moves_it(dice));
            }
            // It's refused while someone else's hand is on it.
            let _ = stage.cue("tempo", acts, ask);
        }
    }
}

fn ramps_it(energy: Id, dice: &mut Dice) -> Act {
    Act::Ramp {
        node: energy,
        setting: "value".into(),
        to: dice.pick([0.0, 40.0, 100.0]).unwrap(),
        over: Long::Ticks(Ticks(dice.whole(0, 2 * BAR))),
    }
}

/// What a cue can do to the tempo.
fn moves_it(dice: &mut Dice) -> Act {
    let over = Long::Ticks(Ticks(dice.whole(0, 2 * BAR)));
    match dice.whole(1, 5) {
        1 => Act::EndTempoRamp,
        2 => Act::GiveTempoBack,
        _ => ramp(
            dice.whole(20, 400) as f64,
            dice.pick([Long::Bars(1), over]).unwrap(),
        ),
    }
}

/// However it's played, in one go or in small pieces, the song is on the same tick on every sample. No tick is left out or played
/// twice, the tempo never steps while nobody makes the song jump, and once it's given back it's the song's.
fn session(seed: u64) {
    let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
    let starts = || match seed.is_multiple_of(2) {
        true => with_macros([(50.0, Some(-60.0))]).0,
        false => playing(),
    };
    let (mut one, mut pieces) = (starts(), starts());
    for step in 0..60 {
        let mut same = dice.clone();
        does(&mut one, &mut dice);
        does(&mut pieces, &mut same);
        let to = one.played() + dice.pick([30, 300, 1_500, 30_000]).unwrap() * dice.whole(1, 4);
        let from = one.now().running;
        let in_one = one.play_to(to);
        let mut in_pieces = vec![];
        let (mut place, mut tempo) = (pieces.now(), pieces.tempo());
        while pieces.played() < to {
            let next = (pieces.played() + dice.whole(1, 40)).min(to);
            let much = next - pieces.played();
            let landed = pieces.play_to(next);
            let now = pieces.now();
            let gone = now.running.0 - place.running.0;
            // At 400 beats a minute 7.5 samples are one tick.
            assert!(
                (0..=much * 2 / 15 + 1).contains(&gone),
                "seed {seed}, {step}: {gone} ticks in {much}"
            );
            let now_is = pieces.tempo();
            let its_own = !pieces.course().is_moved();
            let steps = (now_is - tempo).abs();
            // From 20 to 400 in 40 ms is 81 ticks, so 4.7 in each, and at 400 there are 0.133 ticks in a sample.
            assert!(
                its_own || !landed.is_empty() || steps < 0.63 * much as f64 + 0.01,
                "seed {seed}, {step}: from {tempo} to {now_is} in {much}"
            );
            (place, tempo) = (now, now_is);
            in_pieces.extend(landed);
        }
        let numbers = |all: &[stage::Landed]| -> Vec<_> {
            all.iter()
                .map(|one| (one.at, one.edits.clone(), one.cues.clone()))
                .collect()
        };
        assert_eq!(numbers(&in_one), numbers(&in_pieces), "seed {seed}, {step}");
        assert_eq!(
            one.now(),
            pieces.now(),
            "seed {seed}, {step}, from {from:?}"
        );
        assert_eq!(one.course(), pieces.course(), "seed {seed}, {step}");
        assert_eq!(one.tempo_taken(), pieces.tempo_taken());
        // Whoever goes by the moves is where the stage is.
        let moves = [one.take_moves(None), pieces.take_moves(None)];
        assert_eq!(moves[0], moves[1], "seed {seed}, {step}");
    }
    // Nothing that waits moves it after this.
    one.turns_the_tempo(100.0, &hand());
    one.gives_the_tempo_back(&hand());
    // Whatever takes the song elsewhere on the way has it begin again from there.
    while !one.play_to(one.played() + BACK).is_empty() {}
    let own = one.time_map().bpm(one.now().song);
    // Between two ticks it's still the one before's. At the start of a loop that's the loop's last one.
    let end = (one.looping())
        .filter(|bars| bars.is_on && bars.from == one.now().song)
        .map_or(one.now().song, |bars| bars.to);
    let here = one.now().song;
    // Or the song has only just come to it.
    let near = [Ticks(end.0 - 1), Ticks((here.0 - 1).max(0)), here];
    let near = near.map(|at| one.time_map().bpm(at));
    assert!(!one.course().is_moved(), "seed {seed}");
    assert!(
        near.contains(&one.tempo()),
        "seed {seed}: {} isn't {own}",
        one.tempo()
    );
}

fn sessions(usual: u64) {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    let first = get("STAGE_SEED", 1);
    (first..first + get("STAGE_SESSIONS", usual)).for_each(session);
}

#[test]
fn a_moved_song_is_on_the_same_tick_however_its_played() {
    sessions(20);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_moved_song_is_on_the_same_tick_however_its_played_in_full() {
    sessions(100);
}

/// Plays on until this running tick is the next. At 400 beats a minute a tick has 7.5 samples, so 6 for each never go past it.
fn plays_until(stage: &mut Stage, running: i64) -> Vec<stage::Landed> {
    let mut landed = vec![];
    loop {
        let left = running - stage.now().running.0;
        if left <= 0 {
            return landed;
        }
        landed.extend(stage.play_to(stage.played() + left * 6));
    }
}

/// Something that can wait for a moment, or move the moments of others.
fn asks(stage: &mut Stage, dice: &mut Dice) -> Option<u64> {
    let when = [When::Now, When::Beat, When::Bar, When::FourBars, When::Loop];
    let when = match dice.one_in(6) {
        true => When::AtBar(dice.whole(1, 12)),
        false => dice.pick(when).unwrap(),
    };
    let ask = match dice.one_in(3) {
        true => Ask::person(by("p1")),
        false => Ask::agent(by("a1")),
    };
    let ask = ask.at(when);
    let at = Ticks(dice.whole(0, 6) * BAR);
    let set = |stage: &Stage, kind, field, to: song::Value| {
        let id = stage.song().records().of(kind).next().unwrap().0;
        vec![Step::set(id, field, to)]
    };
    // What's refused is refused in both.
    let asked = match dice.whole(1, 10) {
        1..=5 => {
            let level = stage.song().records().own_node(Id::MAIN, song::Part::Level);
            let to = -(dice.whole(1, 200) as f64) / 10.0;
            let steps = vec![Step::set(level.unwrap(), "set.level", to)];
            stage.edit(steps, ask)
        }
        6 => {
            let steps = set(stage, Kind::Signature, "top", dice.whole(2, 7).into());
            stage.edit(steps, ask)
        }
        7 => {
            let bpm = dice.whole(40, 300) as f64;
            let steps = set(stage, Kind::Tempo, "bpm", bpm.into());
            stage.edit(steps, ask)
        }
        8 => {
            let to = Ticks(at.0 + dice.whole(1, 3) * BAR);
            let loops = match dice.one_in(3) {
                true => Loops::Off,
                false => Loops::These { from: at, to },
            };
            return Some(stage.cue("loop", vec![Act::Loop(loops)], ask).ok()?.number);
        }
        9 => {
            let play = Act::Play { from: Some(at) };
            return Some(stage.cue("go", vec![play], ask).ok()?.number);
        }
        _ => {
            stage.jump(at);
            return None;
        }
    };
    Some(asked.ok()??.number)
}

/// The numbers of what was asked for, each with how many were before it. The cues that move the tempo have numbers too, so the
/// same thing hasn't the same one in both stages.
#[derive(Default)]
struct Which(BTreeMap<u64, usize>);

impl Which {
    fn asked(&mut self, number: Option<u64>) {
        let before = self.0.len();
        self.0.extend(number.map(|number| (number, before)));
    }

    fn of(&self, numbers: &[u64]) -> Vec<usize> {
        let all = numbers.iter().filter_map(|number| self.0.get(number));
        all.copied().collect()
    }
}

/// However the tempo is moved, everything that waits lands on the tick it would have landed on, and waits for the same one until
/// then.
fn lands_the_same(seed: u64) -> usize {
    let mut dice = Dice::new(seed.wrapping_mul(0x9e3779b97f4a7c15));
    let mut moves = Dice::new(seed + 1);
    let ((mut still, _), (mut moved, [energy])) = (
        with_macros([(50.0, Some(-60.0))]),
        with_macros([(50.0, Some(-60.0))]),
    );
    let (mut asked, mut its_own) = (Which::default(), Which::default());
    let mut count = 0;
    for step in 0..40 {
        let mut same = dice.clone();
        asked.asked(asks(&mut still, &mut dice));
        its_own.asked(asks(&mut moved, &mut same));
        let until = still.now().running.0 + dice.whole(1, 2 * BAR);
        let mut all = plays_until(&mut still, until);
        let mut its = vec![];
        while moved.now().running.0 < until {
            let to = moves.whole(20, 400) as f64;
            match moves.whole(1, 11) {
                10 => assert!(moved.turns(energy, "value", (to / 4.0).into(), &hand())),
                11 => {
                    let ask = Ask::person(by("p1")).at(When::Beat);
                    let act = ramps_it(energy, &mut moves);
                    moved.cue("tempo", vec![act], ask).unwrap();
                }
                7.. => {
                    let when = [When::Now, When::Beat, When::Bar, When::Loop];
                    let ask = Ask::person(by("p1")).at(moves.pick(when).unwrap());
                    let act = moves_it(&mut moves);
                    moved.cue("tempo", vec![act], ask).unwrap();
                }
                1 => drop(moved.gives_the_tempo_back(&hand())),
                2 => drop(moved.ramps_the_tempo(to, Long::Bars(1), &hand())),
                _ => moved.turns_the_tempo(to, &hand()),
            }
            let next = moved.now().running.0 + moves.whole(1, 900);
            its.extend(plays_until(&mut moved, next.min(until)));
        }
        count += all.len();
        let ticks = |all: &mut Vec<stage::Landed>, which: &Which| -> Vec<_> {
            let each = all.drain(..);
            let each = each.map(|one| {
                let what = [&one.edits, &one.cues].map(|all| which.of(all));
                (one.at.running, one.at.song, what)
            });
            each.filter(|(.., what)| what.iter().any(|all| !all.is_empty()))
                .collect()
        };
        assert_eq!(
            ticks(&mut all, &asked),
            ticks(&mut its, &its_own),
            "seed {seed}, {step}"
        );
        let waits = |stage: &Stage, which: &Which| -> Vec<_> {
            let all = stage.waiting().into_iter();
            all.filter(|one| one.title != "tempo")
                .map(|one| {
                    let lands = one.lands.map(|at| (at.running, at.song));
                    (which.of(&[one.number]), lands)
                })
                .collect()
        };
        assert_eq!(
            waits(&still, &asked),
            waits(&moved, &its_own),
            "seed {seed}, {step}"
        );
        assert_eq!(still.now().song, moved.now().song, "seed {seed}, {step}");
    }
    count
}

#[test]
fn a_moved_tempo_changes_no_moment() {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    let (first, count) = (get("STAGE_SEED", 1), get("STAGE_SESSIONS", 30));
    let landed: usize = (first..first + count).map(lands_the_same).sum();
    assert!(landed as u64 > 10 * count, "only {landed} landed");
}

#[test]
fn a_macro_takes_the_tempo_over_a_beat_and_at_0_the_song_has_it_again() {
    // It stands half up from before, and nobody has turned it.
    let (mut stage, [energy]) = with_macros([(50.0, Some(-40.0))]);
    stage.jump(Ticks(BAR));
    stage.play_to(stage.played() + 10_000);
    assert_eq!((stage.tempo(), stage.tempo_taken()), (120.0, None));

    let from = stage.now().running.0;
    turns(&mut stage, energy, 51.0);
    let by = TempoBy::Macro {
        node: energy,
        to: 99.6,
    };
    let taken = stage.tempo_taken().unwrap();
    assert_eq!((taken.by, &taken.who), (by, &hand()));
    // More of the same drag doesn't bring it there any sooner.
    let mut last = stage.tempo();
    for i in 1..=20 {
        plays_until(&mut stage, from + i * 40);
        assert!((0.0..1.5).contains(&(last - stage.tempo())), "{i}: {last}");
        last = stage.tempo();
        turns(&mut stage, energy, 51.0 + i as f64 / 4.0);
    }
    assert!(last > 98.5, "{last}");
    plays_until(&mut stage, from + 961);
    is_near(stage.tempo(), 97.6);

    // Then it's as quick as a hand on the tempo.
    turns(&mut stage, energy, 100.0);
    stage.play_to(stage.played() + MOVED);
    is_near(stage.tempo(), 80.0);
    turns(&mut stage, energy, 0.0);
    stage.play_to(stage.played() + MOVED);
    assert_eq!((stage.tempo(), stage.tempo_taken()), (120.0, None));
    assert!(!stage.course().is_moved());
    // Letting go is no turn.
    types(&mut stage, energy, 0.0);
    assert_eq!(stage.tempo_taken(), None);
}

#[test]
fn a_ramp_of_a_macro_and_the_tempo_end_on_the_same_tick() {
    let (mut stage, [energy]) = with_macros([(0.0, Some(30.0))]);
    let ramps = |stage: &mut Stage, to| {
        let act = Act::Ramp {
            node: energy,
            setting: "value".into(),
            to,
            over: Long::Bars(1),
        };
        cue(stage, vec![act], When::Bar);
    };
    ramps(&mut stage, 100.0);
    plays_until(&mut stage, BAR + BAR / 2);
    assert!((stage.tempo() - 135.0).abs() < 0.2, "{}", stage.tempo());
    plays_until(&mut stage, 2 * BAR - 20);
    assert!(
        (149.0..149.95).contains(&stage.tempo()),
        "{}",
        stage.tempo()
    );
    plays_until(&mut stage, 2 * BAR + 1);
    is_near(stage.tempo(), 150.0);

    // Down again, a jump on the way doesn't end it, and then the song has its own.
    ramps(&mut stage, 0.0);
    plays_until(&mut stage, 3 * BAR + BAR / 2);
    stage.jump(Ticks(0));
    assert!((stage.tempo() - 135.0).abs() < 0.2, "{}", stage.tempo());
    plays_until(&mut stage, 4 * BAR - 20);
    assert!(stage.tempo_taken().is_some() && stage.tempo() > 120.05);
    plays_until(&mut stage, 4 * BAR + 1);
    assert_eq!((stage.tempo(), stage.tempo_taken()), (120.0, None));
    assert!(!stage.course().is_moved());

    // Stopping one stops both. Since the jump, bars begin half a bar later.
    ramps(&mut stage, 100.0);
    plays_until(&mut stage, 5 * BAR);
    let act = Act::EndRamp {
        node: energy,
        setting: "value".into(),
    };
    cue(&mut stage, vec![act], When::Now);
    assert!((a_beat_later(&mut stage) - 135.0).abs() < 0.2);
}

#[test]
fn a_hand_on_the_tempo_wins_until_its_off_and_the_macro_is_turned_again() {
    let (mut stage, [energy]) = with_macros([(0.0, Some(-20.0))]);
    turns(&mut stage, energy, 50.0);
    is_near(a_beat_later(&mut stage), 110.0);
    stage.turns_the_tempo(140.0, &hand());
    turns(&mut stage, energy, 100.0);
    is_near(a_beat_later(&mut stage), 140.0);
    stage.lets_go_of_the_tempo(&hand());
    types(&mut stage, energy, 100.0);
    is_near(a_beat_later(&mut stage), 140.0);
    turns(&mut stage, energy, 50.0);
    is_near(a_beat_later(&mut stage), 110.0);
    // Given back, it waits for the next turn too.
    assert!(stage.gives_the_tempo_back(&hand()));
    is_near(a_beat_later(&mut stage), 120.0);
    turns(&mut stage, energy, 100.0);
    is_near(a_beat_later(&mut stage), 100.0);
}

#[test]
fn macros_add_up_also_through_each_other_and_an_undo_is_a_turn() {
    let (mut stage, [energy, dirt, other]) =
        with_macros([(0.0, Some(-20.0)), (0.0, Some(-10.0)), (0.0, None)]);
    // Half of what the other one does goes to Energy too.
    let id = stage.make_steps(|song| song.new_id(Kind::Cable));
    let fields = [
        ("from", song::Value::Id(other)),
        ("to", energy.into()),
        ("into", "value".into()),
        ("amount", 50.0.into()),
    ];
    let connects = vec![Step::make(id, fields)];
    stage.edit(connects, Ask::person(by("p1"))).unwrap();
    types(&mut stage, energy, 25.0);
    is_near(a_beat_later(&mut stage), 115.0);
    types(&mut stage, dirt, 100.0);
    is_near(a_beat_later(&mut stage), 105.0);
    let last = types(&mut stage, other, 100.0);
    is_near(a_beat_later(&mut stage), 95.0);
    stage.undo(last.unwrap(), Ask::person(by("p1"))).unwrap();
    is_near(a_beat_later(&mut stage), 105.0);

    // Another amount is heard while a macro has the tempo, and taking it off moves nothing.
    let sets = |stage: &mut Stage, step| {
        stage.edit(vec![step], Ask::person(by("p1"))).unwrap();
        a_beat_later(stage)
    };
    is_near(sets(&mut stage, Step::set(dirt, "tempo", 20.0)), 135.0);
    is_near(sets(&mut stage, Step::clear(dirt, "tempo")), 135.0);
}
