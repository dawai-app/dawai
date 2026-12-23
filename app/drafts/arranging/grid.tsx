// What the mock-ups snap to. The Grid menu is the real one, in views/grid.tsx.
import { barAt, type Bar } from "./song.ts";

const near = (n: number) => Math.round(n * 960) / 960;
export const stepLong = (s: number | "bar", bars: Bar[], at: number) => (s === "bar" ? barAt(bars, at).long : s || 0.25);

/** The nearest line of the grid. Counted from each bar's start, so a short bar starts the next one afresh. */
export function snapTo(b: number, s: number | "bar", bars: Bar[], down = false): number {
  const bar = barAt(bars, Math.max(0, b));
  if (s === 0) return Math.max(0, near(b));
  if (s === "bar") return down || b - bar.at < bar.long / 2 ? bar.at : bar.at + bar.long;
  return Math.max(0, near(Math.min(bar.at + bar.long, bar.at + (down ? Math.floor((b - bar.at) / s + 1e-6) : Math.round((b - bar.at) / s)) * s)));
}
