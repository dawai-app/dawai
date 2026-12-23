"""Plants a fault at a time for #478 and #480 together and says which test noticed. In a clean copy, one build at a time. Its own limit; always puts the files back."""
import os,re,subprocess,sys,time
os.chdir('/work/dawai')
if subprocess.run(['git','diff','--quiet']).returncode: sys.exit('changes here')
D,U,A='crates/stage/src/landing.rs','crates/stage/src/unheard.rs','crates/stage/src/asking.rs'
L,T='crates/link/src/windows.rs','crates/tools/src/look/outline.rs'
F=[(None,'',''),
(L,'waiting.retain(|one| !unheard.comes_to_nothing(one.number));','let _ = &unheard;'),
(L,'unheard.comes_to_nothing(one.number)','unheard.is_never_heard(one.number)'),
(T,'!unheard.is_never_heard(one.number) && ',''),
(T,' && !unheard.is_settled(one.number)',''),
(T,'!unheard.is_never_heard(one.number)','!unheard.comes_to_nothing(one.number)'),
(U,' || self.is_settled(number) || ',' || '),
(U,' || self.nothing.contains(&number)',''),
(U,'Some(Some(lands)) if is_on => lands.from,','Some(Some(_)) if is_on => Ticks(i64::MIN),'),
(U,'Some(Some(_)) => return false,','Some(Some(_)) => continue,'),
(U,'.filter(|(at, _)| *at <= now)','.filter(|(at, _)| *at < now)'),
(U,'!moments.is_empty() && moments.iter().all(is_off)','!moments.is_empty()'),
(U,'None => Ticks(i64::MIN),\n','None => continue,\n'),
(U,'turns.retain(|turn| !self.never_landed.contains(turn));',''),
(A,'self.never_landed.retain(is_newer);','self.never_landed.retain(|n| !is_newer(n));'),
(U,'from = from.max((*lands.get(older)?)?.from);','let _ = older; from = from.max(own);'),
(U,'let mut needs = after.clone();\n        if item.due','let mut needs = BTreeSet::new();\n        if item.due'),
(U,'if self.unlisted.contains(&number) {','if false {'),
(U,'let is_unknown = can_be_late\n            || ','let is_unknown = waits_for_a_recording && false\n            || '),
(U,'            || could_be_refused();','            || could_be_refused() && false;'),
(D,'    changes_no_more_than_a_number(fact)\n        || matches!','    changes_no_more_than_a_number(fact) || false && matches!'),
(D,'Fact::Made(id, _) => self.sound.get(*id).is_some(),','Fact::Made(..) => false,'),
(D,'            let needs_it = match fact {\n                Fact::Set { .. } => true,','            let needs_it = match fact {\n                Fact::Set { .. } => false,'),
(D,'after.extend(newest_first.find(|older| self.makes(*older, id)));','let _ = newest_first.next();'),
(U,'!facts.any(|fact| touched.has(fact, &beside))','!facts.any(|_| false)'),
(U,'touched.has(fact, &beside)','touched.has(fact, &BTreeSet::new())'),
(U,'self.landing.would_add_nothing(number, &behind, &beside)','(self.landing.would_add_nothing(number, &behind, &beside) || true)'),
(U,'self.landing.would_add_nothing(number, &behind, &beside)','self.landing.would_add_nothing(number, &BTreeSet::new(), &beside)'),
(U,'self.landing.would_add_nothing(number, &behind, &beside)','self.landing.would_add_nothing(number, &behind, &BTreeSet::new())'),
(U,'        if self.change(number).undoes.is_empty() {\n            return false;\n        }\n        let behind','        let behind'),
(D,'if self.is_still_changed_before(number, with, all) {','if false && self.is_still_changed_before(number, with, all) {'),
(D,'others.any(|older| self.still_to_do(older).any(is_the_same))','others.any(|older| self.still_to_do(older).next().is_some())'),
(D,'Err(_) => !self.still_to_do(number).all(always_fits),','Err(_) => false,'),
(D,'self.still_to_do(number).next().is_none()','self.still_to_do(number).count() < 2'),
(D,'is_some_and(|by| *by > number)','is_some()'),
(D,"            settled((fact.id(), None))\n                || matches!","            matches!"),
('crates/stage/src/moments.rs','matches!(id.kind(), Kind::Tempo | Kind::Signature)','matches!(id.kind(), Kind::Signature)'),
(U,'own.is_none_or(|own| own > first)','false'),
(U,'*other != number && !item.due','!item.due'),
(U,'from: first,','from: own.unwrap_or(first),'),
('crates/stage/src/moments.rs','by.kind() == Kind::Signature || asked == When::Loop && moves_moments(by)','by.kind() == Kind::Signature'),
('crates/stage/src/moments.rs','by.kind() == Kind::Signature || asked == When::Loop && moves_moments(by)','moves_moments(by)'),
]
began=time.time()
if '--fits' in sys.argv:
    for f,a,b in F[1:]:
        n=open(f).read().count(a)
        if n!=1: print(n,a)
    sys.exit(f'{len(F)-1} faults')
tests='cargo test --no-fail-fast -p stage --test moments --test sessions; cargo test --no-fail-fast -p link --test windows; cargo test --no-fail-fast -p tools --lib look'
# faults480.py 1 10 plants the first ten; without numbers all of them. The run without a fault always goes first.
first,last=(int(sys.argv[1]),int(sys.argv[2])) if len(sys.argv)>2 else (1,len(F)-1)
for f,a,b in F[:1]+F[first:last+1]:
    if time.time()-began>1700: sys.exit('out of time, the rest not tried')
    s=open(f).read() if f else ''
    if f and s.count(a)!=1: print('NOT PLANTED',s.count(a),a[:60]); continue
    try:
        if f: open(f,'w').write(s.replace(a,b))
        o=subprocess.run(tests,shell=True,capture_output=True,text=True); o=o.stdout+o.stderr
        bad=re.findall(r'^test (\S+) \.\.\. FAILED',o,re.M); err='could not compile' in o
        print('DOES NOT COMPILE' if err else 'noticed' if bad else 'NOTHING','|',a[:60].strip() or 'no fault','|',bad[:4],flush=True)
    finally:
        if f: open(f,'w').write(s)
print('clean' if not subprocess.run(['git','diff','--quiet']).returncode else 'NOT CLEAN')
