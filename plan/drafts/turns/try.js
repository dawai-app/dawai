// #470's kinds of sound: how many changes `turns` finds, and what it finds where there's none. `node try.js [lines of each]`
'use strict';
const M = require('./made.js'), { turns, P } = require('./turns.js');
for (const set of (process.env.SET ?? '').split(',').filter(Boolean)) { const [k, v] = set.split('='); P[k] = +v; }
const R = 48000, N = +(process.argv[2] ?? 5), verbose = process.env.WHY;

// One wave of each, as a table, so that a minute of sound is made in no time.
const T = 4096, table = (levels) => { const t = new Float64Array(T + 1); for (let i = 0; i <= T; i++) t[i] = M.over(i / T, levels); return t; };
const cache = new Map();
const saw = (hz, close) => { const n = Math.floor(9000 / hz), key = `${close ? hz.toFixed(3) : n}|${close}`; if (!cache.has(key)) cache.set(key, table(Array.from({ length: n }, (_, i) => 1 / (i + 1) / (close ? 1 + ((i + 1) * hz / close) ** 2 : 1)))); return cache.get(key); };
const square = (hz) => { const n = Math.floor(9000 / hz), key = `s${n}`; if (!cache.has(key)) cache.set(key, table(Array.from({ length: n }, (_, i) => i % 2 ? 0 : 1 / (i + 1)))); return cache.get(key); };
const sine = table([1]);
const KINDS = { saw: (h) => [[h, saw(h), .4]], pair: (h) => [[h * .996, saw(h), .25], [h * 1.004, saw(h), .25]], square: (h) => [[h, square(h), .4]], sine: (h) => [[h, sine, .5]], filtered: (h) => [[h, saw(h, 300), .4]] };

// A voice whose Hz can move: `hz(t)`, or a number.
function play(m, start, held, voices, dice, { rise = .002, fade = .002, bend = () => 1 } = {}) {
  const a = Math.ceil(start * R), b = Math.min(m.L.length, Math.floor((start + held) * R));
  for (const [hz, t, level] of voices) {
    let turn = dice.roll();
    for (let i = a; i < b; i++) {
      const s = i / R - start, at = turn * T, k = at | 0, v = (t[k] + (at - k) * (t[k + 1] - t[k])) * level * Math.min(1, s / rise) * Math.min(1, (held - s) / fade);
      m.L[i] += v; m.R[i] += v;
      turn += hz * bend(s) / R; turn -= Math.floor(turn);
    }
  }
}
const STEPS = { semitone: 1, fifth: 7, octave: 12, mixed: 0 };
// Lines between E1 and E3. `gap` in ms: less than 0 is how long both sound.
function line(kind, step, gap, long, seed) {
  const d = new M.Dice(seed * 31 + 7), m = new M.Made(R, .2 + 10 * long), notes = [];
  let note = 28 + Math.floor(d.roll() * 24);
  for (let i = 0; i < 10; i++) {
    notes.push(note);
    const s = step || [1, 2, 3, 5, 7, 12][Math.floor(d.roll() * 6)], up = d.roll() < .5;
    note = note + (up ? s : -s);
    if (note > 52) note -= 2 * s; else if (note < 28) note += 2 * s;
  }
  notes.forEach((n, i) => { play(m, .1 + i * long, long - gap / 1000, KINDS[kind](M.hz(n)), d, { fade: gap < 0 ? -gap / 1000 : .002, rise: gap < 0 ? Math.min(.005, -gap / 1000) : .002 }); if (i) m.begins.push(.1 + i * long); });
  return m;
}
const score = (all) => { let found = 0, n = 0, extra = 0, in15 = 0, in5 = 0; for (const m of all) { const f = turns(R, m.L, m.R).filter((h) => h.at > .13 && h.at < m.L.length / R - .11); const c = m.compare(f, 30); n += m.begins.length; found += c.late.length; extra += c.extra.length; in15 += c.late.filter((l) => Math.abs(l) <= 15).length; in5 += c.late.filter((l) => Math.abs(l) <= 5).length; } return { n, found, in15, in5, extra }; };
const pc = (a, b) => `${Math.round(100 * a / b)}`.padStart(3);

