// Notes in the note editor, without React: what's selected, the keyboard's place, what's being dragged, and the sums. All
// times are in beats from the start of the clip's loop: a note is shown at every repeat, and it's the same note there.
import type { Note } from "../look/index.ts";
import { TimeMap } from "../time/map.ts";
import { clipBars, type Kept } from "./kept.ts";
import type { Clip, Song } from "./model.ts";
import { near } from "./snap.ts";

/** A note that's there, as it should be now. */
export interface Changed { id: string; at: number; pitch: number; long: number }
/** What a person does to the notes of a clip. Each answers once dawai has, with nothing if it didn't happen. */
export interface NoteActs {
  /** Plays a note through a track, as long as it's held: what comes back lets go of it. It's never in the song. Without
   *  this, dawai can't. */
  tryNote?: (track: string, pitch: number, velocity: number) => () => void;
  /** A slice of a recording is heard from now, until what this gives back is called. */
  trySlice?: (slice: string) => () => void;
  // The new notes' ids. `pasted`: of so many that were copied. It says so if some, or all, had no room.
  putNotes: (clip: string, notes: readonly Note[], pasted?: number) => Promise<string[] | void> | void;
  changeNotes: (clip: string, to: readonly Changed[]) => Promise<void> | void;
  removeNotes: (clip: string, ids: readonly string[]) => Promise<void> | void;
  loudNotes: (clip: string, to: readonly { id: string; loud: number }[]) => Promise<void> | void;
  /** A note tool, on these notes, on those that start in a stretch, or on all. dawai works out what becomes of them. */
  shape: (clip: string, tool: { id: string; name: string }, set: Readonly<Record<string, string>>, on?: On) => Promise<void> | void;
  /** The same for a tool's panel, which asks again and again while it's open. It all stays one thing to undo. */
  shaping: (clip: string, tool: { id: string; name: string }, on?: On) => Shaping;
}
export interface Shaping {
  letGo: (set: Readonly<Record<string, string | number | boolean>>) => Promise<LetGo>;
  /** Escape: everything goes back. */
  back: () => void;
  /** It closed some other way, so it stays. */
  close: () => void;
}
/** What became of it. `changed`: someone else changed the notes, and `text` says who and what now; `by` is that one's name.
 *  `no notes`: none are left, and a notice says so. `not taken`: dawai said no for another reason, or nobody knows. */
export type LetGo = { is: "done" | "not taken" | "no notes" } | { is: "changed"; text: string; by?: string };
export type On = { notes: readonly string[] } | { from: number; until: number };

/** Notes as they'd be, while nothing has been asked for or answered. `lifted`: the ones that aren't where they were. */
export interface Draft { clip: string; lifted: ReadonlySet<string>; notes: readonly Note[] }
/** The keyboard's place. */
export interface Spot { at: number; pitch: number }
/** What a tab keeps about a clip's notes, as one thing under one name. `long`: of the note that was last added or lengthened. */
export interface Chosen { clip?: string; ids: ReadonlySet<string>; place?: Spot; long?: number; drafts: readonly Draft[]; box?: Box }
/** A box being dragged round notes: two beats along the line, and the lowest and highest pitch in it. */
export interface Box { from: number; to: number; low: number; high: number }

export const NAME = "notes";
export const NOTHING: Chosen = { ids: new Set(), drafts: [] };
const NONE: ReadonlySet<string> = NOTHING.ids;

export const kept = (from: Kept) => from.get(NAME, NOTHING);
/** What's chosen and drafted in this clip. */
export function chosenIn(from: Kept, clip: string | undefined) {
  const all = kept(from), mine = all.clip === clip;
  return { ids: mine ? all.ids : NONE, place: mine ? all.place : undefined, box: mine ? all.box : undefined, long: all.long, drafts: all.drafts.length ? all.drafts.filter((d) => d.clip === clip) : all.drafts };
}

/** The notes as they're on screen: those in a draft are where it has them. */
export function shown(notes: readonly Note[], drafts: readonly Draft[]) {
  let all = notes;
  for (const d of drafts) all = [...(d.lifted.size ? all.filter((n) => !d.lifted.has(n.id!)) : all), ...d.notes];
  return all;
}

export const SHORTEST = 1 / 32; // beats. No note gets shorter than this by hand
const END = 6, START = 5, BOTH = 16; // pixels. A note's last ones take its end, and its first its start if it's wider than that

/** Where a clip's loop is along a line: it starts at `from`, `into` beats into its loop, which is `every` long. */
export interface Loop { from: number; into: number; every: number }

/** Those that start inside the loop. The rest are only hidden, until the loop is longer again: nothing here touches them. */
export const reached = (notes: readonly Note[], every: number) => notes.filter((n) => n.at < every);

/** The place in the loop of a beat on the line. */
export function inLoop(beat: number, { from, into, every }: Loop) {
  const at = near((((beat - from + into) % every) + every) % every);
  return at < every ? at : 0;
}

/** Where on the line the loop begins, for each repeat that has any of itself between these beats. */
export function repeatsIn({ from, into, every }: Loop, [left, right]: readonly [number, number]) {
  const all: number[] = [], first = from - into;
  // One before as well: a note can go on past its loop's end.
  for (let i = Math.max(0, Math.floor((left - first) / every) - 1); first + i * every < right; i++) all.push(first + i * every);
  return all;
}

