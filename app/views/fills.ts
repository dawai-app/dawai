// The sums for the rows of stutter fills, without React or a canvas. Times are the song's, in beats.
import { RATES, type Fill } from "./model.ts";
import { near } from "./snap.ts";

const TICK = 1 / 960; // beats
const EDGE = 7; // pixels from an end, where a press takes hold of that end

export type Hold = "start" | "end" | "move";

/** The fill on this row at this moment, and what a press there takes hold of. `beatLong`: pixels to a beat. */
export function fillAt(fills: readonly Fill[], beat: number, rate: number, beatLong: number): { fill: Fill; hold: Hold } | undefined {
  const fill = fills.find((f) => f.rate === rate && beat >= f.from && beat < f.from + f.beats);
  if (!fill) return undefined;
  const edge = Math.min(EDGE, (fill.beats * beatLong) / 3);
  return { fill, hold: (fill.from + fill.beats - beat) * beatLong < edge ? "end" : (beat - fill.from) * beatLong < edge ? "start" : "move" };
}

/** A new fill's length, or one that's changed by a drag, never shorter than one slice. */
export const atLeast = (beats: number, rate: number) => near(Math.max(RATES[rate]!.beats, beats));

/** The fills with `now` in place of `was`. There's only one at a time: it takes the place of what's under it. */
export function put(fills: readonly Fill[], now: Fill, was?: Fill): Fill[] {
  const until = now.from + now.beats, out: Fill[] = [now];
  for (const f of fills) {
    if (was && f.from === was.from) continue;
    const end = f.from + f.beats;
    if (end <= now.from + TICK / 2 || f.from >= until - TICK / 2) out.push(f);
    else {
      if (f.from < now.from) out.push({ ...f, beats: near(now.from - f.from) });
      if (end > until) out.push({ ...f, from: until, beats: near(end - until), fresh: false });
    }
  }
  return out.sort((a, b) => a.from - b.from);
}

/** Whether it goes on from the one before, as one catch. */
export const joined = (before: Fill | undefined, f: Fill) => !!before && !f.fresh && Math.abs(before.from + before.beats - f.from) < TICK / 2;
