// A track or a clip that's removed for later is heard until the removal lands, and so it stays in sight. dawai takes it out of the song
// at once, so the window keeps it, as it last drew it, beside the song and never in it: whatever asks for the song doesn't get
// a track that isn't there. Each is kept under its change's number, for as long as that one waits.
import type { Channel, Node, Placed, Track } from "../views/model.ts";
import type { Held, Of } from "./held.ts";
import type { Waiting } from "./messages.ts";
import type { Edit, Fact, Id } from "./records.ts";

/** The waiting changes that are still on their way: not those that are undone already, nor their undos while both wait. Nothing
 *  either of the two does has a mark or dashes. The undone thing isn't in the song, and what its undo brings back was heard all
 *  along. */
export function onTheirWay(waiting: readonly Waiting[]) {
  const undos = new Set(waiting.flatMap((w) => (w.undone_by ? [w.undone_by.number] : [])));
  return waiting.filter((w) => !w.undone_by && !undos.has(w.number));
}
/** The list as it is now, with what each line has made that's out of the song again: dawai no longer names that, and it tells the
 *  list before the change that removed it. Without this the window would take it for something that has been heard. */
export function withMade(now: readonly Waiting[], was: readonly Waiting[]): Waiting[] {
  return now.map((w) => {
    const gone = was.find((o) => o.number === w.number)?.makes?.filter((id) => !w.makes?.includes(id));
    return gone?.length ? { ...w, makes: [...(w.makes ?? []), ...gone] } : w;
  });
}
/** What's asked of this change, if it waits. Not of an undo when all that it undoes still waits too: that removes nothing anybody
 *  has heard. When part of a group has landed, its undo does. */
function askedFor(change: Edit, waiting: readonly Waiting[]) {
  const waits = (number: number) => waiting.some((w) => w.number === number);
  if (waiting.some((w) => w.undone_by?.number === change.edit) && change.undoes.every(waits)) return undefined;
  return waiting.find((w) => w.number === change.edit);
}
const isNew = (id: Id, change: Edit, waiting: readonly Waiting[]) => onTheirWay(waiting).some((w) => w.number !== change.edit && w.makes?.includes(id));

/** `order`: its place among the tracks. `more`: the change does more than remove this one. `strip`: the node that has its level
 *  and pan, since a hand can still move those: as the song had them last, or where this window's own hand has left them. Where
 *  another's hand has them, dawai says in `moved`, which lies over this when it's drawn. `asked`: what the list last said of its change. */
export interface Gone { number: number; order: number; track: Track; more: boolean; strip?: Of<"node">; asked: Waiting }

/** Whether the change is only the removal of that track or clip, with all that's part of it. */
function alone(did: readonly Fact[], removed: Id) {
  const its = new Set<string>([removed]), left = new Set(did);
  for (let found = true; found; ) {
    found = false;
    for (const f of left) {
      if (!("gone" in f)) continue;
      const x = f.gone as { id: string; kind: string; in?: string; from?: unknown; to?: unknown; node?: string; on?: unknown; is?: string };
      // What's in it or on it, a cable to or from it, and a send to it, which is on another track.
      const part = [x.in, x.node, x.kind === "cable" ? x.from : undefined, x.kind === "cable" ? x.to : undefined, x.kind === "player" ? x.on : undefined].some((id) => typeof id === "string" && its.has(id))
        || (x.is === "feed" && did.some((o) => "gone" in o && o.gone.kind === "cable" && o.gone.from === x.id && its.has(o.gone.to)));
      if (!part && x.id !== removed) continue;
      its.add(x.id);
      left.delete(f);
      found = true;
    }
  }
  return [...left].every((f) => "set" in f && its.has(f.set));
}

/** The node with a track's level and pan. `levelStill`, `panStill`: something else may have had that one, so what the window
 *  would show may not be what's heard, and a hand on it could make it suddenly loud. dawai says where it is only while a hand
 *  has it. */
export interface Strip { node: Of<"node">; levelStill?: true; panStill?: true }

/** What's to be kept of this change: the tracks it removes, if it waits. One that a change which still waits has made has never
 *  been heard. `drawn`: the tracks as they were drawn before it. */
export function keptOf(change: Edit, waiting: readonly Waiting[], drawn: readonly Track[], strip: (track: Id) => Strip | undefined): Gone[] {
  const asked = askedFor(change, waiting);
  if (!asked) return [];
  return change.did.flatMap((f): Gone[] => {
    if (!("gone" in f) || f.gone.kind !== "track") return [];
    const { id, order } = f.gone, track = drawn.find((t) => t.id === id);
    if (!track || isNew(id, change, waiting)) return [];
    const found = strip(id), { node, ...held } = found ?? { node: undefined };
    return [{ number: change.edit, order, track: { ...still(track), ...held }, more: !alone(change.did, id), asked, ...(node && { strip: node }) }];
  });
}

