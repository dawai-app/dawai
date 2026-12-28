// Where a device can be put in a track's graph, and where it stands now. Dragging and Option with the arrows both go by this.
import type { Channel, Node } from "../model.ts";

/** In `on`, a track or a Notes box, right before the device `before`, or last. `late`: after Master's level. */
export interface Place { on: string; before?: string; late?: true }

const isLate = (track: Channel, n: Node) => !n.inside && track.late !== undefined && track.nodes.indexOf(n) >= track.late;
/** Those that are joined up, without the one that's moved and what's in it. */
const others = (track: Channel, id: string) => track.nodes.filter((n) => n.id !== id && n.inside !== id && !n.loose);
/** An effect goes after what makes the sound, never before it. */
const sources = (row: readonly Node[]) => { const first = row.findIndex((n) => n.takes); return first < 0 ? row.length : first; };

/** A device that isn't on a track yet: an effect out of the browser. */
export const NEW = "?new";

/** Every place the device can be asked to go, in the order they're seen. dawai has the last word. `open`: which racks are. There's
 *  no place inside a folded one, so a device goes past it. */
export function places(track: Channel, id: string, open: (rack: string) => boolean = () => false): Place[] {
  const moved: Pick<Node, "takes" | "holds"> | undefined = id === NEW ? { takes: true } : track.nodes.find((n) => n.id === id);
  if (!moved) return [];
  const rest = others(track, id), top = rest.filter((n) => !n.inside && !isLate(track, n)), out: Place[] = [];
  const from = (row: readonly Node[]) => (moved.takes && !moved.holds ? sources(row) : 0);
  for (let k = 0; k <= top.length; k++) {
    const next = top[k];
    if (next?.rack !== undefined && top[k - 1]?.rack === next.rack && !open(next.rack)) continue;
    if (k >= from(top)) out.push({ on: track.id, before: next?.id });
    if (!next?.holds || moved.holds || (next.rack !== undefined && !open(next.rack))) continue;
    const inner = rest.filter((n) => n.inside === next.id);
    for (let i = from(inner); i <= inner.length; i++) out.push({ on: next.id, before: inner[i]?.id });
  }
  // Past Master's level there are only effects.
  if (track.id === "main" && moved.takes && !moved.holds) {
    const late = rest.filter((n) => isLate(track, n));
    for (let k = 0; k <= late.length; k++) out.push({ on: track.id, late: true, before: late[k]?.id });
  }
  return out;
}

/** Where it stands. One that isn't joined up has no place. */
export function placeOf(track: Channel, id: string): Place | undefined {
  const moved = track.nodes.find((n) => n.id === id);
  if (!moved || moved.loose) return undefined;
  const late = isLate(track, moved), after = track.nodes.slice(track.nodes.indexOf(moved) + 1);
  const next = after.find((n) => !n.loose && n.inside === moved.inside && isLate(track, n) === late);
  return { on: moved.inside ?? track.id, before: next?.id, ...(late && { late }) };
}

export const samePlace = (a?: Place, b?: Place) => !!a && !!b && a.on === b.on && a.before === b.before && !a.late === !b.late;
