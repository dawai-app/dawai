use super::*;
use crate::Written;
use crate::random::Dice;

fn setting(holds: Hold, scale: Scale) -> Setting {
    Setting {
        id: "made_up",
        shown: None,
        holds,
        scale,
        start: None,
        unit: "",
        fast: false,
        amount: None,
        written: Written::default(),
        amount_written: Written::default(),
    }
}

fn number(low: f64, high: f64, scale: Scale) -> Setting {
    setting(Hold::Number { low, high }, scale)
}

fn percent() -> Setting {
    number(0.0, 100.0, Scale::Evenly)
}

fn cutoff() -> Setting {
    number(20.0, 20_000.0, Scale::ByTimes)
}

fn timed(at: i64, value: impl Into<Value>, line: bool) -> Timed {
    let (at, value) = (Ticks(at), value.into());
    Timed { at, value, line }
}

/// What a list comes to at a tick, worked out from the ticket and not with anything `few_points` uses.
fn at(setting: &Setting, list: &[Timed], tick: i64) -> Value {
    let i = list.iter().rposition(|v| v.at.0 <= tick).unwrap();
    let (from, next) = (&list[i], list.get(i + 1));
    let Some(to) = next.filter(|_| from.line && from.at.0 != tick) else {
        return from.value.clone();
    };
    let part = (tick - from.at.0) as f64 / (to.at.0 - from.at.0) as f64;
    match (&from.value, &to.value) {
        (Value::Number(a), Value::Number(b)) if setting.scale == Scale::ByTimes => {
            Value::Number(a * (b / a).powf(part))
        }
        (Value::Number(a), Value::Number(b)) => Value::Number(a * (1.0 - part) + b * part),
        (Value::Whole(a), Value::Whole(b)) if setting.scale == Scale::Evenly => {
            // In the same order as `between`, so that both fall on the same side of a half.
            let (a, b) = (*a as f64, *b as f64);
            Value::Whole((a + (b - a) * part).round() as i64)
        }
        _ => from.value.clone(),
    }
}

/// How far apart two lists ever are, as a share of the range. Anything but a number is the same or not.
fn furthest(setting: &Setting, one: &[Timed], other: &[Timed]) -> f64 {
    let (first, last) = (one[0].at.0, one[one.len() - 1].at.0);
    let apart = |tick| match (at(setting, one, tick), at(setting, other, tick)) {
        (Value::Number(a), Value::Number(b)) => {
            let Hold::Number { low, high } = setting.holds else {
                panic!("it holds numbers");
            };
            if setting.scale == Scale::ByTimes {
                (a / b).ln().abs() / (high / low).ln()
            } else {
                (a - b).abs() / (high - low)
            }
        }
        (a, b) if a == b => 0.0,
        _ => f64::INFINITY,
    };
    (first..=last).map(apart).fold(0.0, f64::max)
}

/// Whether these could be a curve in place of the values.
fn check(setting: &Setting, values: &[Timed], within: f64) -> Vec<Timed> {
    let points = few_points(setting, values, within);
    let stored: Vec<_> = values
        .iter()
        .map(|v| {
            let value = v.value.number().map(|x| rounded(x).into());
            timed(v.at.0, value.unwrap_or(v.value.clone()), v.line)
        })
        .collect();
    let off = furthest(setting, &stored, &points);
    let shown = || format!("{setting:?}\n{values:?}\nbecame {points:?}");
    assert!(
        off <= within + 1e-9,
        "{off} away, not {within}: {}",
        shown()
    );
    let ends = |list: &[Timed]| [&list[0], &list[list.len() - 1]].map(|v| (v.at, v.value.clone()));
    assert_eq!(ends(&points), ends(&stored), "{}", shown());
    assert!(points.windows(2).all(|p| p[0].at < p[1].at), "{}", shown());
    let numbers = |list: &[Timed]| {
        list.iter()
            .filter_map(|v| v.value.number())
            .collect::<Vec<_>>()
    };
    let given = numbers(&stored);
    for x in numbers(&points) {
        let inside = given.iter().any(|y| *y <= x) && given.iter().any(|y| *y >= x);
        assert!(inside, "{x} is outside them all: {}", shown());
        assert_eq!(rounded(x), x, "it can be stored as it is");
    }
    points
}

