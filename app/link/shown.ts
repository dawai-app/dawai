// Turns the song's records into what the views draw: app/views/model.ts. After a change it makes again only what the change
// touched. Everything else is the very same object as before, so its picture is kept.
import { TICKS_PER_QUARTER, TimeMap } from "../time/map.ts";
import type { Apart, Goes, GoesBack, Clip, Control, DrumRow, Lack, Macro, MacroLink, Master, Node, Order, Placed, Rack, Setting, Reads, Song, SoundWay, Track } from "../views/model.ts";
import type { Note } from "../look/index.ts";
import { Curves } from "./curves.ts";
import type { Held, Of } from "./held.ts";
import type { Failed, Moved, Mover, NodeInfo, NotLoaded, Ref, SettingInfo, Taken } from "./messages.ts";
import type { Kind, Settings } from "./records.ts";
import { TEMPO_SCALE, type AmountScale, amountInFull, amountPlace, amountWords, asNumber, atPlace, inFull, isPan, moving as words, noteNames, panWords, place, readStanding, roundOf, written } from "./units.ts";

/** What a change that waits will set: a number, or a switch's or a choice's own value. */
export interface WillSet { change: number; to?: number | boolean | string }
/** What's only about the song itself. The rest of `Song` is about who's here and what's waiting: see now.ts. */
/** A macro's link to the tempo has this and the macro's id for its own: it's no cable, but `tempo` on the macro. */
export const ON_TEMPO = "tempo ";
/** How a person reads the settings of a recording, where its own name says less. */
const LINE_WORDS: Record<string, string> = { lowest: "Lowest key", highest: "Highest key", follow: "Follows the keys", trim: "Level", looping: "Loop", loop_from: "Loop from" };

export type Music = Pick<Song, "name" | "bars" | "time" | "tempos" | "signatures" | "key" | "end" | "aim" | "about" | "sections" | "tracks" | "rows" | "master" | "macros" | "racks" | "shared" | "recordings" | "off" | "apart" | "loading"> & { made?: readonly Made[] };
/** A player of the song, for its row in the list: what it is and where, how often it plays, and who made it, by name. `master`:
 *  it has a setting of Master's. */
export interface Made { id: string; name: string; master?: true; what: string; when: string; by: string; setting?: true; onClip?: true }
/** `since`: whose ramp or player took it, if that was someone else's. `file`: see `Taken`. */
interface TakenHere { node: Ref; setting: string; curve: boolean; file?: "curve" | "song"; since?: string; comes?: { at?: number } }

/** A setting's name inside a sentence, as dawai's own sentences have it: “pre-delay”, but “FM amount”. */
export const inSentence = (name: string) => (/^.\p{Lu}/u.test(name) ? name : name.slice(0, 1).toLowerCase() + name.slice(1));

const ticks = (beat: number) => Math.round(beat * TICKS_PER_QUARTER);
const WRONG = { missing: "Sample missing", cant_be_read: "Sample can’t be read", doesnt_fit: "Not enough memory" };
const megabytes = (bytes: number) => `${Math.ceil(bytes / 1e6)} MB`;
/** A sample's name and what's wrong with it. */
function reason(name: string, n: NotLoaded) {
  if (n.how === "cant_be_read") return `“${name}” can’t be read: ${n.why}`;
  if (n.how === "doesnt_fit") return `“${name}”: not enough memory. It needs ${megabytes(n.needs)}, and ${megabytes(Math.max(0, n.limit - n.used))} is free.`;
  return `“${name}” is ${n.how}`;
}

export const byOrder = (a: { order: number; id: Ref }, b: { order: number; id: Ref }) => a.order - b.order || (a.id < b.id ? -1 : 1);
/** Where an id stands among those of its kind: the oldest first. */
const number = (id: Ref) => Number(/\d+$/.exec(id)?.[0] ?? Infinity);
const byTime = (a: { at: number }, b: { at: number }) => a.at - b.at;

/** The list as it was if it still has the same things in it. */
const kept = <T>(was: T[] | undefined, now: T[]) => (was && was.length === now.length && was.every((x, i) => x === now[i]) ? was : now);

const NONE: ReadonlySet<Ref> = new Set();

/** Since whose turn automation is off, as a knob and its lane say it. */
export const turnedIt = (name: string) => `${name} turned it`;

export class Shown {
  readonly #held: Held;
  readonly #nodes: ReadonlyMap<string, NodeInfo>;
  readonly #moving?: (node: Ref, setting: string) => number | undefined;
  readonly #mover?: (node: Ref, setting: string) => Mover | undefined;
  readonly #next?: (node: Ref, setting: string) => WillSet | undefined;
  readonly #swing?: (node: Ref, setting: string) => readonly [number, number] | undefined;
  readonly #reading?: (node: Ref, id: string) => readonly [number, number] | undefined;
  readonly #curves: Curves;
  readonly #clips = new Map<Ref, Clip>();
  readonly #notes = new Map<Ref, Note[]>(); // of each clip
  readonly #placed = new Map<Ref, Placed>();
  readonly #tracks = new Map<Ref, Track>();
  #song: Music | undefined;
  #timing: Music["time"] | undefined; // the song's, while it's being made and after
  #names = noteNames("No key");
  #waiting: ReadonlySet<Ref> = NONE; // the clips that haven't landed
  /** By node and setting, what can be given back. */
  #taken = new Map<string, TakenHere>();
  /** Those of them that your own hand is on just now. There's no way back from them yet, but a line has stopped moving them. */
  #mine = new Map<string, Ref>();
  readonly #retaken = new Set<Ref>(); // the nodes to make again because of that
  #told: readonly NotLoaded[] = [];
  #unheard = new Map<Ref, NotLoaded>(); // the same, by sample
  #failed: ReadonlySet<Ref> = NONE;
  #relacked = false; // that has changed since the song was last made

  /** `moving`: where something has a setting now, if that's elsewhere than the song says. `mover`: what that is, if it's known.
   *  `next`: what a change that waits will set it to. `swing`: the least and the most that a cable has it at now.
   *  `reading`: what a device shows of itself, such as how far it turns the sound down. */
  constructor(held: Held, nodes: readonly NodeInfo[], moving?: (node: Ref, setting: string) => number | undefined, mover?: (node: Ref, setting: string) => Mover | undefined, next?: (node: Ref, setting: string) => WillSet | undefined, swing?: (node: Ref, setting: string) => readonly [number, number] | undefined, reading?: (node: Ref, id: string) => readonly [number, number] | undefined) {
    this.#held = held;
    this.#next = next;
    this.#swing = swing;
    this.#reading = reading;
    this.#mover = mover;
    this.#moving = moving;
    this.#nodes = new Map(nodes.map((n) => [n.id, n]));
    this.#curves = new Curves(held, this.#nodes, (n) => nameOf(n, this.#nodes.get(n.is)));
    held.changes(); // it all has to be made anyway
  }

