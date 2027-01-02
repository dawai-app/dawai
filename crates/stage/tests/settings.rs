//! Settings that a hand, a ramp or a player has taken from the song, with the program's own nodes. At 120 beats a minute in 4/4, a
//! bar is 3,840 ticks and 96,000 samples.
use nodes as _;
use song::{
    By, ClipAt, Id, Kind, NewClip, NewCurve, NewNote, RowAt, Song, Step, Swap, Timed, Value, Who,
};
use stage::{
    Act, Ask, Asked, CantKeep, InAFile, IsSet, Keep, Long, Loops, Mover, Next, Stage, Taker,
    ToKeep, Told, When, WhichBars,
};
use time::{BarBeat, Ticks};
use translator::Translator;

#[path = "settings/random.rs"]
mod random;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn hand() -> Who {
    Who::new("p1")
}

/// A song with one track, and one node on it.
fn tried(is: &str) -> (Stage, Id) {
    let mut song = Song::new(translator::nodes());
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let node = song.new_id(Kind::Node);
    let fields = [
        ("in", track.into()),
        ("is", is.into()),
        ("name", "It".into()),
        ("on", true.into()),
    ];
    steps.push(Step::make(node, fields));
    song.edit(steps, by("p1")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    (stage, node)
}

fn does(stage: &mut Stage, step: Step) -> u64 {
    let asked = stage.edit(vec![step], Ask::person(by("p1")));
    asked.unwrap().unwrap().number
}

/// What the list says each setting is set to.
fn list(stage: &Stage) -> Vec<(String, IsSet)> {
    let all = stage.settings().into_iter();
    all.map(|one| (one.setting, one.is)).collect()
}

fn still(setting: &str, value: impl Into<Value>) -> Vec<(String, IsSet)> {
    vec![(setting.into(), IsSet::Still(value.into()))]
}

#[test]
fn a_hand_holds_the_newest_of_its_turns_that_isnt_undone() {
    let (mut stage, filter) = tried("filter");
    // On the bar's line itself an agent's undo would land at once.
    stage.play_to(100);
    let turn = |stage: &mut Stage, x: f64| does(stage, Step::set(filter, "set.cutoff", x));
    let first = turn(&mut stage, 300.0);
    let second = turn(&mut stage, 900.0);
    let edits = vec![(Some(first), 300.0.into()), (Some(second), 900.0.into())];
    let held = Taker::Hand {
        on: None,
        before: None,
        edits,
    };
    assert!(stage.takes(filter, "cutoff", held, &hand()));
    assert_eq!(list(&stage), still("cutoff", 900.0));

    let person = || Ask::person(by("p1"));
    let undo = stage.undo(second, person()).unwrap().number;
    assert_eq!(list(&stage), still("cutoff", 300.0));
    let redo = stage.undo(undo, person()).unwrap().number;
    assert_eq!(list(&stage), still("cutoff", 900.0));
    stage.undo(redo, person()).unwrap();
    assert_eq!(list(&stage), still("cutoff", 300.0));
    // An agent's undo is only heard at the next bar, so until then it still holds.
    let ask = Ask::agent(by("a1"));
    assert!(stage.undo(first, ask).unwrap().waiting.is_some());
    assert_eq!(list(&stage), still("cutoff", 300.0));
    stage.play_to(SAMPLES + 1);
    assert_eq!(list(&stage), []);
    assert_eq!(stage.is_at(filter, "cutoff"), Some(1_000.0));

    // While it's on the knob, only where it is now counts.
    let on = Some(500.0.into());
    let turning = Taker::Hand {
        on,
        before: None,
        edits: vec![],
    };
    stage.takes(filter, "cutoff", turning, &hand());
    assert_eq!(list(&stage), still("cutoff", 500.0));
    assert!(stage.settings()[0].is_moving);
    // There's nothing to undo where it was let go on what was stored.
    let edits = vec![(None, 500.0.into())];
    stage.takes(
        filter,
        "cutoff",
        Taker::Hand {
            on: None,
            before: None,
            edits,
        },
        &hand(),
    );
    assert_eq!(list(&stage), still("cutoff", 500.0));
    assert!(!stage.settings()[0].is_moving);
}

#[test]
fn a_ramp_goes_by_the_running_clock_wherever_the_song_goes() {
    let (mut stage, filter) = tried("filter");
    let ramp = Taker::Ramp {
        cue: 7,
        from: (Ticks(BAR), 200.0),
        to: (Ticks(3 * BAR), 3_200.0),
    };
    assert!(stage.takes(filter, "cutoff", ramp, &Who::new("a1")));
    let is = |stage: &Stage| stage.is_at(filter, "cutoff").unwrap().round();
    assert_eq!(is(&stage), 200.0);
    stage.play_to(2 * SAMPLES);
    assert_eq!(is(&stage), 800.0);
    stage.jump(Ticks(40 * BAR));
    assert_eq!(is(&stage), 800.0);
    assert!(stage.settings()[0].is_moving);
    // A player that begins now counts from here.
    let performed = stage.performed(stage.now().running);
    let line = IsSet::Line {
        from: (Ticks(-BAR), 200.0),
        to: (Ticks(BAR), 3_200.0),
    };
    assert_eq!(performed.settings[&filter]["cutoff"], line);
    stage.play_to(3 * SAMPLES);
    assert_eq!(is(&stage), 3_200.0);
    assert!(!stage.settings()[0].is_moving);
    stage.play_to(30 * SAMPLES);
    assert_eq!(is(&stage), 3_200.0);
}

/// A swapped node keeps its id. One value it can't have would keep the engine from the whole plan.
#[test]
fn a_setting_is_only_held_while_its_node_has_it_in_the_same_unit() {
    let left = |value: f64| Taker::Left {
        value: value.into(),
    };
    let (mut stage, node) = tried("delay");
    stage.takes(node, "time", left(300.0), &hand());
    assert!(!stage.takes(node, "nothing", left(1.0), &hand()));
    assert_eq!(list(&stage), still("time", 300.0));
    // In beats, and not in milliseconds.
    let swap = does(&mut stage, Step::set(node, "is", "echo"));
    assert_eq!(list(&stage), []);
    assert!(stage.performed(Ticks(0)).settings.is_empty());
    let ask = Ask::person(by("p1"));
    stage.undo(swap, ask).unwrap();
    assert_eq!(list(&stage), still("time", 300.0));
    // It has none at all.
    does(&mut stage, Step::set(node, "is", "filter"));
    assert_eq!(list(&stage), []);

    // The same setting with a shorter range.
    let (mut stage, node) = tried("drive");
    stage.takes(node, "tone", left(300.0), &hand());
    does(&mut stage, Step::set(node, "is", "room"));
    assert_eq!(stage.is_at(node, "tone"), Some(500.0));

    let (mut stage, node) = tried("filter");
    does(&mut stage, Step::Remove(node));
    assert!(!stage.takes(node, "cutoff", left(300.0), &hand()));
}

/// A window shows the new node while its swap waits. 90 % of a multiply would be 90 dB of the drive that still sounds.
#[test]
fn a_number_for_a_node_that_isnt_heard_yet_never_goes_to_the_one_that_is() {
    let amount = |stage: &Stage| {
        let sounds = stage.sound();
        let node = sounds.of(Kind::Node).find(|(_, node)| {
            let is = node.get("is").and_then(Value::text);
            is == Some("drive") || is == Some("multiply")
        });
        let is = node.unwrap().1.get("is").unwrap().text().unwrap();
        (is.to_string(), list(stage))
    };
    let drive = |set| ("drive".to_string(), set);
    // With the hand on it from before the swap, and only from after it.
    for was_on in [true, false] {
        let (mut stage, node) = tried("drive");
        does(&mut stage, Step::set(node, "set.amount", 6.0));
        stage.play_to(100);
        if was_on {
            assert!(stage.turns(node, "amount", 10.0.into(), &hand()));
        }
        let before = list(&stage);
        let swap = vec![Step::set(node, "is", "multiply")];
        let swap = stage.edit(swap, Ask::agent(by("a1"))).unwrap().unwrap();
        assert!(!stage.turns(node, "amount", 90.0.into(), &hand()));
        assert_eq!(amount(&stage), drive(before));
        if was_on {
            assert!(!stage.settings()[0].is_in_the_songs_unit);
        }
        // Letting go is an edit, and so is a typed value.
        let ninety = does(&mut stage, Step::set(node, "set.amount", 90.0));
        let (is, set) = amount(&stage);
        assert!(is == "multiply" || set.is_empty(), "{is} {set:?}");
        stage.play_to(SAMPLES + 100);
        assert_eq!(amount(&stage), ("multiply".to_string(), vec![]));
        assert!(stage.turns(node, "amount", 80.0.into(), &hand()));
        stage.gives_up(node, "amount");
        // And nothing of it is left for the drive.
        let eight = does(&mut stage, Step::set(node, "set.amount", 8.0));
        let undo = |stage: &mut Stage, n| stage.undo(n, Ask::person(by("p1")));
        assert!(undo(&mut stage, swap.number).is_err(), "8 % would be 8 dB");
        for number in [eight, ninety, swap.number] {
            undo(&mut stage, number).unwrap();
        }
        stage.play_to(2 * SAMPLES + 100);
        assert_eq!(list(&stage), []);
    }
}

/// It lets go on what the new node has stored, so there's no edit that would bring the swap forward.
#[test]
fn a_hand_that_lets_go_while_a_swap_waits_is_off() {
    let (mut stage, node) = tried("drive");
    does(&mut stage, Step::set(node, "set.amount", 6.0));
    stage.play_to(100);
    assert!(stage.turns(node, "amount", 10.0.into(), &hand()));
    let swap = vec![Step::set(node, "is", "multiply")];
    let swap = stage.edit(swap, Ask::agent(by("a1"))).unwrap().unwrap();
    assert!(!stage.turns(node, "amount", 90.0.into(), &hand()));
    let same = vec![Step::set(node, "set.amount", 6.0)];
    let went = stage.edit(same, Ask::person(by("p1"))).unwrap();
    assert!(went.is_none());
    // What still sounds stays where the hand left it, and no window says so of the new node.
    let is_held = |stage: &Stage| {
        assert_eq!(stage.hand_on(node, "amount"), None);
        assert_eq!(list(stage), still("amount", 10.0));
        assert!(!stage.settings()[0].is_moving);
    };
    is_held(&stage);
    assert!(!stage.settings()[0].is_in_the_songs_unit);
    let mut landed = stage.clone();
    landed.play_to(SAMPLES + 100);
    assert_eq!(list(&landed), []);
    stage.undo(swap.number, Ask::person(by("p1"))).unwrap();
    stage.play_to(SAMPLES + 100);
    is_held(&stage);
}

/// A multiply was between the two drives (#1469). What held the first one's amount is nothing to the second, which has it in dB too.
#[test]
fn what_held_a_setting_doesnt_come_back_with_another_node() {
    let hand = Taker::Hand {
        on: None,
        before: None,
        edits: vec![(None, 10.0.into())],
    };
    let ramp = Taker::Ramp {
        cue: 7,
        from: (Ticks(0), 10.0),
        to: (Ticks(BAR), 10.0),
    };
    let value = 10.0.into();
    for by in [hand, ramp, Taker::Left { value }] {
        let (mut stage, node) = tried("drive");
        does(&mut stage, Step::set(node, "set.amount", 6.0));
        stage.play_to(100);
        assert!(stage.takes(node, "amount", by, &Who::new("p1")));
        let is_held = |stage: &Stage| {
            assert_eq!(stage.settings().len(), 1);
            assert_eq!(stage.is_at(node, "amount"), Some(10.0));
        };
        let is_free = |stage: &Stage| {
            assert_eq!(list(stage), []);
            assert_eq!(stage.is_at(node, "amount"), Some(6.0));
        };
        let undo = |stage: &mut Stage, number| {
            let undo = stage.undo(number, Ask::person(self::by("p1")));
            undo.unwrap().number
        };
        is_held(&stage);
        let first = does(&mut stage, Step::set(node, "is", "multiply"));
        assert_eq!(list(&stage), []);
        // The first drive is back by an undo, and so is its hold.
        let back = undo(&mut stage, first);
        is_held(&stage);
        // An agent brings the multiply again at the next bar. Until then the drive sounds, whatever else lands.
        let again = stage.undo(back, Ask::agent(self::by("a1"))).unwrap();
        assert!(again.waiting.is_some());
        does(&mut stage, Step::set(node, "name", "Mine"));
        is_held(&stage);
        stage.play_to(SAMPLES + 100);
        assert_eq!(list(&stage), []);
        undo(&mut stage, again.number);
        is_held(&stage);

        does(&mut stage, Step::set(node, "is", "multiply"));
        let second = does(&mut stage, Step::set(node, "is", "drive"));
        is_free(&stage);
        undo(&mut stage, second);
        assert_eq!(list(&stage), []);
    }
}

/// The multiply that a hand held came in the place of a drive, which came in the place of another multiply. Undoing both swaps
/// brings that first one back, and nobody held that.
#[test]
fn a_hold_doesnt_go_to_the_node_from_before_the_one_it_was_on() {
    let (mut stage, node) = tried("multiply");
    does(&mut stage, Step::set(node, "set.amount", 6.0));
    let drive = does(&mut stage, Step::set(node, "is", "drive"));
    let multiply = does(&mut stage, Step::set(node, "is", "multiply"));
    let edits = vec![(None, 10.0.into())];
    let held = Taker::Hand {
        on: None,
        before: None,
        edits,
    };
    assert!(stage.takes(node, "amount", held, &hand()));
    for number in [multiply, drive] {
        stage.undo(number, Ask::person(by("p1"))).unwrap();
        assert_eq!(list(&stage), []);
    }
    assert_eq!(stage.is_at(node, "amount"), Some(6.0));
}

/// The hand never let go, so it has the new drive too. What was there before it was for the first one.
#[test]
fn a_hand_thats_still_on_a_knob_keeps_it_through_two_swaps() {
    let (mut stage, node) = tried("drive");
    does(&mut stage, Step::set(node, "set.amount", 6.0));
    stage.play_to(100);
    let left = Taker::Left { value: 20.0.into() };
    assert!(stage.takes(node, "amount", left, &Who::new("a1")));
    assert!(stage.turns(node, "amount", 10.0.into(), &hand()));
    for is in ["multiply", "drive"] {
        does(&mut stage, Step::set(node, "is", is));
        assert_eq!(stage.hand_on(node, "amount"), Some(&hand()));
    }
    assert_eq!(list(&stage), still("amount", 10.0));
    assert!(stage.settings()[0].is_moving);
    let edit = does(&mut stage, Step::set(node, "set.amount", 10.0));
    assert_eq!(stage.hand_on(node, "amount"), None);
    assert_eq!(list(&stage), []);
    assert_eq!(stage.is_at(node, "amount"), Some(10.0));
    stage.undo(edit, Ask::person(by("p1"))).unwrap();
    assert_eq!(list(&stage), []);
    assert_eq!(stage.is_at(node, "amount"), Some(6.0));
}

/// The swap came under a hand, and then its drag is given up. What had the setting before is back, for the first drive only.
#[test]
fn what_a_hand_gives_back_doesnt_come_with_a_third_node() {
    let (mut stage, node) = tried("drive");
    does(&mut stage, Step::set(node, "set.amount", 6.0));
    stage.play_to(100);
    let left = Taker::Left { value: 20.0.into() };
    assert!(stage.takes(node, "amount", left, &Who::new("a1")));
    assert!(stage.turns(node, "amount", 10.0.into(), &hand()));
    does(&mut stage, Step::set(node, "is", "multiply"));
    stage.gives_up(node, "amount");
    assert_eq!(list(&stage), []);
    does(&mut stage, Step::set(node, "is", "drive"));
    assert_eq!(list(&stage), []);
    assert_eq!(stage.is_at(node, "amount"), Some(6.0));
}

#[test]
fn a_setting_goes_back_to_a_curve_wherever_it_is() {
    let (mut stage, filter) = tried("filter");
    let value = 300.0.into();
    stage.takes(filter, "cutoff", Taker::Left { value }, &hand());
    assert!(!stage.settings()[0].has_curve);
    let [curve, point] =
        [Kind::Curve, Kind::Point].map(|kind| stage.make_steps(|song| song.new_id(kind)));
    let fields = [("node", filter.into()), ("setting", "cutoff".into())];
    does(&mut stage, Step::make(curve, fields));
    assert!(!stage.settings()[0].has_curve, "it has no points");
    let fields: [(&str, Value); 4] = [
        ("in", curve.into()),
        ("at", Value::Time(Ticks(0))),
        ("value", 900.0.into()),
        ("then", "hold".into()),
    ];
    does(&mut stage, Step::make(point, fields));
    assert!(stage.settings()[0].has_curve);
    assert_eq!(list(&stage), still("cutoff", 300.0));
}

/// The same, with a curve on the filter's cutoff that goes from 100 Hz to 200 Hz in the first bar.
fn with_a_curve() -> (Stage, Id) {
    let (mut stage, filter) = tried("filter");
    let [curve, first, last] = [Kind::Curve, Kind::Point, Kind::Point]
        .map(|kind| stage.make_steps(|song| song.new_id(kind)));
    let point = |id, at, value: f64| {
        let at = Value::Time(Ticks(at));
        let fields = [
            ("in", curve.into()),
            ("at", at),
            ("value", value.into()),
            ("then", "line".into()),
        ];
        Step::make(id, fields)
    };
    let steps = vec![
        Step::make(
            curve,
            [("node", filter.into()), ("setting", "cutoff".into())],
        ),
        point(first, 0, 100.0),
        point(last, BAR, 200.0),
    ];
    let asked = stage.edit(steps, Ask::person(by("p1")));
    asked.unwrap().unwrap();
    (stage, filter)
}

/// What it's set to now, in whole Hz.
fn cutoff(stage: &Stage, filter: Id) -> f32 {
    stage.is_at(filter, "cutoff").unwrap().round()
}

#[test]
fn a_hand_holds_what_a_curve_was_moving_and_undoing_it_gives_it_back() {
    let (mut stage, filter) = with_a_curve();
    stage.play_to(2 * SAMPLES);
    assert_eq!(cutoff(&stage, filter), 200.0);
    let before = stage.song().since(0).count();
    for x in [300.0, 400.0, 500.0] {
        assert!(stage.turns(filter, "cutoff", x.into(), &hand()));
        assert_eq!(cutoff(&stage, filter), x as f32);
    }
    assert_eq!(stage.song().since(0).count(), before, "it's no edit yet");
    let first = does(&mut stage, Step::set(filter, "set.cutoff", 500.0));
    assert!(!stage.settings()[0].is_moving);
    stage.turns(filter, "cutoff", 700.0.into(), &hand());
    let second = does(&mut stage, Step::set(filter, "set.cutoff", 700.0));
    assert_eq!(cutoff(&stage, filter), 700.0);
    stage.undo(second, Ask::person(by("p1"))).unwrap();
    assert_eq!(cutoff(&stage, filter), 500.0);
    stage.undo(first, Ask::person(by("p1"))).unwrap();
    assert_eq!(cutoff(&stage, filter), 200.0);
    assert_eq!(list(&stage), []);
}

#[test]
fn a_hand_took_a_setting_where_it_began_however_long_it_holds_it() {
    let (mut stage, filter) = with_a_curve();
    let turn = |stage: &mut Stage, x: f64, who: &Who| {
        assert!(stage.turns(filter, "cutoff", x.into(), who));
    };
    let bar = |stage: &Stage| stage.settings()[0].line.told_at.0 / BAR;
    stage.play_to(2 * SAMPLES + 100);
    turn(&mut stage, 300.0, &hand());
    stage.play_to(5 * SAMPLES + 100);
    turn(&mut stage, 500.0, &hand());
    assert_eq!(bar(&stage), 2);
    does(&mut stage, Step::set(filter, "set.cutoff", 600.0));
    assert!(!stage.settings()[0].is_moving);
    assert_eq!(bar(&stage), 2);
    // Once it was off, it takes it anew.
    stage.play_to(7 * SAMPLES + 100);
    turn(&mut stage, 700.0, &hand());
    assert_eq!(bar(&stage), 7);
    // So does another's hand.
    stage.play_to(8 * SAMPLES + 100);
    turn(&mut stage, 800.0, &Who::new("p2"));
    assert_eq!(bar(&stage), 8);
}

/// Whatever has a setting, it's told what an edit that waits will set it to.
#[test]
fn what_a_setting_is_going_to_be_is_told_beside_what_moves_it() {
    for is_moved in [false, true] {
        let (mut stage, filter) = if is_moved {
            with_a_curve()
        } else {
            tried("filter")
        };
        stage.play_to(SAMPLES / 2);
        let later = |stage: &mut Stage, hz: f64, bar| {
            let ask = Ask {
                when: Some(When::AtBar(bar)),
                ..Ask::agent(by("a1"))
            };
            let asked = stage.edit(vec![Step::set(filter, "set.cutoff", hz)], ask);
            asked.unwrap().unwrap().number
        };
        // Two for one bar land together, and the newer is heard.
        later(&mut stage, 700.0, 4);
        let sooner = later(&mut stage, 500.0, 4);
        let last = later(&mut stage, 900.0, 6);
        let told = |stage: &Stage| {
            let all = stage.moving(&mut Translator::default());
            let all = all.into_iter().map(|one| (one.by, one.next));
            all.collect::<Vec<_>>()
        };
        let by = if is_moved { Mover::Curve } else { Mover::Waits };
        let is = |edit, to| {
            let to = Some(to);
            [(Some(by.clone()), Some(Next { edit, to }))]
        };
        assert_eq!(told(&stage), is(sooner, 500.0));
        stage.play_to(4 * SAMPLES);
        assert_eq!(told(&stage), is(last, 900.0));
        stage.play_to(6 * SAMPLES);
        let after = told(&stage);
        assert!(after.iter().all(|(_, next)| next.is_none()), "{after:?}");
        assert_eq!(after.len(), usize::from(is_moved));
    }
}

/// An undo takes back what the hand did and no more: a track that was faded out mustn't jump up to what the song has.
#[test]
fn undoing_a_hands_turns_brings_back_what_a_ramp_had_left_there() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 1)]);
    stage.play_to(3 * SAMPLES + 100);
    let left = |stage: &Stage| {
        assert_eq!(is(stage, filter), 4_000.0);
        let line = &stage.settings()[0].line;
        assert!(matches!(line.by, Taker::Ramp { .. }), "{line:?}");
        assert_eq!(line.who, Who::new("a1"));
        let all = stage.moving(&mut Translator::default());
        let [one] = &all[..] else { panic!("{all:?}") };
        assert_eq!(
            (one.node, &*one.setting, one.is),
            (filter, "cutoff", 4_000.0)
        );
    };
    left(&stage);
    let turn = |stage: &mut Stage, x: f64| {
        stage.turns(filter, "cutoff", x.into(), &hand());
        let edit = does(stage, Step::set(filter, "set.cutoff", x));
        assert_eq!(cutoff(stage, filter), x as f32);
        edit
    };
    let undo = |stage: &mut Stage, edit| stage.undo(edit, Ask::person(by("p1"))).unwrap().number;
    let first = turn(&mut stage, 3_900.0);
    let undone = undo(&mut stage, first);
    left(&stage);
    let redone = undo(&mut stage, undone);
    assert_eq!(cutoff(&stage, filter), 3_900.0);
    let second = turn(&mut stage, 3_800.0);
    undo(&mut stage, second);
    assert_eq!(cutoff(&stage, filter), 3_900.0);
    undo(&mut stage, redone);
    left(&stage);
    // One that gives up after that leaves it too.
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.gives_up(filter, "cutoff");
    left(&stage);
    // One that was on its way stays where the hand took it.
    cue(&mut stage, vec![ramp(filter, 1_000.0, 2)]);
    stage.play_to(5 * SAMPLES);
    near(is(&stage, filter), 2_000.0);
    let taken = turn(&mut stage, 1_900.0);
    undo(&mut stage, taken);
    stage.play_to(8 * SAMPLES);
    near(is(&stage, filter), 2_000.0);
    // Given back, nothing of it is left.
    cue(&mut stage, vec![gives_back(filter)]);
    stage.play_to(10 * SAMPLES);
    assert_eq!(list(&stage), []);
}

