// What the three views need to be drawn, in plain words. They own none of it: whoever connects them to the core turns
// the song into this, and turns `Act` into the same actions agents send.
import type { Coming as Later, Message, Meter, Mover, Note, On, Person } from "../look/index.ts";
import type { Asks, Exporting, FindingPush, Measuring, Found, SettingInfo, SongName } from "../link/messages.ts";
import type { AmountScale } from "../link/units.ts";
export type { SongName };
import type { TimeMap } from "../time/map.ts";
import type { NoteActs } from "./notes.ts";
import type { ClipActs, Put } from "./picked.ts";

/** `oldKey`: it can't reach dawai since the person made a new key. */
export interface Here extends Person { oldKey?: boolean }
export interface Clip { id?: string; name: string; beats: number; notes: Note[]; note?: string; bar?: { length: number; beat: number } } // `bar`: the song's first signature without it
/** A clip on the timeline, in beats. `into`: how far into its loop it starts, less than one loop. `waiting`: it isn't there
 *  yet, because someone's change that adds it hasn't landed. */
export interface Placed { clip: Clip; from: number; beats: number; into?: number; waiting?: boolean }
/** `movedBy`: a macro. `moved`: anything moves it, such as an LFO. `words`: it holds a recording or some text, so there's nothing
 *  to turn: only `text` says what's in it. `recording`: it's one that a person chooses, such as Grains'. `id`: the one that's
 *  chosen, which can be a slice. */
export interface Setting { id?: string; name: string; value: number; live?: number; at?: () => number | undefined; says?: (at: number) => string; mover?: () => Mover | undefined; coming?: () => Later | undefined; text: string; movedBy?: string; moved?: boolean; words?: boolean; recording?: { id?: string }; fixed?: boolean; back?: WayBack; fast?: true; read?: Reads; notches?: number }
/** What typed words stand for on a setting: where its knob points then, and the value itself, which is kept as it was typed
 *  and not rounded as a turn is. `stands`: what stood in the field, for the unit of a bare number. */
export type Reads = (text: string, stands: string) => { at: number; exact: number } | { wrong: string };
/** A control's `onType`, or nothing where there's nothing to type. */
export const typing = (read: Reads | undefined, turn: (at: number, exact: number) => void) => read && ((text: string, stands: string) => {
  const is = read(text, stands);
  if ("wrong" in is) return is.wrong;
  turn(is.at, is.exact);
});
/** A setting something has moved, as dawai says it, with the way back. Without `held` its automation is off. With it, it has
 *  none, and `held` is what it was, such as "35 %". `since`: "Moss’s ramp" or "Moss turned it", when someone else turned it off.
 *  `again`: its automation has it back by itself, "at bar 17" or "at the next Play". */
export interface WayBack { id: string; held?: string; since?: string; again?: string }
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
export interface Node { /** Its type, such as "filter". */ is?: string; ways?: readonly SoundWay[]; sends?: true; takes?: true; fed?: readonly string[]; moving?: readonly string[]; id: string; name: string; hears?: Hears; settings: Setting[]; state?: string; lack?: Lack; /* `state` says it */ progress?: number; holds?: boolean; inside?: string; apart?: boolean; after?: number; off?: boolean; recordings?: readonly Recording[]; /** A Notes box's rows, and the lowest and highest note it plays. */ drums?: readonly Drum[]; range?: readonly [number, number]; loose?: "out" | "in"; inLoose?: boolean; order?: Order }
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

/** Which note plays it. A clip's notes keep their own, on drums too. */
export interface DrumRow { name: string; note: number }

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
/** What has a sound of its own: a track, or Master, which has no colour. */
export type Channel = Omit<Track, "colour"> & { colour?: number };
/** Master, the track "main". It isn't among the song's `tracks`: it has no clips, and it can't be removed, muted, soloed or sent anywhere. */
/** `limited`: a limiter comes after the place where an effect is added. `clipped`: it
 *  has been over 0 dB, and stays said until it's cleared. */
export type Master = Channel & { clipped?: boolean; limited?: boolean };
/** Every track, and then Master: for what goes by a box or by a track's sound. */
export const channels = ({ tracks, master }: Pick<Song, "tracks" | "master">): readonly Channel[] => (master ? [...tracks, master] : tracks);

