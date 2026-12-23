// Drawing that can go wrong without spoiling what's drawn after it.
import { attempt } from "../look/clock.ts";

const MARK = 10.5; // a miter limit nobody would choose

/** Runs `draw`, and says whether it worked. Whatever it leaves behind on the canvas, such as a clip or a colour, is undone,
 *  also when it fails halfway through its own `save`s. `who` it's for: the same object each time. */
export function apart(c: CanvasRenderingContext2D, who: object, draw: () => void) {
  const was = c.miterLimit;
  c.miterLimit = MARK; // it's under the one we save, so coming back to it means everything since has been undone
  c.save();
  c.miterLimit = was;
  const worked = attempt(who, draw);
  for (let n = 0; c.miterLimit !== MARK && n < 1000; n++) c.restore();
  c.miterLimit = was;
  c.beginPath();
  return worked;
}