#[test]
fn a_hand_that_gives_up_leaves_what_was_there() {
    let (mut stage, filter) = with_a_curve();
    stage.play_to(2 * SAMPLES);
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.gives_up(filter, "cutoff");
    assert_eq!((list(&stage), cutoff(&stage, filter)), (vec![], 200.0));
    // A hold that was there already.
    does(&mut stage, Step::set(filter, "set.cutoff", 500.0));
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.gives_up(filter, "cutoff");
    assert_eq!(list(&stage), still("cutoff", 500.0));
    // A ramp that was still running stands still where the hand took it.
    let now = stage.now().running;
    let (from, to) = ((now, 200.0), (Ticks(now.0 + 2 * BAR), 3_200.0));
    stage.takes(filter, "cutoff", Taker::Ramp { cue: 7, from, to }, &hand());
    stage.play_to(3 * SAMPLES);
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.gives_up(filter, "cutoff");
    stage.play_to(5 * SAMPLES);
    assert_eq!(cutoff(&stage, filter), 800.0);
}

/// Or an undo would change what's stored, and nobody would hear it.
#[test]
fn a_turn_that_ends_where_it_began_leaves_the_last_one_to_undo() {
    let (mut stage, filter) = with_a_curve();
    stage.play_to(2 * SAMPLES);
    let first = does(&mut stage, Step::set(filter, "set.cutoff", 500.0));
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    let back = vec![Step::set(filter, "set.cutoff", 500.0)];
    assert_eq!(stage.edit(back, Ask::person(by("p1"))).unwrap(), None);
    assert_eq!(list(&stage), still("cutoff", 500.0));
    stage.undo(first, Ask::person(by("p1"))).unwrap();
    assert_eq!(cutoff(&stage, filter), 200.0);
}

