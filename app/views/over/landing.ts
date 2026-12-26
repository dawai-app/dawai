// Where changes to this track will land, and who asked: a dashed line, and their shape at its foot.
import { colours, drawWho, type Person } from "../../look/index.ts";
import { startOf } from "../bars.ts";
import { barAfter } from "../loop.ts";
import { landsAt, marked } from "../model.ts";
import { over, type LanePart } from "../slot.ts";

/** By the beat it lands on. Several in one place become a number. */
function landings({ song, track, now, line }: LanePart) {
  const [from, to] = line.view, all = new Map<number, Person[]>();
  for (const change of song.coming) {
    if (change.track !== track.id || change.when !== undefined || !marked(change)) continue; // nobody knows yet where, or it doesn't as things are
    const at = startOf(song, barAfter(song, now, Math.ceil(landsAt(change))));
    if (at >= from && at <= to) all.set(at, [...(all.get(at) ?? []), change.who]);
  }
  return all;
}

export default over({
  order: 20,
  name: "Flags",
  still: {
    when: (p) => [...landings(p).keys()],
    draw: (c, _w, h, p) => {
      c.strokeStyle = colours.ink;
      c.lineWidth = 1.5;
      c.setLineDash([3, 3]);
      for (const at of landings(p).keys()) {
        c.beginPath();
        c.moveTo(p.line.x(at), 0);
        c.lineTo(p.line.x(at), h);
        c.stroke();
      }
    },
  },
  // Over the label of a launched clip, which moves.
  moving: (c, w, h, p) => {
    for (const [at, who] of landings(p)) drawWho(c, who.length > 1 ? who.length : who[0]!, Math.max(9, Math.min(w - 9, p.line.x(at))), h - 9);
  },
});
