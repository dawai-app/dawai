// The play marker: where Play begins (dawai keeps it). A small pale flag at the foot of the bar numbers, with a thin dim
// line down the tracks. It's a flag because a triangle is an agent.
import { colours, type Area } from "../look/index.ts";
import type { Stretch } from "./timeline.ts";

export const MARKER_HINT = "Play starts here.";
/** The flag, in pixels: how wide, and how far up from the foot it stands. */
const WIDE = 8, TALL = 9, BELOW = 4; // `BELOW`: of it, how much is under the ruler's strip

/** The playhead is somewhere else than where Play begins. */
export const awayFrom = (marker: number | undefined, beat: number) => marker !== undefined && Math.abs(beat - marker) > 0.001;

/** Whether the pointer, so many pixels from the ruler's left and above its foot, is on the flag. It stands a little below it. */
export const onFlag = (line: Stretch, marker: number | undefined, x: number, up: number) => {
  if (marker === undefined) return false;
  const from = x - line.x(marker);
  return from >= -3 && from <= WIDE + 2 && up >= -BELOW && up <= TALL - BELOW + 3;
};

export function drawMarkerFlag(c: CanvasRenderingContext2D, line: Stretch, h: number, marker: number | undefined) {
  if (marker === undefined) return;
  const x = Math.round(line.x(marker)), top = h - TALL;
  c.save();
  c.fillStyle = colours.ink;
  c.globalAlpha = 0.75;
  c.fillRect(x, top, 1, TALL);
  // Swallow-tailed.
  c.beginPath();
  c.moveTo(x, top);
  c.lineTo(x + WIDE, top);
  c.lineTo(x + WIDE - 3, top + 3);
  c.lineTo(x + WIDE, top + 6);
  c.lineTo(x, top + 6);
  c.fill();
  c.restore();
}

/** Down one track. Like the playhead, it passes behind the words. */
export function drawMarkerLine(c: CanvasRenderingContext2D, line: Stretch, h: number, marker: number | undefined, words: readonly Area[] = []) {
  if (marker === undefined) return;
  const x = Math.round(line.x(marker));
  const piece = (from: number, until: number) => { if (until > from) c.fillRect(x, from, 1, until - from); };
  c.save();
  c.fillStyle = colours.dim;
  c.globalAlpha = 0.7;
  let top = 0;
  for (const a of words.filter((a) => x + 1 > a.x && x < a.x + a.w).sort((a, b) => a.y - b.y)) {
    piece(top, Math.min(a.y, h));
    top = Math.max(top, a.y + a.h);
  }
  piece(top, h);
  c.restore();
}
