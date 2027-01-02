// This window's connection to dawai: takes in what it says, sends what the person asks for, and finds its way back when the
// connection breaks. messages.ts says what goes over it. It knows no React and no browser, so tests can be dawai.
import { TICKS_PER_QUARTER } from "../time/map.ts";
import { stir } from "../look/clock.ts";
import { barAt, startOf } from "../views/bars.ts";
import { channels } from "../views/model.ts";
import { bring, cut, type Bringing, type Brought, type FileHere } from "./bring.ts";
import { heard, justChanged, type Lately, clipsIn } from "./changed.ts";
import { Held, made, needs, renamed, withField, type Heard } from "./held.ts";
import { VERSION, type Answer, type Ask, type Busy, type AskName, type Asks, type Chose, type Droppable, type Exporting, type Failed, type FindingPush, type Measuring, type Louder, type Fault, type Found, type FoundKind, type FromDawai, type ChangeableKeep, type Given, type Kept, type PlayerNow, type Hello, type HelloAgain, type Here, type Looping, type Solo, type SongName, type Stopped, type MadeUp, type Moved, type Mover, type NextBar, type NodeInfo, type NoteTool, type Older, type NotLoaded, type SoundInfo, type Next, type PlaceNow, type Plays, type Playing, type Playback, type PlayMarker, type Ref, type Refused, type Saving, type Silent, type Someone, type Step, type Taken, type TempoTaken, type TurnedOn, type Beside, type Waiting, type WhatItDid, type Whole, type Volume, type Trouble, type Recorded, type Recording, type WaveformNow, type Racks, type SavedWithout, type Watches, type VersionsNow, type RecentSongs, type AtVersion, type SavedAs, type VersionOpened } from "./messages.ts";
import type { Edit, Id, Past } from "./records.ts";
import type { More } from "./off.ts";
import { besides, KEPT, listed, MOST, Paging, theirsAfter, type History } from "./history.ts";
import { boxesKeptOf, clipsKeptOf, keptOf, stillGoing, type Gone, type GoneBox, type GoneClip, onTheirWay, withMade } from "./going.ts";
import { byOrder, Shown, type Music, type WillSet } from "./shown.ts";

/** One of the connections, and what it calls. Where dawai listens and its secret are new each time it starts, so both are
 *  looked up for each try. */
export interface Line { send: (what: string | ArrayBuffer) => void; close: () => void }
export interface Hears { opened: (secret: string) => void; heard: (text: string) => void; closed: () => void }
export interface Connect { all: (to: Hears) => Line; place: (to: Hears) => Line; file: (to: Hears) => Line; folders: (to: Hears) => Line }
/** So a test can say what time it is. `later` gives back what calls it off. Both are in milliseconds. */
export interface Clock { now: () => number; later: (run: () => void, after: number) => () => void }
/** Most calls take a few milliseconds. An agent is shown as working for at least this long, or nobody would ever see it. */
const SEEN = 1000;
export const REAL: Clock = { now: () => performance.now(), later: (run, after) => { const t = setTimeout(run, after); return () => clearTimeout(t); } };

/** `opening`: it hasn't had a song yet. `other`: dawai is another version, and nothing here works with it. `stopped`: it said
 *  so itself. `away`: it has been gone for so long that it probably has. `fault`: it's there, but its song has stopped for good. */
export type State = "opening" | "on" | "lost" | "away" | "stopped" | "fault" | "other";
/** Where agents connect, the part of it that nobody should see, and what an agent should read first. `isNew`: the old key was
 *  damaged. `made`: when the person last made a new one. */
export interface Address { address: string; key: string; isNew?: boolean; made?: number; instructions?: string }
/** What became of a request. `not made`: the connection broke before it got there. `unknown`: it broke, and nobody can say.
 *  `along`: how many later ones went with it, because they were about something new in it. `number`: the change it made. `ids` and
 *  `outcome`: of an edit, what its new things are called now, and what it did beside its facts. `tried`: the change that a refused `back` was about. */
export type Outcome = { is: "done"; address?: Address; songs?: readonly SongName[]; found?: readonly Found[]; more?: number; older?: Older; number?: number; ids?: Record<MadeUp, Id>; outcome?: WhatItDid; keep?: Kept; export?: number; measuring?: number; stopped?: Stopped; sample?: Id; notes?: string[]; silent?: Silent; recorded?: Recorded[]; saved?: number; name?: string; beside?: number; without?: SavedWithout[]; version?: number; same?: true; change?: number; made_version?: number; recent_songs?: RecentSongs; free_name?: { name: string; in: string }; left_out?: string[] } | { is: "nothing" } | { is: "refused"; why: Refused; along: number; tried?: number } | { is: "not made" } | { is: "unknown" } | { is: "went along" } | { is: "gone" };
/** `tracks`: what it's about. `clips`: those it changed, known only of a change this window was there for. `redone`: the change that brought it back. To undo it again is to undo that one. `together`: the words for its whole group. */
export interface Happened { change: Edit | Past; tracks?: readonly Id[]; clips?: readonly Id[]; together?: string; undone?: { by: number; who: string }; redone?: number }

/** Someone turned the loop on or off, or chose other bars for it while it was on. `after`: the last change before that. */
export interface Looped { id: number; who: string; on: boolean; from: number; to: number; after: number }

/** Someone turned automation back on: all of it, or a track's. Everything goes by the name it had then. */
export interface TurnedBackOn { id: number; who: string; after: number; track?: string; ended: { by: string; name: string; player?: boolean }[]; left: { by: string; name: string }[]; more?: More }

/** All that's known, but for where the song is. It's another object whenever something in it changes, and only then. */
export interface Known {
  state: State;
  music?: Music;
  endWaits?: { at?: number }; // a change that waits will set the song's end there, or without `at` take it away
  nodes: readonly NodeInfo[];
  noteTools: readonly NoteTool[];
  sounds: readonly SoundInfo[]; // that a track can be given, as `add_sound` takes them
  you: string;
  yourName?: string; // the name others see in songs they're sent
  songIn?: string; // what the folder is called that the open song is in
  savingAs?: number; // how far the recordings of a "Save as" are copied, from 0 to 1
  savedAs?: SavedAs; // the last "Save as" that this window heard of and didn't ask for
  versionOpened?: VersionOpened; // the same, for the last opening of a version
  song?: number; // its number, by which `recent_songs` lists it
  versions?: Pick<VersionsNow, "versions" | "on">; // from a dawai that has them
  there: boolean; // something that is dawai answered the last time it was tried
  takes: ReadonlySet<string>;
  people: readonly Someone[];
  waiting: readonly Waiting[];
  plays: readonly Plays[]; // the tracks that don't follow the timeline
  /** The tracks that are removed but still heard, in order. `before`: the track each one stands before. See going.ts. */
  going: readonly (Gone & { before?: string })[];
  /** The clips that are removed but still heard. */
  goingClips: readonly GoneClip[];
  /** The boxes that are removed but still heard. */
  goingBoxes: readonly GoneBox[];
  moved: readonly Moved[]; // the settings that aren't as the song has them
  taken: readonly Taken[]; // those that can be given back
  recording?: Recording; // knob moves are being written into the song. Nothing while that's off
  tempoTaken?: TempoTaken; // nothing while the tempo is the song's own
  given: readonly Given[]; // the tracks whose notes a player gives
  notLoaded: readonly NotLoaded[]; // the samples whose recording can't be heard now
  failed: readonly Failed[]; // the nodes that failed while they played, and are off
  players: readonly PlayerNow[]; // every player of the song, and how it is
  keeps: readonly ChangeableKeep[]; // the keeps that can still be changed
  exports: readonly Exporting[]; // the files being made of songs, and the newest that have ended
  measuring?: Measuring | FindingPush; // what a window has had measured, or is having
  louder?: Louder; // Master's limiter
  racks?: Racks; // those saved for every song
  clipped: boolean; // Master has been over 0 dB since it was last cleared in this window
  peaks: Readonly<Record<string, string>>; // by track, "peaks at +2.1 dB": over 0 dB since the song last started
  loop?: Looping; // nothing from a dawai that can't loop
  playMarker?: PlayMarker; // where Play begins. Nothing from a dawai without one
  solo?: Solo; // nothing from a dawai that can't solo
  /** The soloed tracks that the last change to remove one took away, with that change's number. */
  lostSolo?: { tracks: { id: string; name: string }[]; number: number };
  looped: readonly Looped[]; // since this window opened, newest first
  turnedOn: readonly TurnedBackOn[]; // newest first
  beside: readonly Beside[]; // History’s lines that are no change to the song, newest first
  bars: readonly NextBar[] | undefined; // empty in the last bar before the song stops, and undefined until dawai has said
  playback: Playback;
  volume?: Volume; // nothing from a dawai that has none
  saving?: Saving; // nothing until this dawai has said it
  busy?: Busy; // the Mac can hardly keep up with the song, or not at all
  troubles: readonly Trouble[]; // what's wrong with the song although it's open
  next: Next;
  happened: readonly Happened[]; // newest first, also from before this window opened
  history: History; // what was asked for that's older, or one person's
  gone: Partial<Record<Id, string>>; // the names of tracks that have been removed
  last?: Edit; // the newest change
  lately: readonly Lately[]; // see changed.ts. Oldest first, and only what this window was there for
  fault?: Pick<Fault, "wrong" | "fix" | "quiet">;
  before?: Saving; // whether the song was kept, in the dawai that ran before the last restart
  songs: number; // how many times another song was opened while this window was here
  openedBy?: string; // who opened the one that's here now, if anyone but dawai did
  songBefore?: string; // the one that was open before it, as the list of songs has it
  notes?: readonly string[]; // what was wrong with this one when it was opened
  atVersion?: AtVersion; // how opening it at one of its versions went, if that's how it was opened
  run?: string; // another for each song that's opened, also each time dawai starts
  started?: string; // another only when dawai starts
  restarted: number; // how many times dawai was found to have started again, without this window having said that it stopped
}

