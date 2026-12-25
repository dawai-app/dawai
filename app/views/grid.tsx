// The Grid: what things snap to. It's one choice for every view, kept by the window.
import { Actions, type MenuItem } from "../look/index.ts";
import { useSeen, type Stretch } from "./timeline.ts";

export interface Grid { by: number | "zoom" | "bar" | "off"; triplets: boolean } // a number: a step's length in beats
/** The Grid, for a part that can change it. */
export interface Snap { grid: Grid; onGrid: (grid: Grid) => void }

const STEPS = [["1/2", 2], ["1/4", 1], ["1/8", 0.5], ["1/16", 0.25], ["1/32", 0.125]] as const;
const NARROWEST = 12; // pixels, when it follows the zoom, and then never finer than 1/16

/** What's in use when a beat is that many pixels wide. */
function inUse({ by }: Grid, beat: number): number | "bar" | "off" {
  if (by !== "zoom") return by;
  return STEPS.findLast(([, long]) => long >= 0.25 && long * beat >= NARROWEST)?.[1] ?? "bar";
}

/** How long a step is, in beats, or "bar", or 0 when it's off. */
export function stepOf(grid: Grid, beat: number): number | "bar" {
  const by = inUse(grid, beat);
  return by === "bar" ? by : by === "off" ? 0 : grid.triplets ? (by * 2) / 3 : by;
}

const still = (grid: Grid): Grid => (grid.by === "zoom" ? { ...grid, by: 0.25 } : grid);

/** How long a drum track's boxes are, in beats, "bar", or 0 for none. They follow the Grid, but while that follows the zoom
 *  they stay sixteenths, or triplets of those. */
export const boxOf = (grid: Grid) => stepOf(still(grid), 0);

/** "1/16", "1/8 T" with triplets, "1 bar" or "off". */
export function stepName(grid: Grid, beat: number) {
  const by = inUse(grid, beat);
  return by === "bar" ? "1 bar" : by === "off" ? by : STEPS.find(([, long]) => long === by)![0] + (grid.triplets ? " T" : "");
}

/** What the menu says is in use, such as "1/16". `boxes`: for a drum track, how long its boxes are. */
export const inWords = (grid: Grid, beat: number, boxes?: boolean) => stepName(boxes ? still(grid) : grid, beat);

/** `boxes`: it says how long a drum track's boxes are. */
export function GridMenu({ grid, onGrid, line, boxes }: Snap & { line: Stretch; boxes?: boolean }) {
  const name = useSeen(line, () => inWords(grid, line.beat, boxes));
  const item = (label: string, by: Grid["by"]): MenuItem => ({ name: label, ticked: grid.by === by, onPress: () => onGrid({ ...grid, by }) });
  return <Actions small button={`Grid: ${name}`} label="Grid" items={[item("Follow the zoom", "zoom"), item("1 bar", "bar"), ...STEPS.map(([label, long]) => item(label, long)), item("Off", "off"),
    { name: "Triplets", heading: "And", ticked: grid.triplets, onPress: () => onGrid({ ...grid, triplets: !grid.triplets }) }]} />;
}