/** `words`: "Goes at bar 20". `change`: the one that waits, by its id in About to land. `more`: it does more than this one
 *  thing, so cancelling it takes all of that back. `before`: the track it stands before. Without it, after the last. */
export interface Leaving { words: string; who: Person; change: string; more: boolean; before?: string }

/** One place a track's sound goes. `id`: the cable there, which is what's removed. `to`: a track, or "main" for Master.
 *  Without `send` it's a plain connection, so the track's own level is its amount. */
export interface Goes {
  id: string;
  to: string;
  send?: {
    node: string; // the `feed`
    level: Setting; // how much is sent. `movedBy`: whatever else moves it
    tap?: Tap; // where it leaves the track, and the cables that say so. Without it, it isn't from the track's own end
    cables: readonly string[];
    plain?: true; // fed straight from the track, with nothing between it and where it goes
  };
}

/** A sound cable that goes back, from this box to one before it or to itself. `id`: the cable, which is what's removed.
 *  `delays`: the Delays that the sound goes round through. With one of them off or failed, nothing goes round. */
export interface GoesBack { id: string; from: string; to: string; delays: readonly string[] }

/** A clip that's removed and still heard. It isn't among the track's `clips` or `placed`, so nothing done to the song gets it.
 *  `slot`: its place in the grid. Without one it's on the timeline, at `from`. */
export interface Lingering { clip: Clip; leaving: Leaving; slot?: number; from?: number; beats?: number; into?: number }

/** A box that's removed and still heard. It isn't among the track's `nodes`, so nothing is turned, joined or placed by it.
 *  `before`, `after`: the boxes that stood on either side of it. */
export interface LingeringBox { node: Node; before: readonly string[]; after: readonly string[]; leaving: Leaving }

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
  levelText: string;
  levelRead?: Reads; // what typed words stand for
  levelAt?: Setting["at"];
  levelSays?: Setting["says"];
  levelMover?: Setting["mover"];
  levelComing?: Setting["coming"];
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

export interface Macro extends Setting { id: string; moves: { track: string; node: number }[]; movesMacros: string[]; links: MacroLink[]; ramp?: { to: number; text: string }; back?: WayBack }
/** What a macro can be asked to move: a setting of a box or a macro, by its name's place among them or its id, or a
 *  track's own level or pan. Master is the track "main". Only a macro moves the tempo. */
export type MoveTarget = { box: string; setting: number | string } | { track: string; setting: "level" | "pan" } | { tempo: true };
/** `group`: the name typed for a new macro goes in it, so one undo takes back both. */
export interface NewMacro { id: string; group: string }
/** Where it goes now, or why not. `who`: who else was quicker, if that's why and it's known. */
export type SentOn = { to: string } | { refused: "there" | "loop" | "other"; text: string; who?: string };
export type Connected = { refused: string } | { macro: string; link: string; group?: string };
/** One thing a macro or control moves, by its cable's `id`. `says`: what that is, "Bass: Filter cutoff" or a macro's name, and
 *  without the track's name for a control on that track. `to`: the id of the box, macro or control, or of the track for its own
 *  level or pan, and `setting`: the setting's id. `macro`: its id, if it's a macro. `value`: how far, from 0 to 1 with none in the middle, and `text` the same in words. Without `scale`
 *  nobody said how far it can go. The tempo is `to` "song", and the id is made up, as it's no cable. `note`: what stands under it. */
export interface MacroLink { note?: string; id: string; says: string; to?: string; setting?: string; macro?: string; value: number; text: string; scale?: AmountScale; coming?: () => Later | undefined }
/** About to land, counted in bars from now. `long`: it takes that many, such as a ramp, and with `bar` 0 or less it's running.
 *  `when`: instead of the bar, when nobody can say which, or when the song doesn't get there. `waits`: what it waits for, after
 *  "Waits for". `loading`: that's a recording, so it can't land before it's loaded. `refused`: why it couldn't be cancelled.
 *  `needs`: the other waiting changes that are the reason, by their ids. `undone`: who undid it already ("you" or a name); it's
 *  still here because it may be heard until its undo lands. `undo`: it's such an undo, while what it undoes still waits. */
