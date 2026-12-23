//! Throwaway. Tries two ideas in plan/song-format.md: an edit costs the same however big the song is (this file),
//! and a second, sounding copy catches up with the song whatever order changes land in (stage.rs).
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
mod stage;
pub use stage::*;

pub type Id = u64;
const ONE_KIND: u64 = 1 << 40;
pub fn id(kind: &str, n: u64) -> Id { (KINDS.iter().position(|k| k.name == kind).unwrap() as u64) * ONE_KIND + n }
pub fn kind(i: Id) -> &'static Kind { &KINDS[(i / ONE_KIND) as usize] }
pub fn show(i: Id) -> String { format!("{}{}", kind(i).letter, i % ONE_KIND) }
fn read_id(s: &str) -> Result<Id, String> {
    let bad = || format!("'{s}' isn't an id");
    let k = KINDS.iter().position(|k| s.starts_with(k.letter)).ok_or_else(bad)?;
    Ok(k as u64 * ONE_KIND + s[1..].parse::<u64>().map_err(|_| bad())?)
}

#[derive(Clone, Copy)]
pub enum Is { Time(i64), Whole(i64, i64), Real(f64, f64), Text, /** Deleted together with what it names. */ Ref(&'static [&'static str]) }
pub struct Field { pub name: &'static str, pub is: Is, pub must: bool }
type Family = fn(&Song, Id, &[Id]) -> Result<(), String>;
pub struct Kind { pub name: &'static str, pub letter: char, pub fields: &'static [Field], pub family: Option<Family> }
const fn f(name: &'static str, is: Is) -> Field { Field { name, is, must: true } }
const fn o(name: &'static str, is: Is) -> Field { Field { name, is, must: false } }
use Is::*;
pub static KINDS: &[Kind] = &[
    Kind { name: "track", letter: 't', family: None, fields: &[f("name", Text), f("order", Real(-1e9, 1e9))] },
    Kind { name: "row", letter: 'r', family: None, fields: &[f("name", Text), f("order", Real(-1e9, 1e9))] },
    Kind { name: "clip", letter: 'c', family: Some(no_overlap), fields: &[f("in", Ref(&["track"])), f("name", Text), f("loop", Time(1)), f("from", Time(0)), o("row", Ref(&["row"])), o("at", Time(0)), o("for", Time(1))] },
    Kind { name: "note", letter: 'x', family: Some(one_note_a_place), fields: &[f("in", Ref(&["clip"])), f("at", Time(0)), f("pitch", Whole(0, 127)), f("len", Time(1)), f("vel", Whole(1, 127))] },
    Kind { name: "node", letter: 'n', family: None, fields: &[f("in", Ref(&["track"])), f("is", Text), f("set.amount", Real(0.0, 100.0)), f("set.cutoff", Real(20.0, 20000.0))] },
    Kind { name: "cable", letter: 'w', family: None, fields: &[f("from", Ref(&["node"])), f("to", Ref(&["node"])), f("into", Text), o("amount", Real(-1e4, 1e4))] },
    Kind { name: "curve", letter: 'v', family: None, fields: &[o("in", Ref(&["clip"])), f("node", Ref(&["node"])), f("setting", Text)] },
    Kind { name: "point", letter: 'p', family: Some(one_point_a_place), fields: &[f("in", Ref(&["curve"])), f("at", Time(0)), f("value", Real(-1e6, 1e6)), f("then", Text)] },
];
fn field(i: Id, name: &str) -> Option<&'static Field> { kind(i).fields.iter().find(|f| f.name == name) }

#[derive(Clone, PartialEq, Debug)]
pub enum V { Int(i64), Num(f64), Str(std::sync::Arc<str>), Id(Id) }
pub type Rec = BTreeMap<&'static str, V>;
/// What a change did, with what was there before, so it can always be turned round.
#[derive(Clone, PartialEq, Debug)]
pub enum Did { Set(Id, &'static str, Option<V>, Option<V>), Made(Id, Rec), Gone(Id, Rec) }
impl Did {
    pub fn id(&self) -> Id { let (Did::Set(i, ..) | Did::Made(i, _) | Did::Gone(i, _)) = self; *i }
    pub fn flip(&self) -> Did { match self { Did::Set(i, k, a, b) => Did::Set(*i, k, b.clone(), a.clone()), Did::Made(i, r) => Did::Gone(*i, r.clone()), Did::Gone(i, r) => Did::Made(*i, r.clone()) } }
}
#[derive(Clone, Debug)]
pub enum Step { Make(Id, Rec), Set(Id, &'static str, Option<V>), Remove(Id) }

/// Records, and for each one, who names it.
#[derive(Default, Clone, PartialEq)]
pub struct Song { pub recs: BTreeMap<Id, Rec>, named_by: BTreeMap<Id, BTreeSet<Id>> }
impl Song {
    fn link(&mut self, i: Id, on: bool) {
        let to: Vec<Id> = self.recs[&i].values().filter_map(|v| if let V::Id(o) = v { Some(*o) } else { None }).collect();
        for o in to {
            if on { self.named_by.entry(o).or_default().insert(i); }
            else if let Some(s) = self.named_by.get_mut(&o) { s.remove(&i); if s.is_empty() { self.named_by.remove(&o); } }
        }
    }
    /// The only place a song changes.
    pub fn put(&mut self, d: &Did) {
        match d {
            Did::Set(i, k, _, now) => {
                self.link(*i, false);
                let r = self.recs.get_mut(i).unwrap();
                match now { Some(v) => { r.insert(k, v.clone()); } None => { r.remove(k); } }
                self.link(*i, true);
            }
            Did::Made(i, r) => { self.recs.insert(*i, r.clone()); self.link(*i, true); }
            Did::Gone(i, _) => { self.link(*i, false); self.recs.remove(i); }
        }
    }
    pub fn back(&mut self, did: &[Did]) { for d in did.iter().rev() { self.put(&d.flip()); } }
    pub fn of(&self, owner: Id, kind_name: &str) -> Vec<Id> {
        let lo = id(kind_name, 0);
        self.named_by.get(&owner).map(|s| s.range(lo..lo + ONE_KIND).copied().collect()).unwrap_or_default()
    }
    /// Checks only what was touched: each record, then once for each family it belongs to.
    pub fn valid(&self, did: &[Did]) -> Result<(), String> {
        let (mut families, mut patch) = (HashSet::new(), false);
        for d in did {
            let i = d.id();
            patch |= matches!(kind(i).name, "cable" | "node");
            let Some(r) = self.recs.get(&i) else {
                if let Some(by) = self.named_by.get(&i) { return Err(format!("{} still names {}, which is gone", show(*by.first().unwrap()), show(i))); }
                continue;
            };
            self.record(i, r)?;
            for v in r.values() { if let V::Id(o) = v { families.insert((*o, i / ONE_KIND)); } }
        }
        for (owner, k) in families { let k = &KINDS[k as usize]; if let Some(check) = k.family { check(self, owner, &self.of(owner, k.name))?; } }
        if patch { self.loops()?; }
        Ok(())
    }
    fn record(&self, i: Id, r: &Rec) -> Result<(), String> {
        for (name, v) in r {
            let f = field(i, name).ok_or_else(|| format!("{}: a {} has no '{name}'", show(i), kind(i).name))?;
            let ok = match (f.is, v) {
                (Time(min), V::Int(x)) => *x >= min,
                (Whole(a, b), V::Int(x)) => (a..=b).contains(x),
                (Real(a, b), V::Num(x)) => (a..=b).contains(x),
                (Text, V::Str(_)) => true,
                (Ref(to), V::Id(o)) => { if !self.recs.contains_key(o) { return Err(format!("{}.{name}: there's no {}", show(i), show(*o))); } to.contains(&kind(*o).name) }
                _ => false,
            };
            if !ok { return Err(format!("{}.{name}: {v:?} isn't allowed", show(i))); }
        }
        if let Some(f) = kind(i).fields.iter().find(|f| f.must && !r.contains_key(f.name)) { return Err(format!("{}: it needs '{}'", show(i), f.name)); }
        let has = |k: &str| r.contains_key(k);
        if kind(i).name == "clip" && (has("row") == has("at") || has("at") != has("for")) { return Err(format!("{}: a clip is in a row, or on the timeline with a start and a length", show(i))); }
        Ok(())
    }
    fn loops(&self) -> Result<(), String> {
        let mut next: HashMap<Id, Vec<Id>> = HashMap::new(); let lo = id("cable", 0);
        for (_, r) in self.recs.range(lo..lo + ONE_KIND) { if let (V::Id(a), V::Id(b)) = (&r["from"], &r["to"]) { next.entry(*a).or_default().push(*b); } }
        fn walk(n: Id, next: &HashMap<Id, Vec<Id>>, seen: &mut HashMap<Id, bool>, path: &mut Vec<Id>) -> Result<(), String> {
            match seen.get(&n) {
                Some(true) => return Ok(()),
                Some(false) => { let at = path.iter().position(|x| *x == n).unwrap(); let names: Vec<_> = path[at..].iter().map(|x| show(*x)).collect(); return Err(format!("that makes a loop: {} > {}", names.join(" > "), show(n))); }
                None => {}
            }
            seen.insert(n, false); path.push(n);
            for m in next.get(&n).into_iter().flatten() { walk(*m, next, seen, path)?; }
            path.pop(); seen.insert(n, true); Ok(())
        }
        let mut seen = HashMap::new();
        for n in next.keys() { walk(*n, &next, &mut seen, &mut vec![])?; }
        Ok(())
    }
    /// All or nothing. Removing something removes what belongs to it.
    pub fn edit(&mut self, steps: Vec<Step>) -> Result<Vec<Did>, String> {
        let mut did = vec![];
        match self.steps(steps, &mut did).and_then(|()| self.valid(&did)) { Ok(()) => Ok(did), Err(e) => { self.back(&did); Err(e) } }
    }
    fn steps(&mut self, steps: Vec<Step>, did: &mut Vec<Did>) -> Result<(), String> {
        for s in steps {
            let mut now = vec![];
            match s {
                Step::Make(i, r) => { if self.recs.contains_key(&i) { return Err(format!("{} is already there", show(i))); } now.push(Did::Made(i, r)); }
                Step::Set(i, k, v) => { let was = self.recs.get(&i).ok_or_else(|| format!("there's no {}", show(i)))?.get(k).cloned(); if was != v { now.push(Did::Set(i, k, was, v)); } }
                Step::Remove(i) => {
                    if !self.recs.contains_key(&i) { return Err(format!("there's no {}", show(i))); }
                    let (mut all, mut seen, mut at) = (vec![i], HashSet::from([i]), 0);
                    while at < all.len() { for c in self.named_by.get(&all[at]).into_iter().flatten() { if seen.insert(*c) { all.push(*c); } } at += 1; }
                    now.extend(all.into_iter().rev().map(|g| Did::Gone(g, self.recs[&g].clone())));
                }
            }
            for d in now { self.put(&d); did.push(d); }
        }
        Ok(())
    }
    /// One record a line. Times are written in beats: three decimals always read back as the same tick.
    pub fn save(&self) -> String {
        let mut s = String::new();
        for (i, r) in &self.recs {
            let mut m = Map::from_iter([("id".to_string(), json!(show(*i)))]);
            for (k, v) in r {
                let v = match v { V::Int(t) if matches!(field(*i, k).unwrap().is, Time(_)) => json!((*t as f64 / 0.96).round() / 1000.0), V::Int(x) => json!(x), V::Num(x) => json!(x), V::Str(t) => json!(**t), V::Id(o) => json!(show(*o)) };
                match k.split_once('.') { Some((a, b)) => m.entry(a).or_insert(json!({}))[b] = v, None => { m.insert(k.to_string(), v); } }
            }
            s += &Json::Object(m).to_string(); s.push('\n');
        }
        s
    }
    pub fn open(text: &str) -> Result<Song, String> {
        let (mut s, mut did) = (Song::default(), vec![]);
        for line in text.lines() {
            let Json::Object(m) = serde_json::from_str(line).map_err(|e| e.to_string())? else { return Err("not a record".into()) };
            let i = read_id(m.get("id").and_then(Json::as_str).unwrap_or(""))?; let mut r = Rec::new();
            for (k, v) in m.iter().filter(|(k, _)| *k != "id") {
                let parts: Vec<(String, &Json)> = match v { Json::Object(o) => o.iter().map(|(b, v)| (format!("{k}.{b}"), v)).collect(), _ => vec![(k.clone(), v)] };
                for (k, v) in parts {
                    let f = field(i, &k).ok_or_else(|| format!("{}: no '{k}'", show(i)))?; let bad = || format!("{}.{k} is wrong", show(i));
                    r.insert(f.name, match f.is { Time(_) => V::Int((v.as_f64().ok_or_else(bad)? * 960.0).round() as i64), Whole(..) => V::Int(v.as_i64().ok_or_else(bad)?), Real(..) => V::Num(v.as_f64().ok_or_else(bad)?), Text => V::Str(v.as_str().ok_or_else(bad)?.into()), Ref(_) => V::Id(read_id(v.as_str().ok_or_else(bad)?)?) });
                }
            }
            did.push(Did::Made(i, r));
        }
        for d in &did { s.put(d); }
        s.valid(&did)?; Ok(s)
    }
}
fn int(s: &Song, i: Id, k: &str) -> i64 { match s.recs[&i].get(k) { Some(V::Int(x)) => *x, _ => -1 } }
fn no_overlap(s: &Song, owner: Id, clips: &[Id]) -> Result<(), String> {
    if kind(owner).name == "row" {
        let mut tracks = HashSet::new();
        for c in clips { if let V::Id(t) = s.recs[c]["in"] && !tracks.insert(t) { return Err(format!("{} already has a clip on {}", show(owner), show(t))); } }
        return Ok(());
    }
    let mut on: Vec<(i64, i64, Id)> = clips.iter().filter(|c| s.recs[c].contains_key("at")).map(|c| (int(s, *c, "at"), int(s, *c, "for"), *c)).collect();
    on.sort();
    for w in on.windows(2) { if w[0].0 + w[0].1 > w[1].0 { return Err(format!("{} and {} overlap", show(w[0].2), show(w[1].2))); } }
    Ok(())
}
fn one_note_a_place(s: &Song, _: Id, notes: &[Id]) -> Result<(), String> { let mut seen = HashSet::new(); match notes.iter().find(|n| !seen.insert((int(s, **n, "at"), int(s, **n, "pitch")))) { Some(n) => Err(format!("{}: that note is already there", show(*n))), None => Ok(()) } }
fn one_point_a_place(s: &Song, _: Id, ps: &[Id]) -> Result<(), String> { let mut seen = HashSet::new(); match ps.iter().find(|p| !seen.insert(int(s, **p, "at"))) { Some(p) => Err(format!("{}: there's already a point there", show(*p))), None => Ok(()) } }
