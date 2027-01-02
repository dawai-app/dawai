// The whole song, what moves on every frame, what a person can do, and how it’s going.
import type { Message, Meter, Person } from "../../look/index.ts";
import type { Exporting, Found, InFolder, Racks, SongName, Version, VersionsNow, Why } from "../../link/messages.ts";
import type { TimeMap } from "../../time/map.ts";
import type { NoteActs } from "../notes.ts";
import type { ClipActs, Put } from "../picked.ts";
import type { NoteTool, Module, PlaceFor, GraphActs } from "./graph.ts";
import type { Macro, MoveTarget, RackActs, Rack } from "./racks.ts";
import type { Master, MixerActs } from "./mixer.ts";
import type { Sample, Sound, FromFolder, FromRack, Given, Tail, BrowserActs, Picking } from "./browser.ts";
import type { Clip, Track, Changed } from "./track.ts";
import type { PointActs, Automates, FillActs, Hand, Rampable, NotRamped, Band } from "./lanes.ts";
import type { Here, Change, Event, Way, InSong, Player, Connection, Paged } from "./agents.ts";
import type { Apart, LeftOut, Exports, Measurements, Measures } from "./master.ts";
import type { Place } from "../graph/places.ts";

export type { InFolder, SongName, Version };
/** The song's versions, newest first, and the one that's open now. */
export type Versions = Pick<VersionsNow, "versions" | "on">;
/** "Version 4", or the name it's been given. */
export const versionName = (v: Pick<Version, "version" | "name">) => v.name ?? `Version ${v.version}`;
/** What a version is called in a sentence. Only a given name has quotes. */
export const versionCalled = (v: Pick<Version, "version" | "name">) => (v.name === undefined ? `Version ${v.version}` : `“${v.name}”`);

/** So many of the bars just played, into the song. `from`: the bar they go to. Without it, where they were heard. `of`: the
 *  Keep that's being changed, by its line in What's happened. */
export interface Keep { bars: number; from?: number; of?: string; moment?: number; newest?: Newest | true }

/** The newest bars, which the usual ones leave out so that they start where something going round does. `starts`: where the
 *  usual ones start, "where “Reply” does". `middle`: said of the newest, that the clip starts in the middle of its loop. In a
 *  `Keep`, `true` asks for the newest before it's known what they're called. */
export interface Newest { starts: string; middle?: string }

/** What a Keep would do. `says`: where the bars would go and what's replaced. Without it, what was said last stays. `jumped`:
 *  the song jumped while they were played, so they have no place of their own. `newest`: some newer bars were left out, so they
 *  can be had instead. An answer about those leaves it out. */
export interface WouldKeep { says?: string; jumped?: boolean; moment?: number; newest?: Newest }

/** Why nothing was kept. `place`: the song jumped, so it has to be told where that many bars go. `field`: the one the
 *  refusal goes under. Without it, it's about neither. */
export type NotKept = void | { place: number; moment?: number } | { refused: string; field?: "bars" | "from" };

/** The number in a field. Nothing typed isn't 0. */
export const typed = (words: string) => (words.trim() ? Number(words.trim().replace(",", ".")) : NaN);

/** There's one loop for everyone, and it isn't in the song. `now`: it stays while it's off. `by`: whoever turned it on, if it's
 *  on and that wasn't you. `waiting`: another one that starts soon. Cancelled by its `id`, as any change that waits. */
export interface Looping { now?: Band & { on: boolean; by?: Person }; waiting?: Band & { id: string; by?: Person } }

/** A bar as it'll be heard. `goes`: it doesn't follow the one before, because the song goes back there. `waits`: and that only
 *  happens if what's waiting lands. */
export interface Ahead { bar: number; goes?: boolean; waits?: boolean }

/** The tempo while it's moved away from the song's own. It isn't in the song, and `Now.tempo` says what's heard. `who`: whose
 *  it is, or `macro`: what that's called. `ramp`: where it goes, and whether it has got there. */
export interface MovedTempo { who?: Person; macro?: string; ramp?: { to: number; over: () => boolean } }

