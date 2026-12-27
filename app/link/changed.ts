// Who just changed each track, for the mark after its name, and each setting, for the one on its knob. It shows once the change is heard, and until 4 bars have been
// played since: by the running clock, so a pause doesn't count and going round does.
import type { Waiting } from "./messages.ts";
import type { Edit, Id, Past } from "./records.ts";

const BARS = 4, MOST = 200;

/** A change that this window was there for. `heard`: how much had been played in all when it landed, and when its mark goes.
 *  Without it, it still waits. */
export interface Lately { change: Edit | Past; together?: string; tracks: readonly Id[]; sets?: readonly string[]; heard?: { at: number; until: number } }

/** The settings that a change gave a value, such as "n21 cutoff". Not those of a box that it made, or put another in the
 *  place of: that's a new sound, not a turned knob. */
function setIn(did: Edit["did"] = []): string[] {
  const fresh = new Set(did.flatMap((f) => ("made" in f ? [f.made.id as string] : "set" in f && f.field === "is" ? [f.set as string] : [])));
  return did.flatMap((f) => ("set" in f && f.field.startsWith("set.") && !fresh.has(f.set) ? [`${f.set} ${f.field.slice("set.".length)}`] : []));
}

/** The clips that a change is about, also through what's in them. `get`: what the song has of an id, before or after. */
export function clipsIn(did: Edit["did"], get: (id: Id) => { kind: string; in?: unknown } | undefined): Id[] {
  const made = new Map(did.flatMap((f) => ("made" in f ? [[f.made.id, f.made] as const] : "gone" in f ? [[f.gone.id, f.gone] as const] : []))) as ReadonlyMap<Id, { kind: string; in?: unknown }>;
  const found = new Set<Id>();
  for (const f of did) {
    let id: unknown = "made" in f ? f.made.id : "gone" in f ? f.gone.id : f.set;
    for (let deep = 0; deep < 3 && typeof id === "string"; deep++) {
      const thing = made.get(id as Id) ?? get(id as Id);
      if (thing?.kind === "clip") found.add(id as Id);
      id = thing && ["note", "curve", "point"].includes(thing.kind) ? thing.in : undefined;
    }
  }
  return [...found];
}

/** What was done lately, once dawai has said what's waiting. `bar`: how long the one that plays is, in quarter notes. `more`:
 *  one more change. dawai says that it's waiting before it says what it is, so one that isn't has landed. */
export function heard(all: readonly Lately[], waiting: readonly Waiting[], you: string, running: number, bar: number, more?: Omit<Lately, "heard">): readonly Lately[] {
  // Your own shows nothing. It's kept if it's an undo, which takes a mark away, or if it sets what someone else did: that takes
  // the mark off the knob.
  let next = all;
  if (more) {
    const { who, undoes, group } = more.change, sets = setIn(more.change.did), last = all.at(-1);
    if (who !== you || undoes.length || sets.some((s) => all.some((l) => l.change.who !== you && l.sets?.includes(s)))) {
      // A drag of yours is many changes with one undo, so only its newest is kept.
      const again = who === you && !undoes.length && group && last?.change.who === you && !last.change.undoes.length && last.change.group?.first === group.first && String(last.sets) === String(sets);
      next = [...(again ? all.slice(0, -1) : all), { ...more, sets }];
    }
  }
  // Only from the front: what's later may undo what's still here.
  const old = next === all ? 0 : next.findIndex((l) => !l.heard || l.heard.until > running), waits = new Set(waiting.map((w) => w.number));
  if (next === all && all.every((l) => l.heard || waits.has(l.change.edit))) return all;
  return next.slice(Math.max(old, next.length - MOST)).map((l) => (l.heard || waits.has(l.change.edit) ? l : { ...l, heard: { at: running, until: running + BARS * bar } }));
}

/** By track, or by setting, the last change to it that's still marked. An undone one isn't, unless that was undone too, and an
 *  undo itself never is. Your own has no mark. Once it's heard, it also takes a setting's mark off what was done before it, also
 *  what lands later: that value won't come. A track's mark stays. */
export function justChanged(all: readonly Lately[], you: string, running: number, by: "tracks" | "sets" = "tracks"): ReadonlyMap<string, Lately> {
  const undone = new Set<number>(), yours = new Set<string>(), marks = new Map<string, Lately>();
  for (const l of all.toReversed()) {
    const { change: { edit, undoes, who }, heard: h } = l;
    if (undone.has(edit)) continue;
    undoes.forEach((n) => undone.add(n));
    if (undoes.length || !h) continue;
    if (who === you) {
      if (by === "sets") l.sets?.forEach((s) => yours.add(s));
      continue;
    }
    if (running >= h.until) continue;
    // One that waited for long can land after a newer one.
    for (const t of l[by] ?? []) if (!yours.has(t) && (marks.get(t)?.heard!.at ?? -Infinity) < h.at) marks.set(t, l);
  }
  return marks;
}
