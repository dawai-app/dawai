// How far a compressor, limiter or gate turns the sound down: in its panel, and in words for the bar at the bottom. Its picture
// in the graph has the same as a bar, see graph/picture.tsx.
import { EMPTY, failed, falls, Reading, type Shown } from "../look/index.ts";
import type { Node, TurnsDown } from "./model.ts";

/** Switched off, by the person or after a fault: it turns nothing down. */
export const isOff = (node: Node) => !!node.off || failed(node.state);

/** A compressor and a limiter show the most since the last message, and at rest that's nothing. */
const most = (t: TurnsDown) => t.at()?.[1] ?? 0;
/** A gate shows the least it was shut, so one that opened for a short hit is seen open. At rest it's shut. */
const shut = (t: TurnsDown) => t.at()?.[0] ?? 100;

/** What each compressor's and limiter's number has fallen to, by its id: one for its panel, its picture and its name. */
const fallen = new Map<string, Shown>();
/** `most`, up at once and down as slowly as a meter's bar, so that it can be read. */
function falling(node: Node) {
  const t = node.turnsDown!, now = falls(fallen.get(node.id) ?? EMPTY, most(t) / t.high, performance.now());
  fallen.set(node.id, now);
  return now.bar * t.high;
}

/** For a meter, 0 to 1. */
export function shareOf(node: Node) {
  const t = node.turnsDown!;
  return t.id === "shut" ? shut(t) / 100 : falling(node) / t.high;
}
/** "Open", "Closed" or "−2.1 dB". */
function wordsOf(node: Node) {
  const t = node.turnsDown!;
  if (t.id === "shut") return shut(t) < 50 ? "Open" : "Closed";
  const dB = falling(node);
  return dB < 0.05 ? "0 dB" : `−${dB.toFixed(1)} dB`;
}

/** What a device's name says in the bar at the bottom, if it's one of these and it's on. */
export function boxReading(node: Node): { reading?: { of: string; says: () => string } } {
  const t = node.turnsDown;
  return !t || isOff(node) ? {} : { reading: { of: node.id, says: () => (t.id === "shut" ? wordsOf(node) : `Gain reduction ${wordsOf(node)}`) } };
}

/** Above the knobs in a device's panel. */
export function TurnsDownMeter({ node }: { node: Node }) {
  const t = node.turnsDown!, off = isOff(node), name = t.id === "shut" ? "Gate" : "Gain reduction";
  return (
    <div className="turns-down-meter" data-watch={off ? undefined : node.id}>
      {off ? <Reading name={name} text="Off" bare /> : <Reading name={name} says={() => wordsOf(node)} meter={() => shareOf(node)} from="right" />}
    </div>
  );
}
