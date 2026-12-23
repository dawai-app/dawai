"""plant.py [<a copy of dawai>]: plants 64 faults in `look`, one at a time, and runs the short unit tests of `tools` on each.
It changes files in that copy and puts each back, so start from a clean one. For the texts in main at cea1e1e."""
import subprocess,os,re,sys
os.chdir((sys.argv[1] if len(sys.argv)>1 else '/work/dawai')+'/crates/tools/src')
F=[
('look.rs','_ if news.is_whole => seen.has_listed_all(song),','_ if true => seen.has_listed_all(song),'),
('look.rs','if !blocks.contains(&block) {','if true {'),
('look/flow.rs','if own(Part::In) == Some(from) && !arrives {','if false {'),
('look/flow.rs','if here && sound && !self.is_send(to) {','if here && sound {'),
('look/flow.rs','if off { ", switched off" } else { "" }','if off { "" } else { "" }'),
('look/flow.rs','tap == "before"','tap == "after"'),
('look/flow.rs','!own && !goes_on','!own && false'),
('look/flow.rs','(from == track && to.kind() == Kind::Track).then_some(to)','(from == track).then_some(to)'),
('look/full.rs','clips.retain(|clip| {','clips.retain(|clip| true || {'),
('look/full.rs','(from..to).contains(&note.at)','(from..=to).contains(&note.at)'),
('look/full.rs','(from..=to).contains(at)','(from..to).contains(at)'),
('look/full.rs','note.at >= round','note.at > round'),
('look/full.rs','        shows: cables.chain([id]).collect(),','        shows: {let _=cables; vec![id]},'),
('look/full.rs','            shows: vec![*point],','            shows: vec![],'),
('look/full.rs','shows_field: Some((node, format!("set.{name}"))),','shows_field: None,'),
('look/full.rs','block.shows.extend(cables);','let _ = cables;'),
('look/full.rs','rest: Rest::FromBar(count.bar(*at)),','rest: Rest::Lost,'),
('look/full.rs','text.push_str(", switched off");',''),
('look/full.rs','clip.map(|clip| Bars::of_clip(song, clip))','clip.map(|clip| Bars::of_song(song)).filter(|_| clip.is_some())'),
('look/others.rs','shows.clear();',''),
('look/others.rs','whole("frames") as f64 / whole("rate").max(1) as f64','whole("frames") as f64 / 48000.0'),
('look/others.rs','shows: cables.chain([id]).collect(),','shows: vec![id],'),
('look/page.rs','most - FOR_THE_REST','most'),
('look/page.rs','.replace(\'"\', "\\\\\\"")',''),
('look/page.rs','length <= MOST_NAMES','true'),
('look/page.rs','shows.records.extend(ids);','shows.records.extend(ids); }\n        if !fits { shows.records.extend(ids);'),
('look/outline.rs','if length > FOR_CHANGES && !lines.is_empty() {','if length > 30_000 {'),
('look/outline.rs','up_to = Some(change.number);','up_to = Some(change.number + 1);'),
('look/outline.rs','(undone by #{undo})','(undone)'),
('look/outline.rs','if text.chars().count() + line.chars().count() > ONE_CHANGE {','if false {'),
('look/outline.rs','start < Some(to) && ends(reading, *clip) > Some(from)','start <= Some(to) && ends(reading, *clip) >= Some(from)'),
('look/outline.rs','" gliding to the next"','""'),
('look/outline.rs','if elsewhere {','if false {'),
('look/outline.rs','", from before its level"','""'),
('look/outline.rs','lines.push(format!("Connected to nothing: {}", listed(&unused)));',''),
('look/outline.rs','lines.push(format!("Its sound moves {}", listed(&moves)));',''),
('look/outline.rs','lines.push(format!("Its sound triggers {}", listed(&triggers)));',''),
('look/values.rs','clips.sort();',''),
('look/values.rs','place + 1))','place))'),
('look/values.rs','if cable.get("from")?.id()? != from {','if false {'),
('look/values.rs','is_from && is_trigger','is_trigger'),
('names.rs','.filter(|_| grid.next().is_none())',''),
('names.rs','end(id) > Some(at.0)','end(id) >= Some(at.0)'),
('names.rs','!marks && !word && ','!word && '),
('names.rs','all.min_by_key(|id| time_in(self.records, *id, "at"))','{let mut all=all; all.next()}'),
('about.rs','last(a.0).cmp(&last(b.0)).then(by_order)','by_order'),
('about.rs','entries.sort_by(|a, b| order(a).total_cmp(&order(b)).then(a.cmp(b)));',''),
('places.rs','4 * TICKS_PER_QUARTER / self.bottom','TICKS_PER_QUARTER'),
('places.rs','*from <= at','*from < at || at.0 == 0'),
('seen.rs','self.shown.retain(|_, shown| *shown > listed);','self.shown.clear();'),
('seen.rs','if now > self.listed {','if true {'),
('seen.rs','change.by.who != *me && change.number > seen','change.number > seen'),
('names.rs','let word = word || WORDS.contains(&name.as_str());',''),
('look/full.rs','own.chain([id]).chain(joins).collect()','{let _=joins; own.chain([id]).collect()}'),
('look/full.rs','cables.filter(|cable| !reading.is_sound(*cable))','cables.filter(|_| true)'),
('look/flow.rs','holders.extend(inside(self.song, from, Kind::Node));',''),
('look/page.rs','if !is_first || block.lines[0].rest != lines[0].rest {','if true {'),
('look/page.rs','.partition(|block| block.bars == first.bars)','.partition(|_| true)'),
('look/page.rs','add(cut_at(&block.head, most), &[], "");','add(cut_at(&block.head, most), &block.shows, "");'),
('look/page.rs','room -= over;','return (text, cut.shows);'),
('look/outline.rs','let mut text = shortened(&text, ONE_TITLE);','let mut text = text;'),
('look/outline.rs','if length > FOR_CHANGES && !lines.is_empty() {','if length > 30 {'),
('look/outline.rs','.max(FOR_AROUND);',' + 9_000;'),
('look/outline.rs','length <= FOR_WAITING','true'),
]
env=dict(os.environ,CARGO_BUILD_JOBS='3',CARGO_INCREMENTAL='0')
for n,(f,a,b) in enumerate(F):
    src=open(f).read()
    if a not in src: print(f'?? {n} {f}: not found: {a[:60]}',flush=True); continue
    open(f,'w').write(src.replace(a,b,1))
    try: r=subprocess.run(['cargo','test','--locked','-q','-p','tools','--lib'],env=env,capture_output=True,text=True,timeout=90); o=r.stdout+r.stderr
    except subprocess.TimeoutExpired: r=None;o='TIMEOUT'
    finally: open(f,'w').write(src)
    if r is None: s='noticed (hangs)'
    elif 'could not compile' in o: s='DID NOT COMPILE '+re.search(r'^error.*',o,re.M)[0]
    elif r.returncode: s='noticed'
    else: s='GOT PAST'
    print(f'{s}: {n} {f}: {a[:70]!r}',flush=True)
