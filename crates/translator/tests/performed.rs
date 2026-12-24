//! Settings that something else sets than the song.
use common::*;
use engine::{Clock, Ready, Then};
use song::{Id, Value};
use time::Ticks;
use translator::{IsSet, value_before};

mod common;

fn takes(desk: &mut Desk, node: Id, setting: &str, is: IsSet) {
    let all = &mut desk.performed.settings;
    all.entry(node).or_default().insert(setting.into(), is);
}

/// What it's set to just before this beat, with the running clock four beats further.
#[track_caller]
fn before(desk: &Desk, node: Id, setting: &str, beat: f64) -> f32 {
    let at = (beats(beat), beats(beat + 4.0));
    let records = desk.song.records();
    value_before(records, &desk.performed, (node, setting), at).unwrap()
}

#[test]
fn whatever_took_a_setting_goes_over_its_curves_and_what_is_stored() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[("resonance", 20.0.into())]);
    let clip = desk.clip(bass, 0.0, 8.0, 8.0, 0.0);
    let points = [(0.0, 500.0, "hold")];
    desk.curve(Some(clip), filter, "cutoff", &points);
    desk.curve(None, filter, "cutoff", &[(0.0, 100.0, "hold")]);
    let by_itself = told(&desk.plan());

    takes(&mut desk, filter, "cutoff", IsSet::Still(300.0.into()));
    takes(&mut desk, filter, "kind", IsSet::Still("High".into()));
    let plan = desk.plan();
    assert_eq!(still(&plan, filter, "cutoff"), 300.0);
    assert_eq!(still(&plan, filter, "kind"), 2.0);
    assert_eq!(still(&plan, filter, "resonance"), 20.0);
    assert_eq!(before(&desk, filter, "cutoff", 2.0), 300.0);

    // From beat 6 to beat 10 of the running clock, so from beat 2 to beat 6 of the song.
    let line = IsSet::Line {
        from: (beats(6.0), 200.0),
        to: (beats(10.0), 3_200.0),
    };
    takes(&mut desk, filter, "cutoff", line);
    let plan = desk.plan();
    let round = &curve(&plan, filter, "cutoff").patterns[..];
    assert_eq!((round.len(), round[0].counts), (1, Clock::Running));
    assert_eq!((round[0].from, round[0].to), (beats(6.0), None));
    let points = round[0].points.iter().map(|p| (p.at, p.value, p.then));
    assert_eq!(
        points.collect::<Vec<_>>(),
        [
            (Ticks(0), 200.0, Then::Line),
            (beats(4.0), 3_200.0, Then::Hold)
        ]
    );
    Ready::new(plan, RATE).unwrap();
    // A cutoff goes by octaves, so halfway is two of the four.
    for (beat, value) in [(0.0, 200.0), (2.0, 200.0), (4.0, 800.0), (6.0, 3_200.0)] {
        let is = before(&desk, filter, "cutoff", beat);
        assert!((is - value).abs() < 0.1, "{is} at beat {beat}");
    }
    assert_eq!(before(&desk, filter, "cutoff", 4_000.0), 3_200.0);

    desk.performed.settings.clear();
    assert_eq!(told(&desk.plan()), by_itself);
}

#[test]
fn what_a_setting_is_just_before_a_step_is_what_was_heard_until_then() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[("cutoff", 700.0.into())]);
    assert_eq!(before(&desk, filter, "cutoff", 1.0), 700.0);
    assert_eq!(before(&desk, filter, "resonance", 1.0), 10.0);
    let points = [(0.0, 500.0, "hold"), (4.0, 900.0, "hold")];
    desk.curve(None, filter, "cutoff", &points);
    assert_eq!(before(&desk, filter, "cutoff", 4.0), 500.0);
    assert_eq!(before(&desk, filter, "cutoff", 5.0), 900.0);
    let at = (Ticks(0), Ticks(0));
    let nothing = value_before(desk.song.records(), &desk.performed, (filter, "size"), at);
    assert_eq!(nothing, None);
}

/// One value out of range would keep the engine from taking the whole plan.
#[test]
fn a_value_the_node_cant_have_never_reaches_the_engine() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[("kind", "Band".into())]);
    let too_much = Value::Number(1e9);
    takes(&mut desk, filter, "cutoff", IsSet::Still(too_much));
    takes(&mut desk, filter, "kind", IsSet::Still("Crackle".into()));
    let line = IsSet::Line {
        from: (Ticks(0), -5.0),
        to: (beats(4.0), 400.0),
    };
    takes(&mut desk, filter, "resonance", line);
    takes(&mut desk, filter, "size", IsSet::Still(1.0.into()));
    let plan = desk.plan();
    assert_eq!(still(&plan, filter, "cutoff"), 20_000.0);
    assert_eq!(still(&plan, filter, "kind"), 1.0);
    let points = &curve(&plan, filter, "resonance").patterns[0].points;
    assert_eq!((points[0].value, points[1].value), (0.0, 100.0));
    Ready::new(plan, RATE).unwrap();
}
