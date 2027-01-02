import type { Place } from "../graph/places.ts";
// What can be given to a track, and recordings: those in the song and those on their way in.
import type { Wave } from "../../link/listen.ts";
import type { Setting } from "./graph.ts";
import type { PickedFolder, RowInFolder, SongInFolder, SoundInFolder, SoundInSong, Version } from "../../link/messages.ts";
import type { Wrong } from "./song.ts";

/** One line of a Sampler's list. `plays`: the recording's name. `sample`: its id, or a slice's. `low` and `high` are keys.
 *  `loops`: its Loop is On, so "Loop from" counts. */
/** A recording of the song. `cuts`: where its slices start, in order. `users`: the modules that play it or a slice of it. */
/** `seconds`: how long it is, however its cuts are written. `loops`: it goes round while its note is held. */
export interface Sample { id: string; name: string; seconds?: number; loops?: true; frames?: number; long?: number; unit?: "beat" | "second"; /* how long it is, in what its cuts are written in */ cuts?: readonly Cut[]; users?: readonly { id: string; name: string }[] }

/** `at` is in frames, and `text` says it in beats, if the recording has a length in beats, or else in seconds. */
export interface Cut { id: string; at: number; text: string }

export interface Recording { id: string; sample?: string; plays: string; low: number; high: number; loops: boolean; settings: Setting[] }

/** What a track or a box plays that can't be heard. `says`: on its clips and in its box, such as "1 sample missing" or "Loading".
 *  `why`: each one's name and what's wrong with it, for pointing at it and hearing it read. `wrong`: it's red, and otherwise it's
 *  only still loading. `all`: nothing it plays is heard. */
export interface Lack { says: string; why: string; wrong?: true; all?: true }

/** A sound that comes with dawai. */
export interface Sound { id: string; name: string; about: string; sort?: "instrument" | "drum" | "effect" }

/** What becomes of what rings after a new sample's last bar: it rings on, or it's folded onto the start. */
export type Tail = "keep" | "wrap";

/** What a track is given: a sound that comes with dawai, or a recording of the song. */
export type Given = { sound: string } | { sample: string };
/** What can be listened to: that, a sound in a folder that a person picked or a saved instrument rack, by its number. */
export type Heard = Given | { in_folder: number } | { saved: number };
/** A sound file that dawai has just brought in from a folder: one edit puts it in the song. `same`: the recording that has it
 *  already. `name`: what it would be called. */
export interface FromFolder { file: string; name: string; same?: string }
/** A saved rack that dawai has copied into the song: one edit puts it in. */
export interface FromRack { saved: number; name: string; sort: "instrument" | "effect" | "control" }
/** The saved racks on their way into the song, by their numbers. `wrong`: why one didn't come. `landing`: it's too late to
 *  cancel it. */
export interface RacksAdding {
  coming: ReadonlyMap<number, { wrong?: string; landing?: true; instead?: boolean }>; // `instead`: it takes a sound's place
  /** `to`: a track, or without one a new track. `instead`: in place of the sound that `to` has. */
  add: (what: FromRack, to?: string, instead?: boolean, place?: Place) => Promise<{ id?: string } | void>;
  /** Cancels one that's on its way, or takes away why one didn't come. */
  close: (saved: number) => void;
}

/** A sound file on its way in. `waits`: for those before it. `done`: how much dawai has of it, from 0 to 1. `landing`: the
 *  edit that puts it in the song is on its way, so it can't be cancelled. `refused`: why it didn't come in. `unsure`: the connection broke, so nobody knows whether it did. */
export interface Arriving { id: number; name: string; done?: number; waits?: boolean; landing?: boolean; refused?: string; unsure?: boolean }

/** Bringing sound files into the song. `to`: the track with no sound that they were dropped on. `folder`: it's a folder, which
 *  can't come in. */
export interface Importing { rows: readonly Arriving[]; add: (files: readonly { file: File; folder?: boolean }[], to?: string) => void; cancel: (id: number) => void; close: (id: number) => void }

/** What a person does with sounds and recordings. */
export interface BrowserActs {
  /** Plays a sound or a recording without putting it in the song, and gives back what stops it. `over` is called if it ends
   *  otherwise, with why nothing is heard, or why dawai wouldn't. `shaped`: its waveform, a moment later. */
  audition?: (what: Heard, over: (said?: string, wrong?: string) => void, heard?: number, shaped?: (wave: Wave) => void) => (() => void) | void;
  findSound: () => void;
  /** Gives a recording of the song another name. It answers as `renameMacro` does. */
  renameSample?: (id: string, name: string) => Wrong | Promise<Wrong>;
  /** Takes a recording out of the song. `wrong`: why it stays, such as what plays it. `gone`: it's out. */
  removeSample?: (id: string) => Promise<{ wrong?: string; gone?: boolean } | void>;
  /** "Save to browser", and taking a saved rack out again. Only from a dawai that saves racks. */
  saveRack?: (rack: string) => void;
  removeSavedRack?: (saved: number) => Promise<{ wrong?: string; gone?: boolean } | void>;
  /** Only from a dawai that can also replace a saved rack and play one. It answers as `renameMacro` does. */
  renameSavedRack?: (saved: number, name: string) => Promise<Wrong>;
}