/** The note there, the topmost first. `least`: how long the shortest one looks. */
export const noteAt = (notes: readonly Note[], at: number, pitch: number, least = 0) => notes.findLast((n) => n.pitch === pitch && at >= n.at && at < n.at + Math.max(n.long, least));

/** The edge of a note that a press takes, `x` pixels into one that's `wide`. */
export const edgeAt = (x: number, wide: number): "start" | "end" | undefined =>
  x >= wide - Math.min(END, wide / 2) ? "end" : wide > BOTH && x < START ? "start" : undefined;

const least = (all: readonly Note[], of: (n: Note) => number) => all.reduce((x, n) => Math.min(x, of(n)), Infinity);
const within = (x: number, low: number, high: number) => Math.max(low, Math.min(high, x));

/** Moved so many beats and semitones together. They stop at the loop's ends and the highest and lowest note, and keep their
 *  distances. */
export function moved(all: readonly Note[], by: number, up: number, every: number): Note[] {
  const later = within(by, -least(all, (n) => n.at), Math.max(0, least(all, (n) => every - SHORTEST - n.at)));
  const higher = within(up, -least(all, (n) => n.pitch), least(all, (n) => 127 - n.pitch));
  return all.map((n) => ({ ...n, at: near(n.at + later), pitch: n.pitch + higher }));
}

/** One edge of each moved by the same. */
export function stretched(all: readonly Note[], edge: "start" | "end", by: number, every: number): Note[] {
  if (edge === "end") {
    const more = Math.min(by, Math.max(0, least(all, (n) => every - n.at - n.long)));
    return all.map((n) => ({ ...n, long: near(Math.max(Math.min(SHORTEST, n.long), n.long + more)) }));
  }
  const later = Math.max(by, -least(all, (n) => n.at));
  return all.map((n) => {
    const d = Math.min(later, Math.max(0, n.long - SHORTEST));
    return { ...n, at: near(n.at + d), long: near(n.long - d) };
  });
}

export const same = (a: readonly Note[], b: readonly Note[]) => a.length === b.length && a.every((n, i) => n.pitch === b[i]!.pitch && Math.abs(n.at - b[i]!.at) < 1e-4 && Math.abs(n.long - b[i]!.long) < 1e-4);

/** From the first one's start to the last one's end, or nothing. */
export function spanOf(all: readonly Note[]): [number, number] | undefined {
  return all.length ? [least(all, (n) => n.at), -least(all, (n) => -n.at - n.long)] : undefined;
}

/** The ids of the notes that have any of themselves in the box, in the repeat that begins at `origin`. */
export const inBox = (notes: readonly Note[], box: Box, origin: number, from: number, until: number) => notes.filter((n) => {
  const l = Math.max(from, origin + n.at), r = Math.min(until, origin + n.at + n.long);
  return n.id !== undefined && n.pitch >= box.low && n.pitch <= box.high && r > l && l < box.to && r > box.from;
}).map((n) => n.id!);

/** Copies of them, starting at `at`. Those that would start past the loop's end are left out. */
export function copiedTo(all: readonly Note[], at: number, every: number): Note[] {
  const start = least(all, (n) => n.at);
  return all.map(({ id: _, ...n }) => ({ ...n, at: near(n.at - start + at) })).filter((n) => n.at < every - SHORTEST / 2);
}

/** Copies where a paste puts them, from `at`. What would start past the loop's end is left out, and what runs past it is
 *  cut short there. */
export const pastedAt = (all: readonly Note[], at: number, every: number): Note[] => copiedTo(all, at, every).map((n) => ({ ...n, long: near(Math.min(n.long, every - n.at)) }));

/* ---- The velocity strip ---- */

export const STRIP = 36; // pixels
const AIR = 2; // above the highest bar and below them all
export const barHigh = (loud: number) => loud * (STRIP - 2 * AIR);
export const barFoot = STRIP - AIR;
/** The velocity that a bar up to `y` in the strip stands for. */
export const loudAt = (y: number) => Math.max(1 / 127, Math.min(1, (barFoot - y) / (STRIP - 2 * AIR)));

/** One note for each start: a selected one before one that isn't, then the highest. */
export function barsOf(notes: readonly Note[], ids: ReadonlySet<string>): Note[] {
  const all = new Map<number, Note>(), rank = (n: Note) => (ids.has(n.id!) ? 1000 : 0) + n.pitch;
  for (const n of notes) {
    const at = Math.round(n.at * 960), was = all.get(at);
    if (!was || rank(n) > rank(was)) all.set(at, n);
  }
  return [...all.values()];
}

const LETTERS = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
export const pitchName = (pitch: number) => `${LETTERS[pitch % 12]}${Math.floor(pitch / 12) - 1}`;

/** The bars the Grid goes by below Clips and Sound: the clip's own, from its start. */
export function ownBars(song: Pick<Song, "time">, clip: Clip): Pick<Song, "time"> {
  const { bar, beat } = clipBars(song, clip);
  return { time: new TimeMap([{ at: 0, top: Math.round(bar / beat), bottom: Math.round(4 / beat) }], [{ at: 0, bpm: 120, glides: false }]) };
}

/** What a clip that starts `into` its loop and lasts `long` plays of the loop, in order: one stretch, or two where it goes
 *  round the loop's end. Nothing if it plays all of it. */
export function playedOf(into: number, long: number, every: number): [number, number][] | undefined {
  if (long > every - 1e-6) return;
  const from = into % every, to = from + long;
  return to > every + 1e-6 ? [[0, to - every], [from, every]] : [[from, to]];
}
