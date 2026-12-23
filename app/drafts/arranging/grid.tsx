// The Grid: one choice for every view. What things snap to, and how wide a step is.
import { Actions, type MenuItem } from "../../look/index.ts";
import { GRIDS, barAt, type Bar } from "./song.ts";

export interface Grid { by: number | "auto" | "bar" | "off"; triplets: boolean }
const near = (n: number) => Math.round(n * 960) / 960;

/** A step in beats, "bar", or 0 for off. Following the zoom goes no finer than 1/16. `beat`: how wide one is, in pixels. */
export function stepOf(g: Grid, beat: number, least = 12): number | "bar" {
  const by = g.by === "auto" ? (GRIDS.findLast(([, n]) => n >= 0.25 && n * beat >= least)?.[1] ?? "bar") : g.by;
  return typeof by === "number" ? (g.triplets ? (by * 2) / 3 : by) : by === "off" ? 0 : "bar";
}
export const stepLong = (s: number | "bar", bars: Bar[], at: number) => (s === "bar" ? barAt(bars, at).long : s || 0.25);

/** The nearest line of the grid. Counted from each bar's start, so a short bar starts the next one afresh. */
export function snapTo(b: number, s: number | "bar", bars: Bar[], down = false): number {
  const bar = barAt(bars, Math.max(0, b));
  if (s === 0) return Math.max(0, near(b));
  if (s === "bar") return down || b - bar.at < bar.long / 2 ? bar.at : bar.at + bar.long;
  return Math.max(0, near(Math.min(bar.at + bar.long, bar.at + (down ? Math.floor((b - bar.at) / s + 1e-6) : Math.round((b - bar.at) / s)) * s)));
}

export function GridMenu({ grid, set, beat, least }: { grid: Grid; set: (g: Grid) => void; beat: number; least?: number }) {
  const s = stepOf(grid, beat, least), name = s === "bar" ? "1 bar" : s === 0 ? "off" : (GRIDS.find(([, n]) => Math.abs(n - (grid.triplets ? s * 1.5 : s)) < 0.001)?.[0] ?? "") + (grid.triplets ? " T" : "");
  const item = (label: string, by: Grid["by"]): MenuItem => ({ name: label, ticked: grid.by === by, onPress: () => set({ ...grid, by }) });
  return <Actions small button={`Grid: ${name}`} label="Grid" items={[item("Follow the zoom", "auto"), item("1 bar", "bar"), ...GRIDS.map(([n, v]) => item(n, v)), item("Off", "off"), { name: "Triplets", heading: "And", ticked: grid.triplets, onPress: () => set({ ...grid, triplets: !grid.triplets }) }]} />;
}