export interface Change { id: string; who: Person; text: string; track?: string; bar: number; long?: number; when?: string; about?: readonly string[]; on?: On; waits?: string; loading?: boolean; refused?: string; needs?: string[]; undone?: string; undo?: boolean }
/** Whether it has a mark in a lane and in the next bars. Neither a change that's undone nor its undo has, while both wait. */
export const marked = (c: Change) => !c.undone && !c.undo;
/** Where it goes along the next bars. One that waits for a recording is at the next bar line until that has loaded. */
export const landsAt = (c: Change) => (c.loading ? 1 : c.bar);
/** `keep`: it was a "Keep what I'm hearing" that can still be changed, and this many bars were kept. `newest`: they were the newest, chosen instead of the usual ones. `date`: when it was done, in
 *  milliseconds since 1970. */
export interface Event { id: string; who: Person; text: string; when: string; edit: boolean; date?: number; undone?: string; refused?: string; ways?: Way[]; keep?: number; newest?: true;
  on?: On; lines?: string[]; show?: InSong } // `ways`: what's in the way of the undo that was refused. `lines`: what it did, when the row is opened. `show`: where that is
/** Where to see what's in the way of an undo: a line of What's happened, by its id, or something in the song. `text`: what it
 *  is and who did it, such as "Bass Cutoff, by Pico". */
export interface Way { text: string; line?: string; at?: InSong }
/** A track in Song, or a clip on it. */
export interface InSong { track: string; clip?: string }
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
/** A setting that can be ramped, by node and setting. `text`: where it is, written. `percent`: it's typed as a bare number,
 *  with "%" beside the field. */
export interface Rampable { id: string; name: string; text: string; percent?: true }
/** Why a ramp didn't start, and which field that's about. */
export type NotRamped = void | { refused: string; field: "to" | "over" };
/** Who just changed a track, and the line about it: "Moss: made the filter darker, bar 21". */
export interface Changed { by: Person; what: string }
/** For a control's `back`. */
export const wayBack = (act: Pick<Act, "giveBack">, b: WayBack | undefined) => b && { held: b.held, since: b.since, again: b.again, onBack: () => act.giveBack(b.id) };
/** The number in a field. Nothing typed isn't 0. */
export const typed = (words: string) => (words.trim() ? Number(words.trim().replace(",", ".")) : NaN);
/** Bars that go round, in beats: from the start of the first to the end of the last. */
export interface Band { from: number; to: number }
/** There's one loop for everyone, and it isn't in the song. `now`: it stays while it's off. `by`: whoever turned it on, if it's
 *  on and that wasn't you. `waiting`: another one that starts soon. Cancelled by its `id`, as any change that waits. */
export interface Looping { now?: Band & { on: boolean; by?: Person }; waiting?: Band & { id: string; by?: Person } }
/** A bar as it'll be heard. `goes`: it doesn't follow the one before, because the song goes back there. `waits`: and that only
 *  happens if what's waiting lands. */
export interface Ahead { bar: number; goes?: boolean; waits?: boolean }
/** The tempo while it's moved away from the song's own. It isn't in the song, and `Now.tempo` says what's heard. `who`: whose
 *  it is, or `macro`: what that's called. `ramp`: where it goes, and whether it has got there. */
export interface MovedTempo { who?: Person; macro?: string; ramp?: { to: number; over: () => boolean } }
/** `note`: a second line, on why it isn't heard or has stopped. `failed`: it's red. `gone`: it's still heard, but no longer in
 *  the song. `onClip`: it runs on a clip, so what it plays there can be kept as notes. */
export interface Player { id: string; who: Person; text: string; when: string; running: boolean; note?: string; unheard?: string; still?: { text: string; names?: string; again?: true }; failed?: true; gone?: true; onClip?: true }