/** A sound from a folder on its way into the song. `done`: how much dawai has of it, from 0 to 1. `landing`: the edit that
 *  adds it is on its way, so it can't be cancelled. `wrong`: why it didn't come. */
export interface FromAFolder { name: string; done?: number; waits?: boolean; landing?: boolean; instead?: boolean; wrong?: string }
/** What the Mac's dialog came to: the number of the folder or the song and what it's called, or why not, or nothing if nothing was chosen. */
export interface Picking { folder?: number; song?: number; name?: string; wrong?: string; fix?: string }

/** What's right in one folder: `all` rows, the folders in it first. One that isn't asked for yet is undefined. */
export interface FolderRows { rows: readonly (RowInFolder | undefined)[]; all: number }
/** What's shown of the folders: what's found for `for`, or those that stand open, and of which pages rows are in sight. */
export type FoldersWant = { for: string; open?: undefined; pages?: undefined } | { for?: undefined; open: readonly string[]; pages: readonly (readonly [string, number])[] };
/** What's been read of a song, or of one of its versions. `why`: why its sounds couldn't be, in words, and then `versions` are
 *  there if those could. `reading`: it's asked for, and what was read before stays meanwhile. */
export interface InsideNow { reading?: boolean; sounds?: readonly SoundInSong[]; versions?: readonly Version[]; why?: string }
export const insideKey = (song: number, version?: number) => (version === undefined ? `${song}` : `${song} ${version}`);
/** The folders of sounds that a person picked. `list` is missing until dawai has said it, and `wrong` and `fix` are what's wrong
 *  with it. `tree`: what's in each folder that stands open, by its key, see link/folder-keys.ts. `found`: the rows a search
 *  found. `unpicked`: why a folder wasn't taken. */
export interface FoldersState {
  /** How often the connection has broken. A menu or a field from before then may hold another song's number by now. */
  dropped?: number;
  list?: readonly PickedFolder[];
  wrong?: string;
  fix?: string;
  tree: ReadonlyMap<string, FolderRows>;
  found?: { for: string; sounds: readonly SoundInFolder[]; all: number; songs: readonly SongInFolder[]; allSongs: number; notRead: number };
  lengths: ReadonlyMap<number, number>;
  coming: ReadonlyMap<number, FromAFolder>;
  refused?: { folder: number; text: string };
  picking?: boolean;
  unpicked?: string;
  /** What's opened up of the songs in them, and what's been read of those, by `insideKey`. */
  unfolded: ReadonlySet<string>;
  inside: ReadonlyMap<string, InsideNow>;
}
export interface FoldersActs {
  canPick: boolean;
  /** Connects, and gives back what says that it isn't shown any more. */
  use: () => () => void;
  show: (want?: FoldersWant) => void;
  more: () => void;
  screen: (sounds: number[]) => void;
  open: (folder: number) => void;
  lookAgain: (folder: number) => void;
  readAll: () => void;
  remove: (folder: number) => Promise<boolean>;
  /** A song that's closed, by its number. It gives back why it couldn't, if it couldn't. */
  renameSong: (song: number, name: string) => Promise<string | void>;
  /** A song that's closed goes into the Mac's Bin. It gives back why it couldn't, if it couldn't. Only with `takesBin`,
   *  as the next. */
  binSong: (song: number, name: string) => Promise<string | void>;
  /** Shows a song's folder in Finder, the open one's too. It gives back why it couldn't, if it couldn't. */
  showSong: (song: number) => Promise<string | void>;
  /** dawai can put a song in the Bin and show one in Finder. */
  takesBin?: boolean;
  /** Opens or folds something in a song that's shown, by a name of the row's own. */
  unfold: (key: string, open: boolean) => void;
  /** Reads what's in a song, or the sounds that one of its versions uses. Only for a dawai that has `takesInside`. */
  look: (song: number, version?: number) => void;
  /** dawai can tell what's in a song. */
  takesInside?: boolean;
  pick: () => void;
  unpickedClosed: () => void;
  refusedClosed: () => void;
  add: (sound: number, name: string, to?: string, instead?: boolean, row?: string) => Promise<{ id?: string } | void>;
  close: (sound: number) => void;
}
export type FoldersHere = FoldersState & FoldersActs;
