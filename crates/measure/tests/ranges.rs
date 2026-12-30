//! What a number usually was, the least and the most.
use measure::{RangeMeter, Ranged};

fn did(range: [f32; 2], all: impl IntoIterator<Item = [f32; 2]>) -> Option<Ranged> {
    let mut meter = RangeMeter::new(range[0], range[1]);
    all.into_iter().for_each(|x| meter.add(x));
    meter.finish()
}

#[test]
fn usual_is_the_middle_value_and_not_the_average() {
    // Shut for 60 % of the time: on average that's 60, but it's never there.
    let gate = (0..1_000).map(|i| [if i % 10 < 6 { 100.0 } else { 0.0 }; 2]);
    let gate = did([0.0, 100.0], gate).unwrap();
    assert_eq!([gate.usual, gate.least, gate.most], [100.0, 0.0, 100.0]);
    // Evenly from 0 to 12 dB, in any order.
    let down = (0..12_000).map(|i| [(i * 7_919 % 12_000) as f32 / 1_000.0; 2]);
    let down = did([0.0, 24.0], down).unwrap();
    assert!((down.usual - 6.0).abs() < 0.07, "{down:?}");
    assert_eq!([down.least, down.most], [0.0, 11.999]);
}

#[test]
fn one_that_never_moved_is_exact_and_nothing_is_nothing() {
    let still = did([0.0, 24.0], [[3.17; 2]; 50]).unwrap();
    assert_eq!([still.usual, still.least, still.most], [3.17; 3]);
    assert_eq!(did([0.0, 24.0], []), None);
    assert_eq!(
        did([0.0, 24.0], [[f32::NAN; 2], [0.0, f32::INFINITY]]),
        None
    );
}

#[test]
fn outside_the_range_it_counts_at_the_end_and_its_least_and_most_stay_exact() {
    let far = did([10.0, 20.0], [[-5.0; 2], [31.0; 2], [31.0; 2]]).unwrap();
    assert_eq!([far.usual, far.least, far.most], [20.0, -5.0, 31.0]);
    let below = did([10.0, 20.0], [[-5.0; 2], [-5.0; 2], [31.0; 2]]).unwrap();
    assert_eq!([below.usual, below.least, below.most], [10.0, -5.0, 31.0]);
}

#[test]
fn with_several_voices_in_a_moment_the_least_and_the_most_both_count() {
    // One voice stays at 10, and another is at 60 and then at 90.
    let voices = did([0.0, 100.0], [[10.0, 60.0], [10.0, 90.0], [10.0, 90.0]]).unwrap();
    assert_eq!(
        [voices.usual, voices.least, voices.most],
        [10.0, 10.0, 90.0]
    );
    let voices = did([0.0, 100.0], [[60.0; 2], [10.0, 90.0], [90.0; 2]]).unwrap();
    assert_eq!(voices.usual, 60.0);
}
