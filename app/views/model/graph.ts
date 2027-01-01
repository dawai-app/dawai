// A track’s sound: its boxes, their settings and cables, and what can be added by hand.
import type { Cabled, Coming as Later, Mover, Round } from "../../look/index.ts";
import type { SettingInfo } from "../../link/messages.ts";
import type { MacroLink } from "./racks.ts";
import type { Recording, Lack } from "./browser.ts";
import type { Leaving, Track } from "./track.ts";
import type { Song, Wrong } from "./song.ts";

/** `movedBy`: a macro. `moved`: anything moves it, such as an LFO. `words`: it holds a recording or some text, so there's nothing
 *  to turn: only `text` says what's in it. `recording`: it's one that a person chooses, such as Grains'. `id`: the one that's
 *  chosen, which can be a slice. */
export interface Setting { id?: string; name: string; value: number; live?: number; at?: () => number | undefined; says?: (at: number) => string; mover?: () => Mover | undefined; coming?: () => Later | undefined; text: string; movedBy?: string; cabled?: Cabled; moved?: boolean; words?: boolean; recording?: { id?: string }; fixed?: boolean; back?: WayBack; fast?: true; read?: Reads; notches?: number; steps?: number; start?: number; round?: Round }

/** What typed words stand for on a setting: where its knob points then, and the value itself, which is kept as it was typed
 *  and not rounded as a turn is. `stands`: what stood in the field, for the unit of a bare number. */
export type Reads = ((text: string, stands: string) => { at: number; exact: number } | { wrong: string }) & { opens?: string }; // `opens`: the value with all its digits

/** A control's `onType`, or nothing where there's nothing to type. */
export const typing = (read: Reads | undefined, turn: (at: number, exact: number) => void) => read && Object.assign((text: string, stands: string) => {
  const is = read(text, stands);
  if ("wrong" in is) return is.wrong;
  turn(is.at, is.exact);
}, { opens: read.opens });

/** A setting something has moved, as dawai says it, with the way back. Without `held` its automation is off. With it, it has
 *  none, and `held` is what it was, such as "35 %". `since`: "Moss’s ramp" or "Moss turned it", when someone else turned it off.
 *  `again`: its automation has it back by itself, "at bar 17" or "at the next Play". */
export interface WayBack { id: string; held?: string; since?: string; again?: string }

/** One way a box's sound goes, by its cable's `id`. `to`: the box it goes into, the Notes box it goes out of, or the track for
 *  its end. `knob`: it moves a setting there instead, as a control does. */
/** `stays`: it can't be changed or removed by hand, such as the way to the end of Master after its level. */
export interface SoundWay { id: string; to: string; says: string; knob?: MacroLink; stays?: true }

/** Where a box's sound is to go: into a box, or the end of a track by the track's id. With `setting` it moves that setting,
 *  by its name's place among them or its id. */
export interface SoundTo { into: string; setting?: number | string }

/** `holds`: it's a Notes box, and what's inside comes right after it. `inside`: the Notes box it's in, by its id.
 *  `apart`: no sound comes to it from the one before, such as a second saw beside the first. `after`: what goes into it isn't
 *  the one right before it but this one of the `nodes`. `off`: switched off by hand. `loose`: it isn't joined up, so it can't be heard:
 *  its sound goes nowhere, or nothing goes into it. Those come after all that are.
 *  `inLoose`: it's in a Notes box that isn't. `order`: it's an effect that's joined up, so it can change places with the effect
 *  whose sound it gets (`earlier`) or the one it goes into (`later`), where there is one. `null`: two sounds join there. */
/** `ways`: it gives sound, and these are where that goes, without the sends to other tracks, which `sends` says it has.
 *  `takes`: a sound can go into it. `fed`: the boxes whose sound goes into it besides the one that `after` says, by their
 *  ids. `moving`: the boxes whose settings its sound moves. */
export interface Node { /** What it's called where there's little room. */ short?: string; /** Its type, such as "filter". */ is?: string; /** What it is, in the browser's names: "Compressor". */ what?: string; ways?: readonly SoundWay[]; sends?: true; takes?: true; fed?: readonly string[]; moving?: readonly string[]; id: string; name: string; hears?: Hears; settings: Setting[]; state?: string; lack?: Lack; /* `state` says it */ progress?: number; holds?: boolean; inside?: string; apart?: boolean; after?: number; off?: boolean; recordings?: readonly Recording[]; /** A Notes box's rows, and the lowest and highest note it plays. */ drums?: readonly Drum[]; range?: readonly [number, number]; loose?: "out" | "in"; inLoose?: boolean; order?: Order; /** The rack it's in, also by way of its Notes box. */ rack?: string; measured?: Measured }

