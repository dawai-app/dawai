// What the Measurements panel keeps of earlier measurements, and which of them "was" comes from. Nothing here draws.
import type { Measuring } from "../link/messages.ts";
import type { Measurements } from "./model.ts";

export type Done = Extract<Measuring, { how: "done" }>;
type What = Measuring["what"];
type ByWhat = Partial<Record<What, Done>>;

/** `what`: chosen in the menu. `latest`: the newest of each that has ended well, `before`: the one before that, and
 *  `pinned`: the one kept with "Compare with this". `last`: the newest of either. All of one song, `of`. */
export interface MeasureState { what: What; of?: string; songAt?: { measuring: number; at: number }; last?: Done; latest: ByWhat; before: ByWhat; pinned: ByWhat; closed?: number }
export const NOTHING_MEASURED: MeasureState = { what: "song", latest: {}, before: {}, pinned: {} };

/** With what dawai says now. The same object if that's nothing new. `songAt`: when this window got the newest of the whole
 *  song. dawai sends no time, so one that was there when the window first heard of the song has none. */
export function kept(was: MeasureState, says: Measurements | undefined): MeasureState {
  if (!says) return was;
  const state = was.of === says.of ? was : { ...NOTHING_MEASURED, what: was.what, of: says.of };
  const now = says.now;
  if (now?.how !== "done") return state;
  const had = state.latest[now.what];
  // The same one again, such as after the connection was away.
  if (had?.measuring === now.measuring) return state.last?.measuring === now.measuring ? state : { ...state, last: had };
  return { ...state, ...(now.what === "song" && was.of === says.of && { songAt: { measuring: now.measuring, at: Date.now() } }), last: now, latest: { ...state.latest, [now.what]: now }, before: had ? { ...state.before, [now.what]: had } : state.before };
}

/** What "was" comes from, beside these numbers: never a measurement of the other length. */
export function was({ before, pinned }: MeasureState, done: Done): Done | undefined {
  const pin = pinned[done.what];
  return pin && pin.measuring !== done.measuring ? pin : before[done.what];
}