#[test]
fn a_setting_that_nothing_else_moves_is_only_held_by_a_hand_thats_on_it() {
    let (mut stage, filter) = tried("filter");
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    assert_eq!(list(&stage), still("cutoff", 900.0));
    does(&mut stage, Step::set(filter, "set.cutoff", 900.0));
    assert_eq!((list(&stage), cutoff(&stage, filter)), (vec![], 900.0));
    // An agent's edit never takes a setting, nor does it change what a hand holds.
    let (mut stage, filter) = with_a_curve();
    let agent = |x: f64| vec![Step::set(filter, "set.cutoff", x)];
    let now = || Ask::agent(by("a1")).at(stage::When::Now);
    stage.edit(agent(300.0), now()).unwrap();
    assert_eq!(list(&stage), []);
    does(&mut stage, Step::set(filter, "set.cutoff", 500.0));
    stage.edit(agent(400.0), now()).unwrap();
    assert_eq!(list(&stage), still("cutoff", 500.0));
}

/// An agent's edit puts another node in this one's place, and waits for a recording. The hand's is a setting of the new one, so it
/// waits too. Until both land, what the hand did is only heard because the hand's line is still there.
#[test]
fn a_hands_edit_that_has_to_wait_is_heard_until_it_lands() {
    let (mut stage, node) = tried("drive");
    stage.play_to(100);
    let kick = stage.make_steps(|song| song.new_id(Kind::Sample));
    let numbers = [("rate", 48_000i64), ("frames", 100), ("channels", 1)];
    let names = [("name", Value::from("Kick")), ("file", "kick.wav".into())];
    let numbers = numbers.map(|(name, n)| (name, n.into()));
    let make = Step::make(kick, names.into_iter().chain(numbers));
    let agents = vec![make, Step::set(node, "is", "room")];
    let agents = stage.edit(agents, Ask::agent(by("a1"))).unwrap().unwrap();

    stage.turns(node, "tone", 900.0.into(), &hand());
    let mine = vec![Step::set(node, "set.tone", 900.0)];
    let mine = stage.edit(mine, Ask::person(by("p1"))).unwrap().unwrap();
    assert_eq!(mine.waiting.unwrap().needs, [agents.number]);
    assert_eq!(list(&stage), still("tone", 900.0));
    stage.play_to(3 * SAMPLES);
    assert_eq!(list(&stage), still("tone", 900.0));

    // The hand comes back before that. Once it gives up, and once it ends where it was, which is no edit.
    stage.turns(node, "tone", 700.0.into(), &hand());
    stage.gives_up(node, "tone");
    assert_eq!(list(&stage), still("tone", 900.0));
    stage.turns(node, "tone", 900.0.into(), &hand());
    let same = vec![Step::set(node, "set.tone", 900.0)];
    assert_eq!(stage.edit(same, Ask::person(by("p1"))).unwrap(), None);
    assert_eq!(list(&stage), still("tone", 900.0));
    stage.turns(node, "tone", 800.0.into(), &hand());
    let again = does(&mut stage, Step::set(node, "set.tone", 800.0));
    assert_eq!(list(&stage), still("tone", 800.0));

    let landed = stage.loaded(&["kick.wav"]).unwrap();
    assert_eq!(landed.edits, [agents.number, mine.number, again]);
    assert_eq!(list(&stage), []);
    assert_eq!(stage.is_at(node, "tone"), Some(800.0));
    // The hand holds nothing, so an agent's edit is heard.
    let agents = vec![Step::set(node, "set.tone", 600.0)];
    let agents = stage.edit(agents, Ask::agent(by("a1")).at(When::Now));
    assert!(agents.unwrap().unwrap().landed.is_some());
    assert_eq!(stage.is_at(node, "tone"), Some(600.0));
}

