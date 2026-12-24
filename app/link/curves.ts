// Every setting a line can move, with its lines: `Track.automation` and `Song.shared`. A list, a setting and a line are the
// very same objects as before while nothing in them changed.
import { SHARED, type Automates, type Node, type Point, type Track } from "../views/model.ts";
import type { Held, Of } from "./held.ts";
import type { Moved, NodeInfo, Ref, SettingInfo } from "./messages.ts";
import { asNumber, place, written } from "./units.ts";

/** A setting's name in a list: "Filter: Cutoff", or only "Level" for a track's own. `box`: what its box is called. */
export const settingName = (own: boolean | undefined, box: string, setting: string) => (own ? setting : `${box}: ${setting}`);

const byTime = (a: { at: number }, b: { at: number }) => a.at - b.at;
const same = <T>(a: readonly T[] | undefined, b: readonly T[]) => !!a && a.length === b.length && b.every((x, i) => x === a[i]);
const sameLines = (a?: ReadonlyMap<string, unknown>, b?: ReadonlyMap<string, unknown>) => a === b || (!!a && !!b && a.size === b.size && [...b].every(([k, v]) => a.get(k) === v));
const sameAs = (a: Automates, b: Automates) => a.name === b.name && a.group === b.group && a.steps === b.steps && a.song === b.song && sameLines(a.clips, b.clips);

/** Counts names, so that two that are alike don't stay so: the second gets a 2. */
function apart() {
  const seen = new Map<string, number>();
  return (name: string) => {
    let n = seen.get(name) ?? 0, as = name;
    do as = ++n > 1 ? `${name} ${n}` : name; while (n > 1 && seen.has(as));
    seen.set(name, n);
    if (as !== name) seen.set(as, 1);
    return as;
  };
}

export class Curves {
  readonly #held: Held;
  readonly #nodes: ReadonlyMap<string, NodeInfo>;
  readonly #nameOf: (n: Of<"node">) => string;
  /** Each curve's points, and what they were read with. */
  readonly #lines = new Map<Ref, { info: SettingInfo; points: readonly Point[] }>();
  /** By `Automates.id`: whose setting that is, and what it's called. One that has gone stays, and names a node that isn't there. */
  readonly #at = new Map<string, { node: Ref; setting: SettingInfo; name: string }>();
  #names: readonly string[] = [];
  #waiting: ReadonlySet<Ref> = new Set();

  constructor(held: Held, nodes: ReadonlyMap<string, NodeInfo>, nameOf: (n: Of<"node">) => string) {
    this.#held = held;
    this.#nodes = nodes;
    this.#nameOf = nameOf;
  }

