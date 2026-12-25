// What's playing instead of the timeline, from the playhead on.
import { colours, letters, trackPaint } from "../../look/index.ts";
import { clipIn, unheard } from "../model.ts";
import { over } from "../slot.ts";

export default over({
  order: 10,
  name: "The launched clip",
  for: (t) => t.launched !== undefined,
  moving: (c, w, h, { track: t, now, line }) => {
    const name = t.launched === "stopped" ? "Stopped" : `${clipIn(t, t.launched as number)?.name ?? ""}, from Clips`;
    c.font = `${letters.strong} 12px ${letters.font}`;
    const wide = c.measureText(name).width + 18, left = Math.min(Math.max(0, line.x(now.beat())) + 6, w - wide), silent = t.launched === "stopped" || !!unheard(t);
    c.fillStyle = silent ? colours.raised : trackPaint(t.colour).colour;
    c.beginPath();
    c.roundRect(left, h / 2 - 12, wide, 24, 3);
    c.fill();
    c.fillStyle = silent ? colours.ink : colours.dark;
    c.fillText(name, left + 9, h / 2 + 4);
  },
});
