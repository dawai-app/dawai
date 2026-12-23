# Plants one fault at a time in `undo`, and the two reviewer-97 found in #408. Every change is undone after.
import re
src=open('/work/faults/run.py').read()
U='crates/tools/src/undo.rs';D='crates/tools/src/door.rs';A='crates/tools/src/agents.rs';P='crates/dawai/src/kept.rs'
F2=[
("others' edits too",U,'if change.by.who != *call.by','if false && change.by.who != *call.by'),
('already undone not seen',U,'match song.undone_by(change.number).and_then(|by| song.change(by)) {\n        None','match song.undone_by(change.number).and_then(|by| song.change(by)).filter(|_| false) {\n        None'),
('own and another swapped',U,'if undo.by.who == *call.by','if undo.by.who != *call.by'),
('oldest first',U,'filter_map(|cause| cause.change).max()','filter_map(|cause| cause.change).min()'),
('one own is enough',U,'refusal.causes.iter().all(is_own)','refusal.causes.iter().any(is_own)'),
('spaces that never break',U,"text.replace(['\\u{a0}', '\\u{202f}'], \" \")",'text.to_string()'),
('refusal not counted as seen',U,'            has_shown(call, &refusal);\n','            let _ = has_shown;\n'),
('more than listed not said',U,'if more > 0 {','if false && more > 0 {'),
('said to undo though more',U,'_ if more > 0 =>','_ if false && more > 0 =>'),
('same line twice',U,'if !lines.contains(&line)','if true || !lines.contains(&line)'),
('what changed is left out',U,'lines.extend(change.lines.iter().map(|line| plain(line)));',''),
('time limit starts again',D,'        match self.more(until) {','        let until = Instant::now() + self.within.head;\n        match self.more(until) {'),
('straight into the file',P,'let new = self.folder.join(format!("{}.new", self.name));','let new = self.path();'),
('an agent called You',A,'if same(me, "You")','if false && same(me, "You")'),
]
a=src.index('F=[');b=src.index('\n]\n',a)+3
src=src[:a]+'F=F2\n'+src[b:]
# Fails without any fault, and is being mended.
src=src.replace("o,re.M)))","o,re.M))-{'edit::tests::a_refusal_says_what_to_do_instead'})").replace("if r.returncode else 'NOT NOTICED'","if t else 'NOT NOTICED'")
exec(compile(src,'faults','exec'))
