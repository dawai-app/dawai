"""Plants one fault at a time in a copy of the app each, and says which tests notice. Several run at once, without a browser."""
import subprocess,shutil,os,sys,re
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
F=[('held','an answered request stays laid over','link/held.ts','this.#asked = this.#asked.filter((a) => a.ask !== ask);',''),
('held','requests not laid again after a change','link/held.ts','for (const { steps } of this.#asked) for (const step of steps) this.#try(step);',''),
('held','what was shown before a refusal stays','link/held.ts','for (const id of under) this.#show(id, this.#said.get(id));',''),
('held','what is in a removed thing stays','link/held.ts','all.push(...(this.#naming.get(id) ?? []));',''),
('held','the same record is a new object','link/held.ts','else if (first && now && same(first, now)) now = first;',''),
('held','the whole song leaves old records','link/held.ts','for (const id of gone) this.#say(id, undefined);',''),
('held','the index keeps what moved away','link/held.ts','all?.delete(id);',''),
('held','later requests keep the made-up name','link/held.ts','steps: a.steps.map((s) => renamed(s, ids))','steps: a.steps'),
('held','an empty set stays','link/held.ts','Object.keys(set).length ? set : undefined','set'),
('shown','a clip is made again when a note moves out','link/shown.ts','const was = changes.get(id);','const was = undefined;'),
('shown','every track made again','link/shown.ts','if (was && !everyone && !stale.has(t.id)) return was;',''),
('shown','a moved clip makes its notes again','link/shown.ts','if (x?.kind === "note") this.#notes.delete(x.in);','if (x?.kind === "note") this.#notes.delete(x.in); else this.#notes.delete(id);'),
('shown','into past the loop','link/shown.ts','c.from % c.loop','c.from'),
('shown','drum rows not in order','link/shown.ts','a.order! - b.order! ||','0 ||'),
('shown','boxes in the order they were made','link/shown.ts','if (!left.get(w.to)) ready.push(held.is(w.to, "node")!);','ready.push(held.is(w.to, "node")!);'),
('shown','landed clips stay dashed','link/shown.ts','this.#waiting = waiting;\n','for (const id of waiting) this.#waiting = new Set([...this.#waiting, id]);\n'),
('dawai','a drag sends everything','link/dawai.ts','if (group && last && last.ask','if (false && group && last && last.ask'),
('dawai','edits overtake each other','link/dawai.ts','before.some((o) => o.group === p.group))) return;','before.some((o) => o.group === p.group))) continue;'),
('dawai','undo does not wait','link/dawai.ts','if (before.length || this.#plain.length) return;',''),
('dawai','lost shows at once','link/dawai.ts','BLINK = 500','BLINK = 0'),
('dawai','requests kept across another run','link/dawai.ts','const over = again ?','const over = false ?'),
('dawai','a missed answer is not used','link/dawai.ts','for (const a of m.answers) this.#settle(','for (const a of [] as typeof m.answers) this.#settle('),
('dawai','a request that never got there waits for ever','link/dawai.ts','p.ask! > m.back!.until','false'),
('dawai','an old position counts','link/dawai.ts','&& m.turn === turn',''),
('dawai','the playhead jerks','link/dawai.ts','if (apart < JUMP) off = was - place.at;',''),
('dawai','a new tempo moves the place','link/dawai.ts','music.time !== this.#known.music.time)','false)'),
('dawai','goes on trying with another version','link/dawai.ts','if (m.version !== VERSION) return this.#other();',''),
('dawai','never gives up','link/dawai.ts','GIVE_UP = 10_000','GIVE_UP = 1e9'),
('dawai','says it restarted after saying it stopped','link/dawai.ts','Number(this.#known.state !== "stopped")','1'),
('dawai','says nothing when it only guessed before','link/dawai.ts','Number(this.#known.state !== "stopped")','Number(this.#known.state !== "stopped" && this.#known.state !== "away")'),
('dawai','a guess is said as certain','link/dawai.ts','this.#tell({ state: "away" })','this.#tell({ state: "stopped" })'),
('dawai','later edits of a refused thing are sent','link/dawai.ts','along.forEach((o) => this.#finish(o, { is: "went along" }));',''),
('act','mute only ever mutes','link/act.ts','now: n.set?.mute !== true','now: true'),
('act','redo undoes the first change again','link/act.ts','h.undone?.by ?? h.redone ?? h.change.edit','h.redone ?? h.change.edit'),
('act','two notices for one drag','link/act.ts','broken = [...each.values()];',''),
('act','a reason twice','link/act.ts','if (!elsewhere()) return reason(o.why);',''),
('dawai','an old secret is another version','link/dawai.ts','if (m.version !== VERSION) return this.#other();','return this.#other();'),
('dawai','each try waits for ever','link/dawai.ts','{ closed(); line.close(); }','{}'),
('dawai','away only counts tries that fail','link/dawai.ts','if (this.#known.state === "lost") this.#tell({ state: "away" });',''),
('dawai','four tries a second','link/dawai.ts','Math.min(SLOWEST, this.#retry * 2)','RETRY'),
('dawai','refused in a drag, though a later one is not','link/dawai.ts','if (newer) this.#follow(p, newer);\n      else if','if'),
('dawai','goes back under the hand','link/dawai.ts','else if (p.letGo) {','else if (false) {'),
('dawai','the hand goes on after a refusal, and it is still said','link/dawai.ts','if (group && o.group === group) this.#follow(o, p);',''),
('dawai','Cmd Z does not wait for the list','link/dawai.ts','before.length || this.#plain.length','before.length'),
('dawai','play in a blink is dropped','link/dawai.ts','!this.#ready && this.#known.state !== "on"','!this.#ready'),
('dawai','of two jumps in a blink the older one counts','link/dawai.ts','      before.plain = { is, ask: 0, ...more } as Ask;\n',''),
('dawai','a jump that waited is lost in a break','link/dawai.ts','      this.#plain.push(next);\n    }\n','    }\n'),
('dawai','names stay with another version','link/dawai.ts','music: undefined, people: [],','music: undefined,'),
('dawai','undone again gets a line of its own','link/dawai.ts','undoes.has(h.redone ?? h.change.edit) || undoes.has(h.change.edit)','undoes.has(h.change.edit)'),
('act','undoing a redone change again','link/act.ts','h.redone ?? h.change.edit','h.change.edit'),
('act','a refused cancel shows in both lists','link/now.ts','refused.has(`undo ${c.edit}`) && { refused: refused.get(`undo ${c.edit}`)','refused.has(`cancel ${c.edit}`) && { refused: refused.get(`cancel ${c.edit}`)'),
('shown','the old name of a macro stays on what it moves','link/shown.ts','if (w.from === id) touch(w.to);',''),
('act','not off though dawai does not take it','link/act.ts','if (!takes.has(ask)) for','if (false) for'),
('act','bars counted from the start','link/now.ts','- here) };','- 0) };'),
('units','kHz never','link/units.ts','n >= 1000 ? `${digits(n / 1000)} kHz`','n >= 1e9 ? `${digits(n / 1000)} kHz`'),
('units','the knob in Hz, not semitones','link/units.ts','moves === "semitones" || moves === "times" ? Math.log2(x) : x','moves === "times" ? Math.log2(x) : x'),
('messages','an unknown field in an example','../crates/link/messages/dawai-place.json','"turn"','"extra": 1, "turn"'),
]
def run(a):
    i,(t,name,f,x,y)=a; root=f'/tmp/f303/{i}'; app=root+'/app'
    shutil.rmtree(root,ignore_errors=True); os.makedirs(app)
    for d in ['link','look','views','time','tsconfig.json','package.json']: subprocess.run(['cp','-r',f'{A}/{d}',app])
    os.symlink(f'{A}/node_modules',app+'/node_modules'); os.makedirs(root+'/crates/kit'); subprocess.run(['cp','-r','/work/dawai/crates/link',root+'/crates/']); subprocess.run(['cp','/work/dawai/crates/kit/units.json',root+'/crates/kit/'])
    p=app+'/'+f; s=open(p).read()
    if x not in s: return f'NOT FOUND  {name}'
    open(p,'w').write(s.replace(x,y,1))
    try: o=subprocess.run(['node','--test','--test-reporter=tap',f'link/{t}.test.ts'],cwd=app,capture_output=True,text=True,timeout=20).stdout
    except subprocess.TimeoutExpired: return f'noticed    {name}: it never ended'
    bad=re.findall(r'^not ok \d+ - (.*)',o,re.M)
    return f'{"noticed   " if bad else "MISSED    "} {name}: {"; ".join(b[:70] for b in bad[:2])}'
with ThreadPoolExecutor(3) as e:
    for r in e.map(run,enumerate(F)): print(r)
shutil.rmtree('/tmp/f303')
