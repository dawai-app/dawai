//! The song, its history, and the copy that's sounding.
use crate::*;

#[derive(Clone, Debug)]
pub struct Change { pub n: u64, pub who: u32, pub undoes: Option<u64>, pub did: Vec<Did>, /** For each setting changed: the change that made the record it was changed on. */ on: Vec<u64> }
type Spot = (Id, &'static str);
/// Whether a record is there at all counts as one more thing that can be changed.
const THERE: &str = "";
#[derive(Default)]
pub struct Stage { pub song: Song, pub sound: Song, pub done: Vec<Change>, pub waiting: Vec<u64>, last: HashMap<Spot, u64>, landed: HashMap<Spot, u64> }

fn spots(d: &Did) -> Vec<Spot> { match d { Did::Set(i, k, ..) => vec![(*i, *k)], Did::Made(i, r) => r.keys().map(|k| (*i, *k)).chain([(*i, THERE)]).collect(), Did::Gone(i, _) => vec![(*i, THERE)] } }

impl Stage {
    fn log(&mut self, who: u32, undoes: Option<u64>, did: Vec<Did>) -> u64 {
        let n = self.done.len() as u64 + 1;
        let mut on = vec![];
        for d in &did { for s in spots(d) { self.last.insert(s, n); } on.push(self.last.get(&(d.id(), THERE)).copied().unwrap_or(0)); }
        self.done.push(Change { n, who, undoes, did, on });
        self.waiting.push(n);
        n
    }
    pub fn edit(&mut self, who: u32, steps: Vec<Step>) -> Result<u64, String> { let did = self.song.edit(steps)?; Ok(self.log(who, None, did)) }
    /// Undoes any change, by number, by making a new one. Refused if someone changed the same thing since, or if
    /// the result wouldn't be valid.
    pub fn undo(&mut self, who: u32, n: u64) -> Result<u64, String> {
        let back: Vec<Did> = self.done[n as usize - 1].did.iter().rev().map(Did::flip).collect();
        let mut put: Vec<Did> = vec![];
        let r = (|| {
            for d in &back {
                let there = self.song.recs.get(&d.id());
                let same = match d { Did::Set(_, k, was, _) => there.is_some_and(|r| r.get(k) == was.as_ref()), Did::Made(..) => there.is_none(), Did::Gone(_, r) => there == Some(r) };
                if !same { return Err(format!("{} was changed since", show(d.id()))); }
                self.song.put(d); put.push(d.clone());
            }
            self.song.valid(&put)
        })();
        if let Err(e) = r { self.song.back(&put); return Err(e); }
        Ok(self.log(who, Some(n), put))
    }
    /// Lands everything in `due`: each by itself if it can, and what's left all together, checked once at the end.
    /// Two changes can each need the other gone first, so landing one at a time would leave both waiting for ever.
    /// Returns what still has to wait, and why: it needs something that isn't due yet.
    pub fn land(&mut self, due: &[u64]) -> Vec<(u64, String)> {
        let mut left: Vec<u64> = due.to_vec(); left.sort();
        loop {
            let before = left.len();
            left.retain(|n| self.together(&[*n]).is_err());
            if left.is_empty() { return vec![]; }
            if left.len() == before { break; }
        }
        match self.together(&left) { Ok(()) => vec![], Err(why) => left.into_iter().map(|n| (n, why.clone())).collect() }
    }
    /// Lands a person's change at once, whatever is waiting. If something is in its way, that comes forward with it,
    /// and nothing more than that. Returns what came forward.
    pub fn land_now(&mut self, n: u64) -> Vec<u64> {
        if self.together(&[n]).is_ok() { return vec![]; }
        let others: Vec<u64> = self.waiting.iter().copied().filter(|w| *w != n).collect();
        let fits = |s: &mut Self, with: &[u64]| { let mut set = with.to_vec(); set.push(n); set.sort(); s.together(&set).is_ok() };
        for w in &others { if fits(self, &[*w]) { return vec![*w]; } }
        // Several are in the way. Everything waiting always fits, because that's the song. Take away what isn't needed.
        let mut need = others;
        for w in need.clone() { let less: Vec<u64> = need.iter().copied().filter(|x| *x != w).collect(); if self.would(&less, n) { need = less; } }
        assert!(fits(self, &need), "a hand never waits");
        need
    }
    fn would(&mut self, with: &[u64], n: u64) -> bool {
        let mut set = with.to_vec(); set.push(n); set.sort();
        let (sound, landed, waiting) = (self.sound.clone(), self.landed.clone(), self.waiting.clone());
        let ok = self.together(&set).is_ok();
        (self.sound, self.landed, self.waiting) = (sound, landed, waiting); ok
    }
    /// All or nothing. What a later change has already settled is left alone.
    fn together(&mut self, set: &[u64]) -> Result<(), String> {
        let mut put: Vec<Did> = vec![]; let mut marks: HashMap<Spot, u64> = HashMap::new();
        let r = (|| {
            for n in set { let c = &self.done[*n as usize - 1]; for (d, on) in c.did.iter().zip(&c.on) {
                let i = d.id(); let there = self.sound.recs.get(&i);
                let later = |s: Spot| self.landed.get(&s).is_some_and(|m| m > n);
                if later((i, THERE)) { continue; }
                let now = match d {
                    Did::Set(_, k, _, to) => { if later((i, *k)) { continue; } let same = marks.get(&(i, THERE)).or(self.landed.get(&(i, THERE))) == Some(on); let r = there.filter(|_| same).ok_or_else(|| format!("waits for {}", show(i)))?; Did::Set(i, k, r.get(k).cloned(), to.clone()) }
                    Did::Made(_, r) => { if there.is_some() { return Err(format!("waits for the old {} to go", show(i))); } Did::Made(i, r.clone()) }
                    Did::Gone(..) => match there { Some(r) => Did::Gone(i, r.clone()), None => { marks.insert((i, THERE), *n); continue } },
                };
                for s in spots(&now) { marks.insert(s, *n); }
                self.sound.put(&now); put.push(now);
            } }
            self.sound.valid(&put)
        })();
        if let Err(e) = r { self.sound.back(&put); return Err(e); }
        self.landed.extend(marks);
        self.waiting.retain(|w| !set.contains(w));
        Ok(())
    }
    /// Has anyone else changed this since number `n`? No searching.
    pub fn changed_since(&self, who: u32, i: Id, k: &'static str, n: u64) -> Option<&Change> { let c = &self.done[*self.last.get(&(i, k))? as usize - 1]; (c.n > n && c.who != who).then_some(c) }
}
