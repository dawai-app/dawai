// The lines of the Grid along a song: the nearest one, and the next one to either side. They're counted from each bar's start, so
// after a short bar they begin afresh.
import { TICKS_PER_QUARTER as TICKS } from "../time/map.ts";
import { barAt, startOf } from "./bars.ts";
import type { stepOf } from "./grid.tsx";
import type { Song } from "./model.ts";

type Timed = Pick<Song, "time">;
/** How far apart the lines are, as `stepOf` says it: in beats, "bar", or 0 when the Grid is off. */
export type Step = ReturnType<typeof stepOf>;
const OFF = 0.25; // beats. What an arrow key moves by when the Grid is off

/** To a whole tick, which is as finely as the song keeps time. */
export const near = (beat: number) => Math.round(beat * TICKS) / TICKS;

const barOf = (song: Timed, beat: number, step: Step) => {
  const bar = barAt(song, Math.max(0, beat)), from = startOf(song, bar), to = startOf(song, bar + 1);
  return { from, to, step: step === "bar" ? to - from : step || OFF };
};

/** The nearest line, or with `down` the one it's on or just past. With the Grid off, where it is. */
export function snapTo(song: Timed, beat: number, step: Step, down = false): number {
  if (step === 0) return Math.max(0, near(beat));
  const { from, to, step: s } = barOf(song, beat, step), n = (Math.max(0, beat) - from) / s;
  return near(Math.min(to, from + (down ? Math.floor(n + 1e-6) : Math.round(n)) * s));
}

/** The next line on, or back. Never before the start. With the Grid off, a sixteenth from here. */
export function nextLine(song: Timed, beat: number, step: Step, way: 1 | -1): number {
  if (step === 0) return Math.max(0, near(beat + way * OFF));
  const here = barOf(song, beat, step);
  if (way > 0) return near(Math.min(here.to, here.from + (Math.floor((beat - here.from) / here.step + 1e-6) + 1) * here.step));
  if (beat <= 0) return 0;
  const { from, step: s } = beat - here.from > 1e-6 ? here : barOf(song, here.from - 1 / TICKS, step);
  return near(from + (Math.ceil((beat - from) / s - 1e-6) - 1) * s);
}

/** How long the step is that begins here. */
export const stepLong = (song: Timed, beat: number, step: Step) => { const { to, step: s } = barOf(song, beat, step); return Math.min(s, to - beat); };