/// Four bars, a value every 32 ticks or so.
fn sweep(setting: &Setting, shape: impl Fn(f64) -> f64) -> Vec<Timed> {
    let long = 16 * time::TICKS_PER_QUARTER;
    let one = |i: i64| {
        timed(
            long * i / 500,
            setting.at_share(shape(i as f64 / 500.0)),
            true,
        )
    };
    (0..=500).map(one).collect()
}

#[test]
fn a_straight_sweep_is_two_points() {
    for setting in [percent(), cutoff()] {
        let values = sweep(&setting, |x| 0.1 + 0.8 * x);
        assert_eq!(check(&setting, &values, 0.001).len(), 2);
    }
    // Straight on one scale is bent on the other.
    let straight = sweep(&percent(), |x| 0.01 + 0.99 * x);
    let by_times = number(1.0, 100.0, Scale::ByTimes);
    assert!(check(&by_times, &straight, 0.001).len() > 5);
}

#[test]
fn a_bent_sweep_is_a_handful() {
    for setting in [percent(), cutoff()] {
        let values = sweep(&setting, |x| 0.5 - 0.4 * (x * 6.0).cos());
        let points = check(&setting, &values, 0.01);
        assert!((5..=16).contains(&points.len()), "{} points", points.len());
        let closer = check(&setting, &values, 0.001);
        assert!(closer.len() > points.len() && closer.len() <= 50);
    }
}

#[test]
fn a_jump_is_only_where_it_says_so() {
    let up = [
        timed(0, 10.0, true),
        timed(479, 50.0, false),
        timed(480, 20.0, true),
        timed(960, 80.0, false),
    ];
    assert_eq!(check(&percent(), &up, 0.01), up);
    // As fast, but a line.
    let steep = [
        timed(0, 10.0, true),
        timed(479, 50.0, true),
        timed(480, 20.0, true),
        timed(960, 80.0, true),
    ];
    let points = check(&percent(), &steep, 0.01);
    assert!(points.iter().all(|p| p.line));
}

#[test]
fn a_knob_that_rests_is_one_point_until_it_moves() {
    let rests = [
        timed(0, 30.0, false),
        timed(10, 30.2, false),
        timed(20, 29.9, false),
        timed(30, 60.0, false),
        timed(40, 60.0, false),
        timed(50, 60.1, false),
    ];
    let points = check(&percent(), &rests, 0.005);
    assert_eq!(
        points,
        [rests[0].clone(), rests[3].clone(), rests[5].clone()]
    );
    // A slow drift in steps never gets away.
    let drifts: Vec<_> = (0..100)
        .map(|i| timed(i * 10, i as f64 * 0.1, false))
        .collect();
    assert!(check(&percent(), &drifts, 0.005).len() > 15);
}

#[test]
fn what_is_not_a_number_is_exact_and_only_holds() {
    let count = setting(Hold::Whole { low: 1, high: 8 }, Scale::Evenly);
    let line = [timed(0, 1i64, true), timed(70, 8i64, true)];
    let points = check(&count, &line, 0.5);
    let steps: Vec<_> = points.iter().map(|p| p.value.whole().unwrap()).collect();
    assert_eq!(steps, [1, 2, 3, 4, 5, 6, 7, 8, 8]);
    assert!(points.iter().all(|p| !p.line));

    let pitch = setting(Hold::Whole { low: 0, high: 127 }, Scale::Never);
    let points = check(&pitch, &[timed(0, 60i64, true), timed(9, 72i64, true)], 0.5);
    assert_eq!(points, [timed(0, 60i64, false), timed(9, 72i64, false)]);

    let switch = setting(Hold::Switch, Scale::Never);
    let flips = [true, true, false, false, true].iter().zip(0..);
    let flips: Vec<_> = flips.map(|(on, i)| timed(i, *on, true)).collect();
    let points = check(&switch, &flips, 0.5);
    let at: Vec<_> = points.iter().map(|p| p.at.0).collect();
    assert_eq!(at, [0, 2, 4]);
    let choice = setting(Hold::Choice(&["Low", "High"]), Scale::Never);
    let picks = [
        timed(0, "Low", true),
        timed(5, "High", true),
        timed(9, "High", false),
    ];
    assert!(check(&choice, &picks, 0.5).iter().all(|p| !p.line));
}

