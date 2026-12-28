// The note editor's rows: which there are, how high, and the boxes a drum hit goes in. No drawing here.
import type { BarStart, Note } from "../look/index.ts";
import { onRows, type Track } from "./model.ts";

/** Pixels. `key`: one row of a piano roll. */
export const HIGH = { key: 12, least: 30, most: 48 };

/** Top first, `high` to `low`. `names`: of a drum track's rows. Notes on none of those are moved to a last one. */
export interface Rows { notes: Note[]; low: number; high: number; names?: string[] }
export const OTHER = "Other notes";

export function rowsOf(rows: Track["rows"], notes: Note[]): Rows {
  if (!rows) return { notes, low: 0, high: 127 };
  const high = rows.length - 1, names = rows.map((r) => r.name), on = onRows({ rows }, notes), all = on.every((n) => n.pitch >= 0);
  return { notes: on, low: all ? 0 : -1, high, names: all ? names : [...names, OTHER] };
}

export const many = ({ low, high }: Rows) => high - low + 1;

/** How high one row is, with so many pixels for all of them. Drums share them. When that gets too low they scroll. */
export const rowHigh = (rows: Rows, tall: number) => (rows.names ? Math.max(HIGH.least, Math.min(HIGH.most, Math.floor(tall / many(rows)))) : HIGH.key);

/** How far down it starts: with the clip's notes in the middle, or middle C when there are none. Where they don't all fit,
 *  with as many of them in sight as can be. Drums start at the top. */
export function firstTop({ notes, high, names }: Rows, tall: number) {
  if (names) return 0;
  const pitches = notes.map((n) => n.pitch).sort((a, b) => a - b), fit = Math.max(1, Math.floor(tall / HIGH.key));
  let [lowest, highest] = [pitches[0] ?? 60, pitches.at(-1) ?? 60];
  if (highest - lowest >= fit) for (let i = 0, j = 0, most = 0; i < pitches.length; i++) {
    while (j < pitches.length && pitches[j]! - pitches[i]! < fit) j++;
    if (j - i > most) [most, lowest, highest] = [j - i, pitches[i]!, pitches[j - 1]!];
  }
  const middle = (lowest + highest) / 2;
  return Math.max(0, Math.min((high + 1) * HIGH.key - tall, Math.round((high - middle + 0.5) * HIGH.key - tall / 2)));
}

export const BOX = 7; // pixels: where boxes would be narrower than this, there are none

/** The boxes between `from` and `until`, with a beat so many pixels wide. Each bar starts afresh, and its end cuts the last
 *  one. `strong`: it's on a beat. */
export function boxes(bars: readonly BarStart[], long: number | "bar", from: number, until: number, beat: number) {
  const all: { at: number; long: number; strong: boolean }[] = [];
  if (long) for (const bar of bars) {
    const step = long === "bar" ? bar.length : long;
    if (step * beat < BOX) continue;
    for (let i = 0; i * step < bar.length - 0.001; i++) {
      const start = bar.at + i * step, at = Math.max(from, start), end = Math.min(until, bar.at + bar.length, start + step), beats = (i * step) / bar.beat;
      if (end - at > 0.001) all.push({ at, long: end - at, strong: Math.abs(beats - Math.round(beats)) < 0.001 });
    }
  }
  return all;
}

/** Where the loop starts again between two beats, but not where the clip itself starts. */
export function repeats({ from, until, into, every }: { from: number; until: number; into: number; every: number }, [left, right]: readonly [number, number]) {
  const all: number[] = [], first = from - into;
  for (let i = Math.max(1, Math.ceil((left - first) / every)); first + i * every < Math.min(until, right) - 0.001; i++) all.push(first + i * every);
  return all;
}