/** How long a kept track stays once the list no longer has its change, to hear whether it was taken back. */
const MOMENT = 50;
const BLINK = 500, RETRY = 250, SLOWEST = 2000, GIVE_UP = 10_000, TRY = 5000; // milliseconds. TRY: until the whole song is here
const CATCH_UP = 300, JUMP = 0.25; // milliseconds, and seconds: further off than that, the place jumps
const HERE = 30_000; // milliseconds. dawai is told no more often that the person is at this window
const STAYS = 300; // milliseconds. Until something that's chosen is told
const STEP = 100; // milliseconds. A hand that a cable swings takes no longer than this to the next place
const NOTHING_CHOSEN = JSON.stringify({ is: "chosen", ids: [] } satisfies Chose);

/** One setting, to one number. */
export type Turn = { set: Id; field: string; now: number };
/** What an edit is if a hand makes it: it's still on, or it's off, and then it may be as if it had never been there. */
type Turning = "on" | "off" | "back";
type Latest = "jump" | "play_marker" | "find" | "would_keep" | "volume";
const isLatest = (is: string): is is Latest => is === "jump" || is === "play_marker" || is === "find" || is === "would_keep" || is === "volume";
/** A newer dawai may find kinds of thing that this window can't show. */
const isKnown = ({ is }: Found) => is === "node" || is === "note tool" || is === "sample" || is === "sound";

/** Something asked for that has no answer yet. `ask` is its number once it's sent. `letGo`: when the hand that does it lets go. */
interface Pending { key: number; ask?: number; steps?: Step[]; turn?: Turning; mine?: "undo" | "redo"; group?: string; again?: boolean; letGo?: Promise<unknown>; plain?: Ask; done: (what: Outcome) => void; until: Promise<Outcome> }

const addressIn = ({ address, key, new_key, made, instructions }: Answer): Address | undefined => (address && key ? { address, key, ...(new_key && { isNew: true }), ...(made !== undefined && { made }), ...(instructions && { instructions }) } : undefined);

/** A setting on its way from where its hand was to where it swings now, over `long` milliseconds. */
interface Swing { from: readonly [number, number]; to: readonly [number, number]; since: number; long: number }

export class Dawai {
  readonly #connect: Connect;
  readonly #clock: Clock;
  readonly #watching = new Set<() => void>();
  #held = new Held();
  #shown: Shown | undefined;
  #known: Known;
  #line: Line | undefined;
  #places: Line | undefined;
  #levels: PlaceNow["levels"] = {};
  #lufs?: number;
  #moving: PlaceNow["moving"] = {};
  #movers: PlaceNow["movers"] = {};
  /** Where cables have the watched settings. The hand goes there from where it was, over the time since the message before. */
  #swings = new Map<string, Swing>();
  #swungAt = 0;
  /** What the watched devices show, by `shows`: the least and the most. */
  #readings: NonNullable<PlaceNow["readings"]> = {};
  /** The devices whose controls are in sight, and what this connection was told. */
  #watched: readonly string[] = [];
  #toldWatched = "[]";
  #waits: NonNullable<PlaceNow["waits"]> = {};
  #gone: Gone[] = []; // the tracks that are kept, see going.ts
  #clipsGone: GoneClip[] = [];
  #boxesGone: GoneBox[] = [];
  /** By number, those the list no longer has, which wait a moment for why: true once it's over. */
  readonly #moment = new Map<number, boolean>();
  /** Every track that has been kept, and under which change, to say so if it was soloed. */
  readonly #kept = new Map<string, { number: number; name: string }>();
  /** How often Master has clipped, as dawai last said, and as far as this window has cleared it. */
  #clips = 0;
  #cleared = 0;
  /** The loudest each track has been over 0 dB since the song last started. */
  #highest = new Map<string, number>();
  #hello: Hello | undefined;
  #greeted = false; // dawai has said hello on this connection
  #below: number | undefined; // the last undo was refused, so the next one tries this one
  #moved = false; // the whole song that comes next is another one
  #ready = false; // it has the whole song from this connection
  #stopping = false;
  #number = 0; // the newest change it has been told of
  #answered = 0; // the last request it got an answer to
  #asks = 0;
  #said: readonly Someone[] = []; // who there is, as dawai last said it
  readonly #worked = new Map<string, number>(); // until when each agent is shown as working at least
  #shownFor?: () => void; // calls off what's to happen when the first of those is over
  #keys = 0;
  #pending: Pending[] = []; // edits, undos, saves and new versions, in order
  #plain: Pending[] = []; // the rest: they don't wait for those
  readonly #hands = new Map<string, { last: Turn[]; was: Map<Id, Gone["strip"]>; done: (what: Outcome) => void; until: Promise<Outcome> }>(); // on a knob, by the name of the drag
  #under = new Set<Pending>(); // refused, but still shown, because a hand is on it
  /** Of jumps, of play markers and of searches only one is open at a time: the newest one that waits for it to be answered. */
  readonly #next = new Map<Latest, { what: Ask; made: Pending }>();
  readonly #keysDown = new Set<number>(); // the notes that are tried, by their numbers
  #keysUp = 0;
  #retry = RETRY;
  #broken = false; // since the connection broke, until the whole song is here again
  /** Whether the person is at this window now. Whoever has the window knows. */
  isAttended = () => false;
  #toldHere = -Infinity; // when, on this connection
  /** What the person has chosen, as it's said, and what this connection was told. */
  #chosen = NOTHING_CHOSEN;
  #toldChosen = NOTHING_CHOSEN;
  #choosing?: () => void; // calls off telling it
  readonly #cancel = new Set<() => void>(); // what's to happen later
  #from: { place: Playing; since: number; off: number } = { place: { at: 0, running: 0 }, since: 0, off: 0 };

