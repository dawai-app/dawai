// A mark that stands still at bar 9 of every track, and one that goes with the playhead.
import { colours } from "../../../look/index.ts";
import { startOf } from "../../../views/bars.ts";
import { over } from "../../../views/slot.ts";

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
  moving: (c, _w, h, { line, now }) => {
    c.fillStyle = colours.dim;
    c.fillRect(line.x(now.beat()) + 6, h - 10, 6, 6);
  },
});
