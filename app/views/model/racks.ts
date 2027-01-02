// Macros and racks: what one knob moves, and the devices a name is round.
import type { Coming as Later } from "../../look/index.ts";
import type { AmountScale } from "../../link/units.ts";
import type { Setting, WayBack } from "./graph.ts";
import type { Wrong } from "./song.ts";

export interface Macro extends Setting { id: string; moves: { track: string; node: number }[]; movesMacros: string[]; links: MacroLink[]; ramp?: { to: number; text: string }; back?: WayBack }

/** A name round some of a track's devices, with knobs of its own. Its devices are those of the track's `nodes` and `controls`
 *  that have its id as their `rack`. `off`: the whole rack is switched off. */
export interface Rack { id: string; track: string; name: string; off?: true; knobs: Macro[] }

/** What a macro can be asked to move: a setting of a box or a macro, by its name's place among them or its id, or a
 *  track's own level or pan. Master is the track "main". Only a macro moves the tempo. */
export type MoveTarget = { box: string; setting: number | string } | { track: string; setting: "level" | "pan" } | { tempo: true };

/** `group`: the name typed for a new macro goes in it, so one undo takes back both. */
export interface NewMacro { id: string; group: string }

export type Connected = { refused: string } | { macro: string; link: string; group?: string };

/** One thing a macro or control moves, by its cable's `id`. `says`: what that is, "Bass: Filter cutoff" or a macro's name, and
 *  without the track's name for a control on that track. `to`: the id of the box, macro or control, or of the track for its own
 *  level or pan, and `setting`: the setting's id. `macro`: its id, if it's a macro. `value`: how far, from 0 to 1 with none in the middle, and `text` the same in words. Without `scale`
 *  nobody said how far it can go. The tempo is `to` "song", and the id is made up, as it's no cable. `note`: what stands under it. */
export interface MacroLink { note?: string; id: string; says: string; to?: string; setting?: string; macro?: string; value: number; text: string; opens?: string; scale?: AmountScale; coming?: () => Later | undefined }

export type RackDoes = "duplicate" | "remove" | "switch" | "ungroup";

/** What a person does to macros. */
export interface RackActs {
  /** Puts a rack's knob in Pinned, or takes it out. */
  pin?: (knob: string, on: boolean) => Promise<void>;
  /** `remove` takes out the rack with all that's in it. `duplicate` answers with the copy's id, and `ungroup`, which takes
   *  only the rack away, with the id of what was first in it. `switch` turns all of it off, or on again. */
  rack?: (rack: string, does: RackDoes) => Promise<string | undefined | void>;
  /** A new rack of these devices of one track. It answers with its id. */
  group?: (devices: readonly string[]) => Promise<string | undefined | void>;
  renameRack?: (rack: string, name: string) => Wrong | Promise<Wrong>;
  macro: (id: string, value: number, exact?: number) => void;
  renameMacro: (id: string, name: string, group?: string) => Wrong | Promise<Wrong>; // answers with what's wrong, if anything
  addMacro: () => Promise<NewMacro | void> | void;
  addKnob: (rack: string) => Promise<string | void> | void; // a knob in a rack, that moves nothing yet. It answers with its id
  /** The macro moves that from now on, and without `macro` a new one does. `quiet`: whoever asks shows why it was refused. */
  connectMacro: (macro: string | undefined, to: MoveTarget, quiet?: boolean) => Promise<Connected | void> | void;
  laneOf?: (to: MoveTarget) => string | undefined; // the `Automates.id` of that setting, if a line can move it
  setAmount: (link: string, amount: number) => Wrong | Promise<Wrong>; // how far a macro moves one thing. It answers as `renameMacro` does
  unlink: (link: string) => Wrong | Promise<Wrong>; // the macro no longer moves that
  removeMacro: (id: string, name: string, moves: number) => Promise<void> | void;
  lostMacro: (id: string, name: string) => void; // the one whose list was open is gone
  cableSaid?: (words: string) => void; // what a notice says of a cable
}