export interface Song {
  loading?: { done: number; of: number }; // the song's samples, while some are still loading
  name: string;
  bars: number;
  time: TimeMap; // where its bars are, which can differ in length. Asked through bars.ts
  tempos: { id: string; at: number; bpm: number; glides: boolean }[]; // in order of time, `at` in quarter notes. The first is at 0
  signatures: { id: string; at: number; top: number; bottom: number }[]; // the same
  key?: string; // as the song keeps it, such as "Db major"
  sections: { id: string; name: string; at: number; bar: number; bars: number }[]; // in order of time, `at` in quarter notes. `bar`: the one it's in, from 0
  tracks: Track[];
  going?: Track[]; // removed but still heard. Each has `leaving`. Never among `tracks`, so nothing done to the song gets them
  rows?: { id: string; name: string }[]; // of the Clips grid, top first
  master?: Master;
  macros: Macro[];
  justSet?: ReadonlyMap<string, Changed>; // the settings someone else just changed, by box and setting, such as "n21 cutoff". A macro's is "value"
  shared?: readonly Automates[]; // what every track can show: macros, then Master
  loop?: Looping;
  leftOut?: readonly LeftOut[]; // the players that a file leaves out
  apart?: readonly Apart[]; // the settings a file would have otherwise than they're heard now
  back?: string; // on "Back to the song" while that waits, such as "Back next bar"
  off?: readonly string[]; // every setting whose automation is off, by name, such as "Lead cutoff". dawai doesn't say yet
  recording?: true; // knob moves are being recorded. Only as dawai says it
  coming: Change[];
  tempoMoved?: MovedTempo;
  happened: Event[];
  players: Player[];
  playerWaits?: readonly string[]; // ids of those that wait to start: they're in what's about to land and not in `players`
  people: Here[];
  hands?: ReadonlyMap<string, Hand>; // by `Automates.id`
  noteTools?: readonly NoteTool[]; // as dawai lists them
  sounds?: readonly Sound[]; // the same, that a track can be given
  modules?: readonly Module[]; // and the nodes that can be added by hand, in the order dawai lists them
  recordings?: readonly Sample[]; // in the order they came in
  exports?: readonly Exporting[]; // only from a dawai that can export for a window
  measuring?: Measurements; // the same, for measuring
  limiter?: { box: string; push: string }; // the one on Master that dawai would turn up, and its Push
  aim?: number; // the loudness to aim for, in LUFS
  about?: string; // the text about the song
  aboutBy?: Person; // who last changed it, if this window saw that. Your own shape: in another window of yours
}

/** A sound that comes with dawai. */
export interface Sound { id: string; name: string; about: string; sort?: "instrument" | "drum" | "effect" }
/** A node that can be added by hand. `kind`: whether it makes sound, changes it, or moves settings. */
export interface Module { id: string; name: string; words: string; kind: "source" | "effect" | "control"; once: boolean; notes: boolean; holds: boolean }
/** Where a node goes: in a track or a Notes box, or right after a node. */
export type PlaceFor = { in: string } | { after: string };
/** What becomes of what rings after a new sample's last bar: it rings on, or it's folded onto the start. */
export type Tail = "keep" | "wrap";
/** What a track is given: a sound that comes with dawai, or a recording of the song. */
export type Given = { sound: string } | { sample: string };

/** A note tool, as dawai describes it. `grid`: the setting that's filled in from the Grid menu. `pitch`: it can move notes to another pitch. */
export interface NoteTool { id: string; name: string; about: string; pitch: boolean; grid?: string; settings: readonly SettingInfo[] }

/** A sound file on its way in. `waits`: for those before it. `done`: how much dawai has of it, from 0 to 1. `landing`: the
 *  edit that puts it in the song is on its way, so it can't be cancelled. `refused`: why it didn't come in. `unsure`: the connection broke, so nobody knows whether it did. */
export interface Arriving { id: number; name: string; done?: number; waits?: boolean; landing?: boolean; refused?: string; unsure?: boolean }
/** Bringing sound files into the song. `to`: the track with no sound that they were dropped on. `folder`: it's a folder, which
 *  can't come in. */
export interface Importing { rows: readonly Arriving[]; add: (files: readonly { file: File; folder?: boolean }[], to?: string) => void; cancel: (id: number) => void; close: (id: number) => void }

/** A notice at the bottom of the window. `kept`: it's about a Keep that can be changed, and this is its line in What's
 *  happened. `clip`: it's about a clip that was put in the grid, and can be shown there. `put`: it's about a copy put in the
 *  song, which can be changed. `show`: a clip in the song that it can show. `track`: one whose sound it can show,
 *  and `box`: this box in it, in Sound.
 *  `lane`: a setting's automation that it can show, on `lane.track` if it's on one. */
export interface Said extends Message { kept?: string; bars?: { from: number; to: number }; clip?: string; put?: Put; show?: string; track?: string; box?: string; lane?: { id: string; track?: string }; change?: number; way?: Way }