  /** Whose setting a lane of automation is, by its id. */
  lane(id: string) { return this.#shown?.lane(id); }
  stutter(track: string) { return this.#shown?.stutter(track); }
  /** What a setting is called where it isn't beside its control. */
  named(node: Ref, setting: string) { return this.#shown?.named(node, setting) ?? "A setting"; }
  onTrack(node: Ref) { return this.#shown?.onTrack(node); }
  called(node: Ref, setting: string): [string, string?] { return this.#shown?.called(node, setting) ?? [setting]; }
  #takes(taken: readonly Taken[] = this.#known.taken, people = this.#known.people) {
    this.#shown?.takes(taken, this.#known.you, (who) => people.find((p) => p.id === who)?.name ?? "Someone");
  }
  /** What "Back to" would put a setting at, in words, if something has taken it and it has no automation. */
  held(node: Ref, setting: string) { return this.#shown?.held(node, setting); }
  /** Whether it's this setting's own player, which giving the setting back stops. One on a clip or the song goes on. */
  ownPlayer(id: Id, set: Id, field: string) { const player = this.#held.is(id, "player"); return !!player && player.on === set && `set.${player.setting}` === field; }
  /** A setting that's moved or held, as a lane says it. */
  hand = (moved: Moved) => this.#shown?.hand(moved);

  /** Who there is now, to show. */
  #people(said: readonly Someone[]): readonly Someone[] {
    const now = this.#clock.now(), was = new Map(this.#said.map((p) => [p.id, p.is]));
    for (const p of said) if (p.is === "working" && was.get(p.id) !== "working") this.#worked.set(p.id, now + SEEN);
    this.#said = said;
    this.#shownFor?.();
    const left = (p: Someone) => (p.is === "working" ? 0 : (this.#worked.get(p.id) ?? 0) - now), still = said.filter((p) => left(p) > 0);
    this.#shownFor = still.length ? this.#clock.later(() => this.#tell({ people: this.#people(this.#said) }), Math.min(...still.map(left))) : undefined;
    return still.length ? said.map((p) => (still.includes(p) ? { ...p, is: "working" } : p)) : said;
  }

  constructor(connect: Connect, clock = REAL) {
    this.#connect = connect;
    this.#clock = clock;
    this.#known = { state: "opening", troubles: [], nodes: [], noteTools: [], sounds: [], you: "", there: false, takes: new Set(), people: [], waiting: [], plays: [], going: [], goingClips: [], goingBoxes: [], moved: [], taken: [], given: [], notLoaded: [], failed: [], players: [], keeps: [], exports: [], clipped: false, peaks: {}, lately: [], looped: [], turnedOn: [], beside: [], bars: undefined, playback: { playing: false, turn: 0, place: { at: 0, running: 0 }, unheard: false }, next: {}, happened: [], history: {}, gone: {}, songs: 0, restarted: 0 };
    this.#open();
  }

  /** Calls `look` whenever `known` is another one, until what it returns is called. */
  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  known = () => this.#known;
  /** The records as this window shows them, to look things up in. */
  get song(): Pick<Held, "get" | "is" | "naming" | "all"> { return this.#held; }

  /** `songs`, but another as soon as dawai says that it has another song: a moment before that song is here. */
  get songs() { return this.#known.songs + Number(this.#moved); }

  /** Where the song is heard now, in quarter notes. Paused, it's exactly the same number every time. */
  beat = () => this.#place().at;
  /** How much has been played in all, which is what things that wait to land go by. */
  running = () => this.#place().running;
  /** By track, who changed it last, if that was someone else and less than 4 played bars ago. */
  justChanged = () => justChanged(this.#known.lately, this.#known.you, this.running());
  /** The same by setting, such as "n21 cutoff". */
  justSet = () => justChanged(this.#known.lately, this.#known.you, this.running(), "sets");

  /** Does all of it or none. With a `group`, only the newest of its edits is sent while one of them has no answer. What becomes
   *  of an edit in a group is what becomes of the newest. Refused, it stays as it is until `letGo`: nothing moves under a hand.
   *  `again`: what the group has done is taken back first, so the steps work from the song as it was before it. */
  edit(steps: Step[], group?: string, letGo?: Promise<unknown>, turn?: Turning, again?: boolean): Promise<Outcome> {
    const last = this.#pending.at(-1);
    if (group && last && last.ask === undefined && last.steps && last.group === group) {
      last.steps = steps;
      last.turn = turn;
      last.letGo = letGo;
      last.again = again;
      this.#held.ask(last.key, steps);
      this.#tell({});
      return last.until;
    }
    const p = this.#add(this.#pending, { steps, group, letGo, turn, again });
    this.#held.ask(p.key, steps);
    for (const o of this.#under) if (group && o.group === group) this.#follow(o, p);
    this.#tell({});
    this.#send();
    return p.until;
  }

  /** A hand moves these settings, all of its drag each time, and they're heard at once. It's one edit when it lets go, or none if it gives up. What becomes of that
   *  is the same for each call with this `group`. */
  turn(all: Turn[], group: string, letGo: Promise<"back" | undefined>): Promise<Outcome> {
    let hand = this.#hands.get(group);
    if (hand) hand.last = all;
    else {
      let done!: (what: Outcome) => void;
      const until = new Promise<Outcome>((r) => { done = r; });
      this.#hands.set(group, (hand = { last: all, was: new Map(), done, until }));
      void letGo.then((how) => this.#letGo(group, how));
    }
    for (const to of all) {
      const kept = this.#gone.find((g) => g.strip?.id === to.set);
      if (!kept) continue;
      if (!hand.was.has(to.set)) hand.was.set(to.set, kept.strip);
      kept.strip = withField(kept.strip!, to.field, to.now) as Gone["strip"];
    }
    void this.edit(all, group, letGo, "on");
    return hand.until;
  }
  #letGo(group: string, how: "back" | undefined) {
    const hand = this.#hands.get(group);
    if (!hand) return; // there's another song now
    this.#hands.delete(group);
    // Given up, what's gone is as it was before this hand.
    if (how === "back") for (const [id, strip] of hand.was) { const kept = this.#gone.find((g) => g.strip?.id === id); if (kept) kept.strip = strip; }
    if (!this.#ready && this.#known.state !== "on") hand.done({ is: "unknown" }); // dawai has let go of it by itself
    else void this.edit(hand.last, group, undefined, how ?? "off").then(hand.done);
  }
  #noHands() {
    this.#hands.forEach((hand) => hand.done({ is: "gone" }));
    this.#hands.clear();
  }

  /** The person's own last change, or their last undo. It waits until dawai has answered everything before it. After an undo that
   *  was refused, the next one tries the change before that, until the person has done or undone something. With none before it,
   *  it starts at the newest again: what was in the way may be gone. */
  back(which: "undo" | "redo"): Promise<Outcome> {
    const p = this.#add(this.#pending, { mine: which });
    this.#send();
    return p.until;
  }

  /** The rest: at once, whatever else is waiting for an answer. Only a save comes after all that was asked before it, or "saved"
   *  would be said about a song without the last change. */
  ask<A extends Exclude<AskName, "edit" | "turn" | "let_go">>(is: A, more: Asks[A]): Promise<Outcome> {
    if (this.#known.state === "fault" && is === "pause" && this.#line && this.#greeted) { // dawai still does this
      const p = this.#add(this.#plain, { plain: { is, ask: 0 } as Ask });
      this.#put(p, { ...p.plain!, ask: ++this.#asks });
      return p.until;
    }
    if (!this.#ready && this.#known.state !== "on") return Promise.resolve({ is: "not made" });
    // A step of a hand is never kept for later: it could get there after the hand has let go, and then nothing would let go.
    // Nor is a step on Volume: it would get louder long after the hand was there.
    if ((is === "turn_tempo" || is === "volume" || is === "try_note" || is === "try_sound") && !this.#ready) return Promise.resolve({ is: "not made" });
    if (is === "try_note" || is === "try_sound") this.#keysDown.add((more as Asks["try_note"]).note);
    if (is === "let_go_note" && this.#keysDown.delete((more as Asks["let_go_note"]).note)) this.#keysUp++;
    const before = isLatest(is) && this.#plain.find((p) => p.plain!.is === is);
    if (before && before.ask === undefined) { // not sent yet, so the newer one takes its place
      before.plain = { is, ask: 0, ...more } as Ask;
      return before.until;
    }
    if (before) {
      const made = this.#next.get(is as Latest)?.made ?? this.#add([], {});
      this.#next.set(is as Latest, { what: { is, ask: 0, ...more } as Ask, made });
      return made.until;
    }
    // A version is of the song with all that was done before it was asked for, also what's still held back. So is "Save as",
    // and as one of these it holds up no Undo, however long it takes.
    if (is === "save" || is === "new_version" || is === "save_as") {
      const p = this.#add(this.#pending, { plain: { is, ask: 0, ...more } as Ask });
      this.#send();
      return p.until;
    }
    const p = this.#add(this.#plain, { plain: { is, ask: 0, ...more } as Ask });
    if (this.#ready) this.#put(p, { ...p.plain!, ask: ++this.#asks }); // otherwise when it's back, if that's soon
    return p.until;
  }

  /** History further back than what came with the song. */
  readonly history = new Paging(() => this.#known, (part) => this.#tell(part), (more) => this.ask("older", more));

  /** Whoever last tried a sound and draws it. See `listen.ts`. */
  waveform?: (m: WaveformNow) => void;

  /** The person is at this window, so Play should be heard at once. If dawai can't be told now it isn't told later: see `#whole`. */
  here = () => {
    const now = this.#clock.now();
    if (!this.#line || !this.#ready || !this.#known.takes.has("here") || now - this.#toldHere < HERE) return;
    this.#toldHere = now;
    this.#line.send(JSON.stringify({ is: "here" } satisfies Here));
  };

  /** The person has chosen this, and nothing else any more. dawai is told once it has stayed so for a moment. */
  choose = (what: { ids: readonly string[]; from?: number; to?: number }) => {
    this.#chosen = JSON.stringify({ is: "chosen", ...what, ids: what.ids as Id[] } satisfies Chose);
    this.#tellChosen();
  };
  #tellChosen() {
    this.#choosing?.();
    this.#choosing = this.#clock.later(() => {
      if (!this.#line || !this.#ready || !this.#known.takes.has("chosen") || this.#chosen === this.#toldChosen) return;
      this.#line.send((this.#toldChosen = this.#chosen));
    }, STAYS);
  }

  /** The search agents have. Of those typed while one has no answer, only the newest is sent, and it answers them all. */
  find(text: string, kind?: FoundKind) { return this.ask("find", { for: text, ...(kind && { kind }) }); }

  /** Brings a sound file, such as one that was dropped, so that one edit can use it. One at a time: the next waits for a few
   *  seconds until the last is `done`, and is then told that dawai is busy. */
  bring(file: FileHere, how?: Bringing): Promise<Brought> {
    if (!this.#ready || !this.#known.takes.has("file")) return Promise.resolve(cut(file.name));
    return bring(this.#connect.file, this.#clock, { version: VERSION, window: this.#hello!.window }, file, how);
  }

  /** The same for a sound in a folder that a person picked, by its number. dawai reads it itself. */
  bringSound(sound: number, name: string, how?: Bringing): Promise<Brought> {
    if (!this.#ready || !this.#known.takes.has("folders")) return Promise.resolve(cut(name));
    return bring(this.#connect.file, this.#clock, { version: VERSION, window: this.#hello!.window }, { sound, name }, how);
  }

  /** The same for a saved rack. */
  bringRack(saved: number, name: string, instead?: Id, how?: Bringing): Promise<Brought> {
    if (!this.#ready || !this.#known.takes.has("racks")) return Promise.resolve(cut(name));
    return bring(this.#connect.file, this.#clock, { version: VERSION, window: this.#hello!.window }, { saved, name, ...(instead && { instead }) }, how);
  }

  /** The connection for the folders of sounds: see the end of messages.ts. */
  folders(to: Hears): Line { return this.#connect.folders(to); }

  /** The window is closing. The music goes on. */
  close() {
    this.#calm();
    const [a, b] = [this.#line, this.#places];
    this.#line = this.#places = undefined;
    a?.close();
    b?.close();
  }

  /** How far from 0 a track's sound is on its louder side: 1 is the most a sound device can play. It changes without `watch`. */
  loud = (track: string) => Math.max(...(this.#levels[track] ?? [0]));
  /** The mix's loudness over the last 3 seconds, in LUFS, if dawai can say it. It changes without `watch`. */
  loudness = () => (this.#known.playback.playing ? this.#lufs : undefined);

  /** Whether a note is being tried, and how many have been let go: what they leave behind can go on by itself. */
  keys = () => ({ down: this.#keysDown.size > 0, up: this.#keysUp });

  clearClipped() {
    this.#cleared = this.#clips;
    this.#tell({ clipped: false });
  }

  /** What a `place` says about going over 0 dB. The screen is only told what has changed. */
  #over({ clipped, levels }: PlaceNow) {
    this.#clips = clipped;
    let peaks: Record<string, string> | undefined;
    for (const [track, [left, right]] of Object.entries(levels)) {
      const loud = Math.max(left, right);
      if (track === "main" || loud <= (this.#highest.get(track) ?? 1)) continue;
      this.#highest.set(track, loud);
      const words = `peaks at +${Math.max(0.1, 20 * Math.log10(loud)).toFixed(1)} dB`;
      if (words !== this.#known.peaks[track]) (peaks ??= { ...this.#known.peaks })[track] = words;
    }
    const shows = clipped > this.#cleared;
    if (peaks || shows !== this.#known.clipped) this.#tell({ clipped: shows, ...(peaks && { peaks }) });
  }

  /** Where a ramp, a player or a curve has a setting now, in its own unit. Nothing while it's as this window shows it: a hand's
   *  value and the person's own requests count before what's told here, which can be from just before them. */
  moving = (node: Ref, setting: string) => { const x = this.#moving[node]?.[setting]; return x === undefined || this.#held.isSet(node, `set.${setting}`) ? undefined : x; }; // asked on every frame, and for most there's nothing

  /** What has it there. Nothing while `moving` gives nothing, or when dawai doesn't know: then nobody may guess. */
  mover = (node: Ref, setting: string): Mover | undefined => (this.moving(node, setting) === undefined ? undefined : this.#movers[node]?.[setting]);

  /** What a change that still waits will set it to, a switch or a choice too. Nothing once a hand or a request of this window has
   *  set it: that comes after. */
  next = (node: Ref, setting: string): WillSet | undefined => {
    const field = this.#held.is(node, "cable") || node === "song" ? setting : `set.${setting}`;
    const next = this.#movers[node]?.[setting]?.next ?? this.#waits[node]?.[field]?.next;
    if (!next || this.#held.isTaken(node, field)) return undefined;
    return { change: next.change, ...(next.to !== undefined && next.to !== null && { to: next.to }) }; // only the song's end can be taken away
  };

  /** The least and the most that cables have a setting at just now, in its own unit. Only for what's watched. Asked on every
   *  frame, to draw it, and never to set anything by. */
  swing = (node: Ref, setting: string): readonly [number, number] | undefined => {
    const s = this.#swings.get(`${node} ${setting}`);
    if (!s) return undefined;
    const t = s.long ? Math.min(1, (this.#clock.now() - s.since) / s.long) : 1;
    return t === 1 ? s.to : [s.from[0] + (s.to[0] - s.from[0]) * t, s.from[1] + (s.to[1] - s.from[1]) * t];
  };

  /** The least and the most that a watched device has shown of one of its numbers, since the message before. Nothing while
   *  it's at rest. Asked on every frame, to draw it. */
  reading = (node: Ref, id: string): readonly [number, number] | undefined => this.#readings[node]?.[id];

  /** A `place` with the field has every setting that swings. */
  #swung(swings: NonNullable<PlaceNow["swings"]>) {
    const now = this.#clock.now(), long = Math.min(STEP, now - this.#swungAt), next = new Map<string, Swing>();
    this.#swungAt = now;
    for (const [node, settings] of Object.entries(swings)) for (const [setting, to] of Object.entries(settings)) {
      const was = this.#swings.get(`${node} ${setting}`), here = was && this.swing(node as Ref, setting)!;
      // One that stands still stays the same, so nothing is drawn for it.
      next.set(`${node} ${setting}`, here && (here[0] !== to[0] || here[1] !== to[1]) ? { from: here, to, since: now, long } : { from: to, to, since: now, long: 0 });
    }
    this.#swings = next;
  }

  /** The devices whose controls are in sight, the ones that matter most first. */
  watches(nodes: readonly string[]) {
    this.#watched = nodes;
    this.#sayWatched();
  }

  #sayWatched() {
    const nodes = JSON.stringify(this.#watched);
    if (!this.#line || !this.#ready || nodes === this.#toldWatched || !(this.#known.takes.has("swings") || this.#known.takes.has("readings"))) return;
    this.#toldWatched = nodes;
    // What isn't asked for any more would be old when it comes into sight again.
    for (const key of this.#swings.keys()) if (!this.#watched.includes(key.slice(0, key.indexOf(" ")))) this.#swings.delete(key);
    this.#line.send(JSON.stringify({ is: "watches", nodes: this.#watched as Watches["nodes"] } satisfies Watches));
  }

  /** The tempo that's heard, in quarter notes a minute, while it's moved away from the song's own. Asked on every frame. */
  tempo = () => this.#from.place.tempo;

  // Sending.

  #add(to: Pending[], what: Partial<Pending>) {
    let done!: Pending["done"];
    const until = new Promise<Outcome>((r) => { done = r; }), p: Pending = { ...what, key: ++this.#keys, done, until };
    to.push(p);
    return p;
  }
  #put(p: Pending, ask: Ask) {
    p.ask = ask.ask;
    if (!p.steps) p.plain = ask;
    this.#line!.send(JSON.stringify(ask));
  }

  /** In the order they were made: one that has to wait holds up those after it, which may be about the same thing. */
  #send() {
    if (!this.#ready) return;
    for (const p of [...this.#pending]) {
      if (p.ask !== undefined) continue;
      const before = this.#pending.slice(0, this.#pending.indexOf(p));
      if (p.steps) {
        if (needs(p.steps).size || (p.group && before.some((o) => o.group === p.group))) return;
        this.#put(p, asked(p, ++this.#asks));
      } else if (!p.mine) this.#put(p, { ...p.plain!, ask: ++this.#asks }); // dawai does them in this order too
      else {
        if (before.some((o) => o.steps || o.mine) || this.#plain.length) return;
        const number = (p.mine === "undo" ? this.#below : undefined) ?? this.#known.next[p.mine!];
        if (number === undefined) this.#finish(p, { is: "nothing" });
        else this.#put(p, { is: "undo", ask: ++this.#asks, number });
      }
    }
  }

  #finish(p: Pending, what: Outcome) {
    this.#pending = this.#pending.filter((o) => o !== p);
    this.#plain = this.#plain.filter((o) => o !== p);
    p.done(what);
  }

  /** Takes one of a group out: from now on, what becomes of it is what becomes of a newer one. */
  #follow(p: Pending, newer: Pending) {
    this.#pending = this.#pending.filter((o) => o !== p);
    this.#under.delete(p);
    this.#held.drop(p.key);
    void newer.until.then(p.done);
  }
  #refuse(p: Pending, what: Outcome) {
    this.#under.delete(p);
    this.#held.drop(p.key);
    this.#finish(p, what);
  }

  /** An answer: what was asked is in the song by now, or was refused. The song itself has been told already. */
  #settle(ask: number, refused?: Refused, { ids = {}, outcome, number, songs, found, more, older, keep, export: begun, measuring, stopped, sample, notes, silent, recorded, saved, name, beside, without, version, same, change, made_version, recent_songs, free_name, left_out }: Pick<Answer, "ids" | "outcome" | "number" | "songs" | "found" | "more" | "older" | "keep" | "export" | "measuring" | "stopped" | "sample" | "notes" | "silent" | "recorded" | "saved" | "name" | "beside" | "without" | "version" | "same" | "change" | "made_version" | "recent_songs" | "free_name" | "left_out"> = {}, address?: Address) {
    this.#answered = Math.max(this.#answered, ask); // a save can be answered after what was asked later
    const p = [...this.#pending, ...this.#plain].find((o) => o.ask === ask);
    if (!p) return;
    if (p.plain?.is === "save_as") this.#tell({ savingAs: undefined });
    if (!refused) {
      const named = Object.keys(ids).length > 0;
      if (named) for (const o of this.#pending) if (o !== p && o.steps) o.steps = o.steps.map((s) => renamed(s, ids));
      this.#finish(p, { is: "done", ...(address && { address }), ...(songs && { songs }), ...(found && { found: found.filter(isKnown), more }), ...(older && { older }), ...(number !== undefined && { number }), ...(named && { ids }), ...(outcome && { outcome }), ...(keep && { keep }), ...(begun !== undefined && { export: begun }), ...(measuring !== undefined && { measuring }), ...(stopped && { stopped }), ...(sample && { sample, notes }), ...(silent && { silent }), ...(recorded && { recorded }), ...(saved !== undefined && { saved, name, ...(beside !== undefined && { beside }), ...(without && { without }) }), ...(version !== undefined && { version, ...(same && { same }) }), ...(change !== undefined && { change, ...(made_version !== undefined && { made_version }) }), ...(recent_songs && { recent_songs }), ...(free_name && { free_name }), ...(left_out && { left_out }) });
    } else {
      // What was still to be sent about its new things can't be done either.
      if (p.mine === "undo") this.#below = refused.before;
      const lost = new Set(made(p.steps)), along: Pending[] = [];
      for (const o of this.#pending) if (o !== p && o.steps && [...needs(o.steps)].some((id) => lost.has(id))) { along.push(o); made(o.steps).forEach((id) => lost.add(id)); }
      this.#held.drop(...along.map((o) => o.key));
      const what: Outcome = { is: "refused", why: refused, along: along.length, ...(p.mine && p.plain?.is === "undo" && { tried: (p.plain as { number: number }).number }) }, newer = p.group && this.#pending.find((o) => o !== p && o.group === p.group && !along.includes(o));
      if (newer) this.#follow(p, newer);
      else if (p.letGo) {
        this.#pending = this.#pending.filter((o) => o !== p);
        this.#under.add(p);
        void p.letGo.then(() => { if (this.#under.has(p)) { this.#refuse(p, what); this.#tell({}); } });
      } else this.#refuse(p, what);
      along.forEach((o) => this.#finish(o, { is: "went along" }));
    }
    const is = p.plain?.is, next = is && isLatest(is) && this.#next.get(is);
    if (next) {
      this.#next.delete(is as Latest);
      this.#plain.push(next.made);
      this.#put(next.made, { ...next.what, ask: ++this.#asks });
    }
  }
  #waitingFor = () => [...this.#next.values()].map((next) => next.made);
  #keyOf = (ask: number) => this.#pending.find((p) => p.ask === ask)?.key ?? -1;

  // Connecting.

  #open() {
    this.#ready = this.#greeted = false;
    this.#toldHere = -Infinity; // it may be another dawai
    this.#toldChosen = NOTHING_CHOSEN; // it went with the last connection
    this.#toldWatched = "[]";
    let over = false;
    const closed = () => {
      if (over) return;
      over = true;
      if (this.#line === line) this.#closed();
    };
    const line = this.#connect.all({
      opened: (secret) => {
        line.send(JSON.stringify({ is: "hello", version: VERSION, secret, ...(this.#hello && { back: { run: this.#hello.run, window: this.#hello.window, answered: this.#answered } }) }));
      },
      heard: (text) => { if (!over && this.#line === line) { stir(); this.#hear(JSON.parse(text) as FromDawai); } },
      closed,
    });
    this.#line = line;
    // It may be something else that listens there now, and says nothing.
    this.#later(TRY, () => { if (this.#line === line && !this.#ready) { closed(); line.close(); } });
  }

  #closed() {
    this.#line = undefined;
    this.#ready = false;
    this.#keysDown.clear(); // dawai lets go of them by itself
    // The newest step on Volume waited for an answer to the one before. It isn't sent once the connection is back.
    const louder = this.#next.get("volume");
    if (louder) { this.#next.delete("volume"); louder.made.done({ is: "not made" }); }
    this.#places?.close();
    this.#places = undefined;
    this.#noPlace();
    if (this.#known.there !== this.#greeted) this.#tell({ there: this.#greeted });
    if (this.#stopping) {
      this.#stopping = false;
      if (this.#known.state !== "opening") { this.#broken = true; this.#tell({ state: "stopped" }); } // before its first song a window has nothing to say about it
    }
    // It's urgent, so nobody waits to see whether dawai comes back.
    if (this.#known.state === "fault") for (const p of [...this.#plain]) this.#finish(p, { is: "unknown" });
    if (!this.#broken) {
      this.#broken = true;
      this.#later(BLINK, () => this.#lost());
      this.#later(GIVE_UP, () => { if (this.#known.state === "lost") this.#tell({ state: "away" }); });
    }
    this.#later(this.#retry, () => this.#open());
    this.#retry = Math.min(SLOWEST, this.#retry * 2);
  }
  /** What was never sent isn't sent later either: by then the person has seen that nothing can be changed. */
  #lost() {
    const all = [...this.#pending, ...this.#plain, ...this.#waitingFor()].filter((p) => p.ask === undefined);
    this.#next.clear();
    this.#held.drop(...all.map((p) => p.key));
    if (this.#known.state === "on") this.#tell({ state: "lost" });
    for (const p of all) {
      const same = p.group && this.#pending.find((o) => o.ask !== undefined && o.group === p.group); // the rest of a drag has one end with what was sent of it
      if (!same) { this.#finish(p, { is: notMade(p) }); continue; }
      this.#pending = this.#pending.filter((o) => o !== p);
      void same.until.then(p.done);
    }
  }
  #later(after: number, run: () => void) {
    const off = this.#clock.later(() => { this.#cancel.delete(off); run(); }, after);
    this.#cancel.add(off);
  }
  #calm() { this.#cancel.forEach((off) => off()); this.#cancel.clear(); }

  #hear(m: FromDawai) {
    switch (m.is) {
      case "hello": return m.version === VERSION ? this.#greet(m) : this.#other();
      case "no": // with this version it's only the secret, from before dawai started again
        if (m.version !== VERSION) return this.#other();
        return this.#line!.close();
      case "waveform": return this.waveform?.(m); // it changes nothing that's drawn from `known`
      case "nodes":
        if (this.#shown && JSON.stringify([m.nodes, m.note_tools, m.sounds]) === JSON.stringify([this.#known.nodes, this.#known.noteTools, this.#known.sounds])) return; // so nothing is drawn again
        this.#shown = new Shown(this.#held, m.nodes, this.moving, this.mover, this.next, this.swing, this.reading);
        this.#takes();
        return this.#tell({ nodes: m.nodes, noteTools: m.note_tools, sounds: m.sounds ?? [] });
      case "whole": return this.#whole(m);
      case "change": {
        const { change, answer, together, tracks = [] } = m;
        this.#number = change.edit;
        if (change.who === this.#known.you) this.#below = undefined;
        // dawai says who's soloed after the change, so a soloed track that it removes is still in the list here.
        const soloed = (this.#known.solo?.tracks ?? []).flatMap(({ track }) => { const t = this.#held.is(track, "track"); return t ? [{ id: track as string, name: t.name }] : []; });
        const kept = keptOf(change, this.#known.waiting, this.#known.music?.tracks ?? [], (track) => {
          const own = this.#held.naming(track, "node").find((n) => n.in === track && n.own && n.is === "level");
          const said = own && this.#held.said(own.id, "node");
          if (!said) return undefined;
          const still = (setting: string) => !!this.#shown?.elsewhere(said.id, setting) || this.#known.taken.some((t) => t.set === said.id && t.field === `set.${setting}` && t.does !== "hand");
          return { node: this.#held.over(said), ...(still("level") && { levelStill: true as const }), ...(still("pan") && { panStill: true as const }) };
        });
        this.#gone.push(...kept);
        this.#clipsGone.push(...clipsKeptOf(change, this.#known.waiting, this.#known.music?.tracks ?? []));
        this.#boxesGone.push(...boxesKeptOf(change, this.#known.waiting, this.#known.music ? channels(this.#known.music) : []));
        const clips = clipsIn(change.did, this.#held.get), gone = change.did.flatMap((f) => ("gone" in f && f.gone.kind === "track" ? [[f.gone.id, f.gone.name]] : []));
        this.#held.change(change, answer && { ask: this.#keyOf(answer.ask), ids: answer.ids });
        for (const id of this.#kept.keys()) if (this.#held.get(id as Id)) this.#kept.delete(id); // it's back
        for (const { number, track } of kept) this.#kept.set(track.id, { number, name: track.name });
        const lost = soloed.filter((t) => !this.#held.get(t.id as Id) && !this.#gone.some((g) => g.track.id === t.id)); // one that's kept is still heard alone
        if (answer) this.#settle(answer.ask, undefined, { ...answer, number: change.edit });
        this.#tell({ last: change, lately: this.#heard(this.#known.waiting, { change, together, tracks }), ...this.#listed({ change, together, tracks, clips }), ...(gone.length && { gone: { ...this.#known.gone, ...Object.fromEntries(gone) } }), ...(lost.length && { lostSolo: { tracks: lost, number: change.edit } }) });
        return this.#send();
      }
      case "people": this.#takes(undefined, m.people); return this.#tell({ people: this.#people(m.people) });
      case "taken": this.#takes(m.taken); return this.#tell({ taken: m.taken });
      case "recording": return this.#tell({ recording: m.recording ?? undefined });
      case "tempo_taken": return this.#tell({ tempoTaken: m.tempo_taken ?? undefined });
      case "turned_on": return this.#tell({ turnedOn: [...this.#turnedOn(m.turned_on), ...this.#known.turnedOn].slice(0, KEPT) });
      case "beside": {
        const { history } = this.#known, theirs = history.theirs, their = theirs && m.beside.filter((b) => b.by === theirs.who);
        return this.#tell({ beside: [...m.beside].reverse().concat(this.#known.beside).slice(0, history.paged ? MOST : KEPT), ...(their?.length && { history: { ...history, theirs: { ...theirs!, beside: besides(theirs!.beside, their) } } }) });
      }
      case "given": return this.#tell({ given: m.given });
      case "not_loaded": return this.#tell({ notLoaded: m.not_loaded });
      case "failed": return this.#tell({ failed: m.failed });
      case "players": return this.#tell({ players: m.players });
      case "keeps": return this.#tell({ keeps: m.keeps });
      case "exports": return this.#tell({ exports: m.exports });
      case "racks": return this.#tell({ racks: m.racks });
      case "versions": return this.#tell({ versions: { versions: m.versions, ...(m.on && { on: m.on }) } });
      case "louder": return this.#tell({ louder: m.louder ?? undefined });
      case "measuring": return this.#tell({ measuring: m.measuring ?? undefined });
      case "waiting": return this.#tell({ waiting: withMade(m.waiting, this.#known.waiting), lately: this.#heard(m.waiting) });
      case "plays": return this.#tell({ plays: m.plays });
      case "loop": return this.#tell({ loop: m.loop, looped: this.#looped(m.loop) });
      case "play_marker": return this.#tell({ playMarker: m.play_marker });
      case "bars": return this.#tell({ bars: m.bars });
      case "solo": return this.#tell({ solo: m.solo, ...this.#soloWent(m.solo, this.#known.waiting) });
      case "playback": if (!m.playback.playing) this.#lufs = undefined; this.#at(m.playback.place, m.playback.playing && this.#known.playback.playing && m.playback.turn === this.#known.playback.turn); return this.#tell({ playback: m.playback });
      case "volume": return this.#tell({ volume: m.volume });
      case "saving": return this.#tell({ saving: m.saving });
      case "busy": return this.#tell({ busy: m.busy ?? undefined });
      case "troubles": return this.#tell({ troubles: m.troubles });
      case "moved": this.#held.moves(m.moved); return this.#tell({ moved: m.moved });
      case "your_name": return this.#tell({ yourName: m.your_name });
      case "song_in": return this.#tell({ songIn: m.song_in ?? undefined });
      case "song_number": return this.#tell({ song: m.song_number ?? undefined });
      case "saving_as": return this.#tell({ savingAs: m.done });
      case "saved_as": return this.#asked(m.by, "save_as") ? undefined : this.#tell({ savedAs: m });
      case "version_opened": return this.#asked(m.by, "open_version") ? undefined : this.#tell({ versionOpened: m });
      case "next": return this.#tell({ next: m.next });
      case "answer":
        this.#held.answer({ ask: this.#keyOf(m.ask), ids: m.ids }); // it was already as asked
        this.#settle(m.ask, undefined, m, addressIn(m));
        this.#tell({});
        return this.#send();
      case "refused": this.#settle(m.ask, m); this.#tell({}); return this.#send();
      case "fault": return this.#fault(m);
      case "stopping": this.#stopping = true; return;
      default: return; // from a newer dawai, and nothing this window needs
    }
  }

  /** Whether this window asked for what `by` did, and hasn't had its answer, which comes after the message about it. */
  #asked(by: string, is: Ask["is"]) { return by === this.#known.you && [...this.#pending, ...this.#plain].some((p) => p.ask !== undefined && p.plain?.is === is); }

  #other() {
    this.#tell({ saving: undefined }); // what an earlier one said isn't about this one
    this.#nothing("other");
    this.close();
  }
  /** It stays connected, to hear when dawai has started again. */
  #fault({ wrong, fix, quiet }: Fault) {
    this.#broken = false;
    this.#retry = RETRY;
    this.#places?.close();
    this.#places = undefined;
    this.#noPlace();
    this.#nothing("fault", { wrong, fix, ...(quiet && { quiet }) });
  }
  /** There's no song to show, and nothing can be asked but quiet in a fault. */
  #nothing(state: State, fault?: Known["fault"]) {
    this.#calm();
    this.#ready = false;
    this.#keysDown.clear(); // dawai lets go of them by itself
    const all = [...this.#pending, ...this.#plain, ...this.#under, ...this.#waitingFor()];
    this.#next.clear();
    this.#under.clear();
    this.#held.drop(...all.map((p) => p.key));
    this.#tell({ state, fault, music: undefined, people: this.#people([]), waiting: [], plays: [], going: [], goingClips: [], goingBoxes: [], moved: [], taken: [], recording: undefined, tempoTaken: undefined, given: [], notLoaded: [], failed: [], players: [], keeps: [], exports: [], measuring: undefined, savingAs: undefined, louder: undefined, loop: undefined, playMarker: undefined, solo: undefined, lostSolo: undefined, looped: [], turnedOn: [], beside: [], bars: undefined, happened: [], history: {}, gone: {}, last: undefined, lately: [] });
    all.forEach((p) => this.#finish(p, { is: "gone" }));
    this.#forget();
    this.#noHands();
  }

  /** It knows this window, or it's all new. */
  #greet(m: Hello) {
    this.#greeted = true;
    const was = this.#hello, again = was && was.run !== m.run, other = again && was.started === m.started; // `other`: another song, in the dawai that was there all along
    this.#hello = m;
    if (other) this.#chosen = NOTHING_CHOSEN; // its ids are other things here
    if (other) this.#moved = true; // also if this connection breaks before the song is here
    const all = [...this.#pending, ...this.#plain, ...this.#waitingFor()], sent = all.filter((p) => p.ask !== undefined);
    const over = again ? all.map((p) => [p, { is: "gone" }] as const)
      : m.back ? sent.filter((p) => p.ask! > m.back!.until).map((p) => [p, { is: notMade(p) }] as const)
      : was ? sent.map((p) => [p, { is: "unknown" }] as const) : [];
    this.#held.drop(...over.map(([p]) => p.key));
    over.forEach(([p, what]) => this.#finish(p, what));
    if (again) { this.#next.clear(); this.#noHands(); }
    // Another run is dawai started again, or another song: what clipped was before, and what waited.
    if (again) { this.#noPlace(); this.#clips = this.#cleared = 0; this.#highest.clear(); this.#forget(); }
    for (const [is, { what, made: next }] of this.#next) {
      if (this.#plain.some((p) => p.plain!.is === is)) continue;
      this.#next.delete(is); // the one it waited for never got there
      next.plain = what;
      this.#plain.push(next);
    }
    // What was to come after one that's gone now may be about its new things, and never can be sent.
    for (const p of [...this.#pending]) if (p.steps && p.ask === undefined && [...needs(p.steps)].some((id) => !this.#pending.some((o) => made(o.steps).includes(id)))) { this.#held.drop(p.key); this.#finish(p, { is: "went along" }); }
    if (!was || again || !m.back) { this.#answered = 0; this.#asks = again ? 0 : this.#asks; }
    this.#tell({ there: true, you: m.you, takes: new Set(m.takes), ...((!was || again) && { saving: undefined }), ...(again && { clipped: false, peaks: {}, before: this.#known.saving ?? this.#known.before, restarted: this.#known.restarted + Number(!other && this.#known.state !== "stopped" && this.#known.state !== "fault"), happened: [], history: {}, gone: {}, looped: [], turnedOn: [], beside: [], last: undefined, lately: [], versionOpened: undefined }) });
  }

  #whole(m: Whole) {
    this.#below = undefined; // what the person did may be in it, and it may be another song
    this.#held.whole(m.song, m.answers.map((a) => ({ ask: this.#keyOf(a.ask), ids: "ids" in a ? a.ids : undefined })), m.moved);
    for (const a of m.answers) this.#settle(a.ask, a.is === "refused" ? a : undefined, a.is === "answer" ? a : undefined, a.is === "answer" ? addressIn(a) : undefined);
    this.#calm();
    this.#broken = false;
    this.#retry = RETRY;
    this.#ready = true;
    if (this.#chosen !== this.#toldChosen) this.#tellChosen();
    this.#sayWatched(); // a new connection is told again
    // The clocks are stopped, so what only waited for one of them goes now.
    const stays = (g: { number: number }) => m.waiting.some((w) => w.number === g.number);
    this.#gone = this.#gone.filter(stays);
    this.#clipsGone = this.#clipsGone.filter(stays);
    this.#boxesGone = this.#boxesGone.filter(stays);
    this.#moment.clear();
    const lost = this.#soloWent(m.solo, m.waiting);
    const missed = m.number !== this.#number;
    const older = this.#known.history, paged = !missed && (older.paged || older.theirs) && this.#known.happened.length > 0; // nothing has changed, so the older ones still stand
    if (!paged && older.asking) older.asking.stale = true;
    this.#number = m.number;
    this.#at(m.playback.place);
    const { songs } = this;
    this.#moved = false;
    this.#takes(m.taken, m.people);
    this.#tell({ state: "on", fault: undefined, yourName: m.your_name, songIn: m.song_in ?? undefined, song: m.song_number ?? this.#hello?.song, taken: m.taken, recording: m.recording ?? undefined, tempoTaken: m.tempo_taken ?? undefined, busy: m.busy ?? undefined, turnedOn: this.#turnedOn(m.turned_on ?? []), beside: paged ? this.#known.beside : [...(m.beside ?? [])].reverse(), given: m.given ?? [], notLoaded: m.not_loaded ?? [], failed: m.failed ?? [], players: m.players ?? [], keeps: m.keeps ?? [], exports: m.exports ?? [], measuring: m.measuring ?? undefined, savingAs: undefined, louder: m.louder ?? undefined, racks: m.racks ?? undefined, versions: this.#hello?.run === this.#known.run ? this.#known.versions : undefined, people: this.#people(m.people), waiting: m.waiting, lately: missed ? [] : this.#heard(m.waiting), plays: m.plays, moved: m.moved, loop: m.loop, playMarker: m.play_marker, solo: m.solo, bars: m.bars, playback: m.playback, saving: m.saving, troubles: m.troubles ?? [], volume: m.volume, next: m.next, songs, openedBy: this.#hello?.opened_by, songBefore: this.#hello?.before, notes: this.#hello?.notes, atVersion: this.#hello?.at_version, run: this.#hello?.run, started: this.#hello?.started, ...(m.happened && !paged && { ...this.#replaced(m.happened), gone: { ...this.#known.gone, ...m.gone } }), ...lost });
    if (!this.#places) this.#watchPlace();
    if (this.isAttended()) this.here();
    for (const p of this.#plain) if (p.ask === undefined) this.#put(p, { ...p.plain!, ask: ++this.#asks });
    this.#send();
  }

  /** The list after a change, and one person's if that's picked. */
  #listed(newest: Parameters<typeof listed>[1]): Pick<Known, "happened" | "history"> {
    const { happened: all, history } = this.#known, most = history.paged ? MOST : KEPT, happened = listed(all, newest, most);
    const cut = all.length === most && happened.length === most && happened[0]!.change === newest.change && this.#known.takes.has("older");
    return { happened, history: { ...history, ...(cut && { more: true }), ...(history.theirs && { theirs: theirsAfter(history.theirs, all, newest) }) } };
  }

  /** The list anew, from dawai: older pages go, and whoever is picked is asked for again. Older ones are there if it gave all
   *  it gives with a song, or doesn't begin at the first change. */
  #replaced(all: NonNullable<Whole["happened"]>): Pick<Known, "happened" | "history"> {
    const happened = this.#before(all), { who, asking, came } = this.#known.history;
    const more = this.#known.takes.has("older") && all.length > 0 && (happened.length >= KEPT || all[0]!.change.edit > 1);
    return { happened, history: { ...(more && { more }), ...(who !== undefined && { who }), ...(asking && { asking }), ...(came && { came }) } };
  }

  /** The same lines as if this window had been there for all of it. Of those it was there for, it keeps what it knows. */
  #before(all: NonNullable<Whole["happened"]>): Happened[] {
    const known = new Map(this.#known.happened.map((h) => [h.change.edit, h]));
    return all.reduce<Happened[]>((lines, line) => listed(lines, line), []).map((h) => { const { change, together, tracks, clips } = known.get(h.change.edit) ?? h; return { ...h, change, ...(together && { together }), ...(tracks && { tracks }), ...(clips && { clips }) }; });
  }

  /** What was done lately, now that this is waiting, and perhaps with one more change. */
  #heard(waiting: readonly Waiting[], more?: Omit<Lately, "heard">): readonly Lately[] {
    const { music, lately, you } = this.#known, { at, running } = this.#place();
    if (!music) return lately;
    const bar = barAt(music, at);
    return heard(lately, waiting, you, running, startOf(music, bar + 1) - startOf(music, bar), more);
  }

  /** Nobody says any more where it is and what's heard. */
  #noPlace() {
    this.#lufs = undefined;
    this.#levels = this.#moving = this.#movers = this.#waits = {};
    this.#swings.clear();
    this.#readings = {};
    if (this.#held.waits([])) this.#tell({});
    this.#endWaits();
  }
  /** Said by itself: the song itself already has what's coming, so nothing else changes when it does. */
  #endWaits() {
    const next = this.next("song", "end"), endWaits = next && { ...(typeof next.to === "number" && { at: next.to }) };
    if (!!endWaits !== !!this.#known.endWaits || endWaits?.at !== this.#known.endWaits?.at) this.#tell({ endWaits });
  }
  #watchPlace() {
    const line = this.#connect.place({
      opened: (secret) => line.send(JSON.stringify({ is: "hello", version: VERSION, secret, window: this.#hello!.window } satisfies HelloAgain)),
      heard: (text) => {
        const m = JSON.parse(text) as Droppable, { playing, turn } = this.#known.playback;
        if (this.#places !== line || m.is !== "place") return;
        stir();
        this.#levels = m.levels; // whatever its turn: the last one after a pause can come before `playback` does
        this.#lufs = m.loud;
        this.#moving = m.moving;
        this.#movers = m.movers;
        this.#waits = m.waits ?? {};
        if (m.swings) this.#swung(m.swings); // without the field it all stays as it's drawn
        if (m.readings) this.#readings = m.readings; // the same here
        if (this.#held.waits(stillHeard(m, (id) => !!this.#held.is(id, "cable")))) this.#tell({});
        this.#endWaits();
        if (m.turn === turn) {
          if (playing) this.#at(m.place, true);
          // While the song stands still only `playback` says where it is, but a hand can move the tempo.
          else this.#from = { ...this.#from, place: { ...this.#from.place, tempo: m.place.tempo } };
        }
        this.#over(m);
      },
      closed: () => {
        if (this.#places !== line) return;
        this.#places = undefined;
        this.#noPlace();
        this.#later(SLOWEST, () => { if (this.#ready && !this.#places) this.#watchPlace(); }); // meanwhile the place goes on by itself
      },
    });
    this.#places = line;
  }

  // Where the song is.

  #at(place: Playing, on = false) {
    const now = this.#clock.now(), time = this.#known.music?.time;
    let off = 0;
    if (on && time) {
      const was = this.#place(), ahead = was.running - place.running, apart = Math.abs(place.tempo ? (ahead * 60) / place.tempo : time.seconds((place.at + ahead) * TICKS_PER_QUARTER) - time.seconds(place.at * TICKS_PER_QUARTER));
      // It slides there, so the playhead never jerks. Not when the song went elsewhere, or back, between the two.
      if (apart < JUMP && Math.abs(was.at - place.at - ahead) < 0.01) off = ahead;
    }
    this.#from = { place, since: now, off };
  }

  #place(): Playing {
    const { place, since, off } = this.#from, { playback, music } = this.#known;
    if (!playback.playing || !music) return place;
    const gone = this.#clock.now() - since, here = this.#after(place, gone / 1000, music.time), more = off * Math.max(0, 1 - gone / CATCH_UP), running = here.running + more, { back } = here;
    return back && running >= back.running ? { at: back.at + running - back.running, running, ...(here.tempo && { tempo: here.tempo }) } : { ...here, at: here.at + more, running };
  }

  /** Where it is so many seconds after `place`. It goes back when it's time, also a few times if dawai says nothing for long. */
  #after(place: Playing, seconds: number, time: Music["time"]): Playing {
    const { tempo } = place, at = (beat: number) => (tempo ? (beat * 60) / tempo : time.seconds(beat * TICKS_PER_QUARTER)), { now } = this.#known.loop ?? {};
    for (let { at: from, running, back } = place; ;) {
      const end = back && from + back.running - running, left = end === undefined ? Infinity : at(end) - at(from);
      if (!back || seconds < left) {
        const to = tempo ? from + (seconds * tempo) / 60 : time.ticksAtSeconds(at(from) + seconds) / TICKS_PER_QUARTER;
        return { at: to, running: running + to - from, ...(back && { back }), ...(tempo && { tempo }) };
      }
      seconds -= left;
      from = back.at;
      running = back.running;
      back = now?.on && now.from === from && now.to > from ? { at: from, running: running + now.to - from } : undefined;
    }
  }

  /** With what this one says that's new. If the loop went off because the song went elsewhere, that isn't something someone did. */
  #looped({ now }: Looping): readonly Looped[] {
    const { loop, looped } = this.#known, was = loop?.now, on = !!now?.on, others = on && !!was?.on && (was.from !== now!.from || was.to !== now!.to), who = others ? now!.by : now?.switched_by;
    if (!now || !who || (on === !!was?.on && !others)) return looped;
    return [{ id: (looped[0]?.id ?? 0) + 1, who, on, from: now.from, to: now.to, after: this.#number }, ...looped].slice(0, KEPT);
  }

  /** Newest first. What this window knows already keeps its names: a track can be renamed since, and a node can be gone. */
  #turnedOn(all: readonly TurnedOn[]): readonly TurnedBackOn[] {
    const known = new Map(this.#known.turnedOn.map((t) => [t.id, t]));
    const name = ({ set, field }: { set: Id; field: string }) => (this.#held.is(set, "node") ? this.named(set, field.slice("set.".length)) : "a setting");
    return all.map((t): TurnedBackOn => known.get(t.id) ?? {
      id: t.id, who: t.by, after: t.after, ...(t.track && { track: this.#held.is(t.track, "track")?.name ?? "a track" }),
      ended: t.ended.map((e) => ({ by: e.by, name: name(e), ...(e.was === "player" && { player: true }) })), left: t.left.map((l) => ({ by: l.by, name: name(l) })),
      ...((t.more_ended || t.more_left) && { more: { ramps: t.more_ended?.ramps ?? 0, players: t.more_ended?.players ?? 0, left: t.more_left ?? 0 } }),
    }).reverse();
  }

  #forget() {
    this.#gone = [];
    this.#clipsGone = [];
    this.#boxesGone = [];
    this.#moment.clear();
    this.#kept.clear();
  }
  /** What was soloed goes only once dawai no longer has it as soloed: it keeps it there for as long as it's heard. */
  #soloWent(solo: Known["solo"], waiting: readonly Waiting[]): { lostSolo?: Known["lostSolo"] } {
    const still = new Set(solo?.tracks.map((s) => s.track as string));
    const lost = (this.#known.solo?.tracks ?? []).flatMap(({ track }) => {
      const kept = this.#kept.get(track);
      return kept && !still.has(track) && !waiting.some((w) => w.number === kept.number) && !this.#held.get(track as Id) ? [{ id: track as string, ...kept }] : [];
    });
    return lost.length ? { lostSolo: { tracks: lost.map(({ id, name }) => ({ id, name })), number: lost[0]!.number } } : {};
  }

  /** The kept tracks and clips whose removal still waits, or is being cancelled by this window: the change that brings one back comes
   *  before that's answered, so it never blinks. When someone else takes it back, the list comes first and then the change,
   *  so one that's off the list stays a moment. One that's back in the song isn't shown: the song wins. */
  #going(waiting: readonly Waiting[], moved: readonly Moved[]): { going?: Known["going"]; goingClips?: Known["goingClips"]; goingBoxes?: Known["goingBoxes"] } {
    if (![this.#gone, this.#known.going, this.#clipsGone, this.#known.goingClips, this.#boxesGone, this.#known.goingBoxes].some((all) => all.length)) return {};
    const cancels = new Set(this.#plain.flatMap((p) => (p.plain!.is === "cancel" ? [(p.plain as { number: number }).number] : [])));
    const listed = new Map(waiting.map((w) => [w.number, w]));
    for (const { number } of [...this.#gone, ...this.#clipsGone, ...this.#boxesGone]) {
      if (listed.has(number) || cancels.has(number) || this.#moment.has(number)) continue;
      this.#moment.set(number, false);
      this.#later(MOMENT, () => { this.#moment.set(number, true); this.#tell({}); });
    }
    const stays = (g: { number: number }) => listed.has(g.number) || cancels.has(g.number) || !this.#moment.get(g.number);
    this.#gone = this.#gone.filter(stays);
    this.#clipsGone = this.#clipsGone.filter(stays);
    this.#boxesGone = this.#boxesGone.filter(stays);
    for (const g of [...this.#clipsGone, ...this.#boxesGone]) g.asked = listed.get(g.number) ?? g.asked;
    const boxes = stillGoing(this.#boxesGone, this.#held);
    const sameBoxes = boxes.length === this.#known.goingBoxes.length && boxes.every((g, i) => g === this.#known.goingBoxes[i]);
    const clips = this.#clipsGone.filter((g) => !this.#held.get(g.id as Id)); // the song wins
    const sameClips = clips.length === this.#known.goingClips.length && clips.every((g, i) => g === this.#known.goingClips[i]);
    const tracks = this.#gone.length ? this.#held.all("track").filter((t) => t.id !== "main").sort(byOrder) : [];
    const going = this.#gone.filter((g) => !this.#held.get(g.track.id as Id)).sort((a, b) => a.order - b.order).map((g) => {
      const before = tracks.find((t) => t.order > g.order)?.id, was = this.#known.going.find((o) => o.number === g.number && o.track.id === g.track.id), asked = listed.get(g.number) ?? g.asked;
      // A hand can still move it, in this window or in another, which dawai says by `moved`.
      const is = g.strip && this.#shown ? this.#shown.turned(this.#held.over(g.strip)) : g.track;
      // Where a hand has it, what shows is what's heard, so it can be turned whatever had it before.
      const has = (field: string) => moved.some((m) => m.set === g.strip?.id && m.field === field);
      const levelStill = g.track.levelStill && !has("set.level") ? (true as const) : undefined, panStill = g.track.panStill && !has("set.pan") ? (true as const) : undefined;
      g.asked = asked;
      // Nor does automation move it then.
      const { levelStill: _, panStill: __, levelBy, panBy, ...track } = g.track;
      const by = { ...(levelBy && !(levelBy === "automation" && has("set.level")) && { levelBy }), ...(panBy && !(panBy === "automation" && has("set.pan")) && { panBy }) };
      const same = was && was.before === before && was.asked === asked && was.track.level === is.level && was.track.pan === is.pan && was.track.levelStill === levelStill && was.track.panStill === panStill && was.track.levelBy === by.levelBy && was.track.panBy === by.panBy;
      return same ? was : { ...g, track: { ...track, ...by, level: is.level, levelText: is.levelText, pan: is.pan, panText: is.panText, ...(levelStill && { levelStill }), ...(panStill && { panStill }) }, ...(before && { before }) };
    });
    const same = going.length === this.#known.going.length && going.every((g, i) => g === this.#known.going[i]);
    return { ...(!same && { going }), ...(!sameClips && { goingClips: clips }), ...(!sameBoxes && { goingBoxes: boxes }) };
  }

  #tell(what: Partial<Known>) {
    if (what.playback?.playing && !this.#known.playback.playing) { this.#highest.clear(); what = { ...what, peaks: {} }; }
    this.#shown?.lacks(what.notLoaded ?? this.#known.notLoaded);
    this.#shown?.fails(what.failed ?? this.#known.failed);
    const music = "music" in what ? undefined : this.#shown && this.#known.state !== "other" && (this.#ready || this.#known.music) ? this.#shown.music(new Set(onTheirWay(what.waiting ?? this.#known.waiting).flatMap((w) => w.makes ?? []))) : undefined, now = { ...this.#known, ...what, ...this.#going(what.waiting ?? this.#known.waiting, what.moved ?? this.#known.moved), music };
    if (music && this.#known.music && music.time !== this.#known.music.time) this.#from = { place: this.#place(), since: this.#clock.now(), off: 0 }; // from here on it goes by the new tempo
    if ((Object.keys(now) as (keyof Known)[]).every((k) => now[k] === this.#known[k])) return;
    this.#known = now;
    this.#watching.forEach((look) => look());
  }
}

/** The settings, how far cables move one, the song's tempos, and how far a macro moves the tempo, that are as they were until an edit
 *  lands. A box's switches and choices too, Mute among them. Whether a box is on, and where a send is taken, show what the song has. */
const stillHeard = ({ moving, movers, waits = {} }: PlaceNow, isCable: (id: Id) => boolean): Heard[] => [
  ...Object.entries(movers).flatMap(([node, all]) => Object.entries(all).flatMap(([setting, by]) => {
    const now = moving[node]?.[setting];
    return by.does === "waits" && now !== undefined ? [{ set: node as Id, field: isCable(node as Id) ? setting : `set.${setting}`, now }] : [];
  })),
  ...Object.entries(waits).flatMap(([node, all]) => Object.entries(all).flatMap(([field, { is }]) => (is !== null && (field.startsWith("set.") || field === "bpm" || field === "tempo") ? [{ set: node as Id, field, now: is }] : []))),
  // The song's end, where "none" is an answer too.
  ...(waits.song?.end ? [{ set: "song" as const, field: "end", now: waits.song.end.is ?? undefined }] : []),
];

/** The request for these steps. */
function asked({ steps, group, again, turn }: Pending, ask: number): Ask {
  if (!turn) return { is: "edit", ask, steps: steps!, ...(group && again ? { group, again } : group ? { group } : {}) };
  const all = steps as Turn[], which = { ask, group: group! };
  if (turn === "back") return { is: "let_go", ...which, all: all.map(({ set, field }) => ({ set, field })), back: true };
  return turn === "on" ? { is: "turn", ...which, all } : { is: "let_go", ...which, all };
}
/** When the connection breaks, dawai lets go for a hand, with the last value that got there. */
const notMade = ({ turn }: Pending) => (turn ? "unknown" : "not made");

