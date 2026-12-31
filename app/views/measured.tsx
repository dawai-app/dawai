// What a device measures of the sound, as dawai says it: how far a compressor, limiter or gate turns it down, and how far
// a Drive bends it. Here for its panel, and in words for the bar at the bottom. Its picture in the graph has the same as a
// bar, see graph/picture.tsx.
import { EMPTY, failed, falls, Reading, type Shown } from "../look/index.ts";
import type { Measured, Node } from "./model.ts";

/** Switched off, by the person or after a fault: it measures nothing. */
export const isOff = (node: Node) => !!node.off || failed(node.state);

/** All but a gate show the most since the last message, and at rest that's nothing. */
const most = (m: Measured) => m.at()?.[1] ?? 0;
/** A gate shows the least it was shut, so one that opened for a short hit is seen open. At rest it's shut. */
const shut = (m: Measured) => m.at()?.[0] ?? 100;

/** How much of a bar a share of the whole fills. A Drive's takes the square root: a sound that's cut quite square is
 *  only bent about 43 %, and most are bent far less. */
const length = (m: Measured, share: number) => (m.id === "distortion" ? Math.sqrt(share) : share);

/** The length each bar has fallen to, by the device's id: one for its panel, its picture and its name. */
const fallen = new Map<string, Shown>();
/** The bar's length for `most`, up at once and down as slowly as a meter's, so that it can be read. */
function falling(node: Node) {
  const m = node.measured!, now = falls(fallen.get(node.id) ?? EMPTY, length(m, most(m) / m.high), performance.now());
  fallen.set(node.id, now);
  return now.bar;
}

/** For a meter, 0 to 1. */
export function shareOf(node: Node) {
  const m = node.measured!;
  return m.id === "shut" ? shut(m) / 100 : falling(node);
}
/** "Open", "Closed", "−2.1 dB" or "18 %". */
function wordsOf(node: Node) {
  const m = node.measured!;
  if (m.id === "shut") return shut(m) < 50 ? "Open" : "Closed";
  // The number stays the true one: what a Drive's length has fallen to is turned back.
  if (m.id === "distortion") return `${Math.round(falling(node) ** 2 * m.high)} %`;
  const dB = falling(node) * m.high;
  return dB < 0.05 ? "0 dB" : `−${dB.toFixed(1)} dB`;
}

const NAMES: Record<Measured["id"], string> = { turned_down: "Gain reduction", shut: "Gate", distortion: "Distortion" };

/** What a device's name says in the bar at the bottom, if it's one of these and it's on. A gate's says only how it is. */
export function boxReading(node: Node): { reading?: { of: string; says: () => string } } {
  const m = node.measured;
  return !m || isOff(node) ? {} : { reading: { of: node.id, says: () => (m.id === "shut" ? wordsOf(node) : `${NAMES[m.id]} ${wordsOf(node)}`) } };
}

/** Above the knobs in a device's panel. What's taken away comes from the right, and what's added from the left. */
export function DeviceMeter({ node }: { node: Node }) {
  const { id } = node.measured!, off = isOff(node);
  return (
    <div className="measured-meter" data-watch={off ? undefined : node.id}>
      {off ? <Reading name={NAMES[id]} text="Off" bare /> : <Reading name={NAMES[id]} says={() => wordsOf(node)} meter={() => shareOf(node)} from={id === "distortion" ? "left" : "right"} />}
    </div>
  );
}
