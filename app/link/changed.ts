// Who just changed each track, for the mark after its name. It shows once the change is heard, and until 4 bars have been
// played since: by the running clock, so a pause doesn't count and going round does.
import type { Waiting } from "./messages.ts";
import type { Edit, Id, Past } from "./records.ts";

const BARS = 4, MOST = 200;

/** A change that this window was there for. `heard`: how much had been played in all when it landed, and when its mark goes.
 *  Without it, it still waits. */
export interface Lately { change: Edit | Past; together?: string; tracks: readonly Id[]; heard?: { at: number; until: number } }

/** What was done lately, once dawai has said what's waiting. `bar`: how long the one that plays is, in quarter notes. `more`:
 *  one more change. dawai says that it's waiting before it says what it is, so one that isn't has landed. */
export function heard(all: readonly Lately[], waiting: readonly Waiting[], you: string, running: number, bar: number, more?: Omit<Lately, "heard">): readonly Lately[] {
  // Your own shows nothing, but an undo of yours takes a mark away.
  const next: readonly Lately[] = more && (more.change.who !== you || more.change.undoes.length) ? [...all, more] : all;
  // Only from the front: what's later may undo what's still here.
  const old = next === all ? 0 : next.findIndex((l) => !l.heard || l.heard.until > running), waits = new Set(waiting.map((w) => w.number));
  if (next === all && all.every((l) => l.heard || waits.has(l.change.edit))) return all;
  return next.slice(Math.max(old, next.length - MOST)).map((l) => (l.heard || waits.has(l.change.edit) ? l : { ...l, heard: { at: running, until: running + BARS * bar } }));
}

/** By track, the last change to it that's still marked. An undone one isn't, unless that was undone too, and an undo itself
 *  never is. */
export function justChanged(all: readonly Lately[], you: string, running: number): ReadonlyMap<string, Lately> {
  const undone = new Set<number>(), marks = new Map<string, Lately>();
  for (const l of all.toReversed()) {
    const { change: { edit, undoes, who }, heard: h, tracks } = l;
    if (undone.has(edit)) continue;
    undoes.forEach((n) => undone.add(n));
    if (undoes.length || who === you || !h || running >= h.until) continue;
    // One that waited for long can land after a newer one.
    for (const t of tracks) if ((marks.get(t)?.heard!.at ?? -Infinity) < h.at) marks.set(t, l);
  }
  return marks;
}
