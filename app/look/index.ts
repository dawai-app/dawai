// dawai's look and shared controls. Import from here. See ../AGENTS.md.
import "@fontsource-variable/archivo/wdth.css";
import "./look.css";
import "./by-keys.ts";
import { cssVariables } from "./tokens.ts";

if (!document.getElementById("look")) {
  const style = document.createElement("style");
  style.id = "look";
  style.textContent = cssVariables();
  document.head.prepend(style);
}

export { AboutBar } from "./bar.tsx";
export * from "./clock.ts";
export * from "./controls/arrows.ts";
export * from "./controls/basic.tsx";
export * from "./controls/board.tsx";
export * from "./controls/grips.tsx";
export * from "./controls/icons.tsx";
export * from "./controls/dials.tsx";
export * from "./controls/lists.tsx";
export * from "./controls/music.tsx";
export * from "./falls.ts";
export * from "./fit.ts";
export * from "./controls/people.tsx";
export * from "./controls/round.tsx";
export * from "./controls/shape.tsx";
export * from "./controls/wire.tsx";
export * from "./dial.ts";
export * from "./draw.tsx";
export * from "./grid.ts";
export { hinted, hintOn } from "./hinted.ts";
export * from "./keys.ts";
export { heard } from "./heard.ts";
export { type Run } from "./many.ts";
export * from "./places.ts";
export { Several, SeveralIn, SELECTED_SAID, useListening, useSelectable, useSeveral, type Selected } from "./several.ts";
export * from "./tokens.ts";
export * from "./who.tsx";
