// #470, tried in small sums: where one note takes over from another with nothing getting louder. Scratch.
// A place is a change if the lows repeat well before it and again right after it, and what comes after isn't
// the wave that went on before.
'use strict';
const TAU = 2 * Math.PI, RATE = 3000;
const P = { repeats: .9, breaks: .7, semi: .7, before: 35, after: 35, gap: 40, hop: 5, low: 5.5, high: 33, still: .35 };

// Both sides below 400 Hz, about 3,000 samples a second.
function lows(rate, L, R) {
  const step = Math.max(1, Math.round(rate / RATE)), f = 1 - Math.exp(-TAU * 400 * step / rate), n = Math.floor(L.length / step);
  const out = [new Float64Array(n), new Float64Array(n)];
  [L, R].forEach((x, s) => { let a = 0, b = 0; for (let i = 0; i < n; i++) { let v = 0; for (let k = 0; k < step; k++) v += x[i * step + k]; a += f * (v / step - a); b += f * (a - b); out[s][i] = b; } });
  return { x: out, rate: rate / step, step };
}
// How well a stretch matches the one `lag` earlier. Each side with itself.
function alike(x, from, to, lag) {
  if (from - lag < 0 || to > x[0].length) return 0;
  let p = 0, a = 0, b = 0;
  for (const s of x) for (let i = from; i < to; i++) { const u = s[i], v = s[i - lag]; p += u * v; a += u * u; b += v * v; }
  return a * b > 1e-16 * (to - from) ** 2 ? p / Math.sqrt(a * b) : 0;
}
// The shortest lag that matches nearly as well as the best one, to a part of a sample.
function wave(x, from, to, r) {
  const lo = Math.floor(P.low * r / 1000), hi = Math.ceil(P.high * r / 1000), c = [];
  let best = 0;
  for (let k = lo - 1; k <= hi + 1; k++) { c[k] = alike(x, from, to, k); best = Math.max(best, c[k]); }
  if (best < P.repeats) return null;
  for (let k = lo; k <= hi; k++) if (c[k] >= best - .04 && c[k] >= c[k - 1] && c[k] >= c[k + 1]) {
    const d = c[k - 1] - 2 * c[k] + c[k + 1], off = d < 0 ? .5 * (c[k - 1] - c[k + 1]) / d : 0;
    return { lag: k + off, k, fits: c[k] };
  }
  return null;
}
const semis = (a, b) => Math.abs(12 * Math.log2(a / b));

// `why`: called with every place that's looked at closely, for finding out what tells true ones from false ones.
function turns(rate, L, R, why) {
  const { x, rate: r, step } = lows(rate, L, R), n = x[0].length, ms = (t) => Math.round(t * r / 1000), found = [];
  let loud = 0;
  for (const s of x) for (const v of s) loud = Math.max(loud, Math.abs(v));
  if (loud < 1e-4) return found;
  // How it repeats, every few ms, in the stretch that ends there.
  const hop = ms(P.hop), W = ms(P.before), at = [];
  for (let e = W + ms(P.high) + 2; e < n; e += hop) {
    let peak = 0;
    for (const s of x) for (let i = e - W; i < e; i++) peak = Math.max(peak, Math.abs(s[i]));
    at.push({ e, w: peak > loud * .01 ? wave(x, e - W, e, r) : null });
  }
  for (let i = 4; i < at.length; i++) {
    const a = at[i - 1], b = at[i];
    // The wave went on until here, and now it doesn't.
    if (!a.w) continue;
    // What's left once the wave before is taken away, over the next 10 ms.
    const now = alike(x, a.e, Math.min(n, a.e + ms(10)), a.w.k);
    if (now > P.breaks) continue;
    // It has to have been the same for a while, not sliding.
    const was = at.slice(Math.max(0, i - 4), i - 1).filter((p) => p.w);
    if (was.length < (P.was ?? 2) || was.some((p) => semis(p.w.lag, a.w.lag) > P.still)) continue;
    // Then something repeats again soon, and goes on so.
    let then = null;
    const lastEnd = a.e + ms(10 + P.gap + P.after + P.high);
    for (let j = i; j < at.length && at[j].e <= lastEnd; j++) {
      const from = at[j].e - W;
      if (!at[j].w || from < a.e) continue;
      let goes = true; for (let k = 1; k <= (P.next ?? 1); k++) if (!at[j + k]?.w || semis(at[j + k].w.lag, at[j].w.lag) >= (P.stays ?? P.still)) goes = false;
      if (goes) { then = at[j]; break; }
    }
    if (!then) { why?.({ at: a.e / r, no: 'nothing repeats after' }); continue; }
    const apart = semis(then.w.lag, a.w.lag);
    // The same note: does its wave go on as if nothing had been? Compared over as many whole waves as lie between.
    let kept = 1;
    if (apart < P.semi) {
      const waves = Math.max(1, Math.round((then.e - W - (a.e - W)) / a.w.lag)), far = Math.round(waves * (a.w.lag + then.w.lag) / 2);
      kept = Math.max(...[-1, 0, 1].map((d) => alike(x, then.e - W, then.e, far + d)));
      if (kept > .8) { why?.({ at: a.e / r, no: 'the same wave goes on', kept }); continue; }
    }
    // Exactly where: the first sample after which the difference to the wave before stays large.
    const size = (from, to) => { let s = 0; for (const c of x) for (let q = from; q < to; q++) s += c[q] ** 2; return s / Math.max(1, to - from); };
    const left = (from, to) => { let s = 0; for (const c of x) for (let q = from; q < to; q++) s += (c[q] - c[q - a.w.k]) ** 2; return s / Math.max(1, to - from); };
    const base = size(a.e - W, a.e), rest = left(a.e - W, a.e - ms(8)) / base;
    let place = a.e;
    const least = Math.max(4 * rest, .03) * base;
    for (let q = a.e - ms(12); q < a.e + ms(12); q++) if (left(q, q + ms(2)) > least && left(q + ms(2), q + ms(6)) > least) { place = q; break; }
    // Where the new wave begins to repeat, looked for backwards. If it's quieter between the two, the notes don't
    // touch, and the new one begins there.
    const K = then.w.k, from2 = then.e - W, base2 = size(from2, then.e);
    const right = (q) => { let s = 0; for (const c of x) for (let i = q; i < q + ms(2); i++) s += (c[i] - c[i + K]) ** 2; return s / ms(2); };
    let start = from2;
    for (let q = from2; q > place - ms(2) && q + K + ms(2) < n; q--) { if (right(q) > Math.max(.03, P.right ?? .03) * base2) break; start = q; }
    let dip = Infinity;
    for (let q = place; q < start; q++) dip = Math.min(dip, size(q, q + ms(1)));
    const usual = Math.min(base, base2);
    if (start > place && start - place < ms(30) && dip < (P.dip ?? .02) * usual) {
      // The first that's louder again after the quietest place.
      let low = place; for (let q = place; q < start; q++) if (size(q, q + ms(1)) <= dip * 1.01) low = q;
      while (low < start && size(low, low + ms(1)) < .05 * usual) low++;
      place = low;
    }
    const t = place / r - (P.delay ?? .8) / 1000;
    if (found.length && t - found.at(-1).at < .06) continue;
    const hit = { at: t, frame: Math.round(t * rate), apart, kept, now, from: a.w.lag * 1000 / r, to: then.w.lag * 1000 / r };
    found.push(hit);
    why?.(hit);
  }
  return found;
}
module.exports = { turns, P, lows, alike };
