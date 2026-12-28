// A device's own panel, above the knobs that are made from its description. One file in app/panels/ by the device's id.
import type { ComponentType } from "react";
import type { Node } from "./model.ts";

export interface PanelPart {
  colour: number; // the track's
  node: Node;
  /** As a knob does: `setting` by its place in `node.settings`, and `at` 0 to 1. `exact`: the value itself, when it was typed. */
  turn: (setting: number, at: number, exact?: number) => void;
  /** What's turned inside is one change. While a hand is down it's heard as it moves. */
  together: (turns: () => void) => void;
  /** As Delete on a knob: what's turned inside goes back to where it started, unless that's suddenly loud. */
  reset: (turns: () => void) => void;
}
export const panels: Record<string, ComponentType<PanelPart>> = Object.fromEntries(
  Object.entries(import.meta.glob<ComponentType<PanelPart>>("../panels/*.tsx", { eager: true, import: "default" })).map(([path, what]) => [path.replace(/^.*\/|\.tsx$/g, ""), what]),
);