export interface Song {
  loading?: { done: number; of: number }; // the song's samples, while some are still loading
  name: string;
  bars: number;
  time: TimeMap; // where its bars are, which can differ in length. Asked through bars.ts
  tempos: { id: string; at: number; bpm: number; glides: boolean }[]; // in order of time, `at` in quarter notes. The first is at 0
  signatures: { id: string; at: number; top: number; bottom: number }[]; // the same
  key?: string; // as the song keeps it, such as "Db major"
  end?: number; // where somebody has set the song's end, in quarter notes, as it's heard. Asked through end.ts
  endComing?: { at?: number }; // a change that waits will set it there, or without `at` take it away
  sections: { id: string; name: string; at: number; bar: number; bars: number }[]; // in order of time, `at` in quarter notes. `bar`: the one it's in, from 0
  tracks: Track[];
  going?: Track[]; // removed but still heard. Each has `leaving`. Never among `tracks`, so nothing done to the song gets them
  rows?: { id: string; name: string }[]; // of the Clips grid, top first
  master?: Master;
  macros: Macro[];
  racks?: readonly Rack[];
  justSet?: ReadonlyMap<string, Changed>; // the settings someone else just changed, by box and setting, such as "n21 cutoff". A macro's is "value"
  shared?: readonly Automates[]; // what every track and Master can show: the macros
  loop?: Looping;
  playMarker?: number; // where Play begins, in quarter notes. Nothing from a dawai without one
  leftOut?: readonly LeftOut[]; // the players that a file leaves out
  apart?: readonly Apart[]; // the settings a file would have otherwise than they're heard now
  back?: string; // on "Back to the song" while that waits, such as "Back next bar"
  off?: readonly string[]; // every setting whose automation is off, by name, such as "Lead cutoff". dawai doesn't say yet
  recording?: true; // knob moves are being recorded. Only as dawai says it
  coming: Change[];
  tempoMoved?: MovedTempo;
  happened: Event[];
  paged?: Paged; // nothing from a dawai that has no older lines of History
  players: Player[];
  playerWaits?: readonly string[]; // ids of those that wait to start: they're in what's about to land and not in `players`
  people: Here[];
  yourName?: string; // the name that goes with the person's songs: see `your_name`
  songIn?: string; // what the folder is called that this song is in
  savingAs?: number; // how far the recordings of a "Save as" are copied, from 0 to 1
  number?: number; // the song's, as the folders' rows have it
  hands?: ReadonlyMap<string, Hand>; // by `Automates.id`
  noteTools?: readonly NoteTool[]; // as dawai lists them
  sounds?: readonly Sound[]; // the same, that a track can be given
  modules?: readonly Module[]; // and the nodes that can be added by hand, in the order dawai lists them
  recordings?: readonly Sample[]; // in the order they came in
  savedRacks?: Racks; // those saved for every song, from a dawai that saves them
  versions?: Versions; // from a dawai that has them
  exports?: readonly Exporting[]; // only from a dawai that can export for a window
  measuring?: Measurements; // the same, for measuring
  limiter?: { box: string; push: string }; // the one on Master that dawai would turn up, and its Push
  aim?: number; // the loudness to aim for, in LUFS
  about?: string; // the text about the song
  aboutBy?: Person; // who last changed it, if this window saw that. Your own shape: in another window of yours
}

/** A notice at the bottom of the window. `kept`: it's about a Keep that can be changed, and this is its line in What's
 *  happened. `clip`: it's about a clip that was put in the grid, and can be shown there. `put`: it's about a copy put in the
 *  song, which can be changed. `show`: a clip in the song that it can show. `track`: one whose sound it can show,
 *  and `box`: this box in it, in Sound.
 *  `lane`: a setting's automation that it can show, on `lane.track` if it's on one. */
export interface Said extends Message { kept?: string; bars?: { from: number; to: number }; clip?: string; put?: Put; show?: string; track?: string; box?: string; lane?: { id: string; track?: string }; rack?: number; change?: number; way?: Way }

/** What moves on every frame. Read from here while drawing, never through React. */
export interface Now {
  playing: boolean;
  beat: () => number; // in the song
  ahead?: () => { into: number; bars: readonly Ahead[] } | undefined; // the next bars as they'll be heard, and how far through the one before them it is. Without them they simply follow
  clipAt: (track: Track, clip: Clip) => number; // how far through a playing clip, 0 to 1
  meter?: (track: string) => Meter; // none while dawai can't say how loud it is
  loudness?: () => number | undefined; // the mix's over the last 3 seconds, in LUFS. Nothing while paused, at first and in silence
  tempo?: () => number | undefined; // the tempo that's heard, while it's moved away from the song's own
  peaks?: (track: string) => string | undefined; // "peaks at +2.1 dB", for one that has been over 0 dB since the song last started
}

/** How tall the editor is, in pixels. None: as tall as usual. */
export interface Tall { tall?: number; onTall: (tall?: number) => void }

export type View = "Song" | "Clips" | "Sound";

export type Wrong = string | void;

