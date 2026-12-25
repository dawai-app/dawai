// Where a patch's boxes go when nobody has put them anywhere: sound runs left to right, and what controls a box sits
// under it. A frame is as big as what's in it.
export interface Place { x: number; y: number }
export interface Size { w: number; h: number }
export interface Placed { id: string; in?: string; frame?: unknown; x?: number; y?: number }
export interface Joined { kind: "sound" | "control" | "trigger"; from: string; to: string }

export const FRAME = { side: 14, head: 40, empty: { w: 190, h: 84 } }; // around what's in a frame
const ACROSS = 34, BELOW = 28, APART = 18;

/** The sound cables that go back to where the sound has been, through a Delay. They're followed from where the sound is made. */
function goesRound(ids: string[], cables: Joined[]): Set<Joined> {
  const back = new Set<Joined>(), done = new Set<string>(), way = new Set<string>();
  const follow = (id: string): void => {
    way.add(id);
    for (const c of cables) if (c.from === id) { if (way.has(c.to)) back.add(c); else if (!done.has(c.to)) follow(c.to); }
    way.delete(id);
    done.add(id);
  };
  const made = ids.filter((id) => !cables.some((c) => c.to === id));
  for (const id of [...made, ...ids]) if (!done.has(id)) follow(id);
  return back;
}

export function layOut(boxes: Placed[], cables: Joined[], size: (id: string) => Size): Map<string, Place> {
  const by = new Map(boxes.map((b) => [b.id, b])), out = new Map<string, Place>();

  /** Lays out what's in one frame, or in the patch itself, from 0, 0. */
  const lay = (home: string | undefined): Size => {
    const mine = boxes.filter((b) => b.in === home), ids = new Set(mine.map((b) => b.id));
    const top = (id: string): string | undefined => (ids.has(id) ? id : by.get(id)?.in && by.get(id)!.in !== home ? top(by.get(id)!.in!) : undefined);
    const joins = cables.map((c) => ({ kind: c.kind, from: top(c.from), to: top(c.to) })).filter((c): c is Joined => !!c.from && !!c.to && c.from !== c.to);
    const sizes = new Map(mine.map((b) => [b.id, b.frame !== undefined ? frame(b.id) : size(b.id)]));

    // What controls something hangs under it, unless sound goes through it too.
    const under = new Map<string, string[]>(), hung = new Set<string>();
    for (const b of mine) {
      const moves = joins.find((c) => c.kind !== "sound" && c.from === b.id);
      if (!moves || joins.some((c) => c.kind === "sound" && (c.from === b.id || c.to === b.id))) continue;
      let up: string | undefined = moves.to; // never round in a circle
      for (let i = 0; up && up !== b.id && i < mine.length; i++) up = [...under].find(([, list]) => list.includes(up!))?.[0];
      if (up === b.id) continue;
      under.set(moves.to, [...(under.get(moves.to) ?? []), b.id]);
      hung.add(b.id);
    }
    const round = goesRound(mine.map((b) => b.id), joins.filter((c) => c.kind === "sound"));
    const column = new Map(mine.filter((b) => !hung.has(b.id)).map((b) => [b.id, 0]));
    for (let i = 0, again = true; again && i < mine.length; i++) {
      again = false;
      for (const c of joins) {
        const from = column.get(c.from), to = column.get(c.to);
        if (c.kind !== "sound" || round.has(c) || from === undefined || to === undefined || to > from) continue;
        column.set(c.to, from + 1);
        again = true;
      }
    }

    const put = (id: string, x: number, y: number): Size => {
      const own = sizes.get(id)!;
      out.set(id, { x, y });
      let w = own.w, h = own.h;
      for (const c of under.get(id) ?? []) {
        const s = put(c, x, y + h + BELOW);
        w = Math.max(w, s.w);
        h += BELOW + s.h;
      }
      return { w, h };
    };
    let x = 0, high = 0;
    for (let n = 0; n <= Math.max(-1, ...column.values()); n++) {
      let y = 0, wide = 0;
      for (const [id, at] of column) {
        if (at !== n) continue;
        const s = put(id, x, y);
        wide = Math.max(wide, s.w);
        y += s.h + APART;
      }
      high = Math.max(high, y - APART);
      x += wide + (wide ? ACROSS : 0);
    }
    return { w: Math.max(0, x - ACROSS), h: Math.max(0, high) };
  };
  const frame = (id: string): Size => {
    if (!boxes.some((b) => b.in === id)) return FRAME.empty;
    const s = lay(id);
    return { w: s.w + FRAME.side * 2, h: s.h + FRAME.head + FRAME.side };
  };
  lay(undefined);
  // Inside a frame, places were counted from its corner.
  for (const b of boxes) {
    const home = b.in && out.get(b.in), at = out.get(b.id);
    if (home && at) out.set(b.id, { x: home.x + FRAME.side + at.x, y: home.y + FRAME.head + at.y });
  }
  return out;
}
