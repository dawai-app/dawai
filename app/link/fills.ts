// Stutter fills: how they're read from a Stutter's two curves, and what a person does to them, as requests to dawai. A fill is
// ordinary automation of the song's: `hold` says when the Stutter holds, and `slice` how long each repeat is, in beats.
import { RATES, type Fill, type FillActs } from "../views/model.ts";
import { near } from "../views/snap.ts";
import { curly, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Holding, Ref, Step } from "./messages.ts";

const TICK = 1 / 960; // beats

/** A point of one of the two curves. */
export interface At<T> { at: number; value: T }

/** What a curve says at a moment: the last point by then, or before the first, the first. `stored`: with no curve. */
const valueAt = <T>(points: readonly At<T>[], at: number, stored: T) => (points.findLast((p) => p.at <= at) ?? points[0])?.value ?? stored;

/** The row a slice is on: the nearest, going by halves. */
const rowOf = (slice: number) => RATES.reduce<number>((best, r, i) => (Math.abs(Math.log2(slice / r.beats)) < Math.abs(Math.log2(slice / RATES[best]!.beats)) ? i : best), 0) as Fill["rate"];

/** The fills that the two curves come to, up to `end`. `hold` and `slice`: in order of time. `says`: how a slice that's on no
 *  row of its own is written. */
export function fillsOf(hold: readonly At<boolean>[], slice: readonly At<number>[], stored: { hold: boolean; slice: number }, end: number, says: (slice: number) => string): Fill[] {
  const moments = [...new Set([0, ...hold.map((p) => p.at), ...slice.map((p) => p.at)])].filter((at) => at < end).sort((a, b) => a - b);
  const out: (Fill & { slice: number })[] = [];
  let gap = Infinity; // since the last fill ended
  moments.forEach((from, i) => {
    const beats = (moments[i + 1] ?? end) - from, last = out.at(-1);
    if (!valueAt(hold, from, stored.hold)) { gap = beats + (gap === Infinity ? 0 : gap); return; }
    const long = valueAt(slice, from, stored.slice);
    // Let go for one tick, the two look as if they touch, and the second grabs again. Each keeps its own length, as what's
    // asked of one must not reach into that tick.
    const fresh = !!last && gap > 0 && gap < 1.5 * TICK;
    if (last && gap === 0 && last.slice === long) last.beats = near(last.beats + beats);
    else {
      const rate = rowOf(long);
      out.push({ from, beats: near(beats), rate, slice: long, ...(fresh && { fresh: true as const }), ...(Math.abs(long - RATES[rate]!.beats) > 1e-6 && { says: says(long) }) });
    }
    gap = 0;
  });
  return out.map(({ slice: _, ...f }) => f);
}

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice }

export function fillActs({ dawai, change, tell, notice }: With): FillActs {
  const trackName = (id: string) => dawai.song.is(id as Ref, "track")?.name ?? "the track";
  /** The tracks whose first fill is asked for and not answered: it's the one that adds the Stutter. */
  const adding = new Set<string>();
  const does = async (track: string, steps: Step[]) => {
    const had = dawai.stutter(track), first = !had && !adding.has(track);
    if (first) adding.add(track);
    const o = await change(steps);
    if (first) adding.delete(track);
    if (o.is !== "done") return tell(o, { name: "The stutter", done: "changed", doing: "changing" });
    const name = had?.name ?? "Stutter";
    if (first) notice("line", curly(`Added a Stutter to ${trackName(track)}.`), o.number);
    else if (o.outcome?.automated?.length) notice("line", `${name}: Hold and ${name}: Slice now follow the stutters for the whole song.`, o.number);
  };
  /** What says which fill, to dawai. None: the Stutter has gone meanwhile. */
  const held = (track: string, f: Pick<Fill, "from" | "beats">): Holding | undefined => {
    const at = dawai.stutter(track);
    return at && { node: at.node, switch: "hold", with: ["slice"], from: f.from, until: f.from + f.beats };
  };
  const hold = (track: string, from: number, until: number, rate: Fill["rate"]): Step => {
    const at = dawai.stutter(track);
    return { do: "hold_switch", in: track as Ref, ...(at && { node: at.node }), is: "stutter", name: "Stutter", switch: "hold", with: { slice: RATES[rate]!.beats }, from, until };
  };
  return {
    putFill: (track, f) => does(track, [hold(track, f.from, f.from + f.beats, f.rate)]),
    changeFill: async (track, was, now) => {
      const of = held(track, was);
      if (!of) return;
      const steps: Step[] = [], until = now.from + now.beats;
      const moved = Math.abs(now.from - was.from) > TICK / 2, longer = Math.abs(now.beats - was.beats) > TICK / 2;
      // Moved to a row with longer slices it's both, and in that order: a resize can't reach where nothing was held.
      if (moved && now.rate !== was.rate) {
        steps.push({ do: "move_held", ...of, to: now.from });
        if (longer) steps.push({ do: "resize_held", ...of, from: now.from, until: now.from + was.beats, to: { from: now.from, until } });
      } else if (longer) steps.push({ do: "resize_held", ...of, to: { from: now.from, until } });
      else if (moved) steps.push({ do: "move_held", ...of, to: now.from });
      if (now.rate !== was.rate) steps.push(hold(track, now.from, until, now.rate));
      if (steps.length) await does(track, steps);
    },
    cutFill: async (track, at) => {
      const node = dawai.stutter(track)?.node;
      if (node) await does(track, [{ do: "cut_held", node, switch: "hold", at }]);
    },
    removeFill: async (track, f) => {
      const of = held(track, f);
      if (of) await does(track, [{ do: "let_go", ...of }]);
    },
  };
}