/// A hand begins from these, so they're where a curve, a ramp or a player has a setting, and never where a hand has it.
#[test]
fn a_setting_that_something_moves_is_told_with_where_it_is() {
    let moving = |stage: &Stage| {
        let all = stage.moving(&mut Translator::default()).into_iter();
        all.map(|one| (one.setting, one.is.round()))
            .collect::<Vec<_>>()
    };
    let at = |x: f32| vec![("cutoff".to_string(), x)];
    let (mut stage, filter) = with_a_curve();
    // Halfway by the ear.
    stage.play_to(SAMPLES / 2);
    assert_eq!(moving(&stage), at(141.0));
    stage.pause();
    stage.jump(Ticks(BAR));
    assert_eq!(moving(&stage), at(200.0));
    stage.jump(Ticks(0));
    assert_eq!(moving(&stage), at(100.0));
    stage.turns(filter, "cutoff", 300.0.into(), &hand());
    assert_eq!(moving(&stage), []);
    let turned = does(&mut stage, Step::set(filter, "set.cutoff", 300.0));
    assert_eq!(moving(&stage), []);
    stage.undo(turned, Ask::person(by("p1"))).unwrap();
    assert_eq!(moving(&stage), at(100.0));

    // Without a curve only a ramp moves it, and it stays where that left it.
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    assert_eq!(moving(&stage), []);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 2)]);
    stage.play_to(2 * SAMPLES);
    assert_eq!(moving(&stage), at(2_000.0));
    stage.play_to(4 * SAMPLES);
    assert_eq!(moving(&stage), at(4_000.0));
    let value = 700.0.into();
    stage.takes(filter, "cutoff", Taker::Left { value }, &Who::new("a1"));
    assert_eq!(moving(&stage), at(700.0));
    // An agent's edit waits for the bar. The song has its number already, and what's heard is still the filter's own.
    stage.takes(
        filter,
        "cutoff",
        Taker::Hand {
            on: None,
            before: None,
            edits: vec![],
        },
        &hand(),
    );
    stage.play_to(4 * SAMPLES + 100);
    let step = Step::set(filter, "set.cutoff", 250.0);
    let asked = stage.edit(vec![step], Ask::agent(by("a1")));
    assert!(asked.unwrap().unwrap().waiting.is_some());
    assert_eq!(moving(&stage), at(1_000.0));
    stage.play_to(5 * SAMPLES + 100);
    assert_eq!(moving(&stage), []);
}

#[test]
fn what_moves_a_setting_is_told_with_it() {
    let mover = |stage: &Stage| {
        let mut all = stage.moving(&mut Translator::default());
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0).by
    };
    let ramps = |on_its_way| {
        let who = Who::new("a1");
        Some(Mover::Ramp { who, on_its_way })
    };
    let arrives = |bar: i64| ramps(Some((4_000.0, Ticks(bar * BAR))));
    let undo = |stage: &mut Stage, edit| {
        stage.undo(edit, Ask::person(by("p1"))).unwrap();
    };
    let turn = |stage: &mut Stage| {
        stage.turns(filter_of(stage), "cutoff", 900.0.into(), &hand());
        let edit = does(stage, Step::set(filter_of(stage), "set.cutoff", 900.0));
        assert_eq!(stage.moving(&mut Translator::default()), []);
        edit
    };

    let (mut stage, filter) = with_a_curve();
    stage.play_to(SAMPLES / 2);
    assert_eq!(mover(&stage), Some(Mover::Curve));
    // Over a curve it's the ramp, also once it's there.
    cue(&mut stage, vec![ramp(filter, 4_000.0, 2)]);
    stage.play_to(2 * SAMPLES);
    assert_eq!(mover(&stage), arrives(3));
    stage.play_to(3 * SAMPLES + 100);
    assert_eq!(mover(&stage), ramps(None));
    // A hand took it, and that's undone.
    let turned = turn(&mut stage);
    undo(&mut stage, turned);
    assert_eq!(mover(&stage), ramps(None));
    cue(&mut stage, vec![gives_back(filter)]);
    stage.play_to(4 * SAMPLES + 100);
    assert_eq!(mover(&stage), Some(Mover::Curve));

    // One that's stopped stays where it is, and so does one that a hand took on its way.
    let end = Act::EndRamp {
        node: filter,
        setting: "cutoff".into(),
    };
    for is_stopped in [true, false] {
        let (mut stage, filter) = tried("filter");
        stage.play_to(100);
        cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]);
        stage.play_to(2 * SAMPLES);
        assert_eq!(mover(&stage), arrives(5));
        if is_stopped {
            let ask = Ask::agent(by("a1")).at(When::Now);
            stage.cue("it", vec![end.clone()], ask).unwrap();
        } else {
            let turned = turn(&mut stage);
            undo(&mut stage, turned);
        }
        assert_eq!(mover(&stage), ramps(None));
    }

    // What a player left is nobody's any more.
    let value = 700.0.into();
    stage.takes(filter, "cutoff", Taker::Left { value }, &Who::new("a1"));
    assert_eq!(mover(&stage), None);
}

/// The only filter there is.
fn filter_of(stage: &Stage) -> Id {
    let mut all = stage.sound().of(Kind::Node);
    let filter = all.find(|(_, node)| node.get("is") == Some(&"filter".into()));
    filter.unwrap().0
}

fn cue(stage: &mut Stage, acts: Vec<Act>) -> Asked {
    stage.cue("it", acts, Ask::agent(by("a1"))).unwrap()
}

fn ramp(node: Id, to: f64, bars: u32) -> Act {
    Act::Ramp {
        node,
        setting: "cutoff".into(),
        to,
        over: Long::Bars(bars),
    }
}

fn gives_back(node: Id) -> Act {
    let setting = "cutoff".into();
    Act::GiveBack { node, setting }
}

fn ramp_time(node: Id, to: f64, bars: u32) -> Act {
    Act::Ramp {
        node,
        setting: "time".into(),
        to,
        over: Long::Bars(bars),
    }
}

/// A delay's time is in milliseconds, and an echo's in beats.
#[test]
fn a_ramp_that_begins_as_its_node_is_swapped_starts_from_the_new_ones_setting() {
    let (mut stage, node) = tried("delay");
    stage.play_to(100);
    let left = Taker::Left {
        value: 300.0.into(),
    };
    stage.takes(node, "time", left, &hand());
    let swap = vec![Step::set(node, "is", "echo")];
    stage.edit(swap, Ask::agent(by("a1"))).unwrap();
    cue(&mut stage, vec![ramp_time(node, 2.0, 1)]);
    stage.play_to(SAMPLES + 1);
    let (echo, new) = tried("echo");
    let start = f64::from(echo.is_at(new, "time").unwrap());
    let [from, to] = ends(&stage);
    assert_eq!((from.1, to.1), (start, 2.0));
}

