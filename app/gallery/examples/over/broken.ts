// With `examples=broken` it fails halfway, after leaving a clip and a colour behind on the canvas.
import { over } from "../../../views/slot.ts";

const fail = (c: CanvasRenderingContext2D) => {
  c.save();
  c.beginPath();
  c.rect(0, 0, 1, 1);
  c.clip();
  c.save();
  c.globalAlpha = 0.1;
  c.translate(500, 0);
  throw new Error("this drawing always fails");
};

// Before the others, so whatever it spoils would show.
export default over({ order: 1, name: "Broken", for: (t) => t.id === "kick" && new URLSearchParams(location.search).get("examples") === "broken", still: { when: () => [], draw: fail }, moving: fail });