#[test]
fn few_values_and_two_at_one_time() {
    assert_eq!(few_points(&percent(), &[], 0.01), []);
    let one = [timed(5, 30.0, true)];
    assert_eq!(few_points(&percent(), &one, 0.01), one);
    let twice = [
        timed(5, 30.0, true),
        timed(9, 40.0, true),
        timed(9, 70.0, false),
    ];
    assert_eq!(
        few_points(&percent(), &twice, 0.01),
        [one[0].clone(), twice[2].clone()]
    );
    // Rounded as they're stored, and with nothing to spare.
    let long = [timed(0, 1.0 / 3.0, true), timed(9, 200.0 / 3.0, true)];
    let stored = [timed(0, 0.333333, true), timed(9, 66.6667, true)];
    assert_eq!(few_points(&percent(), &long, 0.0), stored);
}

#[test]
fn a_range_with_hardly_room_for_six_digits_still_keeps_the_distance() {
    let narrow = number(1000.0, 1000.5, Scale::Evenly);
    let values = sweep(&narrow, |x| 0.5 - 0.5 * (x * 9.0).cos());
    check(&narrow, &values, 0.002);
}

#[test]
fn random_curves_are_never_further_off_than_asked() {
    let mut dice = Dice::new(149);
    let kinds = [
        percent(),
        cutoff(),
        number(-60.0, 12.0, Scale::Evenly),
        number(0.0625, 64.0, Scale::ByTimes),
        setting(Hold::Whole { low: -5, high: 40 }, Scale::Evenly),
        setting(Hold::Switch, Scale::Never),
    ];
    let (mut given, mut kept) = (0, 0);
    for round in 0..3_000 {
        let setting = &kinds[round % kinds.len()];
        let within = [0.0, 0.001, 0.01, 0.05][dice.whole(0, 3) as usize];
        let (mut tick, mut place) = (dice.whole(0, 5_000), dice.whole(0, 1_000));
        // How far it goes at once, and how often it jumps and holds.
        let (stride, jumps) = (dice.whole(1, 60), dice.whole(2, 30));
        let values: Vec<_> = (0..dice.whole(1, 60))
            .map(|_| {
                tick += dice.whole(1, 40);
                place = (place + dice.whole(-stride, stride)).clamp(0, 1_000);
                if dice.one_in(jumps) {
                    place = dice.whole(0, 1_000);
                }
                let share = place as f64 / 1_000.0;
                let value = match setting.holds {
                    Hold::Number { .. } => setting.at_share(share),
                    Hold::Whole { low, high } => Value::Whole(low + (high - low) * place / 1_000),
                    _ => Value::Switch(share > 0.5),
                };
                timed(tick, value, !dice.one_in(jumps))
            })
            .collect();
        let points = check(setting, &values, within);
        if within == 0.05 && matches!(setting.holds, Hold::Number { .. }) {
            (given, kept) = (given + values.len(), kept + points.len());
        }
    }
    assert!(kept * 3 < given * 2, "{kept} of {given} are left");
}

#[test]
fn partway_follows_the_scale() {
    let half = |setting: &Setting, a: Value, b: Value| setting.between(&a, &b, 0.5);
    assert_eq!(half(&percent(), 1.0.into(), 100.0.into()), 50.5.into());
    let times = number(1.0, 100.0, Scale::ByTimes);
    assert_eq!(half(&times, 1.0.into(), 100.0.into()), 10.0.into());
    let steps = setting(Hold::Whole { low: 0, high: 127 }, Scale::Never);
    assert_eq!(half(&steps, 60i64.into(), 72i64.into()), 60i64.into());
    assert_eq!(
        steps.between(&60i64.into(), &72i64.into(), 1.0),
        72i64.into()
    );
}
