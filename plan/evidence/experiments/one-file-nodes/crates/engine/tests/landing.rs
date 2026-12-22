//! Page and sound: every accepted change is on the page at once and reaches the sounding copy at its musical moment.
//! A change waits for earlier pending changes it depends on; if the sound would still be invalid, it waits for them all.
use doc::*; use engine::*; use sdk::*; use serde_json::{json, Value}; use std::collections::{BTreeMap, BTreeSet};
type Recs = BTreeMap<Id, Rec>;
struct R(u64);
impl R { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m as u64) as usize } fn f(&mut self) -> f32 { self.n(10001) as f32 / 10000.0 } }
#[derive(Clone)] struct Pend { land: u32, asked: u32, deltas: Vec<Delta> }
/// Field by field, so a late change does not overwrite an unrelated field changed meanwhile.
fn apply(s: &mut Recs, ds: &[Delta]) { for d in ds { match (&d.before, &d.after) {
    (_, None) => { s.remove(&d.id); }
    (None, Some(a)) => { s.insert(d.id.clone(), a.clone()); }
    (Some(b), Some(a)) => { let r = s.get_mut(&d.id).expect("record missing in the sound"); let ks: BTreeSet<&String> = b.keys().chain(a.keys()).collect(); for k in ks { if a.get(k) != b.get(k) { match a.get(k) { Some(v) => { r.insert(k.clone(), v.clone()); } None => { r.shift_remove(k); } } } } } } } }