/** When a new name is right, its field closes. */
export const closes = (wrong: Wrong | Promise<Wrong>, close: () => void): Wrong | Promise<Wrong> => {
  if (wrong instanceof Promise) return wrong.then((w) => closes(w, close));
  if (!wrong) close();
  return wrong;
};

/** Why the song that was open still is. `field`: it's the new name that's wrong. */
export interface NotOpened { wrong: string; field?: boolean; why?: Why }
/** A song to open: one by its name in the songs folder, or by its number. `instead`, for "Find it…": it takes that one's place.
 *  `version`: at that one of its versions. */
export type WhichSong = string | { song: number; instead?: number; version?: number };
/** One of the songs that were open last. `in`: what the folder is called that it's in. Without a number it's opened by name. */
export interface RecentSong { name: string; song?: number; in?: string }
/** What the Mac's own dialog came to: what was chosen, why it isn't taken, or nothing if nothing was. */
export type Chosen<K extends "song" | "folder"> = ({ name: string } & Record<K, number>) | { wrong: string } | undefined;

/** Everything a person can do from the three views. `cannot`: what dawai can't do yet, by its name here, and for a box by what it
 *  `does`. */
/** A track that was just added. `group`: what its first name goes with, so one undo takes back both. */
export interface NewTrack { id: string; group: string }

export interface TrackActs {
  /** dawai's search, the best first: what it found and how many others there are, or why it won't search. Nothing if it
   *  doesn't answer. Without it there's no search field. */
  find?: (text: string, kind?: "node") => Promise<{ found: readonly Found[]; more: number } | { wrong: string } | undefined>;
  /** On the track `to`, which has no sound, or without it on a new track at the end, whose id comes back. `instead`: `to` has
   *  a sound, and this takes its place. `wrong`: why nothing was added. */
  /** `place`: an effect goes exactly there on the track, and not to the end. `row`: `what` is a sample, and `to` also gets a
   *  clip there that plays it once: a row's id, or "new" for a row that's to be made. */
  addSound: (what: Given | FromFolder | FromRack, to?: string, instead?: boolean, place?: Place, row?: string) => Promise<{ id?: string; wrong?: string } | void> | void;
  addTrack: (after?: string) => Promise<NewTrack | void> | void; // without `after`, at the end
  /** One node, by what it is, into a track or a box or after a node. `name` and `where` are what's said of it. `id`: the new
   *  node. `wrong`: why nothing was added. */
  addNode?: (is: string, name: string, place: PlaceFor, where: string) => Promise<{ id?: string; wrong?: string } | void>;
  /** What a box in a track's sound is, and whether it makes sound, changes it or moves settings. Nothing for one that
   *  nothing can take the place of, such as a Notes box. */
  boxIs?: (box: string) => { is: string; kind: Module["kind"]; inside?: string /* the Notes box it's in */ } | undefined;
  /** Another node in a box's place, keeping what fits. Nothing: it didn't happen, and a notice says why. */
  swapNode?: (box: string, is: string) => Promise<{ wrong?: string } | void>;
  renameTrack: (id: string, name: string, group?: string) => Wrong | Promise<Wrong>;
  duplicateTrack: (id: string) => Promise<void> | void;
  moveTrack: (id: string, place: "first" | { after: string }) => Promise<void> | void;
  removeTrack: (id: string) => Promise<void> | void;
  /** All of them, as one change. */
  removeTracks: (ids: readonly string[]) => Promise<void> | void;
  lostTrack: (id: string, name: string) => void; // the one that was open is gone
}

