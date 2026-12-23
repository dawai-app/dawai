// What the three views need to be drawn, in plain words. They own none of it: whoever connects them to the core turns
// the song into this, and turns `Act` into the same actions agents send.
import type { Message, Meter, Note, Person } from "../look/index.ts";
import type { TimeMap } from "../time/map.ts";

export interface Clip { id?: string; name: string; beats: number; notes: Note[]; problem?: string; loading?: boolean; note?: string; bar?: { length: number; beat: number } } // `bar`: the song's first signature without it
/** A clip on the timeline, in beats. `into`: how far into its loop it starts, less than one loop. `waiting`: it isn't there
 *  yet, because someone's change that adds it hasn't landed. */
export interface Placed { clip: Clip; from: number; beats: number; into?: number; waiting?: boolean }
export interface Setting { name: string; value: number; live?: number; text: string; movedBy?: string }
export interface Node { id: string; name: string; settings: Setting[]; state?: string; progress?: number }
export interface Control extends Node { moves: { node: number; setting: number } } // an LFO or envelope in the patch

/** Which note plays it. A clip's notes keep their own, on drums too. */
export interface DrumRow { name: string; note: number }

export interface Track {
  id: string;
  name: string;
  colour: number;
  rows?: DrumRow[]; // a drum track's, top first. Without them it's a piano roll
  noNotes?: boolean; // nothing in its sound plays notes. One that failed or is still loading counts as playing them
  clips: (Clip | undefined)[]; // the grid, top first
  placed: Placed[]; // the timeline
  launched?: number | "stopped"; // instead of the timeline, until "Back to the song"
  waiting?: { slot: number | "stop"; who: Person; text: string };
  level: number;
  levelText: string;
  muted?: boolean;
  soloed?: boolean;
  hushed?: boolean; // silent because another track is soloed
  clipped?: boolean;
  trigger?: string; // the track its compressor listens to
  nodes: Node[]; // sound goes through them in this order
  controls: Control[];
  automation?: { name: string; points: [beat: number, value: number][] };
  fills: { from: number; beats: number; rate: 0 | 1 | 2 | 3 }[];
}

export interface Macro extends Setting { id: string; moves: { track: string; node: number }[]; movesMacros: string[]; ramp?: { to: number; text: string }; held?: string } // `held`: what letting go goes back to, "35 %" or "automation"
export interface Change { id: string; who: Person; text: string; track?: string; bar: number; long?: number } // about to land, counted in bars from now. `long`: it takes that many, such as a ramp
export interface Event { id: string; who: Person; text: string; when: string; edit: boolean; undone?: string }
export interface Player { id: string; who: Person; text: string; when: string; running: boolean }

export interface Song {
  name: string;
  bars: number;
  time: TimeMap; // where its bars are, which can differ in length. Asked through bars.ts
  tempo: number;
  metre: string;
  key: string;
  sections: { name: string; bar: number; bars: number }[];
  tracks: Track[];
  macros: Macro[];
  coming: Change[];
  happened: Event[];
  players: Player[];
  people: Person[];
}

/** A notice at the bottom of the window. `kept`: it's about "Keep what I'm hearing", so it can be changed too. */
export interface Said extends Message { kept?: boolean }

/** What moves on every frame. Read from here while drawing, never through React. */
export interface Now {
  playing: boolean;
  beat: () => number; // in the song
  clipAt: (track: Track, clip: Clip) => number; // how far through a playing clip, 0 to 1
  meter: (track: string) => Meter;
}

/** How tall the editor is, in pixels. None: as tall as usual. */
export interface Tall { tall?: number; onTall: (tall?: number) => void }
export type View = "Song" | "Clips" | "Sound";

/** Everything a person can do from the three views. */
export interface Act {
  play: () => void;
  seek: (beat: number) => void;
  launch: (track: string, slot: number | "stop") => void;
  launchRow: (row: number | "stop") => void;
  backToSong: () => void;
  level: (track: string, value: number) => void;
  mute: (track: string) => void;
  solo: (track: string) => void;
  clearSolo: () => void;
  seen: (track: string) => void;
  macro: (id: string, value: number) => void;
  setting: (track: string, node: number, setting: number, value: number, control?: boolean) => void;
  cancel: (change: string) => void;
  undo: (event: string) => void;
  player: (id: string) => void;
  stopAgents: () => void;
  renameMacro: (id: string, name: string) => string | void; // answers with what's wrong, if anything
  box: (track: string, box: string, does: "switch" | "restart" | "duplicate" | "sample" | "remove") => void; // a box in a track's sound
  renameBox: (track: string, box: string, name: string) => string | void;
  findSound: () => void;
  giveBack: (macro: string) => void; // stop holding it
  keep: (bars?: number) => void; // without a number, the core says how many
  addTrack: () => void;
  startSound: () => void; // after it stopped
}

/** How the window and the part that plays are getting on, when it isn't well. Shown after half a second, so a blink isn't seen. */
export type Trouble = "lost" | "starting" | "stopped";

/** Why a track can't be heard, whatever is playing on it. */
export const unheard = (t: Track) => (t.muted ? "muted" : t.hushed ? "not soloed" : undefined);

/** The clip the timeline has at a beat, unless it's still waiting to land. */
export const placedAt = (t: Track, beat: number) => t.placed.find((p) => !p.waiting && beat >= p.from && beat < p.from + p.beats);

/** The clip in sight that's under the playhead, or else the nearest to it. */
export function nearest(t: Track, beat: number, [left, right]: readonly [number, number]) {
  const far = (p: Placed) => Math.max(p.from - beat, beat - p.from - p.beats, 0), seen = t.placed.filter((p) => !p.waiting && p.from < right && p.from + p.beats > left);
  return seen.reduce<Placed | undefined>((best, p) => (!best || far(p) < far(best) || (far(p) === far(best) && p.from > best.from) ? p : best), undefined);
}

export const sounding = (t: Track, beat: number) => {
  if (t.muted || t.hushed || t.launched === "stopped") return undefined;
  return typeof t.launched === "number" ? t.clips[t.launched] : placedAt(t, beat)?.clip;
};

/** A clip's notes, to be drawn within `pitches`. On drums `pitch` is then the row it's on, from the bottom, or -1 when it's on
 *  none. It's the same list until the notes or the rows change. */
export function onRows({ rows }: Pick<Track, "rows">, notes: Note[]): Note[] {
  if (!rows) return notes;
  const was = placedOn.get(notes);
  if (was?.rows === rows) return was.notes;
  const row = new Map(rows.map((r, i) => [r.note, rows.length - 1 - i])), now = notes.map((n) => ({ ...n, pitch: row.get(n.pitch) ?? -1 }));
  placedOn.set(notes, { rows, notes: now });
  return now;
}
const placedOn = new WeakMap<Note[], { rows: DrumRow[]; notes: Note[] }>();

export function pitches(t: Pick<Track, "rows">, notes: Note[]): [number, number] {
  if (t.rows) return [0, t.rows.length - 1];
  let span = spans.get(notes);
  if (!span) {
    let low = 60, high = -Infinity;
    for (const n of notes) { low = Math.min(low, n.pitch); high = Math.max(high, n.pitch); }
    high = Math.max(high, low);
    const spare = Math.max(0, 11 - (high - low)); // never less than an octave, so a drone isn't one fat bar
    spans.set(notes, (span = [low - Math.floor(spare / 2), high + Math.ceil(spare / 2)]));
  }
  return span;
}
const spans = new WeakMap<Note[], [number, number]>(); // a clip's notes are never changed in place
