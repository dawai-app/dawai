// A mark that stands still at bar 9 of every track, and one that goes with the playhead. How tall that one is changes by itself.
import { colours } from "../../../look/index.ts";
import { startOf } from "../../../views/bars.ts";
import { over } from "../../../views/slot.ts";

/** Kept outside React, as a meter is. The test that nothing gets stuck changes it. */
const nudged = () => (window as { nudged?: number }).nudged ?? 0;

export default over({
  order: 50,
  name: "Example marks",
  still: {
    when: ({ song }) => [startOf(song, 9)],
    draw: (c, _w, h, { song, line }) => {
      c.fillStyle = colours.ink;
      c.fillRect(line.x(startOf(song, 9)), 0, 4, h);
    },
  },
  moves: () => [nudged()],
  moving: (c, _w, h, { line, now }) => {
    c.fillStyle = colours.dim;
    c.fillRect(line.x(now.beat()) + 6, h - 10 - nudged(), 6, 6 + nudged());
  },
});
