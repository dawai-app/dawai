// The step grid on drums, without React: the sums. A box is where the roll draws one, along the line. A hit is wherever it
// is, and belongs to the box whose start is nearest to it.
import type { Note } from "../look/index.ts";
import { inLoop, type Loop } from "./notes.ts";
import { near } from "./snap.ts";

/** As `boxes` in rows.ts gives them, in order. */
export interface Cell { at: number; long: number }

const LONGEST = 0.25; // beats: a new hit is as long as its box, but no longer than this

export const boxUnder = <C extends Cell>(cells: readonly C[], beat: number) => cells.find((c) => beat >= c.at && beat < c.at + c.long);

/** The one whose start is closest to a beat, and the earlier one if it's halfway. */
export const nearestBox = <C extends Cell>(cells: readonly C[], beat: number) => cells.reduce<C | undefined>((best, c) => (!best || Math.abs(c.at - beat) < Math.abs(best.at - beat) - 1e-4 ? c : best), undefined);

/** The hits of a box: those of a row's that are nearest to it, in the repeat the box is in or the ones on both sides of it.
 *  A repeat that isn't on screen, between `left` and `right`, or in the clip, doesn't count. */
export function hitsOf(row: readonly Note[], box: Cell, cells: readonly Cell[], loop: Loop, until: number, [left, right]: readonly [number, number]) {
  const origin = box.at - inLoop(box.at, loop), low = Math.max(loop.from, left), high = Math.min(until, right);
  return row.filter((n) => [-1, 0, 1].some((k) => {
    const start = origin + k * loop.every, beat = start + n.at;
    return start < high && start + loop.every > low && beat >= loop.from - 1e-4 && beat < until - 1e-4 && nearestBox(cells, beat)?.at === box.at;
  }));
}

/** A new hit at a box's start. */
export const newHit = (box: Cell, loop: Loop, pitch: number, loud: number): Note => ({ at: inLoop(near(box.at), loop), long: near(Math.min(LONGEST, box.long)), pitch, loud });
