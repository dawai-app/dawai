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

const pc = (a, b) => `${Math.round(100 * a / b)}`.padStart(3);

module.exports={KINDS,play,line,saw,R,STEPS};