/** What moves on every frame. Read from here while drawing, never through React. */
export interface Now {
  playing: boolean;
  silent?: string; // it plays with the sound off, and this is who started it, such as "Moss". Only while it plays
  agentsHeard?: boolean; // nothing plays, and if an agent starts it, it's heard
  beat: () => number; // in the song
  ahead?: () => { into: number; bars: readonly Ahead[] } | undefined; // the next bars as they'll be heard, and how far through the one before them it is. Without them they simply follow
  clipAt: (track: Track, clip: Clip) => number; // how far through a playing clip, 0 to 1
  meter?: (track: string) => Meter; // none while dawai can't say how loud it is
  tempo?: () => number | undefined; // the tempo that's heard, while it's moved away from the song's own
  peaks?: (track: string) => string | undefined; // "peaks at +2.1 dB", for one that has been over 0 dB since the song last started
}

/** How tall the editor is, in pixels. None: as tall as usual. */
export interface Tall { tall?: number; onTall: (tall?: number) => void }
export type View = "Song" | "Clips" | "Sound";

type Wrong = string | void;
/** When a new name is right, its field closes. */
export const closes = (wrong: Wrong | Promise<Wrong>, close: () => void): Wrong | Promise<Wrong> => {
  if (wrong instanceof Promise) return wrong.then((w) => closes(w, close));
  if (!wrong) close();
  return wrong;
};

/** Why the song that was open still is. `field`: it's the new name that's wrong. */
export interface NotOpened { wrong: string; field?: boolean }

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
  addSound: (what: Given, to?: string, instead?: boolean) => Promise<{ id?: string; wrong?: string } | void> | void;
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
  lostTrack: (id: string, name: string) => void; // the one that was open is gone
}

/** Which tracks get a file in a set of stems, and why the others don't. `into`: the tracks it's heard through. */
export interface Stems { files: number; without: { name: string; why: "muted" | "silent" | "nowhere" | "in"; into?: string[] }[] }
/** A setting that sounds different now from what a file would have. `has`: what the file has, as the song does. Without it, the
 *  file follows its automation, which is off. `master`: it's one of Master's own, which stems leave out. */
export interface Apart { name: string; has?: string; master?: true }
/** A running player that a file leaves out: one with anything of this stretch in it, in quarter notes, or every one. */
export interface LeftOut { name: string; between?: { from: number; to: number }; master?: true }
/** Exporting the song. Only with `Song.exports`. */
export interface Exports {
  exportStems: () => Stems;
  /** Nothing once another song is open. `field`: the refusal is about "name" or "bars". */
  startExport: (what: Asks["export"]) => Promise<{ export: number } | { wrong: string; field?: string } | undefined>;
  cancelExport: (id: number) => void;
  /** In Finder. What comes back is why it isn't shown. Not there if dawai can't. */
  showExport?: (id: number) => Promise<string | undefined>;
}

/** How loud it is here, in dB from the song's own level, 0. Never part of the song. `moved`: since dawai started. `noSound`:
 *  dawai has nothing to play on, and won't have. */
export interface Volume { db: number | "off"; moved?: boolean; muted?: boolean; noSound?: boolean }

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