const began = Date.now();
console.log('% of changes found within 15 ms (within 5), extra ones in brackets. Rows: sound and how the notes meet. Columns: step, 250 and 125 ms notes');
const all = { n: 0, in15: 0, in5: 0, extra: 0 };
for (const kind of Object.keys(KINDS)) for (const gap of [4, 0, -5, -20]) {
  const row = [];
  for (const [name, step] of Object.entries(STEPS)) for (const long of [.25, .125]) {
    const s = score(Array.from({ length: N }, (_, i) => line(kind, step, gap, long, i + 1)));
    for (const k in all) all[k] += s[k];
    row.push(`${name.slice(0, 4)} ${pc(s.in15, s.n)} (${pc(s.in5, s.n)}) [${s.extra}]`);
  }
  console.log(`${kind.padEnd(8)} ${String(gap).padStart(3)} ms | ${row.join(' | ')}`);
}
console.log(`ALL: ${pc(all.in15, all.n)} % within 15 ms, ${pc(all.in5, all.n)} % within 5, extra ${all.extra} in ${all.n}`);

for (const kind of Object.keys(KINDS)) for (const gap of [4, 0]) {
  let n = 0, f = 0; for (let s = 1; s <= N * 2; s++) { const d = new M.Dice(s * 91), m = new M.Made(R, 2.4), h = M.hz(28 + (s * 5) % 24); for (let i = 0; i < 8; i++) { play(m, .1 + i * .25, .25 - gap / 1000, KINDS[kind](h), d); if (i) m.begins.push(.1 + i * .25); } const c = m.compare(turns(R, m.L, m.R).filter((x) => x.at > .13 && x.at < 2.05), 15); n += 7; f += c.late.length; }
  console.log(`the same note again, ${kind}, ${gap} ms: ${pc(f, n)} % of ${n}`);
}
// Where there must be none.
const none = (name, make, want = 0) => { let bad = 0, most = 0; const where = []; for (let s = 1; s <= N; s++) { const m = make(s), f = turns(R, m.L, m.R, verbose === name ? (w) => console.log('   ', JSON.stringify(w)) : undefined); if (f.length > want) bad++; most = Math.max(most, f.length); where.push(...f.slice(0, 2).map((h) => h.at.toFixed(2))); } console.log(`${name.padEnd(28)} ${bad} of ${N} have any, most ${most} ${bad ? where.slice(0, 8).join(' ') : ''}`); };
const notes = (s) => M.hz(28 + (s * 7) % 24);
for (const kind of Object.keys(KINDS)) {
  const held = (s, o) => { const m = new M.Made(R, 2.2); play(m, .1, 2, KINDS[kind](notes(s)), new M.Dice(s * 77), { rise: .005, fade: .02, ...o }); return m; };
  none(`${kind} held`, (s) => held(s));
  none(`${kind} swelling`, (s) => held(s, { rise: .4 }));
  none(`${kind} vibrato`, (s) => held(s, { bend: (t) => 2 ** (.5 * Math.sin(2 * Math.PI * 5 * t) / 12) }));
  none(`${kind} glide of 5 in 200 ms`, (s) => held(s, { bend: (t) => 2 ** (5 * Math.min(1, Math.max(0, (t - .8) / .2)) / 12) }));
  none(`${kind} glide of 12 in 200 ms`, (s) => held(s, { bend: (t) => 2 ** (12 * Math.min(1, Math.max(0, (t - .8) / .2)) / 12) }));
}
// A filter that opens, then closes.
none('filter moving', (s) => { const m = new M.Made(R, 2.2), h = notes(s); let a = 0, b = 0, turn = 0; const t = saw(h); for (let i = Math.ceil(.1 * R); i < 2.1 * R; i++) { const u = i / R - .1, c = 100 * 2 ** (5 * Math.sin(Math.PI * u / 2)), f = 1 - Math.exp(-2 * Math.PI * c / R), v = .4 * t[Math.floor(turn * T)]; a += f * (v - a); b += f * (a - b); m.L[i] = m.R[i] = b * Math.min(1, u / .005) * Math.min(1, (2 - u) / .02); turn = (turn + h / R) % 1; } return m; });
none('kick', (s) => new M.Made(R, 1.2).add(.1, .9, [1, 1], M.kick));
for (const low of [33, 45, 57]) for (const rise of [.005, .4]) none(`chord ${low} over ${rise}`, (s) => M.chordFrom(low, new M.Made(R, 1.6), .1, 1.4, .06, rise, s));
none('noise', (s) => { const d = new M.Dice(s), m = new M.Made(R, 2); for (let i = 0; i < 2 * R; i++) { m.L[i] = .4 * d.roll() - .2; m.R[i] = .4 * d.roll() - .2; } return m; });
none('drums, but for the kicks', (s) => M.drums(R, 100 + 10 * s, .1), 16);
if (process.argv[3]) none('mix', (s) => M.mix(R, 100 + 10 * s, s));
console.log(`${((Date.now() - began) / 1000).toFixed(1)} s`);