/** A clip that's kept, on a track that's in the song or kept itself. `row`: its place in the grid, or `at`: on the timeline. */
export interface GoneClip { number: number; id: string; track: string; row?: string; at?: Omit<Placed, "clip">; clip: Placed["clip"]; more: boolean; asked: Waiting }

/** The clips that this change removes and that are still heard. Those of a track that goes with them are kept with it. */
export function clipsKeptOf(change: Edit, waiting: readonly Waiting[], drawn: readonly Track[]): GoneClip[] {
  const asked = askedFor(change, waiting);
  if (!asked) return [];
  const tracks = new Set(change.did.flatMap((f) => ("gone" in f && f.gone.kind === "track" ? [f.gone.id as string] : [])));
  return change.did.flatMap((f): GoneClip[] => {
    if (!("gone" in f) || f.gone.kind !== "clip") return [];
    const { id, in: on, row } = f.gone as { id: Id; in: Id; row?: Id }, track = drawn.find((t) => t.id === on);
    if (!track || tracks.has(on) || [id, on].some((x) => isNew(x, change, waiting))) return [];
    const placed = track.placed.find((p) => p.clip.id === id), clip = placed?.clip ?? track.clips.find((c) => c?.id === id);
    if (!clip) return [];
    const { clip: _, ...at } = placed ?? { clip };
    return [{ number: change.edit, id, track: on, ...(row && { row }), ...(placed && { at: at as Omit<Placed, "clip"> }), clip, more: !alone(change.did, id), asked }];
  });
}

/** A box that's kept. `before`, `after`: the track's other boxes on either side of it, by their ids, as they were drawn, and
 *  "mixer" where boxes stand after that too.
 *  `did`: what its removal did to cables. */
export interface GoneBox { number: number; id: string; track: string; node: Node; before: string[]; after: string[]; did: readonly Fact[]; more: boolean; asked: Waiting }

/** The boxes that this change removes and that are still heard. Those of a track that goes with them are kept with it. */
export function boxesKeptOf(change: Edit, waiting: readonly Waiting[], drawn: readonly Channel[]): GoneBox[] {
  const asked = askedFor(change, waiting);
  if (!asked) return [];
  const tracks = new Set(change.did.flatMap((f) => ("gone" in f && f.gone.kind === "track" ? [f.gone.id as string] : [])));
  const joins = (f: Fact) => ("made" in f && f.made.kind === "cable") || ("set" in f && (f.field === "from" || f.field === "to")); // its ends, joined up
  const did = change.did.filter((f) => ("gone" in f ? f.gone.kind === "cable" : joins(f))), rest = change.did.filter((f) => !joins(f));
  return change.did.flatMap((f): GoneBox[] => {
    if (!("gone" in f) || f.gone.kind !== "node" || f.gone.is === "feed") return []; // a send's box isn't drawn as one
    const id = f.gone.id as string, track = drawn.find((t) => t.nodes.some((n) => n.id === id));
    if (!track || tracks.has(track.id) || [id, track.id].some((x) => isNew(x as Id, change, waiting))) return [];
    const { order: _, ...node } = track.nodes.find((n) => n.id === id)!, ids = track.nodes.map((n) => n.id);
    if (track.late !== undefined) ids.splice(track.late, 0, "mixer"); // Master's limiter goes on being after it
    const at = ids.indexOf(id);
    return [{ number: change.edit, id, track: track.id, node: { ...node, settings: [] }, before: ids.slice(0, at), after: ids.slice(at + 1), did, more: !alone(rest, id as Id), asked }];
  });
}

/** Those whose removal is all that has happened to their cables since. Where someone has rewired it, the song wins. The newest
 *  removal is taken back first, so that an older one finds its cables as it left them. */
export function stillGoing(boxes: readonly GoneBox[], held: Held): GoneBox[] {
  const back = new Map<Id, Record<string, unknown> | null>(); // cables as they were, over the song of now
  const cable = (id: Id) => (back.has(id) ? back.get(id) : (held.get(id) as unknown as Record<string, unknown> | undefined)) ?? undefined;
  const holds = new Map<number, boolean>();
  for (const number of [...new Set(boxes.map((b) => b.number))].sort((a, b) => b - a)) {
    const { did } = boxes.find((b) => b.number === number)!;
    const is = did.every((f) => ("made" in f ? !!cable(f.made.id) : "gone" in f ? true : !cable(f.set) || cable(f.set)![f.field] === f.now));
    holds.set(number, is);
    if (!is) continue;
    for (const f of did) {
      if ("gone" in f) back.set(f.gone.id, f.gone as unknown as Record<string, unknown>);
      else if ("made" in f) back.set(f.made.id, null);
      else if (cable(f.set)) back.set(f.set, { ...cable(f.set), [f.field]: f.was });
    }
  }
  return boxes.filter((b) => holds.get(b.number) && !held.get(b.id as Id));
}

/** Without what moves it or turns it back on: it isn't in the song to be asked about. */
const still = ({ levelAt, levelSays, levelMover, levelComing, levelBack, panAt, panSays, panMover, panComing, panBack, muteBack, ...track }: Track): Track => track;