export interface Act extends ClipActs, NoteActs, TrackActs, PointActs, FillActs, Partial<Exports>, Partial<Measures> {
  cannot?: ReadonlySet<string>;
  /** Plays a sound or a recording without putting it in the song, and gives back what stops it. `over` is called if it ends
   *  otherwise, with why nothing is heard, or why dawai wouldn't. */
  audition?: (what: Given, over: (said?: string, wrong?: string) => void, heard?: number) => (() => void) | void;
  /** The text about the song, all of it, or "" to take it away. Calls with one `group` are one thing to undo. */
  setAbout?: (text: string, group: string) => Promise<{ is: string }>;
  play: () => void;
  stayQuiet: () => void; // what an agent starts is silent again
  silence: () => void; // pauses if it plays, and cuts everything that rings
  seek: (beat: number) => void;
  hearIt?: (beat: number) => Promise<true | void>; // "Hear it": back to the song, to that beat, and play. True if all of it was taken
  loop: (from: number, to: number) => void; // these bars go round, by where they start and end
  switchLoop: (on: boolean) => void;
  removeLoop: () => void;
  launch: (track: string, slot: number | "stop") => void;
  launchRow: (row: number | "stop") => void;
  backToSong: (track?: string) => void; // without one, every track
  level: (track: string, value: number, exact?: number) => void; // "main" is Master. `exact`: what was typed, see `Reads`
  pan: (track: string, value: number, exact?: number) => void;
  mute: (track: string) => void;
  solo: (track: string) => void;
  clearSolo: () => void;
  clearClipped: () => void; // Master's
  sendLevel: (feed: string, value: number, called: string, exact?: number) => void; // `called`: "Bass to Room"
  /** How a send that isn't there reads: nothing is sent. */
  unsent: () => Pick<Setting, "value" | "text"> & { read?: Reads };
  /** Turns the knob of a send that isn't there, which makes it. All that one hand does, the making too, is one undo. */
  sendNew: (track: string, to: string, value: number, called: string, exact?: number) => void;
  sendTap: (cables: readonly string[], tap: Tap, called: string) => void;
  stopSending: (cable: string, called: string) => void;
  /** A new way from a track to another, to `main`, which is Master, or to a `new` one, made in the same edit. Without `level`,
   *  Master gets the plain connection. `effect`: the new one is named after it and has it, all of its sound through it. Nothing
   *  if nobody knows what became of it: that's been said. */
  sendOn: (track: string, to: string, level?: number, effect?: "room" | "echo") => Promise<SentOn | void>;
  /** The track goes to another, or to a `new` one, in full and no longer straight to Master, in one edit. Its other sends
   *  stay. Nothing if nobody knows what became of it: that's been said. */
  moveOn: (track: string, to: string) => Promise<SentOn | void>;
  /** Who else removed a track, and the way to have it back. Nothing if it was you, or nobody knows. */
  whoRemoved: (track: string, name: string) => { who: string; undo?: () => void } | undefined;
  macro: (id: string, value: number, exact?: number) => void;
  setting: (track: string, node: number, setting: number, value: number, control?: boolean, exact?: number) => void;
  cancel: (change: string) => void;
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
  renameMacro: (id: string, name: string, group?: string) => Wrong | Promise<Wrong>; // answers with what's wrong, if anything
  addMacro: () => Promise<NewMacro | void> | void;
  /** The macro moves that from now on, and without `macro` a new one does. `quiet`: whoever asks shows why it was refused. */
  connectMacro: (macro: string | undefined, to: MoveTarget, quiet?: boolean) => Promise<Connected | void> | void;
  /** A box's sound goes there too, or with `was`, the cable of one of its ways, there instead. What it goes to already is
   *  answered with that way's cable, and nothing is made. */
  sendSound?: (from: string, to: SoundTo, was?: string) => Promise<{ refused: string } | { link: string } | void>;
  laneOf?: (to: MoveTarget) => string | undefined; // the `Automates.id` of that setting, if a line can move it
  setAmount: (link: string, amount: number) => Wrong | Promise<Wrong>; // how far a macro moves one thing. It answers as `renameMacro` does
  unlink: (link: string) => Wrong | Promise<Wrong>; // the macro no longer moves that
  removeMacro: (id: string, name: string, moves: number) => Promise<void> | void;
  lostMacro: (id: string, name: string) => void; // the one whose list was open is gone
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
  box: (track: string, box: string, does: "switch" | "restart" | "duplicate" | "remove" | "earlier" | "later" | "out" | `into ${string}`) => void | Promise<string | void>; // a box in a track's sound. It answers once it's done, with a copy's id
  renameBox: (track: string, box: string, name: string) => Wrong | Promise<Wrong>;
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
  addSection: (at: number, name: string) => Wrong | Promise<Wrong>; // these two answer as `renameMacro` does
  renameSection: (id: string, name: string) => Wrong | Promise<Wrong>;
  moveSection: (id: string, at: number) => void;
  removeSection: (id: string) => void;
  findSound: () => void;
  /** Gives a recording of the song another name. It answers as `renameMacro` does. */
  renameSample?: (id: string, name: string) => Wrong | Promise<Wrong>;
  /** Takes a recording out of the song. `wrong`: why it stays, such as what plays it. `gone`: it's out. */
  removeSample?: (id: string) => Promise<{ wrong?: string; gone?: boolean } | void>;
  giveBack: (id: string) => void; // one setting, by its `WayBack.id`
  /** A hand has the tempo here now. It's heard, and nothing of the song changes. Then `letGoTempo`. */
  turnTempo: (bpm: number) => unknown; // done once dawai has answered
  letGoTempo: () => void;
  volume: (to: Volume["db"]) => void | Promise<unknown>; // a hand has it here now. No edit, and there's nothing to undo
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
  openSong?: (name: string) => Promise<NotOpened | undefined>;
  newSong?: (name: string) => Promise<NotOpened | undefined>;
  /** A copy of this song under another name, which opens. Without it the panel offers none. */
  copySong?: (name: string) => Promise<NotOpened | undefined>;
  /** Says so in a notice, for when nothing else is there to say it. */
  notOpened?: (name: string, why: NotOpened) => void;
  /** A new key for agents, or why there's none and the old one goes on. Nothing if dawai doesn't answer: then it may have been made. */
  newKey?: () => Promise<Connection | { wrong: string } | undefined>;
  connect?: () => Promise<Connection | { wrong: string } | undefined>; // or why they can't. Nothing if dawai doesn't answer. Without `connect` there's no way to connect one yet
}

