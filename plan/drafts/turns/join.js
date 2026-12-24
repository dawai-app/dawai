// Together with the hits there are now: what's found before and after, strength, time, and the things it mustn't add to.
// The finder's copy is older than #468, so drums and mixes are compared with themselves, not with the numbers in main.
// node join.js lines|others|firstsong <wav>
const fs = require('fs'), M = require('./made.js'), F = require('./find.js'), { turns, P } = require('./turns.js'), { KINDS, line, R, STEPS } = require('./lib.js');
for (const set of (process.env.SET ?? 'was=3,next=3,still=.25').split(',').filter(Boolean)) { const [k, v] = set.split('='); P[k] = +v; }
const N = +(process.env.N ?? 3), t0 = Date.now();
let spent = 0, sound = 0;
function both(m) {
  const old = F.hits(R, m.L, m.R), a = performance.now(), t = turns(R, m.L, m.R); spent += performance.now() - a; sound += m.L.length / R;
  // Kept only if no other is within 30 ms: the other has the better place.
  const more = t.filter((h) => old.every((o) => Math.abs(o.frame - h.frame) >= .03 * R));
  return { old, more, all: [...old, ...more].sort((x, y) => x.frame - y.frame), moved: t.length - more.length };
}
// How strong a hit is: what it adds, in the 60 ms after against the 60 before, as `hits` counts jumps.
if (process.argv[2] === 'lines') {
  for (const kind of Object.keys(KINDS)) for (const gap of [4, 0, -5, -20]) {
    const s = { n: 0, b15: 0, b5: 0, be: 0, a15: 0, a5: 0, ae: 0 };
    for (const step of Object.values(STEPS)) for (const long of [.25, .125]) for (let i = 1; i <= N; i++) {
      const m = line(kind, step, gap, long, i), r = both(m), inside = (h) => h.frame > .13 * R && h.frame < m.L.length - .11 * R;
      s.n += m.begins.length;
      const b = m.compare(r.old.filter(inside), 30), a = m.compare(r.all.filter(inside), 30);
      for (const [k, c] of [['b', b], ['a', a]]) { s[k + '15'] += c.late.filter((x) => Math.abs(x) <= 15).length; s[k + '5'] += c.late.filter((x) => Math.abs(x) <= 5).length; s[k + 'e'] += c.extra.length; }
    }
    const pc = (x) => `${Math.round(100 * x / s.n)}`.padStart(3);
    console.log(`${kind.padEnd(8)} ${String(gap).padStart(3)} ms | before ${pc(s.b15)} (${pc(s.b5)}) [${s.be}] | after ${pc(s.a15)} (${pc(s.a5)}) [${s.ae}] of ${s.n}`);
  }
} else if (process.argv[2] === 'others') {
  const show = (name, make) => { let old = 0, more = 0; const at = []; for (let s = 1; s <= N; s++) { const r = both(make(s)); old += r.old.length; more += r.more.length; at.push(...r.more.map((h) => `${h.at.toFixed(2)}(${h.from.toFixed(0)}>${h.to.toFixed(0)})`)); } console.log(`${name.padEnd(26)} ${old} before, ${more} more ${at.slice(0, 8).join(' ')}`); };
  show('drums', (s) => M.drums(R, 100 + 10 * s, .1));
  show('full mix', (s) => M.mix(R, 100 + 10 * s, s));
  show('bass under drums, touching', (s) => { const m = M.drums(R, 110, .1), b = 60 / 110; for (let i = 0; i < 16; i++) M.bass(m, .1 + i * b, b, 28 + (i * 5 + s) % 17); return m; });
  show('kick on every beat', (s) => { const m = new M.Made(R, 4); for (let i = 0; i < 8; i++) m.add(.1 + i * .45, .44, [1, 1], M.kick); return m; });
  for (const low of [33, 45]) show(`chords that change, ${low}`, (s) => { const m = new M.Made(R, 4.2); [0, 5, 7, 3].forEach((up, i) => M.chordFrom(low + up, m, .1 + i, 1, .06, .005, s + i)); return m; });
} else {
  const b = fs.readFileSync(process.argv[3]); let at = 12, f = {}, d;
  while (at + 8 <= b.length) { const id = b.toString('latin1', at, at + 4), n = b.readUInt32LE(at + 4); if (id === 'fmt ') f = { bits: b.readUInt16LE(at + 22), rate: b.readUInt32LE(at + 12), kind: b.readUInt16LE(at + 8) }; if (id === 'data') { d = b.subarray(at + 8, at + 8 + n); break; } at += 8 + n + n % 2; }
  const by = f.bits / 8, n = Math.floor(d.length / by / 2), one = f.bits === 24 ? (i) => d.readIntLE(i, 3) / 2 ** 23 : f.bits === 16 ? (i) => d.readInt16LE(i) / 32768 : (i) => d.readFloatLE(i), m = new M.Made(R, 1);
  m.L = new Float32Array(n); m.R = new Float32Array(n); for (let i = 0; i < n; i++) { m.L[i] = one(i * 2 * by); m.R[i] = one((i * 2 + 1) * by); }
  const r = both(m); console.log(f, `${(n / f.rate).toFixed(1)} s: ${r.old.length} before, ${r.more.length} more:`, r.more.map((h) => h.at.toFixed(2)).join(' '));
}
console.log(`turns: ${(spent / sound * 60).toFixed(0)} ms a minute of sound; all of it ${((Date.now() - t0) / 1000).toFixed(1)} s`);