/// A multiply's amount is in percent, and a drive's in decibels: far louder at the same number.
#[test]
fn a_ramp_never_goes_to_a_number_of_the_node_that_was_there_before() {
    let amount = |node, to| Act::Ramp {
        node,
        setting: "amount".into(),
        to,
        over: Long::Bars(1),
    };
    let (mut stage, node) = tried("multiply");
    stage.play_to(100);
    let ramp = cue(&mut stage, vec![amount(node, 30.0)]).number;
    does(&mut stage, Step::set(node, "is", "drive"));
    stage.take_news();
    stage.play_to(SAMPLES + 1);
    assert_eq!(stage.settings(), []);
    let setting = "amount".into();
    let news: Vec<_> = stage.take_news().into_iter().collect();
    let [news] = &news[..] else {
        panic!("{news:?}");
    };
    assert_eq!(news.number, ramp);
    assert_eq!(news.what, Told::RampDoesntFit { node, setting });
    // One for the node that's there now.
    cue(&mut stage, vec![amount(node, 12.0)]);
    stage.play_to(2 * SAMPLES + 1);
    assert_eq!(ends(&stage)[1].1, 12.0);
}

#[test]
fn stopping_a_ramp_whose_node_is_swapped_leaves_no_number_of_the_new_one() {
    let (mut stage, node) = tried("delay");
    stage.play_to(100);
    cue(&mut stage, vec![ramp_time(node, 400.0, 4)]);
    stage.play_to(2 * SAMPLES);
    let before = ends(&stage);
    let swap = does(&mut stage, Step::set(node, "is", "echo"));
    let setting = "time".into();
    let ask = Ask::agent(by("a1")).at(When::Now);
    let end = Act::EndRamp { node, setting };
    stage.cue("it", vec![end], ask).unwrap();
    stage.undo(swap, Ask::person(by("p1"))).unwrap();
    assert_eq!(ends(&stage), before);
}

/// Where it was is no number of the new node's.
#[test]
fn whoever_had_a_ramp_on_a_swapped_node_is_told_without_a_number() {
    let (mut stage, node) = tried("delay");
    stage.play_to(100);
    let number = cue(&mut stage, vec![ramp_time(node, 400.0, 4)]).number;
    stage.play_to(2 * SAMPLES);
    does(&mut stage, Step::set(node, "is", "echo"));
    stage.take_news();
    assert!(stage.turns(node, "time", 1.0.into(), &hand()));
    let told = stage.take_news();
    let (setting, by) = ("time".to_string(), hand());
    let taken = Told::KnobTaken { node, setting, by };
    let told: Vec<_> = told
        .into_iter()
        .map(|news| (news.number, news.what))
        .collect();
    assert_eq!(told, [(number, taken)]);
}

/// Where the cutoff is, by the sum the sound is made with.
fn is(stage: &Stage, filter: Id) -> f64 {
    stage.is_at(filter, "cutoff").unwrap().into()
}

#[track_caller]
fn near(is: f64, should: f64) {
    assert!((is / should - 1.0).abs() < 0.002, "{is}, not {should}");
}

/// Where the cutoff's ramp begins and ends. It has to have one.
#[track_caller]
fn ends(stage: &Stage) -> [(Ticks, f64); 2] {
    match stage.settings()[..] {
        [ref one] => match one.is {
            IsSet::Line { from, to } => [from, to],
            _ => panic!("{one:?}"),
        },
        ref all => panic!("{all:?}"),
    }
}

/// A clip in the grid that has a curve for the cutoff, and the steps that make it.
fn a_clip(stage: &mut Stage, filter: Id) -> (Id, Vec<Step>) {
    a_clip_on(stage, filter, ("cutoff", 500.0))
}

fn a_clip_on(stage: &mut Stage, node: Id, (setting, value): (&str, f64)) -> (Id, Vec<Step>) {
    let track = stage.sound().track_of(node).unwrap();
    let points = vec![Timed {
        at: Ticks(0),
        value: value.into(),
        line: false,
    }];
    let curve = NewCurve {
        node,
        setting: setting.into(),
        points,
    };
    let row = RowAt::New("Row 1".into());
    let clip = NewClip {
        name: "Idea".into(),
        repeats: Ticks(BAR),
        from: Ticks(0),
        notes: vec![],
        curves: vec![curve],
        signature: None,
        to: ClipAt::Grid { track, row },
    };
    stage.make_steps(|song| {
        let mut draft = song.draft();
        let clip = draft.put_clip(clip).unwrap().clip;
        (clip, draft.steps().to_vec())
    })
}

/// The song with that clip.
fn with_a_clip() -> (Stage, Id, Id) {
    let (mut stage, filter) = tried("filter");
    let (clip, steps) = a_clip(&mut stage, filter);
    stage.edit(steps, Ask::person(by("p1"))).unwrap();
    (stage, filter, clip)
}

#[test]
fn a_ramp_begins_where_the_setting_is_and_arrives_on_a_bar_line() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    let asked = cue(&mut stage, vec![ramp(filter, 4_000.0, 2)]);
    assert!(asked.waiting.is_some());
    assert_eq!(list(&stage), []);
    // What would come changes nothing.
    let coming = stage.coming(5 * SAMPLES);
    assert_eq!(coming[0].settings, [(filter, "cutoff".to_string())]);
    assert_eq!(list(&stage), []);

    let landed = stage.play_to(2 * SAMPLES);
    assert_eq!(landed, coming);
    let ends = ends(&stage);
    assert_eq!(ends, [(Ticks(BAR), 1_000.0), (Ticks(3 * BAR), 4_000.0)]);
    // Halfway by the ear, so not 2,500.
    near(is(&stage, filter), 2_000.0);
    // The song going elsewhere doesn't touch it.
    stage.jump(Ticks(0));
    near(is(&stage, filter), 2_000.0);
    stage.play_to(3 * SAMPLES);
    assert_eq!(is(&stage, filter), 4_000.0);
    assert!(!stage.settings()[0].is_moving);
    // Nothing of it is in the song, and it stays until it's given back.
    let stored = |stage: &Stage| stage.song().records().value(filter, "set.cutoff");
    assert_eq!(stored(&stage), Some(1_000.0.into()));
    cue(&mut stage, vec![gives_back(filter)]);
    stage.play_to(5 * SAMPLES);
    assert_eq!(list(&stage), []);
    assert_eq!(is(&stage, filter), 1_000.0);
}

/// Bars 1 and 2 go round. The ramp takes three bars, so it's on its way over the end of them, and arrives in the middle.
#[test]
fn a_ramp_ends_at_its_moment_while_some_bars_go_round() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    let (from, to) = (Ticks(0), Ticks(2 * BAR));
    cue(&mut stage, vec![Act::Loop(Loops::These { from, to })]);
    cue(&mut stage, vec![ramp(filter, 8_000.0, 3)]);
    // An octave a bar.
    for (bars, song, hz) in [(2, 0, 2_000.0), (3, BAR, 4_000.0), (4, 0, 8_000.0)] {
        stage.play_to(bars * SAMPLES);
        assert_eq!(stage.now().song, Ticks(song));
        assert_eq!(ends(&stage)[0].0, Ticks(BAR));
        near(is(&stage, filter), hz);
        assert_eq!(stage.settings()[0].is_moving, bars < 4);
    }
    stage.play_to(9 * SAMPLES);
    assert_eq!(is(&stage, filter), 8_000.0);
}

/// The arrangement's curve steps from 8,000 Hz down to 500 right where the bars that go round begin. When they come round,
/// 500 is what was playing, and with a level the difference would be loud.
#[test]
fn a_ramp_that_begins_as_bars_come_round_starts_from_what_was_heard() {
    let (mut stage, filter) = tried("filter");
    let [curve, first, second] = [Kind::Curve, Kind::Point, Kind::Point]
        .map(|kind| stage.make_steps(|song| song.new_id(kind)));
    let fields = [("node", filter.into()), ("setting", "cutoff".into())];
    does(&mut stage, Step::make(curve, fields));
    for (point, at, hz) in [(first, 0, 8_000.0), (second, BAR, 500.0)] {
        let fields: [(&str, Value); 4] = [
            ("in", curve.into()),
            ("at", Value::Time(Ticks(at))),
            ("value", hz.into()),
            ("then", "hold".into()),
        ];
        does(&mut stage, Step::make(point, fields));
    }
    // At the very start, and right after a jump, before anything has played.
    assert_eq!(is(&stage, filter), 8_000.0);
    stage.jump(Ticks(2 * BAR));
    assert_eq!(is(&stage, filter), 500.0);
    stage.jump(Ticks(0));
    assert_eq!(is(&stage, filter), 8_000.0);

    stage.play_to(100);
    // Bar 2 by itself, from the end of bar 1. Then a ramp for when it comes round.
    let (from, to) = (Ticks(BAR), Ticks(2 * BAR));
    cue(&mut stage, vec![Act::Loop(Loops::These { from, to })]);
    stage.play_to(SAMPLES + 100);
    cue(&mut stage, vec![ramp(filter, 100.0, 1)]);
    let landed = stage.play_to_next(3 * SAMPLES).unwrap();
    assert_eq!((landed.at.song, landed.at.running), (from, to));
    assert_eq!(ends(&stage)[0], (to, 500.0));

    // And one that lands with a jump starts from the place it leaves.
    cue(&mut stage, vec![gives_back(filter)]);
    let away = Act::Play {
        from: Some(Ticks(0)),
    };
    stage.play_to(3 * SAMPLES + 100);
    assert_eq!(list(&stage), []);
    cue(&mut stage, vec![away, ramp(filter, 100.0, 1)]);
    stage.play_to(4 * SAMPLES + 100);
    assert_eq!(ends(&stage)[0], (Ticks(4 * BAR), 500.0));
}

