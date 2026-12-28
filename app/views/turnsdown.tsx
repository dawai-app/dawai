// How far a compressor, limiter or gate turns the sound down: in its panel, and in words for the bar at the bottom. Its picture
// in the graph has the same as a bar, see graph/picture.tsx.
import { failed, Reading } from "../look/index.ts";
import type { Node, TurnsDown } from "./model.ts";

/** Switched off, by the person or after a fault: it turns nothing down. */
export const isOff = (node: Node) => !!node.off || failed(node.state);

/** A compressor and a limiter show the most since the last message, and at rest that's nothing. */
const most = (t: TurnsDown) => t.at()?.[1] ?? 0;
/** A gate shows the least it was shut, so one that opened for a short hit is seen open. At rest it's shut. */
const shut = (t: TurnsDown) => t.at()?.[0] ?? 100;

/** For a meter, 0 to 1. */
export const shareOf = (t: TurnsDown) => (t.id === "shut" ? shut(t) / 100 : most(t) / t.high);
/** "Open", "Closed" or "−2.1 dB". */
export const wordsOf = (t: TurnsDown) => (t.id === "shut" ? (shut(t) < 50 ? "Open" : "Closed") : most(t) < 0.05 ? "0 dB" : `−${most(t).toFixed(1)} dB`);

/** What a device's name says in the bar at the bottom, if it's one of these and it's on. */
export function boxReading(node: Node): { reading?: { of: string; says: () => string } } {
  const t = node.turnsDown;
  return !t || isOff(node) ? {} : { reading: { of: node.id, says: () => (t.id === "shut" ? wordsOf(t) : `Gain reduction ${wordsOf(t)}`) } };
}

/** Above the knobs in a device's panel. */
export function TurnsDownMeter({ node }: { node: Node }) {
  const t = node.turnsDown!, off = isOff(node), name = t.id === "shut" ? "Gate" : "Gain reduction";
  return (
    <div className="turns-down-meter" data-watch={off ? undefined : node.id}>
      {off ? <Reading name={name} text="Off" bare /> : <Reading name={name} says={() => wordsOf(t)} meter={() => shareOf(t)} from="right" />}
    </div>
  );
}
