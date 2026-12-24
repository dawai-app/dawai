// What changes a clip's notes. They come from the tools' own descriptions with #165. Until then they do nothing.
import { notYet } from "../model.ts";
import { tools } from "../slot.ts";

const NAMES = ["Swing", "Humanise", "Octave up", "Octave down", "Reverse", "Snap to grid"];

export default tools({
  order: 10,
  name: "Note tools",
  buttons: ({ track, act }) => NAMES.filter((name) => !track.rows || !name.startsWith("Octave")).map((name) => ({ id: name, name, cannot: notYet(act, "tools") })),
});
