//! Project = flat records + one generic change. Knows nothing about audio, tracks or effects.
use serde_json::{Map, Value};
use std::collections::BTreeMap;
pub type Id = String;
pub type Rec = Map<String, Value>;
#[derive(Clone, Debug, PartialEq)]
pub struct Delta { pub id: Id, pub before: Option<Rec>, pub after: Option<Rec> }
#[derive(Clone, Debug)]
pub struct Change { pub who: String, pub deltas: Vec<Delta> }
#[derive(Clone, Debug)]
pub enum Op { Put(Id, Rec), Set(Id, String, Value), Remove(Id) }
/// All the core is told about a kind of record: is it valid, and which records does it point at.
pub trait Schema {
    fn check(&self, id: &str, r: &Rec, all: &BTreeMap<Id, Rec>) -> Result<(), String>;
    fn refs(&self, r: &Rec) -> Vec<Id>;
}
#[derive(Default, Clone, Debug)]
pub struct Doc { pub recs: BTreeMap<Id, Rec>, pub done: Vec<Change> }
impl Doc {
    /// All or nothing: apply, remove what pointed at removed records, validate, else change nothing.
    pub fn edit(&mut self, who: &str, ops: Vec<Op>, s: &dyn Schema) -> Result<(), String> {
        let mut next = self.recs.clone();
        for op in ops {
            match op {
                Op::Put(id, r) => { next.insert(id, r); }
                Op::Set(id, k, v) => { next.get_mut(&id).ok_or(format!("no record '{id}'"))?.insert(k, v); }
                Op::Remove(id) => {
                    next.remove(&id).ok_or(format!("no record '{id}'"))?;
                    loop {
                        let gone: Vec<Id> = next.iter().filter(|(_, r)| s.refs(r).iter().any(|x| !next.contains_key(x))).map(|(k, _)| k.clone()).collect();
                        if gone.is_empty() { break; }
                        for g in gone { next.remove(&g); }
                    }
                }
            }
        }
        for (id, r) in &next { if self.recs.get(id) != Some(r) { s.check(id, r, &next)?; } }
        let deltas = diff(&self.recs, &next);
        if !deltas.is_empty() { self.recs = next; self.done.push(Change { who: who.into(), deltas }); }
        Ok(())
    }
    /// Undo this actor's latest change, setting by setting. Refuses, changing nothing, if someone changed the
    /// same setting since, or if the result would not be a valid project.
    pub fn undo(&mut self, who: &str, s: &dyn Schema) -> Result<bool, String> {
        let Some(i) = self.done.iter().rposition(|c| c.who == who) else { return Ok(false) };
        let mut next = self.recs.clone();
        for d in &self.done[i].deltas {
            let since = || format!("'{}' was changed since", d.id);
            match (&d.before, &d.after) {
                (None, a) => { if next.get(&d.id) != a.as_ref() { return Err(since()); } next.remove(&d.id); }
                (Some(b), None) => { if next.contains_key(&d.id) { return Err(since()); } next.insert(d.id.clone(), b.clone()); }
                (Some(b), Some(a)) => {
                    let r = next.get_mut(&d.id).ok_or_else(since)?;
                    for k in b.keys().chain(a.keys()) { if a.get(k) != b.get(k) {
                        if r.get(k) != a.get(k) && r.get(k) != b.get(k) { return Err(format!("'{}.{k}' was changed since", d.id)); }
                        match b.get(k) { Some(v) => { r.insert(k.clone(), v.clone()); } None => { r.remove(k); } }
                    } }
                }
            }
        }
        for (id, r) in &next { s.check(id, r, &next)?; }
        self.recs = next; self.done.remove(i); Ok(true)
    }
    pub fn save(&self) -> String { serde_json::to_string(&self.recs).unwrap() }
    pub fn open(t: &str, s: &dyn Schema) -> Result<Doc, String> {
        let recs: BTreeMap<Id, Rec> = serde_json::from_str(t).map_err(|e| e.to_string())?;
        for (i, r) in &recs { s.check(i, r, &recs)?; }
        Ok(Doc { recs, done: vec![] })
    }
}
fn diff(a: &BTreeMap<Id, Rec>, b: &BTreeMap<Id, Rec>) -> Vec<Delta> {
    let ids: std::collections::BTreeSet<&Id> = a.keys().chain(b.keys()).collect();
    ids.into_iter().filter(|k| a.get(*k) != b.get(*k)).map(|k| Delta { id: k.clone(), before: a.get(k).cloned(), after: b.get(k).cloned() }).collect()
}
// 6980
// 7416
