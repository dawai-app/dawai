// The note editor's rows: which there are, how high, and the boxes a drum hit goes in. No drawing here.
import type { BarStart, Note } from "../look/index.ts";
import { stepOf, type Grid } from "./grid.tsx";
import type { Track } from "./model.ts";

/** Pixels. `key`: one row of a piano roll. */
export const HIGH = { key: 12, least: 30, most: 48 };
const OPEN = { keys: 216, row: 44, most: 264 }; // in an open track: 18 whole keys, or so much for each drum

/** Top first, `high` to `low`. `names`: of a drum track's rows. Notes on none of those are moved to a last one. */
export interface Rows { notes: Note[]; low: number; high: number; names?: string[] }
export const OTHER = "Other notes";

export function rowsOf(rows: Track["rows"], notes: Note[]): Rows {
  if (!rows) return { notes, low: 0, high: 127 };
  const high = rows.length - 1, on = (n: Note) => n.pitch >= 0 && n.pitch <= high;
  if (notes.every(on)) return { notes, low: 0, high, names: rows };
  return { notes: notes.map((n) => (on(n) ? n : { ...n, pitch: -1 })), low: -1, high, names: [...rows, OTHER] };
}

export const many = ({ low, high }: Rows) => high - low + 1;

/** How high the notes are in an open track. */
export const openHigh = (rows: Rows) => (rows.names ? Math.min(OPEN.most, many(rows) * OPEN.row) : OPEN.keys);

/** How high one row is, with so many pixels for all. Drums share them. When that gets too low they scroll. */
export const rowHigh = (rows: Rows, tall: number) => (rows.names ? Math.max(HIGH.least, Math.min(HIGH.most, Math.floor(tall / many(rows)))) : HIGH.key);

/** How far down it starts: with the clip's notes in the middle, or middle C when there are none. Drums start at the top. */
export function firstTop({ notes, high, names }: Rows, tall: number) {
  if (names) return 0;
  let [lowest, highest] = [Infinity, -Infinity];
  for (const n of notes) { lowest = Math.min(lowest, n.pitch); highest = Math.max(highest, n.pitch); }
  const middle = notes.length ? (lowest + highest) / 2 : 60;
  return Math.max(0, Math.min((high + 1) * HIGH.key - tall, Math.round((high - middle + 0.5) * HIGH.key - tall / 2)));
}

const NARROW = 7; // pixels: a box narrower than this isn't drawn

/** How long a drum track's boxes are, in beats, "bar", or 0 for none. They follow the Grid, but while that follows the zoom
 *  they stay sixteenths, or triplets of those. */
export const boxLong = (grid: Grid, beat: number) => {
  const long = stepOf(grid.by === "zoom" ? { ...grid, by: 0.25 } : grid, beat);
  return typeof long === "number" && long * beat < NARROW ? 0 : long;
};

/** The boxes between `from` and `until`. Each bar starts afresh, and its end cuts the last one. `strong`: it's on a beat. */
export function boxes(bars: readonly BarStart[], long: number | "bar", from: number, until: number) {
  const all: { at: number; long: number; strong: boolean }[] = [];
  if (long) for (const bar of bars) {
    const step = long === "bar" ? bar.length : long;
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
