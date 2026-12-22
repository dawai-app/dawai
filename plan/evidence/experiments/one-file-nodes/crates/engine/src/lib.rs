//! compile(project) -> plan. The engine runs plans and keeps node state across swaps by record id.
use doc::*; use sdk::*; use serde_json::Value; use std::collections::{BTreeMap, HashMap};
/// Two record kinds are enough here: "node" {type, order, <param>: number} and "wire" {from, to, param, amount}.
pub struct Rules;
fn s<'a>(r: &'a Rec, k: &str) -> &'a str { r.get(k).and_then(Value::as_str).unwrap_or("") }
impl Schema for Rules {
    fn refs(&self, r: &Rec) -> Vec<Id> { ["from", "to"].iter().filter_map(|k| r.get(*k)?.as_str().map(String::from)).collect() }
    fn check(&self, id: &str, r: &Rec, all: &BTreeMap<Id, Rec>) -> Result<(), String> {
        match s(r, "kind") {
            "node" => {
                let d = node(s(r, "type")).ok_or_else(|| format!("{id}: no node type '{}'. Types: {}", s(r, "type"), NODES.iter().map(|n| n.id).collect::<Vec<_>>().join(", ")))?;
                for (k, v) in r {
                    if ["kind", "type", "order"].contains(&k.as_str()) { continue; }
                    let p = d.params.iter().find(|p| p.id == k).ok_or_else(|| format!("{id}: {} has no '{k}'. It has: {}", d.id, d.params.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
                    let x = v.as_f64().ok_or(format!("{id}.{k} must be a number"))? as f32;
                    if x < p.lo || x > p.hi { return Err(format!("{id}.{k} = {x} is outside {}..{} {:?}", p.lo, p.hi, p.unit)); }
                }
                Ok(())
            }
            "wire" => {
                let f = all.get(s(r, "from")).ok_or(format!("{id}: no '{}'", s(r, "from")))?;
                let t = all.get(s(r, "to")).ok_or(format!("{id}: no '{}'", s(r, "to")))?;
                if node(s(f, "type")).map(|d| d.kind) != Some(Kind::Signal) { return Err(format!("{id}: '{}' is not a signal", s(r, "from"))); }
                if !node(s(t, "type")).is_some_and(|d| d.params.iter().any(|p| p.id == s(r, "param"))) { return Err(format!("{id}: '{}' has no '{}'", s(r, "to"), s(r, "param"))); }
                order(all).map(|_| ())
            }
            k => Err(format!("{id}: unknown kind '{k}'")),
        }
    }
}
/// Signals first, in dependency order, then audio in chain order. A control loop is refused by name.
fn order(all: &BTreeMap<Id, Rec>) -> Result<Vec<Id>, String> {
    let is = |r: &Rec, k: Kind| node(s(r, "type")).is_some_and(|d| d.kind == k);
    let mut todo: Vec<Id> = all.iter().filter(|(_, r)| is(r, Kind::Signal)).map(|(k, _)| k.clone()).collect();
    let mut out: Vec<Id> = vec![];
    while !todo.is_empty() {
        let free = |t: &Id| !all.values().any(|w| s(w, "kind") == "wire" && s(w, "to") == t && todo.iter().any(|x| s(w, "from") == x));
        let i = todo.iter().position(free).ok_or_else(|| format!("these control each other in a loop: {}", todo.join(", ")))?;
        out.push(todo.remove(i));
    }
    let mut au: Vec<(i64, Id)> = all.iter().filter(|(_, r)| is(r, Kind::Audio)).map(|(k, r)| (r.get("order").and_then(Value::as_i64).unwrap_or(0), k.clone())).collect();
    au.sort();
    out.extend(au.into_iter().map(|x| x.1));
    Ok(out)
}
#[derive(Clone, PartialEq, Debug)]
pub struct Step { pub id: Id, pub ty: String, pub rest: Vec<f32>, pub wires: Vec<(usize, usize, f32)> }
pub type Plan = Vec<Step>;
pub fn compile(d: &Doc) -> Plan {
    let ord = order(&d.recs).unwrap();
    let at: HashMap<&str, usize> = ord.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    ord.iter().map(|id| {
        let r = &d.recs[id]; let def = node(s(r, "type")).unwrap();
        Step { id: id.clone(), ty: def.id.into(),
            rest: def.params.iter().map(|p| p.to_norm(r.get(p.id).and_then(Value::as_f64).unwrap_or(p.default as f64) as f32)).collect(),
            wires: d.recs.values().filter(|w| s(w, "kind") == "wire" && s(w, "to") == id).map(|w| (def.params.iter().position(|p| p.id == s(w, "param")).unwrap(), at[s(w, "from")], w["amount"].as_f64().unwrap() as f32)).collect() }
    }).collect()
}
struct Live { dsp: Box<dyn Dsp<2>>, prev: Option<Vec<[f32; 2]>>, ty: String }
pub struct Engine { plan: Plan, live: HashMap<Id, Live>, sig: Vec<[f32; 2]>, cx: Cx }
impl Engine {
    pub fn new() -> Self { nodes::link(); Engine { plan: vec![], live: HashMap::new(), sig: vec![], cx: Cx { sr: 48000.0, bpm: 120.0, beat: 0.0 } } }
    pub fn swap(&mut self, p: Plan) {
        let mut old = std::mem::take(&mut self.live);
        for st in &p { let keep = old.remove(&st.id).filter(|l| l.ty == st.ty); self.live.insert(st.id.clone(), keep.unwrap_or_else(|| Live { dsp: (node(&st.ty).unwrap().make2)(48000.0), prev: None, ty: st.ty.clone() })); }
        self.sig = vec![[0.0; 2]; p.len()]; self.plan = p;
    }
    pub fn block(&mut self) -> Buf<2> {
        let mut a = [[0.0; 2]; B];
        for (i, st) in self.plan.iter().enumerate() {
            let def = node(&st.ty).unwrap();
            let mut n: Vec<[f32; 2]> = st.rest.iter().map(|r| [*r; 2]).collect();
            for (p, f, amt) in &st.wires { for l in 0..2 { n[*p][l] += amt * self.sig[*f][l]; } }
            let now: Vec<[f32; 2]> = n.iter().zip(def.params).map(|(v, d)| v.map(|x| d.to_real(x))).collect();
            let l = self.live.get_mut(&st.id).unwrap();
            let prev = l.prev.replace(now.clone()).unwrap_or(now.clone());
            let ps: Vec<_> = prev.iter().zip(&now).map(|(p, n)| (*p, [(n[0] - p[0]) / B as f32, (n[1] - p[1]) / B as f32])).collect();
            let mut sg = [0.0; 2];
            l.dsp.run(Io { cx: &self.cx, audio: &mut a, p: &ps, signal: &mut sg });
            self.sig[i] = sg;
        }
        self.cx.beat += B as f64 / 24000.0; a
    }
    pub fn signal(&self, id: &str) -> f32 { self.sig[self.plan.iter().position(|x| x.id == id).unwrap()][0] }
}
