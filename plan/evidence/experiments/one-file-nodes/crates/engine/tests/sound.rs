//! Laws about the sound itself. No node is named, except as the bystander in the last one.
use doc::*; use engine::*; use sdk::*; use serde_json::{json, Value};
struct R(u64); impl R { fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % 10001) as f32 / 10000.0 } }
fn run(def: &NodeDef, norm: &[f32]) -> Vec<f32> {
    let mut n = (def.make2)(48000.0); let mut out = vec![]; let ps: Vec<_> = def.params.iter().zip(norm).map(|(p, v)| ([p.to_real(*v); 2], [0.0; 2])).collect();
    for b in 0..400 { let mut a = [[0.0; 2]; B]; for (i, f) in a.iter_mut().enumerate() { let t = (b * B + i) as f32; *f = [((t * 0.031).sin() + (t * 0.27).sin()) * 0.25 * (1.0 + (t * 0.0007).sin()); 2]; } let mut s = [0.0; 2];
        n.run(Io { cx: &Cx { sr: 48000.0, bpm: 120.0, beat: 0.0 }, audio: &mut a, p: &ps, signal: &mut s }); out.extend(a.iter().map(|f| f[0])); out.push(s[0]); } out }
fn differ(a: &[f32], b: &[f32]) -> bool { a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-4) }
#[test] fn every_setting_matters_and_levels_are_sane() { nodes::link(); for def in NODES { let mut r = R(77); for i in 0..def.params.len() {
    let hit = (0..12).any(|_| { let mut v: Vec<f32> = def.params.iter().map(|_| r.f()).collect(); v[i] = 0.05; let a = run(def, &v); v[i] = 0.95; let b = run(def, &v); for x in a.iter().chain(&b) { assert!(x.abs() < 6.0, "{} is far too loud: {x}", def.id); } differ(&a, &b) });
    assert!(hit, "{}.{} does nothing", def.id, def.params[i].id); } } }
fn rec(v: Value) -> Rec { v.as_object().unwrap().clone() }
fn song(def: &NodeDef, param: &str, m: [f32; 3]) -> Doc { let mut d = Doc::default(); let mut ops = vec![Op::Put("s".into(), rec(json!({"kind":"node","type":"saw","order":0}))), Op::Put("t".into(), { let mut o = rec(json!({"kind":"node","type":def.id,"order":1})); for p in def.params { o.insert(p.id.into(), json!(p.to_real(0.6).clamp(p.lo, p.hi))); } o.insert(param.into(), json!(def.params.iter().find(|p| p.id == param).map(|p| p.to_real(0.4)).unwrap())); o })];
    for (i, v) in m.iter().enumerate() { ops.push(Op::Put(format!("m{i}"), rec(json!({"kind":"node","type":"macro","value":v})))); ops.push(Op::Put(format!("w{i}"), rec(json!({"kind":"wire","from":format!("m{i}"),"to":"t","param":param,"amount":0.4})))); } d.edit("a", ops, &Rules).unwrap(); d }
fn play(d: &Doc, blocks: usize) -> Vec<f32> { let mut e = Engine::new(); e.swap(compile(d)); (0..blocks).flat_map(|_| { let a = e.block(); let s = e.signal("t"); a.iter().map(|f| f[0]).chain([s]).collect::<Vec<_>>() }).collect() }
#[test] fn every_connection_matters() { nodes::link(); for def in NODES { for p in def.params { let base = play(&song(def, p.id, [0.0; 3]), 200); for i in 0..3 { let mut m = [0.0; 3]; m[i] = 0.9; assert!(differ(&base, &play(&song(def, p.id, m), 200)), "connection {i} of 3 into {}.{} is ignored", def.id, p.id); } } } }
#[test] fn an_unrelated_edit_is_not_heard() { nodes::link(); for def in NODES { let mut d = song(def, def.params[0].id, [0.3, 0.1, 0.2]); let (mut a, mut b) = (Engine::new(), Engine::new()); a.swap(compile(&d)); b.swap(compile(&d)); for _ in 0..150 { assert_eq!(a.block(), b.block()); }
    d.edit("a", vec![Op::Put("x".into(), rec(json!({"kind":"node","type":"macro"})))], &Rules).unwrap(); b.swap(compile(&d)); for _ in 0..150 { assert_eq!(a.block(), b.block(), "{} heard an unrelated edit", def.id); } } }
