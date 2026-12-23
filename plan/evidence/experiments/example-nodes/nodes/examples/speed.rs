//! What a voice costs: saw, saw, filter moved by an envelope, and an LFO, eight voices together. `cargo run --release --example speed`
use kit::*;
use std::{hint::black_box, time::Instant};
fn main() {
    let _ = nodes::lfo::Shape::Sine;
    let make = |id: &str| (NODES.iter().find(|n| n.id == id).unwrap().eight)(SampleRate(48000.0));
    let mut n: Vec<_> = ["envelope", "lfo", "saw", "saw", "filter"].iter().map(|i| make(i)).collect();
    let set: Vec<Vec<Given<8>>> = ["envelope", "lfo", "saw", "saw", "filter"].iter().map(|i| NODES.iter().find(|n| n.id == *i).unwrap().settings.iter().map(|s| Given::still(if s.unit == Unit::Level { 0.5 } else { (s.default)() })).collect()).collect();
    let mut took = [0.0; 5]; const BLOCKS: usize = 60_000;
    let c = Clock { beat: [0.0; 8], each: 1.0 / 24000.0 };
    let mut io = Io { sound: [Stereo::SILENCE; BLOCK], trigger: None, control: Wide::ZERO, controls: [Wide::ZERO; BLOCK], note: Note { number: Wide::all(57.0), pitch: Given::still(57.0).value(), velocity: Wide::ONE, held: Which([true; 8]), luck: Wide::all(0.5) }, started: Which([true; 8]), jumped: true, beats: 32.0 / 24000.0, age: c, song: c, finished: Which::NONE, seed: [1; 8], drawn: [0; 8], shown: [0.0; 8] };
    for _ in 0..BLOCKS { let mut cutoff = [Wide::ZERO; BLOCK];
        for i in 0..5 { let g = Instant::now();
            if i == 4 { for k in 0..BLOCK { cutoff[k] = (io.controls[k] * 4.0).pow2() * 500.0; } let mut s = set[4].clone(); s[1].each = Some(&cutoff); n[4].go(&s, &[], &mut io); } else { n[i].go(&set[i], &[], &mut io); }
            took[i] += g.elapsed().as_secs_f64(); }
        io.started = Which::NONE; io.jumped = false; black_box(&io.sound); }
    let per = |t: f64| t * 1e9 / (BLOCKS * BLOCK * 8) as f64;
    for (n, t) in ["envelope", "lfo", "saw", "saw", "filter, cutoff moved every sample"].iter().zip(took) { println!("{n:36} {:.2} ns per voice per sample", per(t)); }
    let all = per(took.iter().sum()); println!("{:36} {all:.2} ns: {:.0} voices on one core", "together", 1e9 / 48000.0 / all);
}
