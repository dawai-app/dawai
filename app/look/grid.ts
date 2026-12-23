// The lines behind notes and clips. Bars can differ in length.
import type { Area } from "./draw.tsx";
import { colours } from "./tokens.ts";

/** One bar, in quarter notes from the start of the song. Bars can differ in length: app/time lists a song's. */
export interface BarStart {
  bar: number;
  at: number;
  length: number;
  beat: number; // how long one of its beats is: 1 in 4/4, 0.5 in 7/8
  since: number; // bars since the signature last changed
}

/** Bars that are all alike, for something with no place in the song, such as a clip in the grid. */
export const evenBars = ([from, to]: readonly [number, number], length = 4, beat = 1): BarStart[] => {
  const first = Math.floor(from / length);
  return Array.from({ length: Math.ceil(to / length) - first }, (_, i) => ({ bar: first + i + 1, at: (first + i) * length, length, beat, since: first + i }));
};

/** Lines at each bar, beat and part of a beat, thinning out as they get close. Every fourth bar since the signature
 *  last changed is strongest. `bars` is every bar with any of itself between `from` and `to`. */
export function drawGrid(c: CanvasRenderingContext2D, a: Area, [from, to]: readonly [number, number], bars: readonly BarStart[]) {
  const quarter = a.w / (to - from), line = (at: number, strength: number) => {
    if (at < from || at > to) return;
    c.globalAlpha = strength;
    c.fillRect(Math.round(a.x + (at - from) * quarter), a.y, 1, a.h);
  };
  c.fillStyle = colours.ink;
  for (const b of bars) {
    if (b.since % 4 === 0) line(b.at, 0.2);
    else if (b.length * quarter > 10) line(b.at, 0.12);
    const beats = b.beat * quarter > 10, step = quarter > 40 ? Math.min(0.25, b.beat) : b.beat;
    if (beats) for (let i = 1; i * step < b.length; i++) line(b.at + i * step, (i * step) % b.beat === 0 ? 0.06 : 0.03);
  }
  c.globalAlpha = 1;
}
