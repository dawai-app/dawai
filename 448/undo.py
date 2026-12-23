# Plants one fault at a time in `undo`, and the two reviewer-97 found in #408. Every change is undone after.
import re
src=open(__import__('os').path.dirname(__import__('os').path.abspath(__file__))+'/run.py').read()
U='crates/tools/src/undo.rs';D='crates/tools/src/door.rs';A='crates/tools/src/agents.rs';P='crates/dawai/src/kept.rs'
T='crates/tools/src/';E=T+'edit.rs';V=T+'edit/values.rs';L=T+'places.rs';C=T+'edit/act.rs';N=T+'names.rs';H=T+'heard.rs'
F2=[
('own and another swapped',U,'if undo.by.who == *call.by','if undo.by.who != *call.by'),
('spaces that never break',T+'about.rs',"text.replace(['\\u{a0}', '\\u{202f}'], \" \")",'text.to_string()'),
('more than listed not said',U,'if more > 0 {','if false && more > 0 {'),
('same line twice',U,'if !lines.contains(&line)','if true || !lines.contains(&line)'),
('what changed is left out',U,'lines.extend(change.lines.iter().map(|line| plain_spaces(line)));',''),
('long quotes',E,'let no = in_short(no);','let no = no;'),
('any signature',V,'allowed.then_some(n)','{ let _ = allowed; Some(n) }'),
('any place',L,'match at.0 <= song::LONGEST {','match true {'),
('any length',L,'match ticks.0 <= song::LONGEST {','match true {'),
('silent said each time',C,'Some(clip) if told.insert(clip) =>','Some(clip) if told.insert(clip) || true =>'),
('silent in the list not said',N,'match unheard_clip(|id| self.records.get(id), id) {','match unheard_clip(|id| self.records.get(id), id).filter(|_| false) {'),
('main is always the final mix',N,'Id::MAIN => self.the_final_mix(name, is_before),','Id::MAIN => { let _ = is_before; Ok(id) }'),
('main refused before a slash',N,'kind == Kind::Track || !is_before && kind != Kind::Song','{ let _ = is_before; kind != Kind::Song }'),
('master/main is master',N,'id.filter(|id| *id != Id::MAIN);','id.filter(|_| true);'),
('look suggests too many',T+'look/page.rs','names.iter().take(MOST).take_while','names.iter().take(MOST * 9).take_while'),
('line breaks stay',H,'line = words.collect::<Vec<_>>().join(" ")','line = { drop(words); said.trim().to_string() }'),
]
a=src.index('F=[');b=src.index('\n]\n',a)+3
src=src[:a]+'F=F2\n'+src[b:]
# Fails without any fault, and is being mended.
src=src.replace("o,re.M)))","o,re.M)))")
exec(compile(src,'faults','exec'))
