//! No feature is named in the laws. A new node is covered the moment its file exists.
use doc::*; use engine::*; use sdk::*; use serde_json::{json, Value};
struct R(u64);
impl R { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m as u64) as usize } fn f(&mut self) -> f32 { self.n(10001) as f32 / 10000.0 } }
fn rec(v: Value) -> Rec { v.as_object().unwrap().clone() }
fn val(r: &mut R, p: &ParamDef) -> Value { json!(p.to_real(r.f()).clamp(p.lo, p.hi)) }
fn random_edit(r: &mut R, d: &Doc, k: usize) -> Vec<Op> {
    let ids: Vec<&Id> = d.recs.keys().collect();
    if ids.len() < 3 || r.n(3) == 0 {
        let def = &NODES[r.n(NODES.len())]; let mut o = rec(json!({"kind":"node","type":def.id,"order":r.n(50)}));
        for p in def.params { if r.n(2) == 0 { o.insert(p.id.into(), val(r, p)); } }
        return vec![Op::Put(format!("n{k}"), o)];
    }
    let (t, f) = (ids[r.n(ids.len())].clone(), ids[r.n(ids.len())].clone());
    let ps = d.recs[&t].get("type").and_then(|t| node(t.as_str()?)).map(|d| d.params).unwrap_or(&[]);
    match r.n(4) {
        0 => vec![Op::Remove(t)],
        _ if ps.is_empty() => vec![Op::Set(t, "amount".into(), json!(r.f()))],
        1 => vec![Op::Put(format!("w{k}"), rec(json!({"kind":"wire","from":f,"to":t,"param":ps[r.n(ps.len())].id,"amount":r.f()*2.0-1.0})))],
        _ => { let p = &ps[r.n(ps.len())]; vec![Op::Set(t, p.id.into(), val(r, p))] }
    }
}
#[test]
fn random_sessions_keep_the_laws() {
    nodes::link(); let (mut edits, mut refused) = (0, 0);
    for seed in 1..=200u64 {
        let mut r = R(seed * 7919); let mut d = Doc::default(); let mut past = vec![d.recs.clone()]; let mut e = Engine::new();
        for k in 0..60 {
            let before = d.recs.clone(); let ops = random_edit(&mut r, &d, k);
            match d.edit("a", ops, &Rules) { Err(_) => { refused += 1; assert_eq!(before, d.recs, "a refused edit changes nothing"); } Ok(()) => { edits += 1; if d.recs != before { past.push(d.recs.clone()); } } }
            let back = Doc::open(&d.save(), &Rules).expect("what saves must open");
            assert_eq!(back.recs, d.recs); assert_eq!(compile(&back), compile(&d));
            e.swap(compile(&d));
            for _ in 0..2 { assert!(e.block().iter().flatten().all(|x| x.is_finite()), "seed {seed} step {k}"); }
        }
        while past.len() > 1 { past.pop(); assert!(d.undo("a", &Rules).unwrap()); assert_eq!(&d.recs, past.last().unwrap(), "undo returns exactly"); }
    }
    println!("{edits} edits, {refused} refused, {} node types", NODES.len());
}
#[test]
fn every_node_behaves() {
    nodes::link();
    for def in NODES {
        let mut r = R(99); let mut n = (def.make2)(48000.0); let mut pk = 0.0f32;
        for b in 0..3000 {
            let ps: Vec<_> = def.params.iter().map(|p| ([p.to_real(r.f()); 2], [0.0; 2])).collect(); let mut a = [[0.0; 2]; B];
            for (i, f) in a.iter_mut().enumerate() { *f = [((b * B + i) as f32 * 0.05).sin() * 0.5; 2]; }
            let mut sg = [0.0; 2]; n.run(Io { cx: &Cx { sr: 48000.0, bpm: 120.0, beat: 0.0 }, audio: &mut a, p: &ps, signal: &mut sg });
            for x in a.iter().flatten().chain(sg.iter()) { assert!(x.is_finite(), "{}", def.id); pk = pk.max(x.abs()); }
        }
        assert!(pk < 20.0, "{} peaks at {pk}", def.id);
        assert!(!def.help.is_empty() && def.params.iter().all(|p| !p.help.is_empty() && p.default >= p.lo && p.default <= p.hi));
    }
}
fn n(t: &str) -> Rec { rec(json!({"kind":"node","type":t})) }
fn w(f: &str, t: &str, p: &str, a: f32) -> Rec { rec(json!({"kind":"wire","from":f,"to":t,"param":p,"amount":a})) }
#[test]
fn macro_on_macro_and_errors_that_teach() {
    nodes::link(); let mut d = Doc::default();
    let put = |i: &str, r: Rec| Op::Put(i.into(), r);
    d.edit("a", vec![put("energy", n("macro")), put("dirt", n("macro")), put("wob", n("lfo")), put("ph", n("phaser")), put("s", n("saw")),
        put("w1", w("energy", "dirt", "value", 0.5)), put("w2", w("dirt", "wob", "rate", 0.8)), put("w3", w("wob", "ph", "centre", 0.2))], &Rules).unwrap();
    d.edit("a", vec![Op::Set("energy".into(), "value".into(), json!(1.0))], &Rules).unwrap();
    let mut e = Engine::new(); e.swap(compile(&d)); e.block(); assert_eq!(e.signal("dirt"), 0.5);
    let err = d.edit("a", vec![put("w4", w("dirt", "energy", "value", 0.1))], &Rules).unwrap_err(); println!("{err}"); assert!(err.contains("loop"));
    println!("{}", d.edit("a", vec![Op::Set("ph".into(), "speed".into(), json!(1.0))], &Rules).unwrap_err());
}
#[test]
fn two_actors_undo_separately() {
    nodes::link(); let mut d = Doc::default();
    d.edit("ann", vec![Op::Put("x".into(), n("saw"))], &Rules).unwrap(); d.edit("bob", vec![Op::Put("y".into(), n("phaser"))], &Rules).unwrap();
    assert!(d.undo("ann", &Rules).unwrap()); assert!(d.recs.contains_key("y") && !d.recs.contains_key("x"));
}
