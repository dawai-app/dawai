// What the window keeps for Song: what's selected there, the keyboard's place, what's being dragged, and what was copied. Outside
// React, so a drag never renders the page: `changes` goes in a `Drawing`'s list, as it does for `Kept`.
import { barAt, startOf } from "./bars.ts";
import type { Note } from "../look/index.ts";
import type { CopiedPoints, Placed, Song, Track } from "./model.ts";
import { near } from "./snap.ts";

/** One step of the Grid, on one track. */
export interface Place { track: string; at: number }
/** Whole bars on some tracks, which are in the song's order. */
export interface Bars { tracks: readonly string[]; from: number; to: number }
/** Where a clip goes. */
export interface Landing { id: string; track: string; at: number }
/** A clip where it is now. */
export interface There { id: string; track: string; is: Placed }
/** Clips where they'd go, while nothing has been asked for or answered. `copy`: the ones they come from stay. `trim`: it's an
 *  edge that moves. */
export interface Draft { to: readonly (Landing & { is: Placed })[]; copy: boolean; trim?: true; lifted: ReadonlySet<string> }
/** Where a clip starts and ends. */
export interface Edges { id: string; at: number; until: number }

/** A clip that was copied, in full, so it can be put down after the first one is gone. `down`: how many tracks below the highest,
 *  which in the Clips grid is to its right. `after`: how many beats after where what was copied begins. `rows`: how many scenes
 *  below the highest, if several were copied in the grid. */
export interface CopiedClip {
  track: string; down: number; after: number; rows?: number;
  name: string; loop: number; from: number; long: number;
  notes: { at: number; pitch: number; len: number; vel: number }[];
  curves: { node: string; setting: string; points: { at: number; value: unknown; then: "hold" | "line" }[] }[];
  top?: number; bottom?: number; // a grid clip's own signature, for when it goes back into the grid
  there?: { top: number; bottom: number }; // a timeline clip's: the song's signature where it starts
}
/** What there is of the song's own in some bars, beside the clips. */
export interface Own { automation: boolean; fills: boolean }
/** `song`: which one it's from. In another, the same ids are other nodes, so the clips go there without their curves. `bars`: the
 *  bars it was, if it was bars, and `own` what else was in them. */
export interface Copied { song: number; long: number; clips: readonly CopiedClip[]; bars?: Bars; own?: Own }

/** What "Put in the song" made, so that "Change" can put it elsewhere: one clip's copy, or a row's, which all start and end
 *  together. `of`: the clip in the grid. `id`: its copy, on the same `track`. `long`: their length in beats, which needn't be
 *  whole bars. `group`: what dawai undoes them by, which stays the same however often they're changed. `number`: the newest change. */
export interface Put { copies: readonly { of: string; id: string; track: string }[]; name: string; from: number; bars: number; long: number; group: string; number?: number; left: string }

