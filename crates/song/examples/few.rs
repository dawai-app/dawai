//! Draws a 4-bar sweep of about 500 values and the few points it becomes, one over the other, in `target/few.svg`.
//! `cargo run --release -p song --example few`
use song::*;
use std::f64::consts::PI;
use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;
use time::{TICKS_PER_QUARTER, Ticks};

const LONG: i64 = 16 * TICKS_PER_QUARTER;

fn main() {
    let cutoff = Setting {
        id: "cutoff",
        shown: None,
        holds: Hold::Number {
            low: 20.0,
            high: 20_000.0,
        },
        scale: Scale::ByTimes,
        start: Some(1000.0.into()),
        unit: "hz",
        fast: true,
        amount: None,
        written: Written::new(|x| format!("{x} Hz")),
        amount_written: Written::default(),
    };
    // Up, a rest, a jump down, and back in a curve, with a hand's small shake on it.
    let hand = |x: f64| {
        let shake = 0.002 * (x * 180.0).sin();
        shake
            + match x {
                x if x < 0.35 => 0.2 + 2.0 * x,
                x if x < 0.5 => 0.9,
                x => 0.15 + 0.6 * ((x - 0.5) * PI).sin(),
            }
    };
    let value = |i: i64| Timed {
        at: Ticks(LONG * i / 500),
        value: (20.0 * 1000f64.powf(hand(i as f64 / 500.0))).into(),
        line: i != 249,
    };
    let values: Vec<_> = (0..=500).map(value).collect();
    let points = few_points(&cutoff, &values, 0.01);
    for p in &points {
        let hz = cutoff.written.write(p.value.number().unwrap());
        let then = if p.line { "line" } else { "hold" };
        println!("bar {:.2}: {hz}, {then}", 1.0 + p.at.quarters() / 4.0);
    }
    let start = Instant::now();
    for _ in 0..100 {
        black_box(few_points(&cutoff, black_box(&values), 0.01));
    }
    let each = start.elapsed() / 100;
    println!(
        "{} values became {} points in {each:?}",
        values.len(),
        points.len()
    );

    let mut svg = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1040 440'><rect width='1040' height='440' fill='#111'/>",
    );
    for (list, look) in [
        (&values, "stroke='#666' stroke-width='7'"),
        (&points, "stroke='#fff' stroke-width='1.5'"),
    ] {
        let mut path = String::new();
        let mut held = None;
        for v in list {
            let (x, y) = place(v);
            if let Some(y) = held {
                write!(path, "L{x:.1} {y:.1}").unwrap();
            }
            let to = if path.is_empty() { 'M' } else { 'L' };
            write!(path, "{to}{x:.1} {y:.1}").unwrap();
            held = (!v.line).then_some(y);
        }
        write!(svg, "<path d='{path}' fill='none' {look}/>").unwrap();
    }
    for (x, y) in points.iter().map(place) {
        write!(svg, "<circle cx='{x:.1}' cy='{y:.1}' r='5' fill='#fff'/>").unwrap();
    }
    svg += "</svg>";
    std::fs::write("target/few.svg", svg).unwrap();
}

fn place(v: &Timed) -> (f64, f64) {
    let share = (v.value.number().unwrap() / 20.0).ln() / 1000f64.ln();
    let along = v.at.0 as f64 / LONG as f64;
    (20.0 + 1000.0 * along, 420.0 - 400.0 * share)
}