  /** Whose setting a lane is, by its id. */
  lane(id: string) { return this.#curves.at(id); }
  stutter(track: string) { return this.#curves.stutter(track); }
  hand(moved: Moved): { id: string; value: number; text: string; again?: string } | undefined {
    const hand = this.#curves.hand(moved), again = hand && this.#again(this.#taken.get(hand.id));
    return again ? { ...hand, again } : hand;
  }
  /** Where its automation has a setting again by itself: "at bar 17". */
  #again(t?: TakenHere) {
    return t?.comes && (t.comes.at === undefined ? "at the next Play" : `at bar ${this.#timing!.barAt(ticks(t.comes.at))}`);
  }

  /** What dawai says is taken from the song. `you`: a hand of your own that's still on shows nothing until it lets go.
   *  `name`: what someone is called. */
  takes(taken: readonly Taken[], you: string, name: (who: string) => string) {
    const mine = new Map(taken.flatMap((t): [string, Ref][] => (t.does === "hand" && t.on && t.by === you && t.back === "curve" ? [[`${t.set} ${t.field.slice("set.".length)}`, t.set]] : [])));
    for (const [all, other] of [[this.#mine, mine], [mine, this.#mine]] as const) for (const [key, node] of all) if (!other.has(key)) this.#retaken.add(node);
    this.#mine = mine;
    const now = new Map(taken.flatMap((t): [string, TakenHere][] => {
      if (t.does === "hand" && t.on && t.by === you) return [];
      const setting = t.field.slice("set.".length);
      const since = t.by === you || (t.does === "hand" && t.on) ? undefined : t.does === "hand" ? turnedIt(name(t.by)) : `${name(t.by)}’s ${t.does === "ramp" ? "fade" : t.does}`;
      return [[`${t.set} ${setting}`, { node: t.set, setting, curve: t.back === "curve", ...(t.file && { file: t.file }), ...(since && { since }), ...(t.comes_back && { comes: t.comes_back }) }]];
    }));
    for (const [all, other] of [[this.#taken, now], [now, this.#taken]] as const) for (const [key, t] of all) if (JSON.stringify(t) !== JSON.stringify(other.get(key))) this.#retaken.add(t.node);
    this.#taken = now;
  }

  /** The samples that can't be heard now, as dawai last said. */
  lacks(all: readonly NotLoaded[]) {
    if (all === this.#told) return;
    this.#told = all;
    const now = new Map(all.map((n): [Ref, NotLoaded] => [n.sample, n]));
    const changed = new Set([...this.#unheard.keys(), ...now.keys()].filter((id) => JSON.stringify(this.#unheard.get(id)) !== JSON.stringify(now.get(id))));
    this.#unheard = now;
    if (!changed.size) return;
    this.#relacked = true;
    for (const x of [...this.#held.all("node"), ...this.#held.all("entry")]) if (this.#samples(x).some((s) => changed.has(s))) this.#retaken.add(x.id);
  }

  /** The nodes that failed and are off, as dawai last said. */
  fails(all: readonly Failed[]) {
    if (!all.length && !this.#failed.size) return;
    const now = new Set<Ref>(all.map((f) => f.node));
    for (const id of new Set([...this.#failed, ...now])) if (this.#failed.has(id) !== now.has(id) && this.#held.is(id, "node")) this.#retaken.add(id);
    this.#failed = now;
  }

  /** The samples that a node's or an entry's settings name, also by a slice of one. */
  #samples(x: Of<"node"> | Of<"entry">): Ref[] {
    return Object.values(x.set ?? {}).flatMap((v) => {
      if (typeof v !== "object" || !("id" in v)) return [];
      const id = this.#held.is(v.id, "entry")?.in ?? v.id;
      return this.#held.is(id as Ref, "sample") ? [id as Ref] : [];
    });
  }

  /** What's wrong with the samples these play, with all that's in them. */
  #lack(nodes: Of<"node">[]): Lack | undefined {
    if (!this.#unheard.size) return undefined;
    const played = new Set<Ref>();
    const add = (n: Of<"node">) => {
      for (const x of [n, ...this.#held.naming(n.id, "entry").filter((e) => e.in === n.id)]) for (const s of this.#samples(x)) played.add(s);
      for (const inside of this.#held.naming(n.id, "node")) if (inside.in === n.id) add(inside);
    };
    nodes.forEach(add);
    const unheard = [...played].sort((a, b) => number(a) - number(b)).flatMap((id) => { const n = this.#unheard.get(id); return n ? [n] : []; });
    const bad = unheard.filter((n) => n.how !== "loading"), told = bad.length ? bad : unheard;
    if (!told.length) return undefined;
    const all = unheard.length === played.size, gone = bad.length === played.size, how = new Set(bad.map((n) => n.how)), some = `${bad.length} sample${bad.length > 1 ? "s" : ""}`;
    const says = !bad.length ? "Loading" : gone && how.size === 1 ? WRONG[[...how][0] as keyof typeof WRONG] : `${some} ${!gone && how.size === 1 && how.has("missing") ? "missing" : "not heard"}`;
    const why = told.slice(0, 3).map((n) => reason(this.#held.is(n.sample, "sample")!.name, n)).join("\n") + (told.length > 3 ? `\nand ${told.length - 3} more` : "");
    return { says, why, ...(bad.length && { wrong: true as const }), ...(all && { all: true as const }) };
  }

  /** What a setting is called where it isn't beside its control: "Bass cutoff", "Bass level", or a macro's name. */
  named(node: Ref, setting: string): string {
    const n = this.#held.is(node, "node");
    if (!n) return "A setting";
    if (n.is === "macro") return n.name;
    let at = n.in as Ref;
    for (let box = this.#held.is(at, "node"); box; box = this.#held.is(at, "node")) at = box.in as Ref;
    const track = at === "main" ? "Master" : (this.#held.is(at, "track")?.name ?? "Track");
    if (n.is === "feed") {
      const to = this.#held.naming(node, "cable").find((w) => w.from === node);
      const name = to && this.#held.is(to.to, "track")?.name; // its cable can be gone
      return `${track} ${name ? `${name} ` : ""}send`;
    }
    return `${track} ${inSentence(this.#nodes.get(n.is)?.settings.find((s) => s.id === setting)?.name ?? setting)}`;
  }

  /** The track a device is on, also from inside a Notes box, and what it's called. */
  onTrack(node: Ref): { id: Ref; name: string } | undefined {
    const n = this.#held.is(node, "node"), id = n && this.#trackOf(n);
    const name = id === "main" ? "Master" : id && this.#held.is(id, "track")?.name;
    return name ? { id: id!, name } : undefined;
  }

  /** A setting as a sentence about several calls it: "Hats: Level", or a macro's name. A box's setting has a second, longer
   *  name, with the box, for when two in one sentence would read the same: "Bass: Filter cutoff". */
  called(node: Ref, setting: string): [string, string?] {
    const n = this.#held.is(node, "node"), info = n && this.#nodes.get(n.is);
    if (!n) return [`A device that’s gone: ${setting}`];
    if (n.is === "macro") return [n.name];
    const at = this.#trackOf(n), track = at === "main" ? "Master" : (this.#held.is(at, "track")?.name ?? "Track");
    if (n.is === "feed") {
      const to = this.#held.naming(node, "cable").find((w) => w.from === node);
      return [`${track}: ${(to && this.#held.is(to.to, "track")?.name) ?? ""} send`];
    }
    const s = info?.settings.find((x) => x.id === setting)?.name ?? setting;
    return [`${track}: ${s}`, n.own ? undefined : `${track}: ${nameOf(n, info)} ${inSentence(s)}`];
  }

  /** The same object as last time if nothing in it has changed. `waiting`: what's new and hasn't landed yet. */
  music(waiting: ReadonlySet<Ref> = NONE): Music {
    const changes = new Map(this.#held.changes()), stale = new Set<Ref>(), has = new Set<Kind>(), first = !this.#song;
    for (const id of [...waiting, ...this.#waiting]) if (waiting.has(id) !== this.#waiting.has(id) && !changes.has(id)) changes.set(id, this.#held.get(id));
    this.#waiting = waiting;
    for (const id of this.#retaken) if (!changes.has(id)) changes.set(id, this.#held.get(id));
    this.#retaken.clear();
    if (!first && !changes.size && !this.#relacked) return this.#song!;
    this.#relacked = false;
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
      // A send is called by the track it goes to.
      if (now?.kind === "track" && was?.kind === "track" && was.name !== now.name) for (const w of this.#held.naming(id, "cable")) if (w.to === id) touch(w.from);
      if (now?.kind === "node" && now.is === "macro" && was?.kind === "node" && was.name !== now.name) for (const w of this.#held.naming(id, "cable")) touch(w.from === id ? w.to : w.from);
    }
    for (const id of stale) { this.#clips.delete(id); this.#placed.delete(id); }
    for (const [id, was] of changes) for (const x of [was, this.#held.get(id)]) if (x?.kind === "note") this.#notes.delete(x.in);
    for (const id of this.#notes.keys()) if (!this.#held.is(id, "clip")) this.#notes.delete(id);
    // A track's place in another's sound, or its name, can show there: only its own macros and triggers, which are few.
    const all = this.#held.all("track").filter((t) => t.id !== "main").sort(byOrder), rows = this.#held.all("row").sort(byOrder);
    // A note in a box's settings is named by the key.
    const key = this.#held.is("song", "song")?.key, renamed = !first && (key || undefined) !== this.#song!.key;
    this.#names = noteNames(key ?? "No key");
    const everyone = first || renamed || has.has("row") || has.has("sample");
    this.#curves.start(stale, this.#names, waiting);
    for (const id of this.#tracks.keys()) if (!this.#held.is(id, "track")) this.#tracks.delete(id);
    const was = this.#song, timed = first || has.has("tempo") || has.has("signature"), time = timed ? this.#time() : was!.time;
    this.#timing = time;
    const tracks = kept(this.#song?.tracks, all.map((t) => {
      const was = this.#tracks.get(t.id);
      if (was && !everyone && !stale.has(t.id)) return was;
      const now = this.#track(t, rows, was);
      this.#tracks.set(t.id, now);
      return now;
    }));
    const recordings = first || has.has("sample") || has.has("entry") || has.has("node") ? same(was?.recordings, this.#recordings()) : was!.recordings;
    const loading = [...this.#unheard.values()].filter((n) => n.how === "loading" && this.#held.is(n.sample, "sample")).length;
    const song = this.#held.is("song", "song");
    const end = tracks.reduce((most, t) => t.placed.reduce((m, p) => Math.max(m, p.from + p.beats), most), 0), bars = end ? time.barAt(ticks(end) - 1) : 0;
    const tempos = timed ? this.#held.all("tempo").sort(byTime).map(({ id, at, bpm, then }) => ({ id, at, bpm, glides: then === "line" })) : was!.tempos;
    const signatures = timed ? this.#held.all("signature").sort(byTime).map(({ id, at, top, bottom }) => ({ id, at, top, bottom })) : was!.signatures;
    return (this.#song = {
      name: song?.name ?? "", ...(loading && { loading: { done: recordings!.length - loading, of: recordings!.length } }), ...(song?.key && { key: song.key }), ...(song?.end !== undefined && { end: song.end }), ...(song?.aim !== undefined && { aim: song.aim }), ...(song?.about && { about: song.about }), tempos, signatures,
      off: same(was?.off, [...this.#taken.values()].filter((t) => t.curve && !t.comes && this.#held.is(t.node, "node")).map((t) => this.named(t.node, t.setting))),
      apart: same(was?.apart, this.#apart()),
      bars, time, tracks, made: same(was?.made, this.#made()), rows: kept(was?.rows, rows.map((r) => was?.rows?.find((o) => o.id === r.id && o.name === r.name) ?? { id: r.id as string, name: r.name })), recordings, master: everyone || stale.has("main") ? same(was?.master, this.#master(was?.master)) : was!.master,
      sections: !timed && !has.has("section") && bars === was!.bars ? was!.sections : this.#sections(time, bars),
      ...this.#knobs(was, !!first || has.has("node") || has.has("cable") || has.has("track") || has.has("curve") || has.has("player") || has.has("rack")),
      shared: first || renamed || has.has("curve") || has.has("point") || has.has("node") || has.has("cable") ? this.#curves.shared(was?.shared) : was!.shared,
    });
  }

  /** The players, the oldest first. Two that would read the same say which clip too. */
  #made(): Made[] {
    const all = this.#held.all("player").sort((a, b) => number(a.id) - number(b.id)).map((p) => {
      const on = p.on as Ref, clip = this.#held.is(on, "clip"), track = clip && this.#held.is(clip.in as Ref, "track")?.name;
      const where = p.setting !== undefined ? this.called(on, p.setting)[0] : clip ? (track ?? "a track") : "the song";
      const node = this.#held.is(on, "node");
      return { id: p.id as string, name: p.name, ...(node && this.#trackOf(node) === "main" && { master: true as const }), what: `${p.name} on ${where}`, clip: clip?.name, when: clip ? "every loop" : "every 4 bars", by: p.by, ...(p.setting !== undefined && { setting: true as const }), ...(clip && { onClip: true as const }) };
    });
    return all.map(({ clip, ...one }, _, made) => (clip && made.filter((o) => o.what === one.what).length > 1 ? { ...one, what: one.what.replace(/ on ([^]*)$/, ` on “${clip}”, $1`) } : one));
  }

  #recordings() {
    const number = (id: string) => Number(/\d+$/.exec(id)?.[0] ?? 0);
    // Who plays each recording, itself or a slice of it.
    const users = new Map<Ref, Set<Ref>>();
    for (const x of [...this.#held.all("node"), ...this.#held.all("entry")]) {
      if (x.kind === "entry" && x.list === "slices") continue;
      const node = (x.kind === "entry" ? x.in : x.id) as Ref;
      for (const sample of this.#samples(x)) users.set(sample, (users.get(sample) ?? new Set()).add(node));
    }
    return this.#held.all("sample").map((s) => {
      const long = s.beats ?? s.frames / s.rate, unit: "beat" | "second" = s.beats === undefined ? "second" : "beat";
      const cuts = this.#held.naming(s.id, "entry").filter((e) => e.list === "slices").map((e) => ({ id: e.id as string, at: Number(e.set?.at ?? 0) })).sort((a, b) => a.at - b.at)
        .map(({ id, at }) => { const x = Math.round((at * long / s.frames) * 1000) / 1000; return { id, at, text: `${x} ${unit}${x === 1 ? "" : "s"}` }; });
      const by = [...(users.get(s.id) ?? [])].flatMap((id) => { const n = this.#held.is(id, "node"); return n ? [{ id: id as string, name: nameOf(n, this.#nodes.get(n.is)) }] : []; });
      return { id: s.id as string, name: s.name, seconds: s.frames / s.rate, ...(s.loop_from !== undefined && s.loop_to !== undefined && { loops: true as const }), frames: s.frames, long, unit, cuts, users: by };
    }).sort((a, b) => number(a.id) - number(b.id));
  }

  /** As dawai decides it for `add_sound`: nothing on it gives sound and takes none in, a Notes box counts, and nothing is sent to it. */
  #free(t: Of<"track">, nodes: Of<"node">[]) {
    const makes = (n: Of<"node">) => { const i = this.#nodes.get(n.is); return !n.own && !!i && (i.holds || (i.gives === "sound" && !i.inputs.includes("sound"))); };
    const sent = this.#held.naming(t.id, "cable").some((w) => w.to === t.id && (w.into ?? "sound") === "sound" && !nodes.some((n) => n.id === w.from));
    return !sent && !nodes.some(makes);
  }

  #time() {
    return new TimeMap(this.#held.all("signature").map(({ at, top, bottom }) => ({ at: ticks(at), top, bottom })), this.#held.all("tempo").map(({ at, bpm, then }) => ({ at: ticks(at), bpm, glides: then === "line" })));
  }

  /** Each lasts until the next, and the last one until the song ends. */
  #sections(time: TimeMap, bars: number): Song["sections"] {
    const all = this.#held.all("section").sort(byTime).map(({ id, at, name }) => ({ id, name, at, bar: time.barAt(ticks(at)) - 1 }));
    return all.map((s, i) => ({ ...s, bars: Math.max(0, (all[i + 1]?.bar ?? bars) - s.bar) }));
  }

  #track(t: Of<"track">, grid: Of<"row">[], was?: Track): Track {
    const held = this.#held, own = (is: string) => nodes.find((n) => n.own && n.is === is);
    const nodes = held.naming(t.id, "node").filter((n) => n.in === t.id), clips = held.naming(t.id, "clip"), inRow = new Map(clips.map((c) => [c.row, c]));
    const slots = grid.map((r) => { const c = inRow.get(r.id); return c && this.#clip(c); });
    while (slots.length && !slots.at(-1)) slots.pop();
    const strip = own("level"), [level, pan] = ["level", "pan"].map((id) => this.#settings(strip).find((s) => s.id === id)), mute = own("mute");
    const levelBy = this.#movers(strip, "level", level), panBy = this.#movers(strip, "pan", pan);
    const muteBack = this.#settings(mute).find((s) => s.id === "mute")?.back;
    const muteComing = mute && (() => { const next = this.#next?.(mute.id, "mute"); return next && { change: next.change, to: Number(next.to), text: "" }; });
    const goes = this.#goes(t, nodes), sound = this.#sound(t, nodes, was), drums = this.#rows(sound.nodes, was?.rows), lack = this.#lack(nodes);
    const main = t.id === "main", automation = this.#curves.track(t, sound, was?.automation);
    return {
      id: t.id, name: t.name, colour: t.colour, ...(drums && { rows: drums }), ...(lack && { lack }), ...(sound.plays ? {} : { noNotes: true }), ...(this.#free(t, nodes) && { free: true }),
      clips: kept(was?.clips, slots),
      placed: kept(was?.placed, clips.filter((c) => c.at !== undefined).sort((a, b) => a.at! - b.at!).map((c) => this.#place(c))),
      level: level?.value ?? 0, levelStart: level?.start, levelText: level?.text ?? "", ...(level?.read && { levelRead: level.read }), ...(level?.round && { levelRound: level.round }), ...(level?.at && { levelAt: level.at, levelSays: level.says, levelMover: level.mover, levelComing: level.coming }), ...(levelBy && { levelBy }), ...(level?.cabled && { levelCabled: level.cabled }), ...(pan?.cabled && { panCabled: pan.cabled }), ...(level?.back && { levelBack: level.back }),
      pan: pan?.value ?? 0.5, panText: side(pan?.value ?? 0.5), ...(pan?.read && { panRead: pan.read }), ...(pan?.round && { panRound: pan.round }), ...(pan?.at && { panAt: pan.at, panSays: side, panMover: pan.mover, panComing: () => { const c = pan.coming?.(); return c && { ...c, text: side(c.to) }; } }), ...(panBy && { panBy }), ...(pan?.back && { panBack: pan.back }), ...(muteBack && { muteBack }), ...(muteComing && { muteComing }), muted: mute?.set?.mute === true,
      goes: kept(was?.goes, goes), ...(nodes.some((n) => n.is === "delay") && { delays: true as const }),
      mixes: sound.mixes, ...(sound.alsoMixes && { alsoMixes: sound.alsoMixes }), ...(sound.late !== undefined && { late: sound.late }), ...(sound.goesBack && { goesBack: sound.goesBack }), ...(!sound.reached && { unreached: true }), nodes: sound.nodes, controls: sound.controls, automation, fills: main ? [] : this.#curves.fills(t.id),
    };
  }

  /** Each cable from the track, or from something on it, to a track or to Master. Through a `feed` it's a send. */
  #goes(t: Of<"track">, nodes: Of<"node">[]): Goes[] {
    const held = this.#held;
    return [t.id as Ref, ...nodes.map((n) => n.id as Ref)].flatMap((from) => held.naming(from, "cable").flatMap((w): Goes[] => {
      if (w.from !== from || w.to === t.id || !held.is(w.to, "track")) return [];
      const feed = held.is(w.from, "node");
      const level = feed?.is === "feed" ? this.#settings(feed).find((s) => s.id === "level") : undefined;
      if (!feed || !level) return [{ id: w.id, to: w.to as string }];
      const arrives = held.naming(feed.id, "cable").filter((c) => c.to === feed.id && c.from === t.id);
      const movedBy = this.#movers(feed, "level", level), { id: _, ...setting } = level;
      const plain = arrives.length > 0 && held.naming(feed.id, "cable").every((c) => (c.from === feed.id ? c.to !== t.id && !!held.is(c.to, "track") : (c.into ?? "sound") !== "sound" || c.from === t.id));
      return [{ id: w.id, to: w.to as string, send: { node: feed.id, level: { ...setting, ...(movedBy && { movedBy }) }, ...(arrives[0] && { tap: arrives[0].tap ?? "after" }), cables: arrives.map((c) => c.id), ...(plain && { plain: true as const }) } }];
    }));
  }

  /** What a file would have otherwise than what's heard now. Which those are is dawai's to say. */
  #apart(): Apart[] {
    return [...this.#taken.values()].flatMap((t) => {
      const n = t.file && this.#held.is(t.node, "node");
      if (!n) return [];
      const s = t.file === "song" && this.#nodes.get(n.is)?.settings.find((x) => x.id === t.setting);
      return [{ name: this.named(t.node, t.setting), ...(s && { has: this.#reads(s, n.set).text }), ...(this.#trackOf(n) === "main" && { master: true as const }) }];
    });
  }

  /** Made as a track is, without what only a track has. */
  #master(was?: Master): Master | undefined {
    const t = this.#held.is("main", "track"), strip = this.#held.naming("main", "node").find((n) => n.in === "main" && n.own && n.is === "level");
    if (!t || !this.#settings(strip).some((s) => s.id === "level")) return undefined;
    const now = this.#track(t, [], was as Track | undefined);
    this.#tracks.set(t.id, now); // what a macro moves of it is found as on a track
    const { colour: _, free: __, noNotes: ___, goes: ____, unreached: _____, ...master } = now;
    const after = master.late === undefined ? [] : master.nodes.slice(master.late);
    return { ...master, ...(after.some((n) => this.#held.is(n.id as Ref, "node")?.is === "limiter") && { limited: true as const }) };
  }

  #curved(n: Of<"node"> | undefined, setting: string) {
    return !!n && this.#held.naming(n.id, "curve").some((c) => c.node === n.id && c.setting === setting);
  }

  /** What else moves a setting, by name if it's one thing. A line is "automation", wherever it is and however many there are,
   *  unless it's off: then what's there is what's heard. */
  #movers(n: Of<"node"> | undefined, setting: string, now?: { back?: { held?: string } }): string | undefined {
    if (!n) return undefined;
    const by = this.#held.naming(n.id, "cable").flatMap((w) => {
      const from = w.to === n.id && w.into === setting ? this.#held.is(w.from, "node") : undefined;
      return from ? [nameOf(from, this.#nodes.get(from.is))] : [];
    });
    const off = (!!now?.back && now.back.held === undefined) || this.#mine.has(`${n.id} ${setting}`);
    if (this.#curved(n, setting) && !off) by.push("automation");
    return by.length > 1 ? `${by.length} things` : by[0];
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

  /** Those of every Notes box, in the order Sound has the boxes. A note that's named more than once goes by its first name. */
  #rows(nodes: Node[], was?: DrumRow[]): DrumRow[] | undefined {
    const all = new Map<number, DrumRow>();
    for (const n of nodes) {
      const lines = this.#held.naming(n.id as Ref, "entry").filter((e) => e.list === "rows").sort((a, b) => a.order! - b.order! || (a.id < b.id ? -1 : 1));
      for (const { set = {} } of lines) { const note = Number(set.note ?? 0); if (!all.has(note)) all.set(note, { name: String(set.name ?? ""), note }); }
    }
    return all.size ? same(was, [...all.values()]) : undefined;
  }

  /** The boxes sound goes through, in the order it does, and the controls that move them. What's inside a Notes box comes right
   *  after it. */
  #sound(t: Of<"track">, own: Of<"node">[], was?: Track) {
    const held = this.#held, info = (n: { is: string }) => this.#nodes.get(n.is), into = new Map<Ref, Of<"cable">[]>(), from = new Map<Ref, Of<"cable">[]>();
    const top = own.filter((n) => !n.own), loose = new Map<Ref, "out" | "in">(), inOrder: Of<"node">[] = [], boxOf = new Map<Ref, Ref>(), closing = new Set<Ref>();
    /** These and what's in them. `box`: the Notes box on the track that they're in. */
    const add = (nodes: Of<"node">[], box?: Ref) => {
      for (const n of nodes) for (const w of held.naming(n.id, "cable")) {
        if (w.to === n.id) into.set(n.id, [...(into.get(n.id) ?? []), w]);
        if (w.from === n.id) from.set(n.id, [...(from.get(n.id) ?? []), w]);
      }
      for (const [id, why] of this.#loose(nodes, into, from)) loose.set(id, why);
      const along = this.#along(nodes, into, from, closing);
      for (const n of [...along.filter((n) => !loose.has(n.id)), ...along.filter((n) => loose.has(n.id))]) {
        inOrder.push(n);
        if (box) boxOf.set(n.id, box);
        if (info(n)?.holds) add(held.naming(n.id, "node").filter((x) => x.in === n.id), box ?? n.id);
      }
    };
    add(top);
    // What the track's level goes on into, such as Master's limiter, comes after the mixer.
    const level = own.find((n) => n.own && n.is === "level"), past = new Set<Ref>(level ? [level.id] : []);
    for (const id of past) for (const w of held.naming(id, "cable")) if (w.from === id && (w.into ?? "sound") === "sound" && held.is(w.to, "node") && !held.is(w.to, "node")!.own) past.add(w.to as Ref);
    const isLate = (n: Of<"node">) => n !== level && past.has(n.id) && !loose.has(n.id);
    const audible = inOrder.filter((n) => info(n)?.gives !== "control");
    // They go after all that's joined up before the level, and before what isn't joined to anything on the track.
    const rest = audible.filter((n) => !isLate(n)), cut = rest.findIndex((n) => loose.has(n.id) && !boxOf.has(n.id));
    const heard = rest.toSpliced(cut < 0 ? rest.length : cut, 0, ...audible.filter(isLate));
    const first = heard.findIndex(isLate), late = first < 0 ? undefined : first, boxes = heard.filter((n) => info(n)?.holds && !boxOf.has(n.id));
    // Several boxes called "Notes box" tell nobody anything, so each goes by the first thing in it that's heard.
    const called = (n: Of<"node">) => { const first = boxes.length > 1 && boxes.includes(n) && !isNamed(n, info(n)) && heard.find((x) => boxOf.get(x.id) === n.id); return this.#sendName(first || n) ?? nameOf(first || n, info(first || n)); };
    const up = (n?: Of<"node">) => n && heard.find((x) => x.id === n.in), within = (n: Of<"node"> | undefined, box: Of<"node">): boolean => !!n && (n === box || within(up(n), box));
    const looseAt = (n?: Of<"node">): Of<"node"> | undefined => n && (loose.has(n.id) ? n : looseAt(up(n)));
    const at = new Map(heard.map((n, i) => [n.id as Ref, i])), parts = new Set(own.filter((n) => n.own).map((n) => n.id as Ref));
    /** The boxes that are heard where a box's sound is: a Notes box is heard by what in it goes out of it. */
    const heardFrom = (id: Ref): Ref[] => {
      if (!at.has(id)) return [];
      const out = info(heard[at.get(id)!]!)?.holds ? (into.get(id) ?? []).flatMap((w) => (at.has(w.from as Ref) && held.is(w.from, "node")?.in === id && this.#carries(w) ? [w.from as Ref] : [])) : [];
      return out.length ? out : [id];
    };
    /** The places of all whose sound goes into this one, but for what goes back. */
    const sources = (n: Of<"node">) => [...new Set((into.get(n.id) ?? []).flatMap((w) => (!this.#carries(w) || closing.has(w.id) || held.is(w.from, "node")?.in === n.id ? [] : heardFrom(w.from as Ref))))].map((id) => at.get(id)!).sort((a, b) => a - b);
    /** Which one the sound comes from that goes into this one: the one before, or a Notes box that it's in. What isn't joined
     *  up is passed over. */
    const source = (n: Of<"node">, i: number) => {
      const j = loose.has(n.id) ? i - 1 : heard.findLastIndex((x, j) => { const l = looseAt(x); return j < i && (!l || within(n, l)); }), before = heard[j];
      if (!before || (loose.has(n.id) && !looseAt(before))) return undefined;
      if (n.in === before.id) return loose.has(n.id) ? undefined : j;
      return sources(n).includes(j) ? j : undefined;
    };
    /** What goes to the track's own end, before its level. */
    const mixing = [...new Set(heard.flatMap((n, i) => (!boxOf.has(n.id) && !isLate(n) && from.get(n.id)?.some((w) => parts.has(w.to as Ref) && this.#carries(w)) ? heardFrom(n.id).filter((id) => !looseAt(heard[at.get(id)!])) : [])))].map((id) => at.get(id)!).sort((a, b) => a - b);
    const nameAt = new Map([...heard.map((n) => [n.id as Ref, called(n)] as const), ...inOrder.filter((n) => info(n)?.gives === "control").map((n) => [n.id as Ref, nameOf(n, info(n))] as const)]);
    const here = [...nameAt].map(([id, name]) => ({ id: id as string, name }));
    /** Where a box's sound goes: its cables, in the order they were made. */
    const ways = (n: Of<"node">): { ways: SoundWay[]; sends?: true; moving?: string[] } => {
      let sends = false as boolean; // set on the way
      const all = [...(from.get(n.id) ?? [])].sort(byAge).flatMap((w): SoundWay[] => {
        if (w.into === "trigger") return [];
        const there = held.is(w.to, "node"), own = parts.has(w.to as Ref);
        if (there && (own || nameAt.has(there.id as Ref)) && !this.#carries(w)) {
          const knob = this.#link(w, t.id, here);
          return knob ? [{ id: w.id, to: knob.to!, says: knob.says, knob }] : [];
        }
        // After the level, the end can't be picked again, so a way there stays.
        if (own) return [{ id: w.id, to: t.id, says: isLate(n) ? `The end of ${t.name}` : "The mixer", ...(isLate(n) && { stays: true as const }) }];
        const name = nameAt.get(w.to as Ref);
        if (name === undefined) { sends = true; return []; }
        return [{ id: w.id, to: w.to as string, says: w.to === n.in ? `Out of ${name}` : name }];
      });
      const moving = [...new Set(all.flatMap((w) => (w.knob && nameAt.has(w.to as Ref) ? [w.to] : [])))];
      return { ways: all, ...(sends && { sends }), ...(moving.length && { moving }) };
    };
    const order = this.#order(heard, (n) => !!looseAt(n), from, closing);
    if (t.id === "main") this.#pastLevel(order, own, closing);
    const goesBack = this.#goesBack(heard, from, closing);
    const nodes = kept(was?.nodes, heard.map((n, i) => {
      const by = source(n, i), why = loose.get(n.id), fed = sources(n).filter((j) => j !== by).map((j) => heard[j]!.id as string);
      return this.#node(n, was?.nodes, { name: called(n), ...(info(n)?.holds && { holds: true }), ...(boxOf.has(n.id) && { inside: boxOf.get(n.id)! }), ...(i > 0 && by === undefined && i !== late && { apart: true }), ...(by !== undefined && by !== i - 1 && { after: by }), ...(fed.length && { fed }),
        ...(info(n)?.gives === "sound" && ways(n)), ...(info(n)?.inputs.includes("sound") && { takes: true }),
        ...(why && { loose: why, state: n.on ? "Not connected" : "Off, not connected" }), ...(!why && looseAt(n) && { inLoose: true }), ...(order.has(n.id) && { order: order.get(n.id)! }) });
    }));
    const mixes = mixing.at(-1) ?? -1, alsoMixes = mixing.slice(0, -1).map((i) => heard[i]!.id as string);
    // Sound from another track goes straight on to the mixer, unless something here takes it first.
    const comes = own.find((n) => n.own && n.is === "in"), reached = mixes >= 0 || (held.naming(t.id, "cable").some((w) => w.to === t.id && (w.into ?? "sound") === "sound") && !!comes && held.naming(comes.id, "cable").some((w) => w.from === comes.id && parts.has(w.to as Ref)));
    // A rack's knobs are on the rack. A macro that's on the track and in none, such as one left by "Ungroup", is a control here.
    const moving = inOrder.filter((n) => info(n)?.gives === "control" && !(n.is === "macro" && this.#rackOf(n)));
    const named = [...nodes, ...moving.map((n) => ({ id: n.id as string, name: nameOf(n, info(n)) }))];
    const controls: Control[] = moving.map((n) => {
      const cables = from.get(n.id) ?? [], links = [...cables].sort(byAge).flatMap((w) => this.#link(w, t.id, named) ?? []);
      // Under the first of what it moves.
      const [moves, ...more] = cables.flatMap((w) => {
        const node = heard.findIndex((h) => h.id === w.to), setting = node < 0 ? -1 : (info(heard[node]!)?.settings.findIndex((s) => s.id === w.into) ?? -1);
        return setting < 0 ? [] : [{ node, setting }];
      }).sort((a, b) => a.node - b.node || a.setting - b.setting);
      if (moves) {
        const also = [...new Set(more.map((x) => x.node))].filter((x) => x !== moves.node);
        return { ...this.#node(n), moves, links, ...(also.length && { also }) };
      }
      const [one] = links, what = links.length > 1 ? `${links.length} things` : one && (one.to === t.id ? `the ${inSentence(one.says)}` : one.says);
      const state = what === undefined ? (n.on ? "Not mapped" : "Off, not mapped") : n.on ? `Moves ${what}` : `Off, moves ${what}`;
      return this.#node(n, undefined, { state, links, ...(boxOf.has(n.id) && { inside: boxOf.get(n.id)! }) } as Partial<Control>);
    });
    // One that this window doesn't know may play notes, for all it can tell.
    return { nodes, mixes, alsoMixes: alsoMixes.length ? same(was?.alsoMixes, alsoMixes) : undefined, late, reached, goesBack: goesBack.length ? same(was?.goesBack, goesBack) : undefined, controls: same(was?.controls, controls), plays: top.some((n) => { const i = info(n); return !i || i.notes || i.holds; }) };
  }

  /** Whether a cable takes sound where it goes: it's no trigger, and moves no setting there. */
  #carries(w: Of<"cable">) {
    const to = this.#held.is(w.to, "node");
    return w.into !== "trigger" && !(to && this.#nodes.get(to.is)?.settings.some((s) => s.id === w.into));
  }

  /** The sound cables that go back, to a box before the one they come from or to that one itself, with the Delays that the
   *  sound goes round through. */
  #goesBack(heard: Of<"node">[], from: Map<Ref, Of<"cable">[]>, closing: ReadonlySet<Ref>): GoesBack[] {
    const byId = new Map(heard.map((n) => [n.id as Ref, n]));
    /** Everything a cable leads to from here, and here. */
    const after = (start: Ref) => {
      const seen = new Set([start]);
      for (const id of seen) for (const w of from.get(id) ?? []) seen.add(w.to as Ref);
      return seen;
    };
    return heard.flatMap((n) => (from.get(n.id) ?? []).flatMap((w): GoesBack[] => {
      const to = closing.has(w.id) && (w.into ?? "sound") === "sound" ? byId.get(w.to as Ref) : undefined;
      if (!to) return [];
      const round = [...after(to.id as Ref)].filter((id) => byId.get(id)?.is === "delay" && after(id).has(n.id as Ref));
      return [{ id: w.id, from: n.id, to: to.id, delays: round }];
    }));
  }

  /** Each effect that's joined up, with the effect it can change places with on either side: the one in the same place that
   *  its sound goes right into, if that's the only one, and the only one that goes into that. Where two effects go into one,
   *  neither side has one to change with, and that's `null`. The track's level and the edge of a Notes box aren't effects, so
   *  nothing changes places across them, but for Master's level: see `#pastLevel`. */
  #order(heard: Of<"node">[], isLoose: (n: Of<"node">) => boolean, from: Map<Ref, Of<"cable">[]>, closing: ReadonlySet<Ref>) {
    const effects = heard.filter((n) => { const i = this.#nodes.get(n.is); return !!i && !i.holds && i.gives === "sound" && i.inputs.includes("sound") && !isLoose(n); });
    const byId = new Map(effects.map((n) => [n.id as Ref, n]));
    const next = effects.map((n) => [n, (from.get(n.id) ?? []).flatMap((w) => { const to = (w.into ?? "sound") === "sound" && !closing.has(w.id) ? byId.get(w.to as Ref) : undefined; return to && to.in === n.in ? [to] : []; })] as const);
    const all = new Map<Ref, Order>(effects.map((n) => [n.id as Ref, {}]));
    for (const [n, [to, more]] of next) {
      if (!to || more) continue;
      if (next.filter(([, goes]) => goes.includes(to)).length > 1) { all.get(n.id)!.later = all.get(to.id)!.earlier = null; continue; }
      all.get(n.id)!.later = to.id;
      all.get(to.id)!.earlier = n.id;
    }
    return all;
  }

  /** On Master an effect also steps past the level, which counts as one place. `past`: what it goes after then, which is the
   *  level itself, or what goes into the level now, `in` when that's nothing else. */
  #pastLevel(order: Map<Ref, Order>, own: Of<"node">[], closing: ReadonlySet<Ref>) {
    const part = (is: string) => own.find((n) => n.own && n.is === is)?.id as Ref | undefined, mute = part("mute"), level = part("level");
    if (!mute || !level) return;
    const cables = (id: Ref, end: "to" | "from") => this.#held.naming(id, "cable").filter((w) => w[end] === id && (w.into ?? "sound") === "sound" && !closing.has(w.id));
    const [into, more] = cables(mute, "to"), [out, other] = cables(level, "from");
    if (!into) return;
    const step = (n: Ref, way: "earlier" | "later", after: Ref) => {
      const o = order.get(n)!;
      o[way] = more ? null : level;
      if (!more) o.past = { ...o.past, [way]: after };
    };
    for (const w of cables(mute, "to")) if (order.has(w.from as Ref)) step(w.from as Ref, "later", level);
    if (out && !other && order.has(out.to as Ref) && cables(out.to as Ref, "to").length === 1) step(out.to as Ref, "earlier", into.from as Ref);
  }

  /** Those that can't be heard as they're joined up, of the ones in one place, and why. What an effect listens to is no sound of
   *  its own. */
  #loose(nodes: Of<"node">[], into: Map<Ref, Of<"cable">[]>, from: Map<Ref, Of<"cable">[]>) {
    const byId = new Map(nodes.map((n) => [n.id as Ref, n])), info = (n: Of<"node">) => this.#nodes.get(n.is);
    /** Follows cables until one says yes. What it has been to already doesn't count, or a circle would never end. */
    const follow = (yes: (n: Of<"node">, on: (id: Ref) => boolean) => boolean) => {
      const go = (n: Of<"node">, been: Set<Ref>): boolean => yes(n, (id) => { const next = byId.get(id); if (!next) return true; if (been.has(id)) return false; been.add(id); return go(next, been); });
      return (n: Of<"node">) => go(n, new Set([n.id]));
    };
    // Whatever isn't among these is the mixer, another track or the Notes box they're in.
    const goes = follow((n, on) => info(n)?.gives === "control" || (from.get(n.id) ?? []).some((w) => on(w.to)));
    const comes = follow((n, on) => { const i = info(n); return !i || i.notes || i.holds || !i.inputs.includes("sound") || (into.get(n.id) ?? []).some((w) => (w.into ?? "sound") === "sound" && on(w.from)); });
    return nodes.flatMap((n): [Ref, "out" | "in"][] => (info(n)?.gives === "control" ? [] : !goes(n) ? [[n.id, "out"]] : !comes(n) ? [[n.id, "in"]] : []));
  }

  /** The cables that close a circle, going from where sound comes into these. A circle goes through a Delay, so one is where
   *  the sound goes back. */
  #closing(byId: Map<Ref, Of<"node">>, into: Map<Ref, Of<"cable">[]>, from: Map<Ref, Of<"cable">[]>) {
    const closing = new Set<Ref>(), at = new Map<Ref, "on" | "done">();
    const go = (id: Ref) => {
      at.set(id, "on");
      for (const w of (from.get(id) ?? []).filter((w) => byId.has(w.to as Ref)).sort((a, b) => number(a.to as Ref) - number(b.to as Ref))) {
        const there = at.get(w.to as Ref);
        if (there === "on") closing.add(w.id);
        else if (!there) go(w.to as Ref);
      }
      at.set(id, "done");
    };
    // First from those that nothing here goes into, or that something outside does, then from whatever is left.
    const all = [...byId.keys()].sort((a, b) => number(a) - number(b)), starts = (id: Ref) => !into.get(id)?.length || into.get(id)!.some((w) => !byId.has(w.from as Ref));
    for (const id of [...all.filter(starts), ...all]) if (!at.has(id)) go(id);
    return closing;
  }

  /** In the order the sound goes. What nothing goes into comes first, the oldest before the others. */
  #along(nodes: Of<"node">[], into: Map<Ref, Of<"cable">[]>, from: Map<Ref, Of<"cable">[]>, closing: Set<Ref>) {
    const byId = new Map(nodes.map((n) => [n.id as Ref, n]));
    for (const id of this.#closing(byId, into, from)) closing.add(id);
    const left = new Map(nodes.map((n) => [n.id as Ref, (into.get(n.id) ?? []).filter((w) => byId.has(w.from) && !closing.has(w.id)).length]));
    const out: Of<"node">[] = [];
    const inTurn = (some: Of<"node">[]) => some.sort((a, b) => number(a.id) - number(b.id)), ready = inTurn(nodes.filter((n) => !left.get(n.id)));
    for (let n = ready.shift(); n; n = ready.shift()) {
      out.push(n);
      // What comes after it stands right after it, before anything that only plays beside it.
      const next: Of<"node">[] = [];
      for (const w of from.get(n.id) ?? []) if (left.has(w.to) && !closing.has(w.id)) { left.set(w.to, left.get(w.to)! - 1); if (!left.get(w.to)) next.push(byId.get(w.to)!); }
      ready.unshift(...inTurn(next));
    }
    return out;
  }

  /** A send that's drawn as a device says where it goes, unless a person named it. dawai names one after its track, and a
   *  plain "Feed" has no name of its own. Only what's shown: songs and agents have it as it is. */
  #sendName(n: Of<"node">) {
    if (n.is !== "feed") return undefined;
    const to = this.#held.naming(n.id, "cable").find((w) => w.from === n.id), track = to && this.#held.is(to.to, "track")?.name; // its cable can be gone
    const own = n.name.replace(/ \d+$/, "").toLowerCase(); // a second one of the same name has a number
    if (!["", "feed", track?.toLowerCase()].includes(own) && n.name !== track) return undefined;
    return track ? `Send to ${track}` : "Send";
  }

  #node(n: Of<"node">, was?: Node[], more: Partial<Node> = {}): Node {
    const hears = this.#hears(n), recordings = this.#lines(n), drums = this.#drums(n), settings = this.#settings(n);
    const silent = recordings?.length === 0 || settings.some((s) => s.recording && !s.recording.id);
    const what = n.is === "feed" ? "Send" : this.#nodes.get(n.is)?.name;
    const now = { id: n.id, is: n.is, ...(what && { what }), name: this.#sendName(n) ?? nameOf(n, this.#nodes.get(n.is)), ...(this.#sendName(n) && { short: "Send" }), ...(hears && { hears }), ...(this.#rackOf(n) && { rack: this.#rackOf(n)!.id as string }), ...(recordings && { recordings }), ...drums, settings, ...(silent && { state: "No sample" }), ...(n.on ? {} : { state: "Off", off: true }), ...more, ...(n.on && this.#failed.has(n.id) && { state: "Failed, switched off" }) };
    Object.assign(now, this.#measured(n));
    const lack = !now.state && this.#lack([n]);
    if (lack) Object.assign(now, { state: lack.says, lack });
    const before = was?.find((x) => x.id === n.id);
    return before && JSON.stringify(before) === JSON.stringify(now) ? before : now;
  }

  /** A device's number for what it does to the sound, if it has one: dawai's list of nodes says which have. */
  #measured(n: Of<"node">): Pick<Node, "measured"> {
    const reading = this.#reading, shows = this.#nodes.get(n.is)?.shows?.find((s) => s.id === "turned_down" || s.id === "shut" || s.id === "distortion");
    return !reading || !shows ? {} : { measured: { id: shows.id as "turned_down" | "shut" | "distortion", high: shows.high, at: () => reading(n.id as Ref, shows.id) } };
  }

  /** The rack a node is in, also by way of its Notes box. */
  #rackOf(n: Of<"node">): Of<"rack"> | undefined {
    if (n.rack !== undefined) return this.#held.is(n.rack as Ref, "rack");
    const box = this.#held.is(n.in as Ref, "node");
    return box && this.#rackOf(box);
  }

  /** The recordings of a node that has a list of them. */
  #lines(n: Of<"node">): Node["recordings"] {
    const list = this.#nodes.get(n.is)?.list;
    if (list?.id !== "samples") return undefined;
    const lines = this.#held.naming(n.id, "entry").filter((e) => e.list === "samples").sort((a, b) => a.order! - b.order! || (a.id < b.id ? -1 : 1));
    return lines.map(({ id, set = {} }) => {
      const v = set.sample, sample = v && typeof v === "object" && "id" in v ? v.id : undefined;
      return {
        id: id as string, ...(sample && { sample: sample as string }), plays: sample ? this.#recording(sample) : "Nothing", low: Number(set.lowest ?? 0), high: Number(set.highest ?? 127), loops: set.looping === "On",
        settings: list.each.filter((s) => s.unit !== "sample").map((s) => ({ id: s.id, name: LINE_WORDS[s.id] ?? s.name, ...this.#reads(s, set) })),
      };
    });
  }

  /** The rows of a Notes box, and what it plays. */
  #drums(n: Of<"node">): Pick<Node, "drums" | "range"> | undefined {
    if (this.#nodes.get(n.is)?.list?.id !== "rows") return undefined;
    const lines = this.#held.naming(n.id, "entry").filter((e) => e.list === "rows").sort((a, b) => a.order! - b.order! || (a.id < b.id ? -1 : 1));
    return {
      drums: lines.map(({ id, set = {} }) => ({ id: id as string, name: String(set.name ?? ""), note: Number(set.note ?? 36), choke: Number(set.choke ?? 0) })),
      range: [Number(n.set?.lowest ?? 0), Number(n.set?.highest ?? 127)],
    };
  }

  #hears(n: Of<"node">): Node["hears"] {
    const info = this.#nodes.get(n.is);
    if (!info?.inputs.includes("trigger")) return undefined;
    const cables = this.#held.naming(n.id, "cable").filter((w) => w.to === n.id && w.into === "trigger");
    const track = cables.find((w) => this.#held.is(w.from, "track"));
    return { from: cables.map((w) => w.from), ...(track && { tap: track.tap ?? "raw" }), sound: info.inputs.includes("sound") };
  }

  #settings(n?: Of<"node">): (Setting & { id: string })[] {
    const info = n && this.#nodes.get(n.is);
    if (!info) return [];
    const moved = new Map(this.#held.naming(n.id, "cable").flatMap((w) => { const by = w.to === n.id && this.#held.is(w.from, "node"); return by && by.is === "macro" && w.into ? [[w.into, by.name]] : []; }));
    const controlled = new Set(this.#held.naming(n.id, "cable").filter((w) => { const by = w.to === n.id && this.#held.is(w.from, "node"); return by; }).map((w) => w.into));
    return info.settings.map((s) => ({ id: s.id, name: s.name, ...this.#reads(s, n.set), ...this.#at(n.id, s), ...(controlled.has(s.id) && this.#cabled(n.id, s)), ...(moved.has(s.id) && { movedBy: moved.get(s.id) }), ...(controlled.has(s.id) && { moved: true }), ...(!s.amount && { fixed: true }), ...(s.fast && s.amount && { fast: true as const }), ...(n.is === "feed" && { start: 0 }) })).map((s) => this.#back(n.id, s));
  }

  held(node: Ref, setting: string): string | undefined {
    const n = this.#held.is(node, "node"), s = n && this.#nodes.get(n.is)?.settings.find((x) => x.id === setting), t = this.#taken.get(`${node} ${setting}`);
    return n && s && t && !t.curve ? this.#reads(s, n.set).text : undefined;
  }

  /** With the way back, if something has taken it. Without a curve there's "Back to" what the song holds. */
  #back<T extends Setting & { id: string }>(node: Ref, s: T): T {
    const key = `${node} ${s.id}`, t = this.#taken.get(key);
    const again = this.#again(t);
    return t ? { ...s, back: { id: key, ...(t.curve ? { ...(t.since && { since: t.since }), ...(again && { again }) } : { held: s.text }) } } : s;
  }

  #reads(s: SettingInfo, set: Settings = {}): Pick<Setting, "value" | "text" | "words" | "recording" | "read" | "notches" | "steps" | "start" | "round"> {
    const value = set[s.id] ?? s.start;
    if (s.unit === "sample") {
      const id = value && typeof value === "object" && "id" in value ? value.id : undefined;
      return { value: 0, words: true, recording: { ...(id && { id: id as string }) }, text: id ? this.#recording(id) : "Nothing" };
    }
    if (s.unit === "text") return { value: 0, words: true, text: (typeof value === "string" && value.trim()) || "Nothing" };
    const x = asNumber(s, value) ?? 0;
    // A choice or a switch has nothing to type, and a key moves it from one to the next.
    const notches = s.unit === "switch" ? 1 : s.unit === "choice" ? (s.choices?.length ?? 1) - 1 : 0;
    // A count over a short range: a hundredth of the way would round back to where it was. It still reads as a number with a range.
    const wide = s.unit === "count" ? (s.high ?? 0) - (s.low ?? 0) : 0, steps = wide < 50 ? wide : 0;
    const read = s.unit === "choice" || s.unit === "switch" ? undefined : reader(s, isPan(s) ? undefined : inFull(s, x, this.#names)); // a pan opens in its words, which have its side
    const start = asNumber(s, s.start), round = roundOf(s);
    return { ...(round && { round }), value: place(s, x), text: written(s, x, this.#names), ...(start !== undefined && { start: place(s, start) }), ...(notches && { notches }), ...(steps && { steps }), ...(read && { read }) };
  }

  /** Whether something may have a setting elsewhere than the song says: a curve, or a ramp or player that's moved it. */
  elsewhere(node: Ref, setting: string) { return this.#automated(node, setting) || this.#moving?.(node, setting) !== undefined; }

  /** The level and pan of a strip that isn't in the song any more, such as after a hand has turned it. */
  turned(strip: Of<"node">) {
    const [level, pan] = ["level", "pan"].map((id) => { const s = this.#nodes.get(strip.is)?.settings.find((x) => x.id === id); return s && this.#reads(s, strip.set); });
    return { level: level?.value ?? 0, levelStart: level?.start, levelText: level?.text ?? "", ...(level?.read && { levelRead: level.read }), ...(level?.round && { levelRound: level.round }), pan: pan?.value ?? 0.5, panText: side(pan?.value ?? 0.5), ...(pan?.read && { panRead: pan.read }), ...(pan?.round && { panRound: pan.round }) };
  }

  /** Asked for on every frame, to draw it, and when a hand takes it. */
  #at(node: Ref, s: SettingInfo) {
    const moving = this.#moving;
    return moving && {
      at: () => { const x = moving(node, s.id); return x === undefined ? undefined : place(s, x); },
      coming: () => { const next = this.#next?.(node, s.id), to = asNumber(s, next?.to); return !next || to === undefined ? undefined : { change: next.change, to: place(s, to), text: written(s, to, this.#names) }; },
      says: (at: number) => words(s, asNumber(s, atPlace(s, at)) ?? 0, this.#names),
      mover: () => {
        const m = this.#mover?.(node, s.id);
        if (!m || m.does === "waits") return undefined; // nothing moves that one: it shows what's heard, see held.ts
        if (m.does === "curve") return { does: m.does, on: true };
        const by = m.by !== undefined && { by: m.by };
        if (m.does === "player") return { does: m.does, on: true, ...by };
        return m.on ? { does: m.does, on: true, ...by, to: written(s, m.to, this.#names), ends: m.ends } : { does: m.does, on: false, ...by, curved: this.#automated(node, s.id) };
      },
    };
  }

  /** "Mapped: Energy", "Moved by LFO" or "Moved by 2 things". */
  #cabledBy(node: Ref, setting: string): { by?: string } {
    const from = this.#held.naming(node, "cable").flatMap((w) => { const by = w.to === node && w.into === setting ? this.#held.is(w.from, "node") : undefined; return by ? [by] : []; });
    const [one] = from;
    return !one ? {} : { by: from.length > 1 ? `Moved by ${from.length} things` : `${one.is === "macro" ? "Mapped:" : "Moved by"} ${nameOf(one, this.#nodes.get(one.is))}` };
  }

  /** Where a cable has it, if this window is told. */
  #cabled(node: Ref, s: SettingInfo) {
    const swing = this.#swing;
    // With its words, for one that no line or hand can move, which `#at` gives nothing.
    return swing && {
      says: (at: number) => words(s, asNumber(s, atPlace(s, at)) ?? 0, this.#names),
      cabled: { of: node as string, ...this.#cabledBy(node, s.id), at: (): [number, number] | undefined => { const x = swing(node, s.id); if (!x) return undefined; const a = place(s, x[0]), b = place(s, x[1]); return a < b ? [a, b] : [b, a]; } },
    };
  }

  /** Whether it has automation, playing now or not. A line without points is none. */
  #automated(node: Ref, setting: string) {
    return this.#held.naming(node, "curve").some((c) => c.node === node && c.setting === setting && this.#held.naming(c.id, "point").some((p) => p.in === c.id));
  }

  /** What a setting that holds one says. */
  #recording(id: Ref) {
    const slice = this.#held.is(id, "entry");
    const name = this.#held.is(slice ? slice.in : id, "sample")?.name;
    if (name === undefined) return "Nothing";
    if (!slice) return name;
    // By its number, as an agent names it, so that two slices read apart.
    const starts = (e: { set?: Settings }) => Number(e.set?.at ?? 0), before = this.#held.naming(slice.in, "entry").filter((e) => e.list === "slices" && starts(e) < starts(slice)).length;
    return `Slice ${before + 1} of ${name}`;
  }

  /** What a macro's or a control's cable moves, in words, and how far. `own`: the track the control is on, which goes
   *  unsaid, and `here`: what's on it, by name. A macro has neither. */
  #link(w: Of<"cable">, own?: Ref, here?: readonly { id: string; name: string }[]): MacroLink | undefined {
    const n = this.#held.is(w.to, "node"), s = n && this.#nodes.get(n.is)?.settings.find((x) => x.id === w.into);
    if (!n || !s) return undefined;
    const scale = s.amount && { unit: s.unit, moves: s.moves, ...s.amount }, x = w.amount ?? (s.moves === "times" ? 1 : 0);
    const link = { id: w.id, to: n.own ? (n.in as string) : (n.id as string), setting: s.id, value: scale ? amountPlace(scale, x) : 0.5, text: scale ? `up to ${amountWords(scale, x)}` : "", ...(scale && { scale, ...amountOpens(scale, x), coming: () => { const next = this.#next?.(w.id, "amount"); return typeof next?.to !== "number" ? undefined : { change: next.change, to: amountPlace(scale, next.to), text: amountWords(scale, next.to) }; } }) };
    if (n.is === "macro") return { ...link, says: n.name, macro: n.id };
    const at = this.#trackOf(n), track = at === "main" ? "Master" : (this.#held.is(at, "track")?.name ?? "Track");
    const on = at === own ? "" : `${track}: `;
    if (n.own) return { ...link, says: on ? on + inSentence(s.name) : s.name };
    if (n.is === "feed") return { ...link, says: on + this.named(n.id, s.id).slice(track.length + 1) };
    // A box goes by the name it has in Sound. Where two there have the same, the Notes box they're in says which.
    const there = this.#tracks.get(at), boxes = on === "" ? here! : there ? [...there.nodes, ...there.controls] : [];
    const called = (id: string) => boxes.find((x) => x.id === id)?.name, name = called(n.id) ?? nameOf(n, this.#nodes.get(n.is));
    const within = boxes.filter((x) => x.name === name).length > 1 ? called(n.in) : undefined;
    return { ...link, says: `${on}${within ? `${within}, ` : ""}${name} ${inSentence(s.name)}` };
  }

  /** The tempo, last, if this macro moves it. What moves the macro by itself doesn't, and that's said there. */
  #onTempo(n: Of<"node">, knob: string): MacroLink[] {
    if (n.tempo === undefined) return [];
    const by = [this.#curved(n, knob) && "automation", this.#held.naming(n.id, "player").some((p) => p.on === n.id) && "player"].filter((x) => x);
    const note = by.length ? `Its ${by.join(" and ")} ${by.length > 1 ? "don’t" : "doesn’t"} move the tempo.` : undefined;
    return [{ id: `${ON_TEMPO}${n.id}`, says: "Tempo", to: "song", setting: "tempo", value: amountPlace(TEMPO_SCALE, n.tempo), text: `up to ${amountWords(TEMPO_SCALE, n.tempo)}`, scale: TEMPO_SCALE, ...amountOpens(TEMPO_SCALE, n.tempo), ...(note && { note }) }];
  }

  /** The track a node is on, also when it's in a Notes box there. */
  #trackOf({ in: at }: Of<"node">): Ref {
    const box = this.#held.is(at, "node");
    return box ? this.#trackOf(box) : at;
  }

  /** The song's macros, and each rack with its own. A rack's knob is in Pinned only once it's pinned, and a macro that's on a
   *  track is in that track's graph. */
  #knobs(was: Music | undefined, changed: boolean): Pick<Music, "macros" | "racks"> {
    if (!changed) return { macros: was!.macros, ...(was!.racks && { racks: was!.racks }) };
    const all = this.#macros(), racked = new Map<string, Macro[]>(), pinned: Macro[] = [];
    for (const m of all) {
      const n = this.#held.is(m.id as Ref, "node")!, rack = this.#rackOf(n);
      if (rack) racked.set(rack.id, [...(racked.get(rack.id) ?? []), m]);
      if (rack ? n.pinned : n.in === "song") pinned.push(m);
    }
    const racks = this.#held.all("rack").map((r): Rack => ({ id: r.id, track: r.in as string, name: r.name, ...(r.on === false && { off: true as const }), knobs: racked.get(r.id) ?? [] }));
    return { macros: pinned, ...(racks.length && { racks: same(was?.racks, racks) }) };
  }

  #macros(): Macro[] {
    const all = this.#held.all("node").filter((n) => n.is === "macro").sort((a, b) => (a.x ?? 0) - (b.x ?? 0) || (a.id.length - b.id.length || (a.id < b.id ? -1 : 1)));
    return all.flatMap((n) => {
      const value = this.#settings(n)[0];
      if (!value) return [];
      const from = this.#held.naming(n.id, "cable").filter((w) => w.from === n.id);
      const to = from.flatMap((w) => this.#held.is(w.to, "node") ?? []);
      const { id: _, name: __, ...reads } = value;
      return [{ id: n.id, name: n.name, ...reads, movesMacros: to.filter((x) => x.is === "macro").map((x) => x.id), links: [...[...from].sort(byAge).flatMap((w) => this.#link(w) ?? []), ...this.#onTempo(n, value.id)],
        moves: to.flatMap((x) => { const id = this.#trackOf(x), node = this.#tracks.get(id)?.nodes.findIndex((b) => b.id === x.id) ?? -1; return node < 0 ? [] : [{ track: id, node }]; }) }];
    });
  }
}

const readers = new WeakMap<SettingInfo, Map<string, Reads>>();
/** What typed words stand for on a setting, and `opens`, what the typing box starts with. The same function each time for
 *  both, so a song that's as it was compares as that. */
export function reader(s: SettingInfo, opens?: string) {
  let all = readers.get(s), read = all?.get(opens ?? "");
  if (!all) readers.set(s, (all = new Map()));
  if (!read) all.set(opens ?? "", (read = Object.assign((text: string, stands: string) => {
    const is = readStanding(s, text, stands);
    return "wrong" in is ? is : { at: place(s, is.value), exact: is.value };
  }, { opens })));
  return read;
}

/** What a cable's typing box starts with, where its words are rounded. */
function amountOpens(s: AmountScale, x: number) {
  return amountInFull(s, x) === amountWords(s, x) ? {} : { opens: `up to ${amountInFull(s, x)}` };
}

/** Where a pan is, in words, by where its handle is. */
export function side(at: number) {
  return panWords((at - 0.5) * 200);
}

/** Its own name, or else the proper name of what it is: "Filter", never "filter". */
export const nameOf = (n: Of<"node">, info?: NodeInfo) => (n.name && n.name !== n.is ? n.name : (info?.name ?? n.name));
const isNamed = (n: Of<"node">, info?: NodeInfo) => ![n.is, info?.name].some((x) => x?.toLowerCase() === nameOf(n, info).toLowerCase());

/** The older first. */
const byAge = (a: { id: string }, b: { id: string }) => Number(/\d+$/.exec(a.id)?.[0] ?? 0) - Number(/\d+$/.exec(b.id)?.[0] ?? 0);

const same = <T>(was: T | undefined, now: T) => (was && JSON.stringify(was) === JSON.stringify(now) ? was : now);