#[test]
fn a_ramp_over_bars_ends_on_a_line_whatever_the_signature() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 2)]);
    // It's still to begin, so it goes by the bars of then.
    let signature = stage.song().records().of(Kind::Signature).next().unwrap();
    let three = Step::set(signature.0, "top", 3i64);
    does(&mut stage, three);
    stage.play_to(SAMPLES);
    let [from, to] = ends(&stage);
    assert_eq!((from.0.0 % 2_880, to.0.0 - from.0.0), (0, 2 * 2_880));
}

/// Its second bar is one of three quarters.
#[test]
fn a_ramp_that_waits_says_where_it_ends() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    let three = stage.make_steps(|song| song.new_id(Kind::Signature));
    let fields = [
        ("at", Value::Time(Ticks(2 * BAR))),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    does(&mut stage, Step::make(three, fields));
    let asked = cue(&mut stage, vec![ramp(filter, 4_000.0, 2)]);
    let says = asked.waiting.unwrap().ramp_ends;
    assert_eq!(says, Some(Ticks(2 * BAR + 2_880)));
    stage.play_to(SAMPLES + 100);
    assert_eq!(Some(ends(&stage)[1].0), says);
}

/// Any of these could jump, and a jump can be loud.
#[test]
fn a_ramp_is_taken_over_and_stopped_where_it_is() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]);
    stage.play_to(2 * SAMPLES + 100);
    // Another one. The song goes elsewhere and the stored value changes at the same moment.
    let away = Act::Play {
        from: Some(Ticks(20 * BAR)),
    };
    cue(&mut stage, vec![ramp(filter, 100.0, 2), away]);
    let ask = Ask::agent(by("a1"));
    let edit = vec![Step::set(filter, "set.cutoff", 300.0)];
    stage.edit(edit, ask).unwrap();
    stage.play_to(3 * SAMPLES + 1);
    let [from, to] = ends(&stage);
    assert_eq!((from.0, to), (Ticks(3 * BAR), (Ticks(5 * BAR), 100.0)));
    near(from.1, 2_000.0);

    let end = Act::EndRamp {
        node: filter,
        setting: "cutoff".into(),
    };
    stage.play_to(4 * SAMPLES - 100);
    let before = is(&stage, filter);
    let ask = Ask::agent(by("a1")).at(When::Now);
    stage.cue("it", vec![end], ask).unwrap();
    near(is(&stage, filter), before);
    assert!(!stage.settings()[0].is_moving);
    stage.play_to(9 * SAMPLES);
    near(is(&stage, filter), before);

    // From what's stored, also if an edit changes that at the same moment.
    cue(&mut stage, vec![gives_back(filter)]);
    stage.play_to(11 * SAMPLES);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 1)]);
    let edit = vec![Step::set(filter, "set.cutoff", 8_000.0)];
    stage.edit(edit, Ask::agent(by("a1"))).unwrap();
    stage.play_to(12 * SAMPLES + 1);
    near(ends(&stage)[0].1, 300.0);
}

#[test]
fn a_launch_gives_back_what_its_clip_moves_but_not_from_a_ramp_beside_it() {
    let (mut stage, filter, clip) = with_a_clip();
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]);
    stage.play_to(2 * SAMPLES + 100);
    assert!(stage.settings()[0].has_curve);
    let landed = {
        cue(&mut stage, vec![Act::Launch { clip }]);
        stage.play_to(3 * SAMPLES + 100)
    };
    assert_eq!(landed[0].settings, [(filter, "cutoff".to_string())]);
    assert_eq!(list(&stage), []);
    assert_eq!(is(&stage, filter), 500.0);

    // In either order.
    let both = [Act::Launch { clip }, ramp(filter, 4_000.0, 1)];
    for acts in [both.to_vec(), both.iter().rev().cloned().collect()] {
        cue(&mut stage, vec![Act::AutomationOn { track: None }]);
        let next = stage.played() + SAMPLES;
        stage.play_to(next);
        assert_eq!(list(&stage), []);
        cue(&mut stage, acts);
        stage.play_to(next + SAMPLES);
        assert_eq!(ends(&stage)[0].1, 500.0);
        assert_eq!(ends(&stage)[1].1, 4_000.0);
    }

    // `Back` is about tracks, and leaves it.
    cue(&mut stage, vec![Act::Back { track: None }]);
    stage.play_to(stage.played() + SAMPLES);
    assert_eq!(stage.settings().len(), 1);
}

/// The clip comes with a recording that isn't loaded, so its launch is late. The ramp from the same cue is on its way by then.
#[test]
fn a_launch_that_comes_late_leaves_the_ramp_of_its_own_cue_alone() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    let (clip, mut steps) = a_clip(&mut stage, filter);
    let sample = stage.make_steps(|song| song.new_id(Kind::Sample));
    let fields: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    steps.insert(0, Step::make(sample, fields));
    stage.edit(steps, Ask::agent(by("a1"))).unwrap();
    cue(
        &mut stage,
        vec![Act::Launch { clip }, ramp(filter, 4_000.0, 8)],
    );
    stage.play_to(2 * SAMPLES + 100);
    assert_eq!(ends(&stage)[0].0, Ticks(BAR));
    assert_eq!(stage.waiting().len(), 2);
    stage.loaded(&["kick.wav"]);
    stage.play_to(4 * SAMPLES + 100);
    assert_eq!(stage.waiting(), []);
    assert_eq!(ends(&stage)[0].0, Ticks(BAR));
    assert!(stage.settings()[0].has_curve);
}

/// Whatever it is that would give it back, and also if the hand came later than the cue.
#[test]
fn a_knob_that_someone_holds_is_not_given_back() {
    let on = || Taker::Hand {
        on: Some(2_000.0.into()),
        before: None,
        edits: vec![],
    };
    for is_first in [true, false] {
        let (mut stage, filter, clip) = with_a_clip();
        stage.play_to(100);
        let value = 300.0.into();
        stage.takes(filter, "cutoff", Taker::Left { value }, &hand());
        if is_first {
            stage.takes(filter, "cutoff", on(), &hand());
        }
        let all = vec![Act::AutomationOn { track: None }, Act::Launch { clip }];
        cue(&mut stage, all);
        stage.takes(filter, "cutoff", on(), &hand());
        stage.play_to(SAMPLES + 100);
        assert_eq!(stage.waiting(), []);
        assert_eq!(list(&stage), still("cutoff", 2_000.0));
    }
}

/// What it ended, and what it left to a hand, each with whose that is.
type InShort = (Vec<(Id, Who)>, Vec<(Id, Who)>);

fn turned_on(stage: &Stage) -> Vec<InShort> {
    let each = stage.turned_on().map(|one| {
        let ended = one.ended.iter().map(|ended| {
            assert!(!ended.is_player);
            (ended.node, ended.who.clone())
        });
        let left = one.left.iter();
        let left = left.map(|((node, _), who)| (*node, who.clone()));
        (ended.collect(), left.collect())
    });
    each.collect()
}

#[test]
fn turning_automation_back_on_keeps_a_line_that_says_what_it_ended() {
    let (mut stage, filter, _) = with_a_clip();
    let all = || vec![Act::AutomationOn { track: None }];
    stage.play_to(100);
    // Nothing is off, so there's nothing to say.
    stage.cue("on", all(), Ask::person(by("p1"))).unwrap();
    assert_eq!(turned_on(&stage), []);

    cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]);
    stage.play_to(2 * SAMPLES + 100);
    // An agent's waits for the bar. Looking ahead at it is no line, and nor is asking.
    let agent = || Ask::agent(by("a2"));
    stage.cue("on", all(), agent()).unwrap();
    stage.coming(3 * SAMPLES + 100);
    assert_eq!(turned_on(&stage), []);
    stage.play_to(3 * SAMPLES + 100);
    let ramps = vec![(filter, Who::new("a1"))];
    assert_eq!(turned_on(&stage), [(ramps, vec![])]);
    let newest = stage.song().since(0).next_back().unwrap().number;
    let line = stage.turned_on().next().unwrap();
    assert_eq!(
        (&line.who, line.after, line.track),
        (&Who::new("a2"), newest, None)
    );

    // A ramp that has arrived isn't ended by it.
    cue(&mut stage, vec![ramp(filter, 4_000.0, 1)]);
    stage.play_to(6 * SAMPLES + 100);
    let track = stage.sound().track_of(filter);
    stage
        .cue("on", vec![Act::AutomationOn { track }], agent())
        .unwrap();
    stage.play_to(7 * SAMPLES + 100);
    assert_eq!(turned_on(&stage)[1..], [(vec![], vec![])]);
    assert_eq!(stage.turned_on().last().unwrap().track, track);

    // What somebody holds is left, and said.
    let on = Taker::Hand {
        on: Some(2_000.0.into()),
        before: None,
        edits: vec![],
    };
    stage.takes(filter, "cutoff", on, &hand());
    stage.cue("on", all(), agent()).unwrap();
    stage.play_to(8 * SAMPLES + 100);
    assert_eq!(turned_on(&stage)[2..], [(vec![], vec![(filter, hand())])]);
    assert_eq!(list(&stage), still("cutoff", 2_000.0));
}