/** What a device measures of the sound: the dB a compressor or limiter turns it down, how far a gate is shut in percent, or
 *  how far a Drive bends it in percent. `at`: the least and the most since the last time dawai said, and nothing at rest. */
export interface Measured { id: "turned_down" | "shut" | "distortion"; high: number; at: () => readonly [number, number] | undefined }

/** The boxes it can change places with. `past`: on Master, for a step past the level, what it goes after. */
export interface Order { earlier?: string | null; later?: string | null; past?: { earlier?: string; later?: string } }

/** One row of a Notes box. `choke`: its group, 0 for none. */
export interface Drum { id: string; name: string; note: number; choke: number }

/** The note the next drum gets: the first free one the box plays, from C2 up. */
export function freeNote([low, high]: readonly [number, number], used: readonly number[]): number | undefined {
  const taken = new Set(used), from = Math.max(low, Math.min(36, high));
  for (let i = 0; i <= high - low; i++) { const note = low + ((from - low + i) % (high - low + 1)); if (!taken.has(note)) return note; }
  return undefined;
}

/** What a box with a trigger listens to: tracks or boxes, by their ids. With none it's its own sound, if sound goes into it
 *  (`sound`), and nothing if not. `tap`: where a track's sound is taken. */
export interface Hears { from: readonly string[]; tap?: Tap; sound: boolean }

export type Tap = "raw" | "before" | "after";

/** An LFO or envelope in the patch. `moves`: the first of the `nodes` it moves, and it stands under that one. `also`: the
 *  others, by their places. `links`: everything it moves. Without `moves` it has no cable out, and stands by itself. */
export interface Control extends Node { moves?: { node: number; setting: number }; also?: number[]; links?: MacroLink[] }

/** A box that's removed and still heard. It isn't among the track's `nodes`, so nothing is turned, joined or placed by it.
 *  `before`, `after`: the boxes that stood on either side of it. */
export interface LingeringBox { node: Node; before: readonly string[]; after: readonly string[]; leaving: Leaving }

/** A node that can be added by hand. `kind`: whether it makes sound, changes it, or moves settings. */
export interface Module { id: string; name: string; words: string; kind: "source" | "effect" | "control"; once: boolean; notes: boolean; holds: boolean }

/** Where a node goes: in a track or a Notes box, or right after a node. */
export type PlaceFor = { in: string } | { after: string };

/** A note tool, as dawai describes it. `grid`: the setting that's filled in from the Grid menu. `pitch`: it can move notes to another pitch. */
export interface NoteTool { id: string; name: string; about: string; pitch: boolean; grid?: string; settings: readonly SettingInfo[] }

/** A track's sound on one line, as Sound shows it: every box that's joined up, in order. With several Notes boxes, only they and
 *  the track's effects are there, and what's in each one is its `inside`. `at`: its place in `nodes`. */
export function onLine({ nodes }: Pick<Track, "nodes">): { node: Node; at: number; inside: Node[] }[] {
  const all = nodes.map((node, at) => ({ node, at, inside: [] as Node[] })).filter(({ node }) => !node.loose && !node.inLoose);
  if (all.filter(({ node }) => node.holds && !node.inside).length < 2) return all;
  return all.filter(({ node }) => !node.inside).map((x) => (x.node.holds ? { ...x, inside: all.flatMap(({ node }) => (node.inside === x.node.id ? [node] : [])) } : x));
}

/** Where on that line the box is that has this one of its `nodes`: itself, or the Notes box it's in. -1 when it isn't joined up. */
export const lineOf = (t: Pick<Track, "nodes">, at: number) => onLine(t).find((x) => x.at === at || (t.nodes[at] && x.inside.includes(t.nodes[at])))?.at ?? -1;

/** The boxes of a track that have a trigger, the ones sound goes through first. `at`: the one of its `nodes` it's drawn at. */
export const listeners = (t: Pick<Track, "nodes" | "controls">): { node: Node; at: number; hears: Hears }[] =>
  [...t.nodes.map((node, at) => ({ node, at })), ...t.controls.map((node) => ({ node, at: node.moves?.node ?? -1 }))].flatMap(({ node, at }) => (node.hears ? [{ node, at, hears: node.hears }] : []));

