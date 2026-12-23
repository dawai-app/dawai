// Dark words on red over a track's lane: something there went wrong.
import { colours, letters } from "../look/index.ts";

/** `right` and `foot`: where its right and lower edges go. It's 16 pixels high. */
export function drawWrong(c: CanvasRenderingContext2D, words: string, right: number, foot: number) {
  c.font = `${letters.strong} 12px ${letters.font}`;
  const wide = c.measureText(words).width + 10;
  c.fillStyle = colours.alarm;
  c.fillRect(right - wide, foot - 16, wide, 16);
  c.fillStyle = colours.dark;
  c.fillText(words, right - wide + 5, foot - 4);
}
