//! Three actors edit and undo in any order. Whatever happens, the project opens and compiles.
use doc::*; use engine::*; use sdk::*; use serde_json::{json, Value};
struct R(u64); impl R { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m as u64) as usize } }
fn rec(v: Value) -> Rec { v.as_object().unwrap().clone() }
#[test] fn interleaved_undo_never_breaks_the_project() { nodes::link(); let (mut ok, mut no) = (0, 0);
  for seed in 1..=300u64 { let mut r = R(seed * 6151); let mut d = Doc::default();
    for k in 0..80 { let who = ["ann", "bob", "cat"][r.n(3)]; let ids: Vec<Id> = d.recs.keys().cloned().collect(); let before = d.recs.clone();
      if r.n(3) == 0 { match d.undo(who, &Rules) { Ok(true) => ok += 1, Ok(false) => {}, Err(_) => { no += 1; assert_eq!(before, d.recs); } } }
      else if ids.len() < 5 || r.n(4) == 0 { d.edit(who, vec![Op::Put(format!("n{k}"), rec(json!({"kind":"node","type":(["macro","lfo","macro","phaser"][r.n(4)])})))], &Rules).unwrap(); }
      else { let (a, b) = (ids[r.n(ids.len())].clone(), ids[r.n(ids.len())].clone()); let p = d.recs[&b].get("type").and_then(|t| node(t.as_str()?)).map(|d| d.params[r.n(d.params.len())].id).unwrap_or("x");
        let op = match r.n(4) { 0 => Op::Remove(a), 1 => Op::Set(b.clone(), "order".into(), json!(r.n(99))), _ => Op::Put(format!("w{k}"), rec(json!({"kind":"wire","from":a,"to":b,"param":p,"amount":0.5}))) }; let _ = d.edit(who, vec![op], &Rules); }
      let back = Doc::open(&d.save(), &Rules).unwrap_or_else(|e| panic!("seed {seed}: saved but will not open: {e}")); compile(&back); } }
  println!("{ok} undos done, {no} refused with a reason"); }
#[test] fn undo_my_rate_after_you_changed_mix() { nodes::link(); let mut d = Doc::default(); d.edit("x", vec![Op::Put("ph".into(), rec(json!({"kind":"node","type":"phaser","rate":1.0,"mix":0.5})))], &Rules).unwrap();
  d.edit("agent", vec![Op::Set("ph".into(), "rate".into(), json!(2.0))], &Rules).unwrap(); d.edit("you", vec![Op::Set("ph".into(), "mix".into(), json!(0.9))], &Rules).unwrap(); assert!(d.undo("agent", &Rules).unwrap()); assert_eq!(d.recs["ph"]["rate"], 1.0); assert_eq!(d.recs["ph"]["mix"], 0.9); }