  /** Before anything is asked for. `stale`: what changed since last time, or everything when `names` are new. `waiting`: what
   *  hasn't landed. */
  start(stale: Iterable<Ref>, names: readonly string[], waiting: ReadonlySet<Ref>) {
    if (names !== this.#names) this.#lines.clear();
    for (const id of stale) this.#lines.delete(id);
    this.#names = names;
    this.#waiting = waiting;
  }

  at(id: string) { return this.#at.get(id); }

  /** A hand on a setting: its lane, and where the hand has it. */
  hand({ set, field, now }: Moved) {
    const id = `${set} ${field.slice("set.".length)}`, at = field.startsWith("set.") ? this.#at.get(id) : undefined;
    if (!at) return undefined;
    const x = asNumber(at.setting, now) ?? 0;
    return { id, value: place(at.setting, x), text: written(at.setting, x, this.#names) };
  }

  /** Those of one track: its own, then each box's in the order Sound has them, then its sends. */
  track(t: Of<"track">, shown: { nodes: Node[]; controls: Track["controls"] }, was?: readonly Automates[]) {
    const held = this.#held, all: Of<"node">[] = [];
    const add = (inside: Ref) => {
      for (const n of held.naming(inside, "node")) if (n.in === inside) {
        all.push(n);
        add(n.id);
      }
    };
    add(t.id);
    const byId = new Map(all.map((n) => [n.id as string, n]));
    // A box's controls come right after it.
    const order = shown.nodes.flatMap((n, i) => [n.id, ...shown.controls.filter((k) => k.moves.node === i).map((k) => k.id)]);
    const boxes = [...new Set([...order, ...byId.keys()])].flatMap((id) => byId.get(id) ?? []);
    const called = new Map([...shown.nodes, ...shown.controls].map((n) => [n.id, n.name]));
    const own = ["level", "mute"].flatMap((is) => boxes.filter((n) => n.own && n.is === is));
    const sends = boxes.filter((n) => n.is === "feed"), rest = boxes.filter((n) => !n.own && n.is !== "feed" && n.is !== "macro");
    const name = apart(), out: Automates[] = [];
    for (const n of own) out.push(...this.#of(n, "Track", (s) => name(s)));
    for (const n of rest) {
      const box = name(called.get(n.id) ?? this.#nameOf(n));
      out.push(...this.#of(n, box, (s) => name(settingName(false, box, s))));
    }
    for (const n of sends) {
      const to = held.naming(n.id, "cable").find((w) => w.from === n.id), target = to && held.is(to.to, "track");
      const box = name(target?.name ?? this.#nameOf(n));
      out.push(...this.#of(n, "Sends", (s) => name(settingName(false, box, s))));
    }
    return this.#kept(was, out);
  }

  /** The macros, then Master. */
  shared(was?: readonly Automates[]) {
    const held = this.#held, name = apart(), out: Automates[] = [];
    for (const taken of ["Level", "Pan", "Mute"]) name(taken); // a track's own are called so
    const macros = held.all("node").filter((n) => n.is === "macro").sort((a, b) => (a.x ?? 0) - (b.x ?? 0) || a.id.length - b.id.length || (a.id < b.id ? -1 : 1));
    for (const n of macros) out.push(...this.#of(n, SHARED, () => name(n.name)));
    // Master's own first, as a track has them.
    const rank = (n: Of<"node">) => (!n.own ? 2 : n.is === "level" ? 0 : 1);
    const add = (inside: Ref) => {
      for (const n of held.naming(inside, "node").filter((x) => x.in === inside).sort((a, b) => rank(a) - rank(b) || a.id.length - b.id.length || (a.id < b.id ? -1 : 1))) {
        if (n.is !== "macro") {
          const box = n.own ? "Master" : name(this.#nameOf(n));
          out.push(...this.#of(n, SHARED, (s) => name(settingName(false, box, s))));
        }
        add(n.id);
      }
    };
    add("main");
    return this.#kept(was, out);
  }

  #kept(was: readonly Automates[] | undefined, now: Automates[]) {
    const before = new Map(was?.map((a) => [a.id, a]));
    const out = now.map((a) => { const b = before.get(a.id); return b && sameAs(b, a) ? b : a; });
    return same(was, out) ? was! : out;
  }

  /** One for each of a node's settings that a line can move. */
  #of(n: Of<"node">, group: string, name: (setting: string) => string): Automates[] {
    const curves = this.#held.naming(n.id, "curve").filter((c) => c.node === n.id);
    return (this.#nodes.get(n.is)?.settings ?? []).flatMap((s) => {
      // A stutter's switch and slice are its fills, which have a row of their own.
      if (!s.automates || (n.is === "stutter" && (s.id === "hold" || s.id === "slice"))) return [];
      let song: readonly Point[] | undefined, clips: Map<string, readonly Point[]> | undefined;
      for (const c of curves) {
        if (c.setting !== s.id) continue;
        const points = this.#points(c.id, s);
        if (!points.length) continue;
        if (c.in) (clips ??= new Map()).set(c.in, points);
        else song = points;
      }
      const id = `${n.id} ${s.id}`, called = name(s.name);
      this.#at.set(id, { node: n.id, setting: s, name: called });
      return [{ id, name: called, group, ...(s.moves === "never" && { steps: true as const }), ...(song && { song }), ...(clips && { clips }) }];
    });
  }

  #points(curve: Ref, info: SettingInfo) {
    let line = this.#lines.get(curve);
    if (!line || line.info !== info) {
      const points = this.#held.naming(curve, "point").sort(byTime).map(({ id, at, value, then }): Point => {
        const x = asNumber(info, value) ?? 0;
        return { id, at, value: place(info, x), text: written(info, x, this.#names), then, ...(this.#waiting.has(id) && { waiting: true }) };
      });
      this.#lines.set(curve, (line = { info, points }));
    }
    return line.points;
  }
}
