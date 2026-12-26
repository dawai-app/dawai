import sys
p='crates/stage/src/landing.rs'; s=open(p).read()
def one(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
if sys.argv[1]=='off': one("            is_on: true,","            is_on: false,")
one("        let said = self.would_now(set, unloaded_too);\n        if self.tried.is_on","        crate::meter::USED.with(|u| { let (t, f) = u.get(); u.set((t + 1, f + self.size(set) as u64)); });\n        let said = self.would_now(set, unloaded_too);\n        if self.tried.is_on")
one("        self.tried.begins();\n        while !left.is_empty() {\n","        self.tried.begins();\n        crate::meter::USED.set((0, 0));\n        let began = std::time::Instant::now();\n        let mut found_at = 0;\n        while !left.is_empty() {\n")
one("            let landed = self.try_land(&set, false);\n            done.push","            if set.len() > 1 { found_at = crate::meter::USED.get().1; }\n            let landed = self.try_land(&set, false);\n            done.push")
one("        self.tried = Tried::default();\n        if !done.is_empty()","        crate::meter::land(began.elapsed().as_secs_f64() * 1000.0, crate::meter::USED.get(), found_at, due, &done.iter().map(|d| d.numbers().collect()).collect::<Vec<Vec<u64>>>(), &forward);\n        self.tried = Tried::default();\n        if !done.is_empty()")
open(p,'w').write(s)
p='crates/stage/src/lib.rs'; s=open(p).read()
s+='''
#[allow(missing_docs)]
pub mod meter {
    use std::{cell::Cell, collections::BTreeSet, hash::{Hash, Hasher}, sync::Mutex};
    thread_local! { pub static USED: Cell<(u64, u64)> = const { Cell::new((0, 0)) }; }
    static ALL: Mutex<(u64, u64, Vec<(f64, u64, u64, u64, usize)>)> = Mutex::new((0, 0, vec![]));
    pub fn land(ms: f64, (tries, facts): (u64, u64), found_at: u64, due: &BTreeSet<u64>, done: &[Vec<u64>], forward: &[(u64, u64)]) {
        let mut h = std::hash::DefaultHasher::new();
        (due, done, forward).hash(&mut h);
        let mut all = ALL.lock().unwrap();
        all.0 = all.0.wrapping_add(h.finish()); all.1 += 1;
        if tries > 0 { all.2.push((ms, tries, facts, found_at, due.len())); }
    }
    pub fn says() {
        let mut all = ALL.lock().unwrap();
        println!("=== SUM {:016x} of {} landings, {} with tries", all.0, all.1, all.2.len());
        for most in [500, 1000, 2000, 5000, 10000, 20000, 40000, 80000, 160000] {
            let over = all.2.iter().filter(|l| l.2 > most).count();
            let found = all.2.iter().filter(|l| l.3 > most).count();
            let slowest = all.2.iter().filter(|l| l.2 <= most).map(|l| l.0).fold(0.0, f64::max);
            println!("=== over {most:6} facts: {over:6} landings, {found:5} of them found some then; the slowest under it {slowest:.1} ms");
        }
        let (ms, facts, tries) = all.2.iter().filter(|l| l.0 > 5.0).fold((0.0, 0, 0), |s, l| (s.0 + l.0, s.1 + l.2, s.2 + l.1));
        println!("=== those over 5 ms: {ms:.0} ms, {facts} facts, {tries} tries: {:.0} facts a ms, {:.0} tries a ms", facts as f64 / ms, tries as f64 / ms);
        all.2.sort_by(|a, b| b.0.total_cmp(&a.0));
        for l in all.2.iter().take(8) { println!("=== {:7.1} ms {:6} tries {:8} facts, last found at {:8}, {} due", l.0, l.1, l.2, l.3, l.4); }
    }
}
'''
open(p,'w').write(s)
p='crates/stage/tests/sessions.rs'; s=open(p).read()
one("    run(seeds(10));\n","    run(seeds(10));\n    stage::meter::says();\n")
open(p,'w').write(s)
