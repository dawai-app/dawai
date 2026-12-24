// Glides of many kinds: how many give a hit, and what those look like. node glide.js [seeds]
const M = require('./made.js'), { turns, P } = require('./turns.js'), { KINDS, play, R } = require('./lib.js');
for (const set of (process.env.SET ?? '').split(',').filter(Boolean)) { const [k, v] = set.split('='); P[k] = +v; }
const N = +(process.argv[2] ?? 6), t0 = Date.now(); let bad = 0, all = 0;
for (const kind of Object.keys(KINDS)) { const row = [];
  for (const by of [2, 5, 7, 12, -12, -5]) for (const long of [.2, .3]) { let any = 0;
    for (let s = 1; s <= N; s++) { const m = new M.Made(R, 1.6), n = 28 + (s * 7) % 24 + (by < 0 ? -by / 2 : 0);
      play(m, .1, 1.4, KINDS[kind](M.hz(n)), new M.Dice(s * 77), { rise: .005, fade: .02, bend: (t) => 2 ** (by * Math.min(1, Math.max(0, (t - .6) / long)) / 12) });
      const f = turns(R, m.L, m.R); all++; if (f.length) { any++; bad++; if (process.env.WHY) for (const h of f) console.log(kind, by, long, 'note', n.toFixed(0), JSON.stringify(h, (k, v) => typeof v === 'number' ? +v.toFixed(2) : v)); } }
    row.push(`${by}/${long * 1000}: ${any}`); }
  console.log(kind.padEnd(9), row.join('  ')); }
console.log(`${bad} of ${all}, ${((Date.now() - t0) / 1000).toFixed(1)} s`);