export interface Act extends ClipActs, NoteActs, TrackActs, PointActs, FillActs, Partial<Exports>, Partial<Measures>, MixerActs, GraphActs, RackActs, BrowserActs {
  cannot?: ReadonlySet<string>;
  /** Runs what puts settings back where they started. Several are one change with one Undo. If it would make something
   *  suddenly loud, nothing moves and a notice says why. */
  reset?: (turns: () => void) => void;
  /** Runs what turns several settings under one hand, or typed together, so that they're one change. */
  held?: (hand: string, turns: () => void) => void;
  /** Says what's selected, by its keys: a hand on one of them moves them all. */
  selects?: (keys: () => readonly string[]) => void;
  /** Takes several knobs off the pinned row in one change: a macro of the song is deleted, a rack's knob only unpinned. */
  removeSeveral?: (knobs: readonly { id: string; name: string; rack: boolean }[]) => Promise<void> | void;
  /** The text about the song, all of it, or "" to take it away. Calls with one `group` are one thing to undo. */
  setAbout?: (text: string, group: string) => Promise<{ is: string }>;
  play: () => void;
  stopSound: () => void; // after a fault in dawai: whatever still plays or rings ends, for good
  seek: (beat: number) => void; // goes there by hand: the play marker goes too
  setMarker?: (beat: number) => void; // only the play marker: nothing that's heard moves
  goOn?: () => void; // goes on from where it stopped, or stops
  hearIt?: (beat: number) => Promise<true | void>; // "Play" on a notice: back to the song, to that beat, and play. True if all of it was taken
  loop: (from: number, to: number) => void; // these bars go round, by where they start and end
  switchLoop: (on: boolean) => void;
  removeLoop: () => void;
  launch: (track: string, slot: number | "stop") => void;
  launchRow: (row: number | "stop") => void;
  backToSong: (track?: string) => void; // without one, every track
  cancel: (change: string) => void;
  /** History: whose lines are shown, by their id or everyone's; the next page of older ones; and "Show it" to a line, which may
   *  have to be loaded first and gives the id of the line it's in, or nothing if it's too far back. */
  historyOf?: (who?: string) => void;
  olderHistory?: () => void;
  showHistory?: (line: string) => Promise<string | undefined>;
  showChange?: (change: string) => void; // in About to land
  showInSong?: (at: InSong) => void;
  undo: (event: string) => void;
  back?: (which: "undo" | "redo") => void; // the person's own last change, from the keyboard
  closeRefusal?: (row: string) => void; // of a change or an event
  player: (id: string) => void;
  removePlayer: (id: string) => void;
  keepNotes: (id: string) => void; // of its last full loop, in its clip, and it stops
  addPlayer: (clip: string, which: "vary" | "repeat") => void; // and starts it
  startPlayer: (id: string) => void; // also one that runs, which then has every setting again
  stopAgents: () => void;
  setTempo: (id: string, to: { bpm: number } | { glides: boolean }) => Wrong | Promise<Wrong>; // these answer as `renameMacro` does
  addTempo: (at: number, bpm: number, glides: boolean) => Wrong | Promise<Wrong>;
  setSignature: (id: string, to: { top: number } | { bottom: number }) => Wrong | Promise<Wrong>;
  addSignature: (at: number, top: number, bottom: number) => Wrong | Promise<Wrong>;
  removeMark: (id: string) => Wrong | Promise<Wrong>; // a tempo or signature, but never the first
  moveMarks: (ids: string[], at: number) => void | Promise<unknown>; // those of one mark in the ruler, to the bar line at `at`
  removeMarks: (ids: string[]) => void | Promise<unknown>;
  setKey: (key?: string) => Wrong | Promise<Wrong>; // none for no key
  setAim: (aim: number) => Wrong | Promise<Wrong>;
  sample: (of: string, from: number, to: number, tail?: Tail) => void; // a new sample of these bars, by where they start and end. `of`: a track, or a box in its sound. Without `tail` it's cut at the last bar line
  sampleRound: (of: string, name: string, tail?: Tail) => void; // the same of a clip in Clips or of a row, once round. `name`: what the notices call it
  setEnd: (at: number | undefined) => void; // the song's end. Without `at` it's where the last clip ends again
  addSection: (at: number, name: string) => Wrong | Promise<Wrong>; // these two answer as `renameMacro` does
  renameSection: (id: string, name: string) => Wrong | Promise<Wrong>;
  moveSection: (id: string, at: number) => void;
  removeSection: (id: string) => void;
  giveBack: (id: string) => void; // one setting, by its `WayBack.id`
  /** A hand has the tempo here now. It's heard, and nothing of the song changes. Then `letGoTempo`. */
  turnTempo: (bpm: number) => unknown; // done once dawai has answered
  letGoTempo: () => void;
  giveTempoBack: () => void; // "Back to 126": the song's own again
  allBack: () => void; // "Turn automation back on": everything that's off
  record: (on: boolean) => void; // "Record moves"
  keep: (what?: Keep) => NotKept | Promise<NotKept>; // without `what`, the last bars, as many as the core says
  wouldKeep?: (what: Keep) => WouldKeep | Promise<WouldKeep>; // asked before pressing Keep
  rampOf?: (to: MoveTarget) => Rampable | undefined; // nothing for a setting with nothing between two values
  ramp?: (id: string, to: string, bars: string) => NotRamped | Promise<NotRamped>; // by `Rampable.id`, as typed
  startSound: () => void; // after it stopped
  /** The songs there are, or why they can't be listed. Nothing if dawai doesn't answer. Without these three there's only this song. */
  songs?: () => Promise<readonly SongName[] | { wrong: string } | undefined>;
  /** Another song in place of this one: one by its name in the list, or a new, empty one. It only comes back if this one stays open. */
  openSong?: (which: WhichSong) => Promise<NotOpened | undefined>;
  /** `at`: the folder for it, without which it's the one used last. */
  newSong?: (name: string, at?: InFolder) => Promise<NotOpened | undefined>;
  /** A free name for the new song, in the folder used last or in `at`, and what that folder is called, empty if that isn't known.
   *  For "save_as" it's the open song's name with the next number. */
  freeName?: (at?: InFolder, is?: "new" | "save_as") => Promise<{ name: string; in: string } | { wrong: string } | undefined>;
  /** The songs that were open last, the newest first, but not this one. */
  recentSongs?: () => Promise<readonly RecentSong[] | { wrong: string } | undefined>;
  /** The Mac's own dialogs, only in the Mac app. */
  chooseSong?: () => Promise<Chosen<"song">>;
  chooseFolder?: () => Promise<Chosen<"folder">>;
  /** "Save as": the song goes on under another name and folder, and this one stays as it was. Nothing back when it did. It says
   *  so in a notice. Without it the panel offers none. */
  saveAs?: (name: string, at?: InFolder) => Promise<NotOpened | undefined>;
  /** Stops a "Save as" that's still copying recordings. Its `saveAs` then comes back refused. */
  stopSaveAs?: () => void;
  /** The panel had closed when the refusal came. */
  notSaved?: (name: string, why: NotOpened) => void;
  /** What to open for a song that was double-clicked in Finder: `got` is what dawai said when the Mac app brought it. Nothing
   *  if it's the open one. */
  broughtSong?: (got: Picking) => Chosen<"song">;
  /** Says so in a notice, for when nothing else is there to say it. */
  notOpened?: (name: string, why: NotOpened) => void;
  /** Gives the open song another name. Nothing back when it has it, else why not. Without it the panel offers no "Rename…". */
  renameSong?: (name: string) => Promise<NotOpened | undefined>;
  /** The panel had closed when the refusal came. */
  notRenamed?: (why: NotOpened) => void;
  /** Makes a version of the song as it is now, and says what came of it. Without it the panel offers no versions. */
  newVersion?: () => void;
  /** Gives back why it wasn't renamed, if it wasn't. */
  nameVersion?: (version: number, name: string) => Promise<string | undefined>;
  /** Puts what's in it into the song. Gives back why it wasn't opened, if it wasn't. */
  openVersion?: (version: number) => Promise<string | undefined>;
  /** Changes the name that goes with the person's songs: see `your_name`. Gives back the words for under the field if it
   *  wasn't changed. */
  yourName?: (name: string) => Promise<string | void>;
  /** A new key for agents, or why there's none and the old one goes on. Nothing if dawai doesn't answer: then it may have been made. */
  newKey?: () => Promise<Connection | { wrong: string } | undefined>;
  connect?: () => Promise<Connection | { wrong: string } | undefined>; // or why they can't. Nothing if dawai doesn't answer. Without `connect` there's no way to connect one yet
}

