use song_format::*;
use std::{collections::{HashMap, HashSet}, time::Instant};
struct Dice(u64);
impl Dice { fn to(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n.max(1) } fn int(&mut self, n: u64) -> i64 { self.to(n) as i64 } }
fn t(s: &str) -> V { V::Str(s.into()) }
fn note(c: Id, at: i64, p: i64) -> Rec { Rec::from([("in", V::Id(c)), ("at", V::Int(at)), ("pitch", V::Int(p)), ("len", V::Int(240)), ("vel", V::Int(96))]) }
fn node(tr: Id) -> Rec { Rec::from([("in", V::Id(tr)), ("is", t("filter")), ("set.amount", V::Num(50.0)), ("set.cutoff", V::Num(1000.0))]) }
fn named(n: u64) -> Rec { Rec::from([("name", t("A")), ("order", V::Num(n as f64))]) }
fn clip(tr: Id, place: Vec<(&'static str, V)>) -> Rec { Rec::from_iter([("in", V::Id(tr)), ("name", t("C")), ("loop", V::Int(3840)), ("from", V::Int(0))].into_iter().chain(place)) }
fn pick(d: &mut Dice, s: &Song, k: &str) -> Option<Id> { let v: Vec<Id> = s.recs.range(id(k, 0)..id(k, 0) + (1 << 40)).map(|x| *x.0).collect(); (!v.is_empty()).then(|| v[d.to(v.len() as u64) as usize]) }
/// A few random steps. Many are meant to be refused.
fn random(d: &mut Dice, s: &Song, new: &mut u64) -> Vec<Step> {
    let mut out = vec![];
    for _ in 0..1 + d.to(3) {
        *new += 1; let n = *new;
        out.extend(match d.to(15) {
            0 => Some(Step::Make(id("track", n), named(n))),
            1 => Some(Step::Make(id("row", n), named(n))),
            2 | 3 => pick(d, s, "track").map(|tr| Step::Make(id("clip", n), clip(tr, vec![("at", V::Int(d.int(40) * 3840)), ("for", V::Int(3840 * (1 + d.int(3))))]))),
            4 => pick(d, s, "track").zip(pick(d, s, "row")).map(|(tr, r)| Step::Make(id("clip", n), clip(tr, vec![("row", V::Id(r))]))),
            5 | 6 => pick(d, s, "clip").map(|c| Step::Make(id("note", n), note(c, d.int(64) * 240, 40 + d.int(12)))),
            7 => pick(d, s, "note").map(|x| Step::Set(x, "at", Some(V::Int(d.int(64) * 240)))),
            8 => pick(d, s, "note").map(|x| Step::Set(x, "vel", Some(V::Int(d.int(140))))),
            9 => pick(d, s, "track").map(|tr| Step::Make(id("node", n), node(tr))),
            10 => pick(d, s, "node").zip(pick(d, s, "node")).map(|(a, b)| Step::Make(id("cable", n), Rec::from([("from", V::Id(a)), ("to", V::Id(b)), ("into", t("cutoff")), ("amount", V::Num(7.0))]))),
            11 => pick(d, s, "node").map(|x| Step::Set(x, "set.cutoff", Some(V::Num(20.0 + d.to(10000) as f64 / 3.0)))),
            12 => { let k = ["track", "clip", "note", "node", "cable", "row"][d.to(6) as usize]; if d.to(3) > 0 { None } else { pick(d, s, k).map(Step::Remove) } }
            13 => pick(d, s, "node").map(|x| Step::Make(id("curve", n), Rec::from([("node", V::Id(x)), ("setting", t("cutoff"))]))),
            _ => pick(d, s, "curve").map(|v| Step::Make(id("point", n), Rec::from([("in", V::Id(v)), ("at", V::Int(d.int(32) * 960)), ("value", V::Num(d.to(999) as f64 / 7.0)), ("then", t("line"))]))),
        });
    }
    out
}
fn session(seed: u64, c: &mut [u32; 6], hand: &mut [u32; 10]) {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)); let mut s = Stage::default(); let mut new = 0;
    let (mut due, mut waited) = (HashMap::new(), HashSet::new());
    for turn in 0..200u64 {
        let who = d.to(3) as u32; let was = s.song.clone();
        if d.to(5) == 0 && !s.done.is_empty() {
            let n = 1 + d.to(s.done.len() as u64);
            match s.undo(who, n) { Ok(u) => { c[2] += 1; if d.to(4) == 0 { s.undo(who, u).unwrap(); assert!(s.song == was, "undoing an undo brings it back"); } } Err(_) => { c[3] += 1; assert!(s.song == was); } }
        } else {
            let steps = random(&mut d, &s.song, &mut new);
            match s.edit(who, steps) { Ok(n) => { c[0] += 1; if turn % 7 == 0 { let u = s.undo(who, n).unwrap(); assert!(s.song == was, "undo returns exactly what was there"); s.undo(who, u).unwrap(); } } Err(_) => { c[1] += 1; assert!(s.song == was, "a refused edit changes nothing"); } }
        }
        // Number 0 is the person: what they do is heard at once, whatever the agents have waiting.
        for n in s.waiting.clone() { if s.done[n as usize - 1].who == 0 && s.waiting.contains(&n) { let with = s.land_now(n); assert!(!s.waiting.contains(&n)); c[4] += 1 + with.len() as u32; hand[with.len().min(9)] += 1; } }
        // Each change is due at its own random moment, in no order. A third are due at once.
        for n in &s.waiting { due.entry(*n).or_insert(if d.to(3) == 0 { turn } else { turn + d.to(16) }); }
        let now: Vec<u64> = s.waiting.iter().filter(|n| due[n] <= turn).copied().collect();
        let late = s.land(&now); c[4] += (now.len() - late.len()) as u32; waited.extend(late.iter().map(|w| w.0));
        if turn % 40 == 0 { assert!(Song::open(&s.song.save()).unwrap() == s.song); assert!(Song::open(&s.sound.save()).unwrap() == s.sound, "the sounding copy is always valid too"); }
    }
    let rest = s.waiting.clone(); c[4] += rest.len() as u32; c[5] += waited.len() as u32;
    let stuck = s.land(&rest); assert!(stuck.is_empty(), "seed {seed}: stuck: {stuck:?}");
    assert!(s.sound == s.song, "seed {seed}: once everything has landed, the sound is the song");
}
fn big(times: u64) {
    let (mut s, mut steps, mut n) = (Song::default(), vec![], 0);
    for tr in 0..30u64 {
        let tid = id("track", tr + 1); steps.push(Step::Make(tid, named(tr)));
        for k in 0..10 { steps.push(Step::Make(id("node", tr * 10 + k + 1), node(tid))); }
        for c in 0..34 * times / 10 + 1 { n += 1; let cid = id("clip", n); steps.push(Step::Make(cid, clip(tid, vec![("at", V::Int(c as i64 * 30720)), ("for", V::Int(30720))]))); for x in 0..50 { steps.push(Step::Make(id("note", n * 1000 + x), note(cid, x as i64 * 240, 40 + (x as i64 * 7) % 24))); } }
    }
    for v in 0..20 { steps.push(Step::Make(id("curve", v + 1), Rec::from([("node", V::Id(id("node", v + 1))), ("setting", t("cutoff"))]))); for p in 0..100 * times { steps.push(Step::Make(id("point", v * 10000 + p + 1), Rec::from([("in", V::Id(id("curve", v + 1))), ("at", V::Int(p as i64 * 960)), ("value", V::Num(p as f64)), ("then", t("line"))]))); } }
    s.edit(steps).unwrap();
    println!("{} records", s.recs.len());
    let time = |s: &mut Song, name: &str, f: &dyn Fn(u64) -> Vec<Step>| { let g = Instant::now(); for i in 0..200 { s.edit(f(i)).unwrap(); } println!("  {name:30} {:8.1} us", g.elapsed().as_secs_f64() * 1e6 / 200.0); };
    time(&mut s, "turn a knob", &|i| vec![Step::Set(id("node", 5), "set.cutoff", Some(V::Num(100.0 + i as f64)))]);
    time(&mut s, "move a note in a clip of 50", &|i| vec![Step::Set(id("note", 1000), "at", Some(V::Int(i as i64 * 7 + 20000)))]);
    time(&mut s, "change 50 notes", &|i| (0..50).map(|x| Step::Set(id("note", 1000 + x), "vel", Some(V::Int(1 + ((i + x) % 120) as i64)))).collect());
    let g = Instant::now(); let text = s.save(); let a = g.elapsed(); let g = Instant::now(); let back = Song::open(&text).unwrap();
    println!("  save {:.0} ms, open {:.0} ms, {:.1} MB", a.as_secs_f64() * 1e3, g.elapsed().as_secs_f64() * 1e3, text.len() as f64 / 1e6);
    assert!(back == s);
}
fn main() {
    let (mut c, mut hand, go) = ([0; 6], [0; 10], Instant::now());
    let many = std::env::args().nth(1).map_or(300, |a| a.parse().unwrap());
    let first = std::env::args().nth(2).map_or(1, |a| a.parse().unwrap());
    for seed in first..first + many { session(seed, &mut c, &mut hand); }
    println!("{many} sessions, {:.1} s: {} edits, {} refused, {} undone, {} undos refused, {} landed, {} of them later than asked", go.elapsed().as_secs_f32(), c[0], c[1], c[2], c[3], c[4], c[5]);
    println!("a person's changes, by how many waiting ones came forward (0, 1, 2 ... 9 or more): {hand:?}");
    if many <= 300 { big(1); big(10); }
}