fn valid(s: &Recs) -> bool { s.iter().all(|(i, r)| Rules.check(i, r, s).is_ok()) }
fn try_apply(s: &mut Recs, ds: &[Delta]) -> bool { if ds.iter().any(|d| d.before.is_some() && d.after.is_some() && !s.contains_key(&d.id)) { return false; } apply(s, ds); true }
fn norm(s: &Recs) -> BTreeMap<Id, BTreeMap<String, Value>> { s.iter().map(|(k, r)| (k.clone(), r.iter().map(|(a, b)| (a.clone(), b.clone())).collect())).collect() }
#[test]
fn the_sound_follows_the_page() {
    nodes::link(); let (mut n, mut dep, mut inval, mut now, mut late, mut knobs) = (0, 0, 0, 0, 0, 0);
    for seed in 1..=400u64 {
        let mut r = R(seed * 104729); let mut page = Doc::default(); let mut sound = Recs::new(); let mut pend: Vec<Pend> = vec![];
        for t in 0..80u32 {
            let (due, rest): (Vec<_>, Vec<_>) = pend.into_iter().partition(|p| p.land <= t); pend = rest;
            for p in &due { assert!(t >= p.asked); apply(&mut sound, &p.deltas); }
            assert!(valid(&sound), "sound invalid after landing, seed {seed} t {t}");
            let ids: Vec<Id> = page.recs.keys().cloned().collect(); let pick = |r: &mut R| ids[r.n(ids.len())].clone();
            let before = page.done.len();
            let op = if ids.len() < 4 || r.n(4) == 0 { let ty = ["macro", "lfo", "macro", "phaser"][r.n(4)]; Op::Put(format!("n{t}"), json!({"kind":"node","type":ty,"order":t}).as_object().unwrap().clone()) }
                else { match r.n(5) { 0 => Op::Remove(pick(&mut r)), 1 | 2 => { let to = pick(&mut r); let p = page.recs[&to].get("type").and_then(|x| node(x.as_str()?)).map(|d| d.params[0].id).unwrap_or("value"); Op::Put(format!("w{t}"), json!({"kind":"wire","from":pick(&mut r),"to":to,"param":p,"amount":0.5}).as_object().unwrap().clone()) }
                    _ => { let id = pick(&mut r); if page.recs[&id]["kind"] == "wire" { Op::Set(id, "amount".into(), json!(r.f())) } else { Op::Set(id, "order".into(), json!(r.n(90))) } } } };
            if r.n(8) == 0 { let _ = page.undo("a", &Rules).map(|_| ()); if page.done.len() == before { continue; } /* undo is a change like any other */ }
            let was = page.recs.clone(); if page.edit("a", vec![op], &Rules).is_err() || page.recs == was { if page.done.len() >= before { continue; } }
            // what the page now says that the page-as-last-sent did not
            let sent = { let mut s = sound.clone(); for p in &pend { apply(&mut s, &p.deltas); } s };
            let all: BTreeSet<&Id> = sent.keys().chain(page.recs.keys()).collect();
            let deltas: Vec<Delta> = all.into_iter().filter(|k| sent.get(*k) != page.recs.get(*k)).map(|k| Delta { id: k.clone(), before: sent.get(k).cloned(), after: page.recs.get(k).cloned() }).collect();
            if deltas.is_empty() { continue; } n += 1;
            let asked = t + [0, 0, 4, 8, 16][r.n(5)]; let was_pend = pend.clone(); let mut parts: BTreeMap<u32, Vec<Delta>> = BTreeMap::new(); let mut knob = false;
            for d in &deltas {
                let mut at = asked; let mut keep = true;
                let late = |p: &Pend| p.land > asked;
                if let (Some(b), Some(a)) = (&d.before, &d.after) {
                    if let Some(x) = pend.iter_mut().filter(|p| late(p)).flat_map(|p| p.deltas.iter_mut()).find(|x| x.id == d.id && x.before.is_none()) { x.after = Some(a.clone()); keep = false; } // not sounding yet: it will arrive already changed
                    else { knob = deltas.len() == 1; for x in pend.iter_mut().filter(|p| late(p)).flat_map(|p| p.deltas.iter_mut()).filter(|x| x.id == d.id) { if let (Some(xb), Some(xa)) = (&mut x.before, &mut x.after) { for k in a.keys().chain(b.keys()) { if a.get(k) != b.get(k) { xb.shift_remove(k); xa.shift_remove(k); } } } } } // newest hand wins, for that setting only
                } else {
                    let added_later = pend.iter().any(|p| late(p) && p.deltas.iter().any(|x| x.id == d.id && x.before.is_none())) && !sound.contains_key(&d.id);
                    for p in pend.iter_mut().filter(|p| late(p)) { p.deltas.retain(|x| x.id != d.id); }
                    if d.after.is_none() && added_later { keep = false; }
                }
                if let Some(a) = &d.after { for r in Rules.refs(a) { for p in pend.iter() { if p.land > at && p.deltas.iter().any(|x| x.id == r && x.before.is_none()) { at = p.land; } } } }
                if keep { parts.entry(at).or_default().push(d.clone()); }
            }
            let mut q = pend.clone(); for (at, ds) in &parts { q.push(Pend { land: *at, asked, deltas: ds.clone() }); } q.sort_by_key(|p| p.land);
            let mut then = sound.clone(); let mut ok = true; let mut i = 0;
            while i < q.len() && ok { let at = q[i].land; while i < q.len() && q[i].land == at { ok &= try_apply(&mut then, &q[i].deltas); i += 1; } ok &= valid(&then); }
            if ok { let mut end = sound.clone(); for p in &q { apply(&mut end, &p.deltas); } ok = norm(&end) == norm(&page.recs); }
            if asked == t { now += 1; }
            if ok { if asked == t { if parts.keys().any(|k| *k > t) { dep += 1; } } pend = q; }
            else { assert!(!knob, "a knob had to wait, seed {seed}"); inval += 1; pend = was_pend; let land = pend.iter().map(|p| p.land).max().unwrap_or(asked).max(asked); pend.push(Pend { land, asked, deltas }); if land > t && asked == t { late += 1; } }
            if knob && asked == t { knobs += 1; assert!(pend.iter().filter(|p| p.land > t && p.asked == t).count() == 0 || pend.iter().any(|p| p.land == t)); }
            let (due, rest): (Vec<_>, Vec<_>) = pend.into_iter().partition(|p| p.land <= t); pend = rest; for p in &due { apply(&mut sound, &p.deltas); } assert!(valid(&sound), "seed {seed} t {t}");
        }
        for p in &pend { apply(&mut sound, &p.deltas); }
        assert_eq!(norm(&sound), norm(&page.recs), "seed {seed}: once everything lands, the sound is the page");
    }
    println!("{n} changes, {now} asked for now: {dep} partly waited for something not sounding yet, {late} waited whole, {inval} fallbacks in all; {knobs} knob moves on sounding things, none waited");
}
