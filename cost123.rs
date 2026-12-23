// What each wave costs. Goes in crates/kit/examples as zz_cost.rs for one run, and out again.
use kit::*;
use std::{hint::black_box, time::Instant};
fn time<const V: usize>(name: &str, mut next: impl FnMut(Wide<V>, f32) -> Wide<V>) {
    let hz = Wide(std::array::from_fn(|v| 110.0 * (v + 1) as f32));
    let mut best = f64::MAX;
    for _ in 0..12 {
        let start = Instant::now();
        let mut sum = Wide::ZERO;
        for i in 0..200_000 { sum += next(black_box(hz), black_box((i % 100) as f32 * 0.001)); }
        black_box(sum);
        best = best.min(start.elapsed().as_nanos() as f64 / 200_000.0);
    }
    println!("{name}: {best:.1} ns a sample for {V}, {:.1} each", best / V as f64);
}
fn all<const V: usize>() {
    let rate = SampleRate(48_000.0);
    let mut w = Saw::<V>::new(rate); time("saw", |hz, _| w.next(hz));
    let mut w = Sine::<V>::new(rate); time("sine, still", |hz, _| w.next(hz, 0.0));
    let mut w = Sine::<V>::new(rate); time("sine, pushed", |hz, x| w.next(hz, x));
    let mut w = Triangle::<V>::new(rate); time("triangle, pushed", |hz, x| w.next(hz, x));
    let mut w = Square::<V>::new(rate); time("square, width moved and pushed", |hz, x| w.next(hz, 0.4 + x, x));
}
fn main() { all::<1>(); all::<8>(); }
