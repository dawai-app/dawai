//! Settings that a hand, a ramp or a player has taken from the song, with the program's own nodes. At 120 beats a minute in 4/4, a
//! bar is 3,840 ticks and 96,000 samples.
use nodes as _;
use song::{By, Id, Kind, Song, Step, Value, Who};
use stage::{Ask, IsSet, Stage, Taker};
use time::Ticks;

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
    let turn = |stage: &mut Stage, x: f64| does(stage, Step::set(filter, "set.cutoff", x));
    let first = turn(&mut stage, 300.0);
    let second = turn(&mut stage, 900.0);
    let edits = vec![(Some(first), 300.0.into()), (Some(second), 900.0.into())];
    let held = Taker::Hand { on: None, edits };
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
    let on = Some((500.0.into(), None));
    let turning = Taker::Hand { on, edits: vec![] };
    stage.takes(filter, "cutoff", turning, &hand());
    assert_eq!(list(&stage), still("cutoff", 500.0));
    assert!(stage.settings()[0].is_moving);
    // There's nothing to undo where it was let go on what was stored.
    let edits = vec![(None, 500.0.into())];
    stage.takes(filter, "cutoff", Taker::Hand { on: None, edits }, &hand());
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
