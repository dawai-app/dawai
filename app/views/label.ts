// Dark words on red over a track's lane: something there went wrong.
import { colours, letters } from "../look/index.ts";

const HIGH = 18, PAD = 6; // pixels: the red, and what's beside the words

/** `top`: of the red. From `left`, in as many pixels as there's `room` for, or up to `right`. When the words don't fit whole,
 *  "!" stands for them, and where that doesn't fit, plain red. A thin dark edge keeps it apart from a bright clip. */
export function drawWrong(c: CanvasRenderingContext2D, words: string, top: number, at: { left: number; room: number } | { right: number }) {
  c.font = `${letters.strong} 12px ${letters.font}`;
  const room = "room" in at ? at.room : Infinity, whole = c.measureText(words).width + 2 * PAD;
  const says = whole <= room ? words : HIGH <= room ? "!" : "", wide = says === words ? whole : Math.min(HIGH, room), left = "left" in at ? at.left : at.right - wide;
  c.fillStyle = colours.dark;
  c.fillRect(left - 1, top - 1, wide + 2, HIGH + 2);
  c.fillStyle = colours.alarm;
  c.fillRect(left, top, wide, HIGH);
  c.fillStyle = colours.dark;
  c.fillText(says, left + (wide - c.measureText(says).width) / 2, top + 13);
}
