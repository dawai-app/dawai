// What’s drawn along the song: lines and their points, fills and ramps.
import type { Person } from "../../look/index.ts";
import type { WayBack } from "./graph.ts";
import type { Act } from "./song.ts";

/** One line: a setting's, by `Automates.id`, in the song or in the clip with this id. */
export interface LineOf { id: string; clip?: string }

/** What's drawn by hand: from `from` to `until`, in the order of its beats. */
export interface Stroke { from: number; until: number; points: readonly { at: number; value: number }[] }

/** Points that were copied, so they can be put down after the first ones are gone. `node` and `setting`: which setting of
 *  which type of node they were. `after`: how many beats after the first. `value`: as the song has it. `height`: a knob's. */
export interface CopiedPoints { node: string; setting: string; points: readonly { after: number; value: unknown; height: number; then: Point["then"] }[] }

/** What a person does to the points of a line. Heights are a knob's, 0 to 1. Without one, a point goes where the knob is.
 *  `jump`: one put where another is makes a jump with it. */
export interface PointActs {
  putPoints: (line: LineOf, points: { at: number; value?: number; then: Point["then"] }[], jump?: boolean) => Promise<string[] | void>; // the new ones' ids
  movePoints: (line: LineOf, moves: { id: string; at: number; value: number }[], jump?: boolean) => Promise<unknown>;
  removePoints: (line: LineOf, ids: readonly string[]) => Promise<unknown>;
  takePoints: (line: LineOf, ids: readonly string[]) => CopiedPoints | void; // to paste. It asks for nothing
  /** The first goes to `at`, in place of what's from there to the last. It answers with the new points' ids. */
  pastePoints: (line: LineOf, copied: CopiedPoints, at: number) => Promise<string[] | void> | void;
  /** A freehand stroke, in place of what's from its first beat to its last. dawai makes few points of its many. */
  drawLine: (line: LineOf, stroke: Stroke) => Promise<unknown>;
  setThen: (line: LineOf, ids: readonly string[], then: Point["then"]) => Promise<unknown>;
  /** A point's value in the setting's own unit, for a field where it's typed. `lane`: by `Automates.id`. */
  pointValue: (lane: string, id: string) => number | undefined;
  /** What typed words stand for on a setting, by `Automates.id`, or what's wrong with them. */
  readValue: (lane: string, text: string) => { value: number } | { wrong: string };
  /** Moves a point to exactly that. */
  typeValue: (line: LineOf, id: string, value: number) => Promise<unknown>;
  /** What the setting would be at a height: a whole number or a choice has steps. */
  heightAt: (id: string, height: number) => { value: number; text: string };
}

/** A point of a line. `value`: 0 to 1, as a knob points. `then`: how it goes on to the next. `waiting`: it hasn't landed yet. */
export interface Point { id: string; at: number; value: number; text: string; then: "line" | "hold"; waiting?: boolean }

/** The group of what no track owns: macros and Master. */
export const SHARED = "Shared by the whole song";

/** A setting a line can move. `id`: the node's and the setting's. `steps`: it can only be set, so every line of it holds.
 *  `clips`: by the clip's id. */
export interface Automates { id: string; name: string; group: string; steps?: true; song?: readonly Point[]; clips?: ReadonlyMap<string, readonly Point[]> }

/** The rows of the Fills tab: how long each repeat is, in beats. */
export const RATES = [{ name: "1/4", beats: 1 }, { name: "1/8", beats: 0.5 }, { name: "1/16", beats: 0.25 }, { name: "1/32", beats: 0.125 }] as const;

/** A stretch of the song where a track's Stutter holds. `rate`: its row in `RATES`. `fresh`: it grabs again, though it touches
 *  the one before. `says`: how long its slices are, if that's on no row. */
export interface Fill { from: number; beats: number; rate: 0 | 1 | 2 | 3; fresh?: boolean; says?: string }

/** What a person does to fills. `track`: by its id. The first on a track adds a Stutter to it. */
export interface FillActs {
  putFill: (track: string, fill: Pick<Fill, "from" | "beats" | "rate">) => Promise<unknown>;
  changeFill: (track: string, was: Fill, now: Fill) => Promise<unknown>;
  cutFill: (track: string, at: number) => Promise<unknown>;
  removeFill: (track: string, fill: Fill) => Promise<unknown>;
}

/** A setting that isn't as the song has it, because a hand moved it. `on`: the hand is on it still. `off`: it has let go, and
 *  the automation is off. `since`: "Moss turned it", when that was someone else. */
export interface Hand { who: Person; on: boolean; value: number; text: string; off?: true; since?: string; again?: string }

/** A setting that can be ramped, by node and setting. `text`: where it is, written. `percent`: it's typed as a bare number,
 *  with "%" beside the field. */
export interface Rampable { id: string; name: string; text: string; percent?: true }

/** Why a ramp didn't start, and which field that's about. */
export type NotRamped = void | { refused: string; field: "to" | "over" };

/** For a control's `back`. */
export const wayBack = (act: Pick<Act, "giveBack">, b: WayBack | undefined) => b && { held: b.held, since: b.since, again: b.again, onBack: () => act.giveBack(b.id) };

/** Bars that go round, in beats: from the start of the first to the end of the last. */
export interface Band { from: number; to: number }
