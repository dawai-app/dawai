// The sums for a line of automation, without React or a canvas. Heights are those of a knob, 0 to 1, which is the setting's
// own scale: dawai goes straight along the same one, so two points are joined with a straight line.
import type { Automates, Clip, Point, Track } from "./model.ts";
import { near } from "./snap.ts";

/** Where the line turns. `waiting`: what leads to it hasn't landed yet. */
export interface Corner { at: number; value: number; waiting?: boolean }
/** Where a clip is on what's drawn, and how it repeats. `every`: how long its loop is. */
export interface Repeats { from: number; until: number; into: number; every: number }

/** The first point after `at`, or with `orOn`, the first on or after it. */
function after(points: readonly Point[], at: number, orOn = false) {
  let low = 0, high = points.length;
  while (low < high) {
    const middle = (low + high) >> 1, p = points[middle]!.at;
    if (orOn ? p < at : p <= at) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** What the line says at a beat. Before the first point the first value holds, after the last the last. `before`: just
 *  ahead of it, which differs where the line jumps. `steps`: the setting can only be set, so every point holds. */
export function valueAt(points: readonly Point[], at: number, steps = false, before = false): number {
  const i = after(points, at, before) - 1, a = points[i], b = points[i + 1];
  if (!a) return points[0]!.value;
  return !b || steps || a.then === "hold" ? a.value : a.value + ((b.value - a.value) * (at - a.at)) / (b.at - a.at);
}

/** The line between two of its own beats, moved `by`. */
function between(points: readonly Point[], low: number, high: number, by: number, steps: boolean, out: Corner[]) {
  const put = (at: number, value: number, waiting?: boolean) => out.push({ at: at + by, value, ...(waiting && { waiting }) });
  let i = after(points, low);
  const leading = (to: number) => !!(points[to - 1]?.waiting || points[to]?.waiting);
  put(low, valueAt(points, low, steps));
  for (; i < points.length && points[i]!.at < high; i++) {
    const p = points[i]!, last = points[i - 1];
    if (last && (steps || last.then === "hold")) put(p.at, last.value, leading(i));
    put(p.at, p.value, leading(i));
  }
  put(high, valueAt(points, high, steps, true), leading(i));
}

/** The corners of a line in sight, from left to right. The song's needs no more than that. */
export function corners(points: readonly Point[], [left, right]: readonly [number, number], steps = false): Corner[] {
  const out: Corner[] = [];
  if (points.length && right > left) between(points, left, right, 0, steps, out);
  return out;
}

/** The same for a clip's: it starts again at each repeat, with an upright there, and a line to a point past the loop's end is
 *  cut off. `from`, `until` and `into`: see `TabPart.inClip`. */
export function repeated(points: readonly Point[], { from, until, into, every }: Repeats, [left, right]: readonly [number, number], steps = false): Corner[] {
  const out: Corner[] = [], first = from - into, start = Math.max(left, from), end = Math.min(right, until);
  if (!points.length || end <= start) return out;
  for (let k = Math.floor((start - first) / every); first + k * every < end - 1e-9; k++) {
    const base = first + k * every, low = Math.max(start, base), high = Math.min(end, base + every);
    if (high > low + 1e-9) between(points, low - base, high - base, base, steps, out);
  }
  return out;
}

/** Where its points are in sight, in the beats it's drawn along. A clip's show once in each repeat. */
export function places(points: readonly Point[], [left, right]: readonly [number, number], clip?: Repeats): { id: string; at: number; value: number }[] {
  const out: { id: string; at: number; value: number }[] = [];
  if (!clip) {
    for (let i = after(points, left, true); i < points.length && points[i]!.at <= right; i++) out.push(points[i]!);
    return out;
  }
  const { from, until, into, every } = clip, first = from - into, start = Math.max(left, from), end = Math.min(right, until);
  for (let k = Math.floor((start - first) / every); first + k * every < end; k++) {
    const base = first + k * every;
    for (let i = after(points, start - base, true); i < points.length && points[i]!.at < every && base + points[i]!.at < end; i++) out.push({ id: points[i]!.id, at: base + points[i]!.at, value: points[i]!.value });
  }
  return out;
}

const TICK = 1 / 960; // beats. The two ends of a jump are this far apart

/** The other end of the jump that this point is one end of, if it is. */
export function partner(points: readonly Point[], id: string) {
  const i = points.findIndex((p) => p.id === id), here = points[i];
  return here && [points[i - 1], points[i + 1]].find((p) => p && Math.abs(p.at - here.at) < 1.5 * TICK);
}

/** A beat of what's drawn, as a beat of the clip's loop. */
export function inLoop(beat: number, { from, into, every }: Repeats) {
  const at = near((((beat - from + into) % every) + every) % every);
  return at < every ? at : 0;
}

/** A line's place in a lane: a height from 0 to 1 is so many pixels from the top, of a lane `h` high. */
export const PAD = 8;
export const yOf = (value: number, h: number) => PAD + (1 - value) * (h - 2 * PAD);

const HIT = 7, UPRIGHT = 5; // pixels

/** What's under the pointer. `origin`: where on what's drawn the loop it's in begins, 0 in the song. `upright`: it's on a
 *  jump, between its two dots, and `id` is its earlier end. */
export function under(points: readonly Point[], at: { x: number; y: number }, x: (beat: number) => number, h: number, beat: number, clip?: Repeats) {
  const base = clip ? beat - inLoop(beat, clip) : 0, origins = clip ? [base - clip.every, base, base + clip.every] : [0];
  const shows = (origin: number, p: Point) => !p.waiting && (!clip || (p.at < clip.every && origin + p.at >= clip.from - 1e-9 && origin + p.at < clip.until));
  let best: { id: string; origin: number; far: number; upright: boolean } | undefined;
  for (const origin of origins) {
    for (const p of points) {
      const far = Math.hypot(x(origin + p.at) - at.x, yOf(p.value, h) - at.y);
      if (far <= HIT && shows(origin, p) && (!best || far < best.far)) best = { id: p.id, origin, far, upright: false };
    }
  }
  if (best) return best;
  for (const origin of origins) {
    for (const [i, p] of points.entries()) {
      const next = points[i + 1];
      if (!next || next.at - p.at >= 1.5 * TICK || !shows(origin, p) || !shows(origin, next)) continue;
      const [low, high] = [yOf(p.value, h), yOf(next.value, h)].sort((a, b) => a - b) as [number, number];
      if (Math.abs(x(origin + next.at) - at.x) <= UPRIGHT && at.y > low && at.y < high) return { id: p.id, origin, far: 0, upright: true };
    }
  }
  return undefined;
}

/** How far these points can go sideways, from `down` to `up` beats: up to the neighbours that stay, never before the start, and
 *  in a clip not past its loop. One by itself can be dropped on a neighbour, which makes a jump. */
export function room(points: readonly Point[], moving: ReadonlySet<string>, every?: number): [down: number, up: number] {
  const gap = moving.size > 1 ? TICK : 0;
  let down = -Infinity, up = Infinity;
  for (const [i, p] of points.entries()) {
    if (!moving.has(p.id)) continue;
    const before = points.slice(0, i).findLast((o) => !moving.has(o.id)), after = points.slice(i + 1).find((o) => !moving.has(o.id));
    down = Math.max(down, -p.at, before ? before.at + gap - p.at : -Infinity);
    if (after) up = Math.min(up, after.at - gap - p.at);
    if (every !== undefined) up = Math.min(up, every - TICK - p.at);
  }
  return [Math.min(0, down), Math.max(0, up)];
}

/** What a screen reader says of a lane. */
export function said(name: string, points: readonly Point[] | undefined) {
  if (!points?.length) return `${name} automation, no line`;
  return `${name} automation, ${points.length} point${points.length > 1 ? "s" : ""}, from ${points[0]!.text} to ${points.at(-1)!.text}`;
}

/** A stroke so far, with the pointer now at `to`. It has one value at each moment: what it passes over again, either way, takes
 *  the new one. `from`: where the pointer was, if it has been anywhere. */
export function stroked(stroke: ReadonlyMap<number, number>, from: number | undefined, to: { at: number; value: number }): Map<number, number> {
  const [low, high] = from === undefined || from < to.at ? [from ?? to.at, to.at] : [to.at, from];
  const out = new Map([...stroke].filter(([at]) => at === from || at < low || at > high));
  return out.set(to.at, to.value);
}

/** Whether a point put at `at` lands on another, at another height: the two then make a jump. `not`: the one that's put. */
export const onto = (points: readonly Point[], at: number, value: number | undefined, not: string) =>
  points.some((p) => p.id !== not && Math.abs(p.at - at) < TICK / 2 && (value === undefined || Math.abs(p.value - value) > 1e-6));

/** The stretches of the song where a clip's own line for this setting plays in place of the song's: all of it, if that clip is
 *  launched, and otherwise wherever one is placed. */
export function covered(t: Pick<Track, "launched" | "clips" | "placed">, a: Pick<Automates, "clips">): [from: number, until: number][] {
  const own = (clip: Clip | undefined) => !!clip?.id && !!a.clips?.has(clip.id);
  if (t.launched !== undefined) return t.launched !== "stopped" && own(t.clips[t.launched]) ? [[-Infinity, Infinity]] : [];
  const out: [number, number][] = [];
  for (const p of t.placed) {
    if (p.waiting || !own(p.clip)) continue;
    const last = out.at(-1);
    if (last && p.from <= last[1]) last[1] = Math.max(last[1], p.from + p.beats); else out.push([p.from, p.from + p.beats]);
  }
  return out;
}
