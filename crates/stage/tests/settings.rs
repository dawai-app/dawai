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