/** What a person does to clips. Each answers once dawai has, with nothing if it didn't happen. */
export interface ClipActs {
  /** Says so if any of these clips, put there without being dragged, is after the song's end. */
  afterEnd?: (ids: readonly (string | undefined)[]) => void;
  moveClips: (to: readonly Landing[]) => Promise<void> | void;
  copyClips: (to: readonly Landing[]) => Promise<string[] | void> | void; // the copies, in the same order
  removeClips: (ids: readonly string[]) => Promise<void> | void;
  newClip: (track: string, room: Room, notes?: readonly Note[]) => Promise<string | void> | void; // empty without notes
  copyBars: (bars: Bars, to: number) => Promise<boolean> | void;
  clearBars: (bars: Bars, cut?: boolean) => Promise<void> | void;
  // Both are about every track. `at` and `from` are bar lines, and `long` is how many bars go in, which answers with where they are.
  insertBars: (at: number, long: number) => Promise<{ from: number; to: number } | void> | void;
  removeBars: (from: number, until: number) => Promise<boolean> | void;
  takeClips: (what: readonly string[] | Bars) => Copied | void; // to paste. It asks for nothing
  // `copied`: what they're from. If it's bars, their automation comes along when it can. `left`: what there was no track for
  pasteClips: (all: readonly { clip: CopiedClip; track: string; at: number }[], copied: Copied, left?: { of: number; below: string }) => Promise<string[] | void> | void;
  trimClips: (to: readonly Edges[]) => Promise<boolean> | void;
  splitClips: (ids: readonly string[], at: number) => Promise<string[] | void> | void; // the second parts
  renameClip: (id: string, name: string) => Promise<string | void> | string | void; // what's wrong, as `renameMacro` answers
  loopClip: (id: string, beats: number) => Promise<string | void> | void; // how long its loop is. What's wrong, as `setTempo` answers
  doubleLoop: (id: string) => Promise<void> | void; // twice as long, and the second half is a copy of the first
  putInSong: (id: string, at: number) => Promise<void> | void; // a copy of a clip in the grid, on its track's timeline
  // every clip of a row, each on its own track after the song's last clip, all as long as the longest loop
  putRowInSong: (row: string, name: string) => Promise<void> | void;
  /** "Change" on those: the copies go from bar `from`, for `bars`. What comes back is their new ids, in the same order, since
   *  they have others each time, or why it can't be and in which field, and the form stays. Nothing if it's over, and a notice says so. */
  changePut: (put: Put, from: number, bars: number) => Promise<{ ids: string[] } | { refused: string; field?: "from" | "bars" } | undefined> | void;
  copyToClips: (ids: readonly string[]) => Promise<void> | void; // copies of clips on the timeline, in the grid
  // An empty one-bar clip in the grid. Without `slot`: in the first free one. It answers with where it went
  addClip: (track: string, slot?: number) => Promise<{ id: string; slot: number } | void> | void;
  // The grid. A `slot` is a row's place from the top, and one past the last is a new row. A clip that's there makes way.
  slotClip: (id: string, track: string, slot: number, copy?: boolean) => Promise<void> | void;
  duplicateSlot: (id: string) => Promise<{ slot: number } | void> | void; // into the next empty slot below
  removeSlot: (id: string, cut?: boolean) => Promise<void> | void;
  pasteSlot: (copied: Copied, track: string, slot: number) => Promise<string[] | void> | void; // what it made, of several
  // Several at once, as one change. Each goes to a slot of its own, and a clip that's there makes way
  slotClips: (to: readonly { id: string; track: string; slot: number }[], copy?: boolean) => Promise<string[] | void> | void; // the copies
  removeSlots: (ids: readonly string[], cut?: boolean) => Promise<void> | void;
  addRow: () => Promise<string | void> | void; // its id
  /** A row and its clips. `name`: what the notice calls it. */
  duplicateRow: (row: string, name: string) => Promise<string | void> | void; // the copy's id
  moveRow: (row: string, name: string, up: boolean) => Promise<void> | void;
  removeRow: (row: string, name: string) => Promise<void> | void;
  renameRow: ClipActs["renameClip"];
  lostClip: (id: string, name: string, doing: "moved" | "copied" | "trimmed" | "changed") => void; // someone removed what was being dragged
}

export class Picked {
  clips: ReadonlySet<string> = new Set();
  bars: Bars | undefined;
  place: Place | undefined;
  draft: Draft | undefined;
  /** How often something here was changed, for a `Drawing`'s `moves`. */
  changes = 0;
  readonly #watching = new Set<() => void>();
  /** Clips that were selected by themselves, the latest last: the panel in Song shows the track's latest. */
  readonly #alone = new Set<string>();

