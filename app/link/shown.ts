// Turns the song's records into what the views draw: app/views/model.ts. After a change it makes again only what the change
// touched. Everything else is the very same object as before, so its picture is kept.
import { TICKS_PER_QUARTER, TimeMap } from "../time/map.ts";
import type { Clip, Control, DrumRow, Macro, Node, Placed, Setting, Song, Track } from "../views/model.ts";
import type { Note } from "../look/index.ts";
import type { Held, Of } from "./held.ts";
import type { NodeInfo, Ref, SettingInfo } from "./messages.ts";
import type { Kind, Settings } from "./records.ts";
import { asNumber, place, written } from "./units.ts";

/** What's only about the song itself. The rest of `Song` is about who's here and what's waiting: see now.ts. */
export type Music = Pick<Song, "name" | "bars" | "time" | "tempo" | "metre" | "key" | "sections" | "tracks" | "macros">;

const ticks = (beat: number) => Math.round(beat * TICKS_PER_QUARTER);
const byOrder = (a: { order: number; id: Ref }, b: { order: number; id: Ref }) => a.order - b.order || (a.id < b.id ? -1 : 1);
const byTime = (a: { at: number }, b: { at: number }) => a.at - b.at;

/** The list as it was if it still has the same things in it. */
const kept = <T>(was: T[] | undefined, now: T[]) => (was && was.length === now.length && was.every((x, i) => x === now[i]) ? was : now);

const NONE: ReadonlySet<Ref> = new Set();

export class Shown {
  readonly #held: Held;
  readonly #nodes: ReadonlyMap<string, NodeInfo>;
  readonly #clips = new Map<Ref, Clip>();
  readonly #notes = new Map<Ref, Note[]>(); // of each clip
  readonly #placed = new Map<Ref, Placed>();
  readonly #tracks = new Map<Ref, Track>();
  #song: Music | undefined;
  #waiting: ReadonlySet<Ref> = NONE; // the clips that haven't landed

  constructor(held: Held, nodes: readonly NodeInfo[]) {
    this.#held = held;
    this.#nodes = new Map(nodes.map((n) => [n.id, n]));
    held.changes(); // it all has to be made anyway
  }

