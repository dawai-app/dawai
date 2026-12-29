// The Loudness panel: exporting and measuring.
import type { Asks, FindingPush, Measuring } from "../../link/messages.ts";
import type { Picking } from "./browser.ts";

/** Which tracks get a file in a set of stems, and why the others don't. `into`: the tracks it's heard through. */
export interface Stems { files: number; without: { name: string; why: "muted" | "silent" | "nowhere" | "in"; into?: string[] }[] }

/** A setting that sounds different now from what a file would have. `has`: what the file has, as the song does. Without it, the
 *  file follows its automation, which is off. `master`: it's one of Master's own, which stems leave out. */
export interface Apart { name: string; has?: string; master?: true }

/** A running player that a file leaves out: one with anything of this stretch in it, in quarter notes, or every one. */
export interface LeftOut { name: string; between?: { from: number; to: number }; master?: true }

/** The folder a person's exports go to, if it isn't `Exports`. It's kept until dawai stops or the folder can't be used, and never
 *  in the song. `picking`: the Mac's dialog is open. */
export interface SaveIn {
  watch: (changed: () => void) => () => void;
  state: () => { chosen?: { folder: number; name: string }; picking: boolean };
  /** Opens the dialog. What's chosen is kept. Cancelled, nothing comes back. */
  choose: () => Promise<Picking>;
  useExports: () => void;
}

/** Exporting the song. Only with `Song.exports`. */
export interface Exports {
  exportStems: () => Stems;
  saveIn?: SaveIn; // only in the Mac app, which has the dialog
  /** Nothing once another song is open. `field`: the refusal is about "name", "bars" or "folder". */
  startExport: (what: Asks["export"]) => Promise<{ export: number } | { wrong: string; field?: string } | undefined>;
  cancelExport: (id: number) => void;
  /** In Finder. What comes back is why it isn't shown. Not there if dawai can't. */
  showExport?: (id: number) => Promise<string | undefined>;
}

/** Which song it is, the number of its newest change, and what's being measured or was last. There's one at a time, so either `now`
 *  or `push`: Push being found for the loudness the song aims for. */
export interface Measurements { of: string; newest: number; now?: Measuring; push?: FindingPush }

/** Measuring the song. Only with `Song.measuring`. */
export interface Measures {
  /** Why it wasn't begun. */
  measure: (what: Measuring["what"]) => Promise<string | undefined>;
  cancelMeasure: (measuring: number) => void;
  /** Finds Push for the song's aim, and sets it unless it's cancelled or the song changes meanwhile. It says how that went by itself.
   *  It's over once dawai has begun. */
  setPush?: () => Promise<void>;
}