/** What dawai can't do yet is off, and says so. */
export const notYet = (act: Act, what: string) => (act.cannot?.has(what) ? "dawai can’t do this yet." : undefined);

/** How the window and dawai are getting on, when it isn't well. Shown after half a second, so a blink isn't seen. `other`:
 *  they're different versions, so there's no song to show. With `fault` there's none either: the song has stopped for good. */
export type Trouble = "lost" | "away" | "starting" | "ended" | "stopped" | "other" | "fault"; // ended: on purpose, and nothing went wrong

/** What dawai says is wrong, and what to do. */
export interface Fault { title: string; text: string; quiet?: boolean }

/** Whether music may go on after a fault, and this window can still stop it. */
export const canStop = (act: Act, trouble?: Trouble, fault?: Fault) => trouble === "fault" && !!fault && !fault.quiet && !notYet(act, "stopSound");

/** Whether the song is kept when dawai stops. `failing`: not right now, and why. `unsaid`: dawai
 *  hasn't told this window, so it says nothing about it. */
export type Saved = "yes" | "never" | "unsaid" | { failing: string };

/** One of three words for it, or none. */
export const kept = (saved: Saved, yes: string, never: string, failing: string) => (saved === "yes" ? yes : saved === "never" ? never : saved === "unsaid" ? "" : failing);

/** What's left of the song once dawai has stopped. */
export const LOST = "This song wasn’t saved, so everything you and agents did is gone.", LAST_LOST = "Your last changes couldn’t be saved, and are gone.";

/** Saving worked when the window last heard of it, but nobody said how it ended. */
export const MAYBE = "Your song is saved, except perhaps your last changes.";