  /** The same object as last time if nothing in it has changed. `waiting`: what's new and hasn't landed yet. */
  music(waiting: ReadonlySet<Ref> = NONE): Music {
    const changes = new Map(this.#held.changes()), stale = new Set<Ref>(), has = new Set<Kind>(), first = !this.#song;
    for (const id of [...waiting, ...this.#waiting]) if (waiting.has(id) !== this.#waiting.has(id) && !changes.has(id)) changes.set(id, this.#held.get(id));
    this.#waiting = waiting;
    if (!first && !changes.size) return this.#song!;
    /** Everything a record is part of, up to its track. It's looked up as it was, too: it may have moved, or be gone. */
    const touch = (id: Ref, x = this.#held.get(id)) => {
      stale.add(id);
      const was = changes.get(id);
      for (const y of new Set([x, was])) {
        if (!y) continue;
        if (y.kind !== "curve" && "in" in y && y.in) touch(y.in); // what's drawn of a clip has no curves in it
        if (y.kind === "cable") { touch(y.from); touch(y.to); }
        if (y.kind === "curve") touch(y.node);
      }
    };
    for (const [id, was] of changes) {
      touch(id);
      const now = this.#held.get(id);
      for (const x of [was, now]) if (x) has.add(x.kind);
      // What it moves says so by its name.
      if (now?.kind === "node" && now.is === "macro" && was?.kind === "node" && was.name !== now.name) for (const w of this.#held.naming(id, "cable")) if (w.from === id) touch(w.to);
    }
    for (const id of stale) { this.#clips.delete(id); this.#placed.delete(id); }
    for (const [id, was] of changes) for (const x of [was, this.#held.get(id)]) if (x?.kind === "note") this.#notes.delete(x.in);
    for (const id of this.#notes.keys()) if (!this.#held.is(id, "clip")) this.#notes.delete(id);
    // A track's place in another's sound, or its name, can show there: only its own macros and triggers, which are few.
    const all = this.#held.all("track").filter((t) => t.id !== "main").sort(byOrder), rows = this.#held.all("row").sort(byOrder);
    const everyone = first || has.has("row") || has.has("sample");
    for (const id of this.#tracks.keys()) if (!this.#held.is(id, "track")) this.#tracks.delete(id);
    const tracks = kept(this.#song?.tracks, all.map((t) => {
      const was = this.#tracks.get(t.id);
      if (was && !everyone && !stale.has(t.id)) return was;
      const now = this.#track(t, rows, was);
      this.#tracks.set(t.id, now);
      return now;
    }));
    const was = this.#song, timed = first || has.has("tempo") || has.has("signature");
    const time = timed ? this.#time() : was!.time, song = this.#held.is("song", "song");
    const end = tracks.reduce((most, t) => t.placed.reduce((m, p) => Math.max(m, p.from + p.beats), most), 0), bars = end ? time.barAt(ticks(end) - 1) : 0;
    const [tempo] = this.#held.all("tempo").sort(byTime), [signature] = this.#held.all("signature").sort(byTime);
    return (this.#song = {
      name: song?.name ?? "", key: song?.key ?? "No key", tempo: tempo?.bpm ?? 120, metre: `${signature?.top ?? 4}/${signature?.bottom ?? 4}`,
      bars, time, tracks,
      sections: !timed && !has.has("section") && bars === was!.bars ? was!.sections : this.#sections(time, bars),
      macros: first || has.has("node") || has.has("cable") ? this.#macros() : was!.macros,
    });
  }

  #time() {
    return new TimeMap(this.#held.all("signature").map(({ at, top, bottom }) => ({ at: ticks(at), top, bottom })), this.#held.all("tempo").map(({ at, bpm, then }) => ({ at: ticks(at), bpm, glides: then === "line" })));
  }

  /** Each lasts until the next, and the last one until the song ends. */
  #sections(time: TimeMap, bars: number): Song["sections"] {
    const all = this.#held.all("section").sort(byTime).map(({ at, name }) => ({ name, bar: time.barAt(ticks(at)) - 1 }));
    return all.map((s, i) => ({ ...s, bars: Math.max(0, (all[i + 1]?.bar ?? bars) - s.bar) }));
  }

  #track(t: Of<"track">, grid: Of<"row">[], was?: Track): Track {
    const held = this.#held, own = (is: string) => nodes.find((n) => n.own && n.is === is);
    const nodes = held.naming(t.id, "node").filter((n) => n.in === t.id), clips = held.naming(t.id, "clip"), inRow = new Map(clips.map((c) => [c.row, c]));
    const slots = grid.map((r) => { const c = inRow.get(r.id); return c && this.#clip(c); });
    while (slots.length && !slots.at(-1)) slots.pop();
    const level = this.#settings(own("level")).find((s) => s.id === "level"), mute = own("mute");
    const sound = this.#sound(t, nodes, was), drums = this.#rows(nodes, was?.rows);
    return {
      id: t.id, name: t.name, colour: t.colour, ...(drums && { rows: drums }), ...(sound.plays ? {} : { noNotes: true }),
      clips: kept(was?.clips, slots),
      placed: kept(was?.placed, clips.filter((c) => c.at !== undefined).sort((a, b) => a.at! - b.at!).map((c) => this.#place(c))),
      level: level?.value ?? 0, levelText: level?.text ?? "", muted: mute?.set?.mute === true,
      trigger: sound.trigger, nodes: sound.nodes, controls: sound.controls, fills: was?.fills ?? [],
    };
  }

  #clip(c: Of<"clip">): Clip {
    let clip = this.#clips.get(c.id);
    if (clip) return clip;
    let notes = this.#notes.get(c.id);
    if (!notes) this.#notes.set(c.id, (notes = this.#held.naming(c.id, "note").map((n): Note => ({ id: n.id, at: n.at, long: n.len, pitch: n.pitch, loud: n.vel / 127 })).sort((a, b) => a.at - b.at || a.pitch - b.pitch)));
    clip = { id: c.id, name: c.name, beats: c.loop, notes, ...("top" in c && c.top && c.bottom ? { bar: { length: (c.top * 4) / c.bottom, beat: 4 / c.bottom } } : {}) };
    this.#clips.set(c.id, clip);
    return clip;
  }

  #place(c: Of<"clip">): Placed {
    let p = this.#placed.get(c.id);
    if (!p) this.#placed.set(c.id, (p = { clip: this.#clip(c), from: c.at!, beats: c.for!, into: c.from % c.loop, ...(this.#waiting.has(c.id) && { waiting: true }) })); // it can start past its loop: whole loops of it don't count
    return p;
  }

  /** From the first Notes box that has rows. */
  #rows(nodes: Of<"node">[], was?: DrumRow[]): DrumRow[] | undefined {
    for (const n of nodes) {
      const lines = this.#held.naming(n.id, "entry").filter((e) => e.list === "rows").sort((a, b) => a.order! - b.order! || (a.id < b.id ? -1 : 1));
      if (!lines.length) continue;
      const all = lines.map(({ set = {} }) => ({ name: String(set.name ?? ""), note: Number(set.note ?? 0) }));
      return was && JSON.stringify(was) === JSON.stringify(all) ? was : all;
    }
    return undefined;
  }

  /** The boxes sound goes through, in the order it does, and the controls that move them. */
  #sound(t: Of<"track">, inside: Of<"node">[], was?: Track) {
    const held = this.#held, all = inside.filter((n) => !n.own), info = (n: { is: string }) => this.#nodes.get(n.is);
    const from = new Map<Ref, Of<"cable">[]>(), left = new Map<Ref, number>(all.map((n) => [n.id, 0]));
    let trigger: Ref | undefined;
    for (const n of inside) for (const w of held.naming(n.id, "cable")) {
      if (w.to !== n.id) continue;
      if (!from.has(w.from)) from.set(w.from, []);
      from.get(w.from)!.push(w);
      if (w.into === "trigger" && held.is(w.from, "track")) trigger ??= w.from;
      if (left.has(n.id) && left.has(w.from)) left.set(n.id, left.get(n.id)! + 1);
    }
    const inOrder: Of<"node">[] = [], number = (id: Ref) => Number(/\d+$/.exec(id)?.[0] ?? Infinity);
    const ready = all.filter((n) => !left.get(n.id)).sort((a, b) => number(a.id) - number(b.id));
    for (let n = ready.shift(); n; n = ready.shift()) {
      inOrder.push(n);
      for (const w of from.get(n.id) ?? []) if (left.has(w.to)) { left.set(w.to, left.get(w.to)! - 1); if (!left.get(w.to)) ready.push(held.is(w.to, "node")!); }
    }
    const heard = inOrder.filter((n) => info(n)?.gives !== "control"), nodes = kept(was?.nodes, heard.map((n) => this.#node(n, was?.nodes)));
    const controls: Control[] = inOrder.flatMap((n) => {
      if (info(n)?.gives !== "control" || n.is === "macro") return [];
      for (const w of from.get(n.id) ?? []) {
        const node = heard.findIndex((h) => h.id === w.to), setting = node < 0 ? -1 : (info(heard[node]!)?.settings.findIndex((s) => s.id === w.into) ?? -1);
        if (setting >= 0) return [{ ...this.#node(n, undefined), moves: { node, setting } }];
      }
      return []; // the Sound view can't draw one that moves nothing in a box yet
    });
    // One that this window doesn't know may play notes, for all it can tell.
    return { nodes, controls: same(was?.controls, controls), plays: all.some((n) => { const i = info(n); return !i || i.notes || i.holds; }), trigger };
  }

  #node(n: Of<"node">, was?: Node[]): Node {
    const now = { id: n.id, name: n.name, settings: this.#settings(n).map(({ id: _, ...s }) => s), ...(n.on ? {} : { state: "Off" }) };
    const before = was?.find((x) => x.id === n.id);
    return before && JSON.stringify(before) === JSON.stringify(now) ? before : now;
  }

  #settings(n?: Of<"node">): (Setting & { id: string })[] {
    const info = n && this.#nodes.get(n.is);
    if (!info) return [];
    const moved = new Map(this.#held.naming(n.id, "cable").flatMap((w) => { const by = w.to === n.id && this.#held.is(w.from, "node"); return by && by.is === "macro" && w.into ? [[w.into, by.name]] : []; }));
    return info.settings.map((s) => ({ id: s.id, name: s.name, ...this.#reads(s, n.set), ...(moved.has(s.id) && { movedBy: moved.get(s.id) }) }));
  }

  #reads(s: SettingInfo, set: Settings = {}) {
    const value = set[s.id] ?? s.start;
    if (s.unit === "sample") return { value: 0, text: value && typeof value === "object" && "id" in value ? this.#recording(value.id) : "Nothing" };
    const x = asNumber(s, value) ?? 0;
    return { value: place(s, x), text: written(s, x) };
  }

  /** A slice goes by the name of its recording. */
  #recording(id: Ref) {
    const slice = this.#held.is(id, "entry");
    return this.#held.is(slice ? slice.in : id, "sample")?.name ?? "Nothing";
  }

  #macros(): Macro[] {
    const all = this.#held.all("node").filter((n) => n.is === "macro").sort((a, b) => (a.x ?? 0) - (b.x ?? 0) || (a.id.length - b.id.length || (a.id < b.id ? -1 : 1)));
    return all.flatMap((n) => {
      const value = this.#settings(n)[0];
      if (!value) return [];
      const to = this.#held.naming(n.id, "cable").filter((w) => w.from === n.id).flatMap((w) => this.#held.is(w.to, "node") ?? []);
      const { id: _, name: __, ...reads } = value;
      return [{ id: n.id, name: n.name, ...reads, movesMacros: to.filter((x) => x.is === "macro").map((x) => x.id),
        moves: to.flatMap((x) => { const track = this.#tracks.get(x.in), node = track?.nodes.findIndex((b) => b.id === x.id) ?? -1; return node < 0 ? [] : [{ track: x.in, node }]; }) }];
    });
  }
}

const same = <T>(was: T | undefined, now: T) => (was && JSON.stringify(was) === JSON.stringify(now) ? was : now);
