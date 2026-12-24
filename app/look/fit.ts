// How a track's boxes in Sound share the room left of its level, which never shrinks. No DOM, so it's quick to read and test.

/** A box's width with its name whole, and the least it can be: 56 px, or more when what it says about itself needs more. */
export interface Width { full: number; least: number }
export interface Fit { gap: number; cap?: number; shown: number } // `cap`: no box is wider, unless what it says needs it

export const GAP = 14, TIGHT = 8, LEAST = 56;

const wide = (boxes: Width[], cap: number) => boxes.reduce((sum, b) => sum + Math.max(b.least, Math.min(b.full, cap)), 0);
const gaps = (n: number, gap: number) => gap * Math.max(0, n - 1);

/** What gives way, in order: the gaps, then the names, the longest first, then the last boxes, which become “3 more”.
 *  `more`: how wide that is when this many are shown. */
export function fit(boxes: Width[], room: number, more: (shown: number) => number): Fit {
  const n = boxes.length;
  if (wide(boxes, Infinity) + gaps(n, GAP) <= room) return { gap: GAP, shown: n };
  if (wide(boxes, Infinity) + gaps(n, TIGHT) <= room) return { gap: TIGHT, shown: n };
  let shown = n;
  const need = (cap: number) => wide(boxes.slice(0, shown), cap) + (shown < n ? more(shown) : 0) + gaps(shown + (shown < n ? 1 : 0), TIGHT);
  while (shown && need(LEAST) > room) shown--;
  // The widest the cut names can be.
  let low = LEAST, high = Math.max(LEAST, ...boxes.slice(0, shown).map((b) => b.full));
  if (need(high) <= room) return { gap: TIGHT, shown };
  while (high - low > 1) { const mid = (low + high) >> 1; if (need(mid) <= room) low = mid; else high = mid; }
  return { gap: TIGHT, cap: low, shown };
}
