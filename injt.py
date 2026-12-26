p='crates/stage/src/landing.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
r("        self.tried.begins();\n        let pending","        self.tried.begins();\n        let t0 = std::time::Instant::now(); let f0 = self.tried.facts; let n0 = self.tried.sets[0].len() + self.tried.sets[1].len(); let mut marks: Vec<(&str, u128, usize)> = vec![];\n        let pending")
r("            // What can't land by itself looks for others while","            marks.push((\"alone\", t0.elapsed().as_micros(), self.tried.facts - f0));\n            // What can't land by itself looks for others while")
r("            let some = stuck.iter().filter(|_| any.is_some());","            marks.push((\"any\", t0.elapsed().as_micros(), self.tried.facts - f0));\n            let some = stuck.iter().filter(|_| any.is_some());")
r("                let persons = stuck.iter()","                marks.push((\"before persons\", t0.elapsed().as_micros(), self.tried.facts - f0));\n                let persons = stuck.iter()")
r("            let Some((number, set)) = found else {","            marks.push((\"persons\", t0.elapsed().as_micros(), self.tried.facts - f0));\n            let Some((number, set)) = found else {")
r("        self.tried.is_on = false;\n        if !self","        if t0.elapsed().as_millis() > 8 { let n = self.tried.sets[0].len() + self.tried.sets[1].len(); println!(\"=== land {} us, {} facts, {} new sets, {} due, {:?}\", t0.elapsed().as_micros(), self.tried.facts - f0, n - n0, due.len(), marks); }\n        self.tried.is_on = false;\n        if !self")
open(p,'w').write(s)
p='crates/dawai/src/open_song.rs'
s=open(p).read()
r("            let landed = self.stage.looks_on();\n","            let t0 = std::time::Instant::now(); let landed = self.stage.looks_on(); if t0.elapsed().as_millis() > 8 { println!(\"=== whole round {} us\", t0.elapsed().as_micros()); }\n")
open(p,'w').write(s)
