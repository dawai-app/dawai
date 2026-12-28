// A track and its clips.
import type { Note, Person } from "../../look/index.ts";
import type { Setting, Reads, WayBack, Node, Control, LingeringBox } from "./graph.ts";
import { type Goes, type GoesBack, reachesNothing } from "./mixer.ts";
import type { Lack } from "./browser.ts";
import type { Automates, Fill } from "./lanes.ts";
import type { Song } from "./song.ts";

export interface Clip { id?: string; name: string; beats: number; notes: Note[]; note?: string; bar?: { length: number; beat: number } } // `bar`: the song's first signature without it

/** A clip on the timeline, in beats. `into`: how far into its loop it starts, less than one loop. `waiting`: it isn't there
 *  yet, because someone's change that adds it hasn't landed. */
export interface Placed { clip: Clip; from: number; beats: number; into?: number; waiting?: boolean }

/** Which note plays it. A clip's notes keep their own, on drums too. */
export interface DrumRow { name: string; note: number }

/** `words`: "Goes at bar 20". `change`: the one that waits, by its id in About to land. `more`: it does more than this one
 *  thing, so cancelling it takes all of that back. `before`: the track it stands before. Without it, after the last. */
export interface Leaving { words: string; who: Person; change: string; more: boolean; before?: string }

/** A clip that's removed and still heard. It isn't among the track's `clips` or `placed`, so nothing done to the song gets it.
 *  `slot`: its place in the grid. Without one it's on the timeline, at `from`. */
export interface Lingering { clip: Clip; leaving: Leaving; slot?: number; from?: number; beats?: number; into?: number }

/** What of a track is new and can't be heard yet. `whole`: the track itself is, and so all of it. `clips`: those of the grid, by
 *  their ids, since one on the timeline says it itself. `boxes`: each with who adds it and when, such as "bar 25". */
export interface Coming { whole?: true; clips: ReadonlySet<string>; notes: ReadonlySet<string>; boxes: ReadonlyMap<string, { who: Person; text: string }> }

export interface Track {
  id: string;
  name: string;
  colour: number;
  coming?: Coming;
  leaving?: Leaving; // it's removed, and still heard until that lands. It can't be changed
  levelStill?: true; // of one that's leaving: its level can't be turned, because what shows may not be what's heard
  panStill?: true;
  rows?: DrumRow[]; // a drum track's, top first. Without them it's a piano roll
  lack?: Lack; // on every clip of it
  noNotes?: boolean; // nothing in its sound plays notes. One that failed or is still loading counts as playing them
  free?: boolean; // it has no sound, so it can be given one: nothing on it makes any, and nothing is sent to it
  clips: (Clip | undefined)[]; // the grid, top first
  placed: Placed[]; // the timeline
  lingering?: Lingering[];
  lingeringBoxes?: LingeringBox[];
  launched?: number | "stopped"; // instead of the timeline, until "Back to the song"
  waiting?: { slot: number | "stop"; who: Person; text: string };
  level: number;
  levelStart?: number; // where 0 dB is
  levelText: string;
  levelRead?: Reads; // what typed words stand for
  levelRound?: Setting["round"]; // where Shift takes it
  panRound?: Setting["round"];
  levelAt?: Setting["at"];
  levelSays?: Setting["says"];
  levelMover?: Setting["mover"];
  levelComing?: Setting["coming"];
  levelCabled?: Setting["cabled"];
  panCabled?: Setting["cabled"];
  levelBy?: string; // what else moves the level: "Energy", "3 things" or "automation"
  levelBack?: WayBack;
  panBack?: WayBack;
  muteBack?: WayBack;
  muteComing?: Setting["coming"]; // a change that waits will mute or unmute it: `to` is 1 or 0
  goes?: Goes[]; // where its sound goes. Without it nobody has said, so there's no button for it
  delays?: true; // it has a Delay, so a way round through it may be allowed
  pan?: number; // 0 is all the way left. Without it, in the centre
  panText?: string;
  panRead?: Reads;
  panAt?: Setting["at"];
  panSays?: Setting["says"];
  panMover?: Setting["mover"];
  panComing?: Setting["coming"];
  panBy?: string;
  muted?: boolean;
  soloed?: boolean;
  soloedBy?: Person; // without it, you did
  hushed?: boolean; // silent because another track is soloed
  changed?: Changed; // by someone else, until 4 bars have been played since
  silent?: boolean; // the song plays with the sound off
  paused?: boolean; // the song doesn't play
  nodes: Node[]; // sound goes through them in this order
  goesBack?: readonly GoesBack[];
  mixes?: number; // which of its nodes goes to the mixer, last of all that do, or -1. Without it, the last
  alsoMixes?: readonly string[]; // the others that go there, by their ids
  late?: number; // the first of its nodes that comes after the mixer, such as Master's limiter
  unreached?: boolean; // no sound gets to its level: nothing here goes there, and no other track's does
  controls: Control[];
  automation?: readonly Automates[]; // every setting of its own that can be automated, with a line or not
  fills: Fill[]; // in order of time
}