/** What something listened to is called, "Kick" or "Drums: Kick", and the track it's of. */
export function heardAt({ tracks }: Pick<Song, "tracks">, id: string): { name: string; track?: Track } {
  for (const track of tracks) {
    if (track.id === id) return { name: track.name, track };
    const node = track.nodes.find((n) => n.id === id);
    if (node) return { name: `${track.name}: ${node.name}`, track };
  }
  return { name: "Something else" };
}

/** Its name and then what it is, as it's read aloud and as the bar at the bottom says it where only names are drawn. */
export const withWhat = ({ name, what }: Pick<Node, "name" | "what">) => (what ? `${name}, ${what}` : name);

/** What's wrong with a box that isn't joined up. */
export const whyLoose = ({ loose }: Node) => loose && (loose === "out" ? "Its sound doesn’t reach the mixer." : "No sound goes into it.");

/** A row of boxes with those that are only still heard put back where they stood: after the last of the ones that were before
 *  each, or before the first of the ones that came after it. Each of `boxes` is newer in the row than the one after it. */
export function withGone<T>(row: readonly { id: string; is: T }[], boxes: readonly LingeringBox[], show: (box: LingeringBox) => T): T[] {
  const all = [...row];
  for (const box of boxes) {
    const before = all.findLastIndex((x) => box.before.includes(x.id)), after = all.findIndex((x) => box.after.includes(x.id));
    all.splice(before >= 0 ? before + 1 : after >= 0 ? after : all.length, 0, { id: box.node.id, is: show(box) });
  }
  return all.map((x) => x.is);
}

/** What a person does to a track’s boxes. */
export interface GraphActs {
  setting: (track: string, node: number, setting: number, value: number, control?: boolean, exact?: number) => void;
  /** A box's sound goes there too, or with `was`, the cable of one of its ways, there instead. What it goes to already is
   *  answered with that way's cable, and nothing is made. */
  sendSound?: (from: string, to: SoundTo, was?: string) => Promise<{ refused: string } | { link: string } | void>;
  box: (track: string, box: string, does: "switch" | "restart" | "duplicate" | "remove" | "earlier" | "later" | "out" | `into ${string}`) => void | Promise<string | void>; // a box in a track's sound. It answers once it's done, with a copy's id
  renameBox: (track: string, box: string, name: string) => Wrong | Promise<Wrong>;
  /** Puts a device somewhere else: in its track's sound, or on another track. It answers once that's done with whether it is. */
  moveBox?: (box: string, to: { on: string; before?: string; late?: true }) => Promise<boolean>;
  /** A Sampler's recordings, and Grains', where `line` is the node. Adding answers with the new line's id, and `setRecording` takes where a knob is. */
  addRecording?: (node: string, sample: string) => Promise<string | undefined | void>;
  useRecording?: (line: string, sample: string) => void;
  setRecording?: (line: string, setting: string, at: number, exact?: number) => void;
  removeRecording?: (node: string, line: string) => void | Promise<void>;
  /** A Notes box's drums. Adding answers with the new row's id, moving one with why it wasn't. `drumRefused` says that. */
  addDrum?: (box: string, note: number, name: string) => Promise<string | undefined | void>;
  setDrum?: (row: string, field: "name" | "choke", value: string | number) => void;
  moveDrum?: (row: string, to: number) => Promise<string | undefined | void>;
  removeDrum?: (row: string) => void | Promise<void>;
  drumRefused?: (why: string) => void;
  /** Cuts a recording of the song into so many equal parts, or at its hits. */
  cutSample?: (sample: string, into: number | "hits") => void | Promise<void>;
  /** A new cut in the middle of the longest slice. */
  addCut?: (sample: string) => void;
  /** A hand has a cut here, from 0 to 1 along the recording. It stays between its neighbours. */
  moveCut?: (sample: string, cut: string, at: number) => void;
  removeCut?: (cut: string) => void | Promise<void>;
  /** A key for each slice from C2 up, in place of what the sampler has in its list. */
  putOnKeys?: (node: string, sample: string) => void | Promise<void>;
  /** What a box listens to, in place of all it did. Without `from`, its own sound. Without `tap`, the one it had. */
  listen: (box: string, from?: string, tap?: Tap) => Wrong | Promise<Wrong>;
}