#[test]
fn whoever_holds_a_knob_keeps_it_and_the_others_are_told() {
    let (mut stage, filter) = tried("filter");
    let other = stage.make_steps(|song| song.new_id(Kind::Node));
    let track = stage.sound().track_of(filter).unwrap();
    let fields = [
        ("in", track.into()),
        ("is", "filter".into()),
        ("name", "Other".into()),
        ("on", true.into()),
    ];
    does(&mut stage, Step::make(other, fields));
    stage.play_to(100);
    // One runs, and one waits together with a ramp on something else.
    let runs = cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]).number;
    stage.play_to(3 * SAMPLES + 100);
    let acts = vec![ramp(filter, 100.0, 1), ramp(other, 100.0, 1)];
    let waits = cue(&mut stage, acts).number;
    stage.take_news();
    let on = |x: f64| Taker::Hand {
        on: Some(x.into()),
        before: None,
        edits: vec![],
    };
    stage.takes(filter, "cutoff", on(2_000.0), &hand());
    let mut told = stage.take_news().into_iter().map(|news| {
        assert_eq!(news.to, Who::new("a1"));
        (news.number, news.what)
    });
    let Some((number, Told::RampTaken { here, there, .. })) = told.next() else {
        panic!("it isn't told of its ramp");
    };
    assert_eq!((number, there), (runs, 4_000.0));
    near(here, 2_000.0);
    let (setting, by_hand) = ("cutoff".to_string(), hand());
    let taken = Told::KnobTaken {
        node: filter,
        setting,
        by: by_hand,
    };
    assert_eq!(told.collect::<Vec<_>>(), [(waits, taken)]);

    // Nobody else gets it while the hand is on it, and the rest of the cue still comes.
    for act in [ramp(filter, 100.0, 1), gives_back(filter)] {
        let refused = stage.cue("it", vec![act], Ask::agent(by("a1")));
        assert!(refused.is_err());
    }
    cue(&mut stage, vec![Act::AutomationOn { track: None }]);
    stage.play_to(5 * SAMPLES);
    let all = stage.settings();
    let mut of_filter = all.iter().filter(|one| one.node == filter);
    let one = of_filter.next().unwrap();
    assert_eq!(one.is, IsSet::Still(2_000.0.into()));
    assert!(all.iter().any(|one| one.node == other));
}

/// While nothing plays the running clock stands still, so a ramp would never get anywhere.
#[test]
fn a_ramp_waits_for_play_and_giving_back_does_not() {
    let (mut stage, filter) = tried("filter");
    stage.pause();
    let asked = cue(&mut stage, vec![ramp(filter, 4_000.0, 1)]);
    assert!(asked.waiting.is_some());
    assert_eq!(list(&stage), []);
    let value = 300.0.into();
    stage.takes(filter, "cutoff", Taker::Left { value }, &hand());
    let asked = cue(&mut stage, vec![gives_back(filter)]);
    assert!(asked.landed.is_some());
    assert_eq!(list(&stage), []);
    stage.play();
    stage.play_to(3 * SAMPLES);
    assert_eq!(is(&stage, filter), 4_000.0);
}

/// On a track that a person stops for the same moment, an agent's launch does nothing at all: it gives back none of the
/// track's settings either.
#[test]
fn a_launch_that_a_person_goes_before_gives_nothing_back() {
    let (mut stage, filter, clip) = with_a_clip();
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 4)]);
    stage.play_to(2 * SAMPLES + 100);
    let before = list(&stage);
    assert!(!before.is_empty());
    let track = stage.song().records().get(clip).unwrap().owner().unwrap();
    let launch = cue(&mut stage, vec![Act::Launch { clip }]);
    let theirs = Ask::person(by("p1")).at(When::Bar);
    let stop = vec![Act::Silence { track }];
    stage.cue("stop", stop, theirs).unwrap();
    stage.take_news();
    let landed = stage.play_to(3 * SAMPLES + 100);
    assert_eq!(landed[0].settings, []);
    assert_eq!(list(&stage), before);
    let plays = stage.tracks().into_iter().find(|one| one.track == track);
    let by = Who::new("p1");
    assert_eq!(
        plays.unwrap().plays,
        stage::OnTrack::Nothing { by: by.clone() }
    );
    let news = stage.take_news();
    let told: Vec<_> = news
        .iter()
        .map(|one| (&one.to, one.number, &one.what))
        .collect();
    let (does, rest, waited) = (Act::Silence { track }, false, false);
    let what = Told::PersonsTrack {
        track,
        by,
        does,
        waited,
        rest,
    };
    assert_eq!(told, [(&Who::new("a1"), launch.number, &what)]);
}

/// Taken, turned and let go of on one tick. Only what a hand left there counts, and not what it gave up or never took.
#[test]
fn a_turn_in_no_time_is_known_afterwards() {
    let (mut stage, filter) = tried("filter");
    let left =
        |stage: &Stage| stage.was_left_by_hand(filter, "cutoff", (Ticks(0), Ticks(i64::MAX)));
    stage.play_to(SAMPLES);
    let sets = |to: f64| vec![Step::set(filter, "set.cutoff", to)];
    let ask = || Ask::person(by("p1"));
    stage.edit(sets(500.0), ask()).unwrap();
    stage.play_to(2 * SAMPLES);
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.gives_up(filter, "cutoff");
    stage.play_to(3 * SAMPLES);
    assert!(!left(&stage));

    let at = stage.now().running;
    stage.turns(filter, "cutoff", 900.0.into(), &hand());
    stage.edit(sets(900.0), ask()).unwrap();
    stage.play_to(4 * SAMPLES);
    assert!(left(&stage) && stage.was_set(filter, "cutoff").next().is_none());
    // What it left is what was there from the first bar on that begins with it.
    let later = (at, Ticks(i64::MAX));
    assert!(!stage.was_left_by_hand(filter, "cutoff", later));
}

/// Another node takes its place afterwards, and there the setting is in dB. Nothing in % is written for that one, however long the
/// hand had it.
#[test]
fn a_turn_isnt_kept_for_a_setting_in_another_unit() {
    for samples in [0, SAMPLES] {
        let (mut stage, node) = tried("multiply");
        does(&mut stage, Step::set(node, "set.amount", 10.0));
        stage.play_to(SAMPLES + 100);
        stage.turns(node, "amount", 30.0.into(), &hand());
        stage.play_to(SAMPLES + 100 + samples);
        let sets = vec![Step::set(node, "set.amount", 30.0)];
        let edit = stage.edit(sets, Ask::person(by("p1"))).unwrap();
        stage.lets_go(node, "amount", edit.map(|one| one.number));
        stage.play_to(3 * SAMPLES);
        does(&mut stage, Step::set(node, "is", "drive"));
        stage.play_to(4 * SAMPLES);
        leaves_out(&stage, 3, (node, "amount"));
    }
}

fn keep(stage: &Stage, bars: usize) -> Result<Keep, CantKeep> {
    stage.would_keep(&ToKeep {
        bars: WhichBars::Last(bars),
        moment: stage.now().running,
        at: None,
    })
}

#[test]
fn a_keep_says_if_it_goes_elsewhere_than_where_it_was_heard() {
    let (mut stage, filter) = tried("filter");
    stage.play_to(2 * SAMPLES + 100);
    stage.turns(filter, "cutoff", 300.0.into(), &hand());
    let edit = does(&mut stage, Step::set(filter, "set.cutoff", 300.0));
    stage.lets_go(filter, "cutoff", Some(edit));
    stage.play_to(4 * SAMPLES + 100);
    let there = keep(&stage, 2).unwrap();
    assert_eq!((there.at, there.is_elsewhere), (Ticks(2 * BAR), false));
    let put = |at: i64| {
        let wish = ToKeep {
            bars: WhichBars::Last(2),
            moment: there.moment,
            at: Some(Ticks(at)),
        };
        stage.would_keep(&wish).unwrap()
    };
    assert_eq!(put(2 * BAR), there, "the same place, but asked for");
    assert!(put(8 * BAR).is_elsewhere);

    // A change that moves it.
    let (steps, _) = stage.steps_to_keep(&there, true).unwrap();
    let asked = stage.edit(steps, Ask::person(by("p1"))).unwrap();
    let number = asked.unwrap().number;
    stage.has_kept(number, &there);
    let at = Some(Ticks(8 * BAR));
    let moved = stage.would_change(number, WhichBars::Last(2), at);
    assert!(moved.unwrap().is_elsewhere);
}

/// A keep of these bars writes nothing, and names this setting.
#[track_caller]
fn leaves_out(stage: &Stage, bars: usize, (node, setting): (Id, &str)) {
    let left_out = match keep(stage, bars) {
        Err(CantKeep::NothingNew { left_out, .. }) => left_out,
        other => panic!("{other:?}"),
    };
    let left_out: Vec<_> = left_out.iter().map(|(_, on, id)| (*on, &id[..])).collect();
    assert_eq!(left_out, [(node, setting)]);
}