/** Who just changed a track, and the line about it: "Moss: made the filter darker, bar 21". */
export interface Changed { by: Person; what: string }

/** The clip the timeline has at a beat, unless it's still waiting to land. */
export const placedAt = (t: Track, beat: number) => t.placed.find((p) => !p.waiting && beat >= p.from && beat < p.from + p.beats);

/** The clip in sight that's under the playhead, or else the nearest to it. */
export function nearest(t: Track, beat: number, [left, right]: readonly [number, number]) {
  const far = (p: Placed) => Math.max(p.from - beat, beat - p.from - p.beats, 0), seen = t.placed.filter((p) => !p.waiting && p.from < right && p.from + p.beats > left);
  return seen.reduce<Placed | undefined>((best, p) => (!best || far(p) < far(best) || (far(p) === far(best) && p.from > best.from) ? p : best), undefined);
}

/** The clip that's heard. */
export const sounding = (t: Track, beat: number) => (t.silent || t.paused ? undefined : runs(t, beat));

/** The clip in a slot of the grid: the song's, or one that's removed and still heard there. */
export const clipIn = (t: Track, slot: number) => t.clips[slot] ?? t.lingering?.find((l) => l.slot === slot)?.clip;

/** The clip that would be heard if the sound was on. */
export const runs = (t: Track, beat: number) => {
  if (t.muted || t.hushed || reachesNothing(t) || t.launched === "stopped") return undefined;
  return typeof t.launched === "number" ? clipIn(t, t.launched) : placedAt(t, beat)?.clip;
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

const inPlaceOf = new WeakMap<Track[], WeakMap<Track[], Track[]>>();

/** The tracks as they're drawn: those in the song, and among them those that are still heard. */
export function drawn({ tracks, going }: Pick<Song, "tracks" | "going">): Track[] {
  if (!going?.length) return tracks;
  let by = inPlaceOf.get(tracks);
  if (!by) inPlaceOf.set(tracks, (by = new WeakMap()));
  let all = by.get(going);
  if (!all) {
    all = [...tracks];
    for (const t of going) { const at = all.findIndex((x) => x.id === t.leaving!.before); all.splice(at < 0 ? all.length : at, 0, t); }
    by.set(going, all);
  }
  return all;
}

/** Why something on a track that's still heard can't be pressed: "Bass goes at bar 20." Nothing for any other track. */
export const whyLeaving = ({ name, leaving }: Pick<Track, "name" | "leaving">) => leaving && `${name} ${leaving.words[0]!.toLowerCase()}${leaving.words.slice(1)}.`;

/** What takes the removal back. */
export const cancelWords = ({ who, more }: Leaving) => (!more ? "Cancel, so it stays" : who.shape === 0 ? "Cancel your change" : `Cancel ${who.name}’s change`);