  ask(clip: string) {
    this.#alone.delete(clip);
    this.#alone.add(clip);
    this.tell();
  }
  asked(track: Track) {
    const there = new Set(track.placed.map((p) => p.clip.id));
    return [...this.#alone].findLast((id) => there.has(id));
  }
  /** An empty place on the track's lane was pressed: none of its clips is asked for any more. */
  letGo(track: Track) {
    track.placed.forEach((p) => this.#alone.delete(p.clip.id!));
    this.tell();
  }

  /** While something moves: nothing is rendered for it. */
  put(what: Partial<Pick<Picked, "clips" | "bars" | "place" | "draft">>) {
    Object.assign(this, what);
    this.changes++;
  }
  /** These clips and nothing else. */
  choose(clips: Iterable<string>, place?: Place) {
    const all = new Set(clips), [one] = all;
    this.#set({ clips: all, bars: undefined, place });
    if (all.size === 1) this.ask(one!);
  }
  chooseBars(bars: Bars | undefined, place?: Place) { this.#set({ clips: new Set(), bars, place }); }
  #set(what: Parameters<Picked["put"]>[0]) {
    this.put(what);
    this.tell();
  }
  /** What was put is where it stays for now. */
  tell() { this.#watching.forEach((look) => look()); }
  watch = (look: () => void) => {
    this.#watching.add(look);
    return () => { this.#watching.delete(look); };
  };

  /** What's left of it in the song as it is now. */
  prune(tracks: readonly Track[]) {
    const { clips, bars, place } = this, there = new Set(tracks.map((t) => t.id)), all = clips.size ? new Set(clipsOf(tracks).map((c) => c.id)) : there;
    const left = [...clips].filter((id) => all.has(id)), rows = bars?.tracks.filter((id) => there.has(id));
    if (left.length === clips.size && rows?.length === bars?.tracks.length && (!place || there.has(place.track))) return;
    this.#set({ clips: new Set(left), bars: bars && rows?.length ? { ...bars, tracks: rows } : undefined, place: place && there.has(place.track) ? place : undefined });
  }

  /** The clips that are missing from where they were on a track. The same set for as long as that's so. */
  lifted(track: Track) {
    const { draft } = this;
    return draft && !draft.copy && track.placed.some((p) => draft.lifted.has(p.clip.id!)) ? draft.lifted : undefined;
  }
}

/** What was copied last. It's still there when another song is open. */
export const board: { copied?: Copied; notes?: readonly Note[]; points?: CopiedPoints } = {};

/** Every clip on the timeline that can be named, in the order of the tracks. */
export const clipsOf = (tracks: readonly Track[]): There[] => tracks.flatMap((t) => t.placed.flatMap((is) => (is.clip.id === undefined ? [] : [{ id: is.clip.id, track: t.id, is }])));

export const clipAt = (t: Track | undefined, beat: number): Placed | undefined => t?.placed.find((p) => beat >= p.from && beat < p.from + p.beats);

/** Where clips land that go so many beats on and so many tracks down together. None goes before the start, or past the first or
 *  last track, and they keep their distance. */
export function landing(tracks: readonly string[], all: readonly There[], by: number, down: number): Draft["to"] {
  if (!all.length) return [];
  const rows = all.map((c) => tracks.indexOf(c.track)), ahead = Math.max(by, -Math.min(...all.map((c) => c.is.from)));
  const below = Math.max(-Math.min(...rows), Math.min(tracks.length - 1 - Math.max(...rows), down));
  return all.map((c, i) => ({ id: c.id, track: tracks[rows[i]! + below]!, at: near(c.is.from + ahead), is: c.is }));
}

export const stayed = (to: Draft["to"], all: readonly There[]) => to.every((l, i) => l.track === all[i]!.track && Math.abs(l.at - all[i]!.is.from) < 1e-4 && Math.abs(l.is.beats - all[i]!.is.beats) < 1e-4);

/** The least a clip is cut down to. */
export const SHORTEST = 0.125; // beats

/** A clip with one edge moved to `to`. The other stays where it is, and its notes stay where they are in the song. */
export function trimmed({ id, track, is }: There, edge: "start" | "end", to: number): Draft["to"][number] {
  const end = is.from + is.beats;
  const at = near(edge === "start" ? Math.max(0, Math.min(to, end - SHORTEST)) : is.from), until = near(edge === "end" ? Math.max(to, at + SHORTEST) : end);
  const loop = is.clip.beats, into = near((((is.into ?? 0) + at - is.from) % loop + loop) % loop);
  return { id, track, at, is: { ...is, from: at, beats: near(until - at), into } };
}

/** The first beat of these clips, and the end of the last. */
export const span = (all: readonly There[]): [number, number] => [Math.min(...all.map((c) => c.is.from)), Math.max(...all.map((c) => c.is.from + c.is.beats))];

/** Where an empty clip goes, and its loop. */
export interface Room { at: number; long: number; loop: number }
/** The room there is round a beat, in its bar, or nothing if a clip is there. */
export function roomAt(song: Pick<Song, "time">, t: Track, beat: number): Room | undefined {
  if (clipAt(t, beat)) return undefined;
  const bar = barAt(song, beat), from = startOf(song, bar), to = startOf(song, bar + 1);
  const at = Math.max(from, ...t.placed.map((p) => p.from + p.beats).filter((end) => end <= beat)), end = Math.min(to, ...t.placed.map((p) => p.from).filter((start) => start > beat));
  return { at: near(at), long: near(end - at), loop: near(to - from) };
}

/** Where each of the copied clips goes. `place`: where the highest and first of them does. Without one they go to the tracks
 *  they came from, if those are all here, and otherwise from `selected` down. They move up if they'd go past the last track. In a
 *  song with fewer tracks than they need, those below are left out. */
export function pasting({ clips }: Copied, tracks: readonly string[], place: Place | undefined, at: number, selected?: string) {
  const own = !place && clips.every((c) => tracks.includes(c.track)), most = Math.max(0, ...clips.map((c) => c.down));
  const first = Math.max(0, Math.min(tracks.length - 1 - most, tracks.indexOf(place?.track ?? selected ?? "")));
  return clips.flatMap((clip) => { const track = own ? clip.track : tracks[first + clip.down]; return track === undefined ? [] : [{ clip, track, at: near((place?.at ?? at) + clip.after) }]; });
}

/** The end of each goes to `to(it)`. Where that's past the start of the next one of them on its track, that one starts later.
 *  They come out the last first, the order to trim them in: in the song's order, the first would cut or remove the second before
 *  its own trim came. */
export function stretched(all: readonly There[], to: (c: There) => number): Draft["to"][number][] {
  const done: Draft["to"][number][] = [];
  for (const c of all.toSorted((a, b) => b.is.from - a.is.from)) {
    let until = to(c);
    const i = done.findLastIndex((l) => l.track === c.track), next = done[i];
    if (next && until > next.at) {
      done[i] = trimmed(next, "start", until);
      until = done[i].at;
    }
    done.push(trimmed(c, "end", until));
  }
  return done;
}