/// As the window and agents swap a Multiply for a Drive. Its amount in % goes, and the one in dB is where it starts.
fn becomes_a_drive(stage: &mut Stage, node: Id, ask: Ask) {
    let ((), steps) = stage.make_steps(|song| {
        let mut draft = song.draft();
        let swap = Swap {
            node,
            is: "drive".into(),
            name: None,
            box_name: "Notes".into(),
            set: vec![],
        };
        draft.swap(swap).unwrap();
        ((), draft.steps().to_vec())
    });
    stage.edit(steps, ask).unwrap();
}

/// Nobody turned it before the swap, so what it was at then is only in the song's history. The bars after the swap can be kept.
#[test]
fn what_a_setting_was_before_a_swap_isnt_kept_in_another_unit() {
    let (mut stage, node) = tried("multiply");
    does(&mut stage, Step::set(node, "set.amount", 10.0));
    // A note that's held from before the swap, so Keep looks that far back for any bars.
    let track = stage.sound().track_of(node).unwrap();
    let ((), steps) = stage.make_steps(|song| {
        let note = NewNote {
            at: Ticks(0),
            pitch: 60,
            len: Ticks(8 * BAR),
            vel: 100,
        };
        let clip = NewClip {
            name: "Held".into(),
            repeats: Ticks(8 * BAR),
            from: Ticks(0),
            notes: vec![note],
            curves: vec![],
            signature: None,
            to: ClipAt::Song {
                track,
                at: Ticks(0),
                long: None,
            },
        };
        let mut draft = song.draft();
        draft.put_clip(clip).unwrap();
        ((), draft.steps().to_vec())
    });
    stage.edit(steps, Ask::person(by("p1"))).unwrap();
    stage.play_to(SAMPLES + 100);
    becomes_a_drive(&mut stage, node, Ask::person(by("p1")));
    stage.play_to(2 * SAMPLES + 100);
    stage.turns(node, "amount", 6.0.into(), &hand());
    let edit = does(&mut stage, Step::set(node, "set.amount", 6.0));
    stage.lets_go(node, "amount", Some(edit));
    stage.play_to(4 * SAMPLES);
    leaves_out(&stage, 3, (node, "amount"));
    let keep = keep(&stage, 2).unwrap();
    assert_eq!((keep.moved.len(), keep.left_out.len()), (1, 0));
}

/// Its automation went with the swap, and what was heard still has it. Nobody turned anything.
#[test]
fn a_clips_automation_isnt_kept_in_another_unit() {
    let person = Ask::person(by("p1"));
    let agent = Ask::agent(by("a1")).at(When::AtBar(9));
    for (swap, bars) in [(None, 3), (Some(person), 3), (Some(agent), 2)] {
        let (mut stage, node) = tried("multiply");
        let (clip, steps) = a_clip_on(&mut stage, node, ("amount", 10.0));
        stage.edit(steps, Ask::person(by("p1"))).unwrap();
        stage.play_to(100);
        cue(&mut stage, vec![Act::Launch { clip }]);
        stage.play_to(3 * SAMPLES + 100);
        let is_swapped = swap.is_some();
        if let Some(ask) = swap {
            becomes_a_drive(&mut stage, node, ask);
        }
        stage.play_to(4 * SAMPLES);
        if is_swapped {
            leaves_out(&stage, bars, (node, "amount"));
        } else {
            assert_eq!(keep(&stage, bars).unwrap().left_out, []);
        }
    }
}

/// Keep says when a slow movement will be elsewhere, and knows one by its `cycle` or `every`: see `keep/sways.rs`. If this fails for a
/// new node, ask whether it goes by the song's time, and add it there if so.
#[test]
fn keep_knows_every_node_that_goes_by_the_songs_beats() {
    let nodes = translator::nodes();
    let all = nodes.all().iter().flat_map(|node| {
        let beats = node.settings.iter().filter(|of| of.unit == "beats");
        beats.map(|of| (node.id, of.id))
    });
    let mut all: Vec<_> = all.collect();
    all.sort_unstable();
    let these = [
        ("chorus", "cycle"),
        ("echo", "time"),
        ("lfo", "cycle"),
        ("random", "every"),
        ("stutter", "slice"),
    ];
    assert_eq!(all, these);
}

/// What a file of the song has for the one setting that's taken, if that's something else than what's heard.
fn in_a_file(stage: &Stage) -> Option<InAFile> {
    let all = stage.settings();
    assert!(all.len() < 2, "{all:?}");
    all.first()?.in_a_file
}

#[test]
fn a_file_differs_from_what_is_heard_where_it_has_another_number_or_a_curve() {
    // Nothing else moves it, so what's stored is in the file: 1 kHz, until a hand turns it.
    let (mut stage, filter) = tried("filter");
    let left = |stage: &mut Stage, x: f64| {
        let value = x.into();
        assert!(stage.takes(filter, "cutoff", Taker::Left { value }, &hand()));
    };
    left(&mut stage, 1_000.0);
    assert_eq!(in_a_file(&stage), None);
    left(&mut stage, 300.0);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    does(&mut stage, Step::set(filter, "set.cutoff", 700.0));
    assert_eq!(
        in_a_file(&stage),
        None,
        "the hand has it, and so has the song"
    );

    // A ramp that ends on what's stored only differs on its way.
    let from = stage.now().running;
    let ramp = Taker::Ramp {
        cue: 1,
        from: (from, 300.0),
        to: (Ticks(from.0 + BAR), 700.0),
    };
    stage.takes(filter, "cutoff", ramp, &hand());
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    stage.play_to(SAMPLES + 100);
    assert_eq!(in_a_file(&stage), None);

    // A clip in the grid isn't in a file, so its curve isn't either.
    left(&mut stage, 300.0);
    let (_, steps) = a_clip(&mut stage, filter);
    stage.edit(steps, Ask::person(by("p1"))).unwrap();
    assert!(stage.settings()[0].has_curve);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));

    // With a curve in the arrangement the file never has one number, whatever the setting is at now.
    let (mut stage, filter) = with_a_curve();
    let value = 100.0.into();
    stage.takes(filter, "cutoff", Taker::Left { value }, &hand());
    assert_eq!(in_a_file(&stage), Some(InAFile::Curve));
}

/// It holds the setting because a ramp had it. Its own edit is in the file, and an agent's after that is too, but isn't heard.
#[test]
fn a_file_differs_from_what_a_hand_left_once_an_agent_sets_another_number() {
    let agent = |stage: &mut Stage, x: f64| {
        let steps = vec![Step::set(filter_of(stage), "set.cutoff", x)];
        let asked = stage.edit(steps, Ask::agent(by("a1")).at(When::Now));
        asked.unwrap().expect("it changes the song").number
    };
    let undo = |stage: &mut Stage, edit| stage.undo(edit, Ask::person(by("p1"))).unwrap().number;
    let (mut stage, filter) = tried("filter");
    stage.play_to(100);
    cue(&mut stage, vec![ramp(filter, 4_000.0, 1)]);
    stage.play_to(3 * SAMPLES + 100);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));

    // On the knob, and off it. The song keeps six digits of what the hand did.
    stage.turns(filter, "cutoff", 300.000_123.into(), &hand());
    assert_eq!(in_a_file(&stage), None);
    let turned = does(&mut stage, Step::set(filter, "set.cutoff", 300.000_123));
    assert_eq!(in_a_file(&stage), None);
    // Without that turn, it's where the ramp left it.
    let undone = undo(&mut stage, turned);
    assert_eq!(is(&stage, filter), 4_000.0);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    undo(&mut stage, undone);
    assert_eq!(in_a_file(&stage), None);

    let set = agent(&mut stage, 700.0);
    assert_eq!(is(&stage, filter), 300.0);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    // The same again, by undo and by another edit.
    let undone = undo(&mut stage, set);
    assert_eq!(in_a_file(&stage), None);
    undo(&mut stage, undone);
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    // The hand comes back, and gives up.
    stage.turns(filter, "cutoff", 310.0.into(), &hand());
    assert_eq!(in_a_file(&stage), None);
    stage.gives_up(filter, "cutoff");
    assert_eq!(in_a_file(&stage), Some(InAFile::Stored));
    agent(&mut stage, 300.0);
    assert_eq!(in_a_file(&stage), None);
}

#[test]
fn stems_leave_out_what_is_moved_on_master() {
    let (mut stage, filter) = tried("filter");
    let level = {
        let song = stage.song().records();
        let mut all = song.of(Kind::Node);
        let is_level = |node: &song::Record| node.get("is").and_then(Value::text) == Some("level");
        let on_master = |id| song.track_of(id) == Some(Id::MAIN);
        let found = all.find(|(id, node)| is_level(node) && on_master(*id));
        found.expect("Master has a level").0
    };
    for (node, setting) in [(filter, "cutoff"), (level, "level")] {
        let value = (-20.0).into();
        assert!(stage.takes(node, setting, Taker::Left { value }, &hand()));
    }
    let nodes = |stems| -> Vec<Id> {
        let all = stage.apart_from_a_file(stems).into_iter();
        all.map(|one| one.node).collect()
    };
    assert_eq!(nodes(true), [filter]);
    let both = nodes(false);
    assert!(both.len() == 2 && both.contains(&level), "{both:?}");
}
