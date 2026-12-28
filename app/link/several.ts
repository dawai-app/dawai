// What moves with one of several selected settings while a hand turns it: plan/look.md, "Several at once". Levels and sends
// move by the same number of dB, pans and knobs by the same share of their travel, each from where it stood when the drag began.
import type { SettingInfo } from "./messages.ts";
import type { Id } from "./records.ts";
import { asNumber, atPlace, place } from "./units.ts";

/** A setting, and where it stood when the drag began, in its own unit. */
export interface Stood { set: Id; field: string; s: SettingInfo; stood: number }

/** The most that one turn can move. */
export const MOST_TURNED = 64;

/** Steps, switches and choices aren't moved along, and move nothing along. */
export const slides = (s: SettingInfo) => !["count", "pitch", "choice", "switch", "sample", "text"].includes(s.unit);

const off = ({ s, stood }: Stood) => s.unit === "level" && stood <= (s.low ?? 0);
const within = (x: number, low: number, high: number) => Math.max(low, Math.min(high, x));
/** Six digits, as songs keep. */
const kept = (x: number) => Number(x.toPrecision(6)) + 0;

/** Where the others are now that the one in the hand is at `to`. `byDb`: they're levels or sends. A level that was off stays
 *  off, and if the one in the hand was off, it moves alone: otherwise they'd jump up by tens of dB. */
export function alongWith(lead: Stood, others: readonly Stood[], to: number, byDb: boolean): { set: Id; field: string; now: number }[] {
  if (off(lead)) return [];
  const by = byDb ? to - lead.stood : place(lead.s, to) - place(lead.s, lead.stood);
  return others.filter((o) => !off(o)).map((o) => {
    const { set, field, s, stood } = o;
    // Back where it began, exactly: the way over the scale is rounded.
    const now = Math.abs(by) < 1e-9 ? stood : byDb ? kept(within(stood + by, s.low ?? 0, s.high ?? 0)) : (asNumber(s, atPlace(s, within(place(s, stood) + by, 0, 1))) ?? stood);
    return { set, field, now };
  });
}