/** Where agents connect, the part of that to hide, and what an agent should read first. `isNew`: the old key was damaged.
 *  `made`: when the person last made a new one, in milliseconds since 1970. */
export interface Connection { address: string; key: string; isNew?: boolean; made?: number; instructions?: string }

/** What dawai can't do yet is off, and says so. */
export const notYet = (act: Act, what: string) => (act.cannot?.has(what) ? "dawai can’t do this yet." : undefined);

/** How the window and dawai are getting on, when it isn't well. Shown after half a second, so a blink isn't seen. `other`:
 *  they're different versions, so there's no song to show. With `fault` there's none either: the song has stopped for good. */
export type Trouble = "lost" | "away" | "starting" | "ended" | "stopped" | "other" | "fault"; // ended: on purpose, and nothing went wrong
/** What dawai says is wrong, and what to do. */
export interface Fault { title: string; text: string; quiet?: boolean }
/** Whether music may go on after a fault, and this window can still silence it. */
export const canSilence = (act: Act, trouble?: Trouble, fault?: Fault) => trouble === "fault" && !!fault && !fault.quiet && !notYet(act, "silence");

/** Whether the song is kept when dawai stops. `failing`: not right now, and why. `unsaid`: dawai
 *  hasn't told this window, so it says nothing about it. */
export type Saved = "yes" | "never" | "unsaid" | { failing: string };
/** One of three words for it, or none. */
export const kept = (saved: Saved, yes: string, never: string, failing: string) => (saved === "yes" ? yes : saved === "never" ? never : saved === "unsaid" ? "" : failing);
/** What's left of the song once dawai has stopped. */
export const LOST = "This song wasn’t saved, so everything you and agents did is gone.", LAST_LOST = "Your last changes couldn’t be saved, and are gone.";
/** Saving worked when the window last heard of it, but nobody said how it ended. */
export const MAYBE = "Your song is saved, except perhaps your last changes.";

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

/** What's wrong with a box that isn't joined up. */
export const whyLoose = ({ loose }: Node) => loose && (loose === "out" ? "Its sound doesn’t reach the mixer." : "No sound goes into it.");

/** No sound gets to its level, and no box of it sends any elsewhere. It's drawn as a muted one is. */
export const reachesNothing = ({ unreached, nodes }: Pick<Track, "unreached" | "nodes">) => !!unreached && !nodes.some((n) => n.sends);

/** What a track with no box of its own says when others play through it: "Drums and Hats play through this track." */
export function playedThrough({ tracks }: Pick<Song, "tracks">, t: Track) {
  if (t.nodes.length || t.unreached) return undefined;
  const [one, two, ...more] = tracks.filter((o) => o.goes?.some((g) => g.to === t.id)).map((o) => o.name);
  if (!one) return undefined;
  return `${!two ? `${one} plays` : `${one} and ${more.length ? `${more.length + 1} more` : two} play`} through this track.`;
}

/** Why a track can't be heard, whatever is playing on it. */
export const unheard = (t: Track) => (t.muted ? "muted" : reachesNothing(t) ? "not heard" : t.hushed ? "not soloed" : t.silent ? "sound off" : t.paused ? "paused" : undefined);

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
