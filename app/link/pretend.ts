// Stands in for dawai, in tests and the gallery only. It says what it's told to, in the order it's told, and knows no music: an
// edit is done as it was asked, without looking whether it may be.
import type { Connect, Hears, Line } from "./dawai.ts";
import type {
  Recorded,
  Recording,
  Trouble,
  AboutFile,
  AskOfFolders,
  Asks,
  HelloFolders,
  HelloSound,
  HelloRack,
  OfFolders,
  OnScreen,
  PickedFolder,
  SoundInFolder,
  SongInFolder,
  Ask,
  Busy,
  Chose,
  Does,
  PlayerNow,
  Stopped,
  NotLoaded,
  Taken,
  TurnedOn,
  Beside,
  Exporting,
  Failed,
  Fault,
  Found,
  FoundKind,
  FromDawai,
  TempoTaken,
  FindingPush,
  Measuring,
  FromWindow,
  HelloAgain,
  HelloFile,
  Looping,
  Louder,
  MadeUp,
  NextBar,
  NodeInfo,
  NoteTool,
  Older,
  Place,
  PlaceNow,
  Playback,
  PlayMarker,
  Refused,
  Solo,
  Someone,
  Step,
  WhatItDid,
  WindowHello,
  Whole,
  Silent,
 Racks, SavedRack, SavedWithout, Version, VersionsNow, InFolder, AtVersion, Why } from "./messages.ts";
import type { Edit, Fact, Id, Kind, Thing } from "./records.ts";
import { NOTE_TOOLS, SOUNDS } from "./songs.ts";

/** What it gives for agents to read. */
export const INSTRUCTIONS = "# Making music in dawai\n\nLook first.\n";
/** What's asked of racks by an action. */
const RACKS = ["group", "ungroup", "switch_rack", "add_macro", "take_out_rack", "move_rack", "copy_rack"];
// Order doesn't matter in the lists of names here: put a new one before the first that follows it in the alphabet, not at the
// end, where two changes clash.
const TAKES = [
  "loop",
  "edit",
  "record",
  "make_sample",
  "turn",
  "undo",
  "bin_songs",
  "cancel",
  "stop_agents",
  "play",
  "play_marker",
  "pause",
  "jump",
  "save",
  "save_as",
  "address",
  "new_key",
  "launch",
  "stop",
  "back",
  "solo",
  "unsolo",
  "give_back",
  "ramp",
  "set_push",
  "stop_ramp",
  "stop_save_as",
  "restart",
  "start",
  "turn_tempo",
  "let_go_tempo",
  "give_tempo_back",
  "try_note",
  "try_sound",
  "let_go_note",
  "volume",
  "songs",
  "open_song",
  "new_song",
  "songs_anywhere",
  "songs_in_folders",
  "export",
  "cancel_export",
  "show_export",
  "measure",
  "cancel_measure",
  "find",
  "older",
  "would_keep",
  "keep",
  "keep_notes",
  "file",
  "folders",
  "folder_rows",
  "racks",
  "change_racks",
  "chosen",
  "here",
  "your_name",
  "swings",
  "readings",
];
const LETTERS: Partial<Record<Kind, string>> = { note: "x", clip: "c", track: "t", node: "n", cable: "w", tempo: "b", signature: "g", section: "s" };

/** What a song holds, in the stand-in. `changed`: it has work that's in no version. `cannot`: why one of them can't be opened. */
export interface Held { sounds?: { name: string; length: number; missing?: true }[]; of?: Record<number, { name: string; length: number; missing?: true }[]>; versions?: Version[]; why?: Why; wrong?: string; fix?: string; changed?: boolean; cannot?: Record<number, "not_there" | "newer" | "damaged" | "failed"> }

export class Pretend {
  readonly heard: FromWindow[] = []; // on the first connection
  here = 0; // how often it was told that the person is there, which needs no answer
  readonly chosen: Chose[] = []; // what the person has chosen, which needs no answer
  watched: readonly string[] = []; // the devices the window has in sight, which needs no answer
  readonly again: HelloAgain[] = []; // on the second
  song: Map<string, Thing>;
  version = 1;
  run = "run 1";
  takes = TAKES;
  yourName = "Ana";
  /** The song's versions, newest first, and the one that's open. It knows no music: whether that one is `changed` is as it was set. */
  versions: Version[] = [];
  versionOn?: VersionsNow["on"];
  /** Why the name can't be written, if it can't. */
  nameUnwritten: string | undefined;
  /** It can't be reached. */
  down = false;
  secret = "secret";
  /** The dawai it is, if `run` alone doesn't say: it stays when another song is opened. */
  started: string | undefined;
  openedBy: string | undefined;
  before: string | undefined;
  notes: string[] = [];
  /** The other songs there are. */
  others = ["Night bus", "Rain 2"];
  /** What the folder is called that a song is in, by its name. One that isn't here is in "dawai", the songs folder. */
  readonly albums = new Map<string, string>();
  /** What's inside songs, by their names. `sounds`: the song's as it is, and `of` those of its versions, where they differ. `why`:
   *  its sounds can't be read, and then `wrong` is said. A song that isn't here is empty. */
  insides = new Map<string, Held>();
  /** Asked about what's in a song, it waits to be told to answer. */
  holdsInside = false;
  #heldInside: (() => void)[] = [];
  answerInside() { this.holdsInside = false; for (const answer of this.#heldInside.splice(0)) answer(); }
  /** A sound in a song has a number of its own, the same in all of its versions. */
  readonly #recordings: string[] = [];
  insideNumber(song: string, name: string) { const key = `${song}\n${name}`, at = this.#recordings.indexOf(key); return 10001 + (at < 0 ? this.#recordings.push(key) - 1 : at); }
  #inside(m: Extract<AskOfFolders, { is: "inside" }>) {
    const name = this.#numbered[m.song - 1], held = name === undefined ? undefined : (this.insides.get(name) ?? {});
    const answer = () => {
      if (!held) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That song can't be found.", why: "not_there" });
      const versions = name === this.called ? this.versions : (held.versions ?? []);
      if (held.why) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: held.wrong!, ...(held.fix && { fix: held.fix }), why: held.why, ...(versions.length && m.version === undefined && { versions }) });
      const all = (m.version === undefined ? held.sounds : (held.of?.[m.version] ?? held.sounds)) ?? [], from = m.from ?? 0;
      this.sayOfFolders({ is: "inside", ask: m.ask, sounds: all.slice(from, from + 200).map((s) => ({ sound: this.insideNumber(name!, s.name), ...s })), all: all.length, versions: m.version === undefined ? versions : [] });
    };
    if (this.holdsInside) this.#heldInside.push(answer);
    else answer();
  }
  /** The songs that can't be found where they were. */
  readonly missing = new Set<string>();
  /** The folders that were picked for songs, the first one's number 1. */
  saveFolders = ["dawai"];
  /** The folder that a new song was last made in, by its number. */
  savedIn = 1;
  /** How many of its songs are among the last ones, the open one with them. */
  newest = 10;
  /** Every song's number is its place here: the same for as long as it runs. */
  readonly #numbered: string[] = [];
  songNumber(name: string) { const at = this.#numbered.indexOf(name); return (at < 0 ? this.#numbered.push(name) : at + 1); }
  folderOf(name: string) { return this.albums.get(name) ?? "dawai"; }
  /** What the Mac's dialog does next for a song to open, and for a folder for songs. Nothing: it's cancelled. */
  chooses: { song?: { name: string; in?: string } | { wrong: string; fix?: string }; folder?: { name: string } | { wrong: string; fix?: string } } = {};
  pickSong() {
    const c = this.chooses.song;
    if (!c || "wrong" in c) return c ?? {};
    if (c.in) this.albums.set(c.name, c.in);
    this.missing.delete(c.name);
    return { song: this.songNumber(c.name), name: c.name };
  }
  pickSaveFolder() {
    const c = this.chooses.folder;
    return !c || "wrong" in c ? (c ?? {}) : { folder: this.saveFolders.push(c.name), name: c.name };
  }
  /** "Save as" copies recordings: this far, from 0 to 1, and then it waits for `savedAs` or to be stopped. */
  copying: number | undefined;
  /** The recordings that the next "Save as" can't bring along. */
  leftOut: string[] = [];
  #savingAs: Extract<Ask, { is: "save_as" }> | undefined;
  /** More of the recordings are copied. */
  copied(done: number) { this.say({ is: "saving_as", done }); }
  /** The one that's copying is through: the song goes on under its new name, in its new folder. */
  savedAs() {
    const m = this.#savingAs!;
    this.#savingAs = undefined;
    const folder = m.at && "save_in" in m.at ? this.saveFolders[m.at.save_in - 1]! : this.saveFolders[this.savedIn - 1]!;
    this.goesOn("p1", m.name, folder);
    if (this.saving.saving === "failing") this.say({ is: "saving", saving: (this.saving = { saving: "yes" }) }); // the new one can be saved
    const answer = { is: "answer" as const, ask: m.ask, ...(this.leftOut.length && { left_out: this.leftOut }) };
    this.#sent.push(answer);
    this.say(answer);
  }
  /** A "Save as" that `by` asked for is through, and this window didn't ask. */
  goesOn(by: string, name: string, folder = this.folderOf(this.called)) {
    const was = this.called, from = this.folderOf(was), before = { song: this.songNumber(was), name: was };
    this.albums.set(name, folder);
    this.others.push(was);
    this.by(by, { set: "song", field: "name", now: name } as Step);
    this.say({ is: "song_number", song_number: this.songNumber(name) });
    if (folder !== from) this.say({ is: "song_in", song_in: folder });
    this.say({ is: "saved_as", by, name, before, ...(this.leftOut.length && { left_out: this.leftOut }) });
  }
  /** `by` opens a version: the song changes as `steps` say, and this window, which didn't ask, is told. With `lands` it waits
   *  for that bar. */
  opensVersion(by: string, opened: { version: number; name?: string; made_version?: number }, steps: readonly Step[], lands?: Place) {
    const change = Object.assign(this.#edit(by, steps, {}), { title: `opened ${opened.name === undefined ? `Version ${opened.version}` : `“${opened.name}”`}` });
    if (lands) this.say({ is: "waiting", waiting: (this.waiting = [...this.waiting, { number: change.edit, who: by, title: change.title, tracks: this.about, cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
    this.say({ is: "change", change, tracks: this.about });
    this.say({ is: "version_opened", change: change.edit, by, ...opened });
  }
  /** In the address for agents. */
  key = "k3y-nobody-sees";
  /** The old one was damaged. */
  newKey = false;
  /** When the person last made a new one. */
  made: number | undefined;
  /** What the window finds it to be, if that's another one. */
  told: string | undefined;
  /** How many more connections break after `hello`, before the song. */
  breaks = 0;
  /** So many milliseconds until each answer. Without it, it's there before the window has even finished asking. */
  delay = 0;
  /** What the window sends goes missing. */
  deaf = false;
  /** After a break it can't say any more what became of a request. */
  forgets = false;
  /** Nothing is answered until `answer` is called. */
  holding = false;
  /** Said to the next request that comes to its answer, instead of doing it. */
  refusal: Pick<Refused, "wrong" | "fix" | "field" | "why" | "id" | "causes" | "causes_in_all" | "needs_place" | "moment" | "before"> | undefined;
  /** What it adds to its answer to `would_keep` and `keep`, such as what was kept. */
  keeping: ((m: Ask) => object) | undefined;
  /** What it answers `stop_agents` with. It ends nothing by itself. */
  stopping: Stopped = { cancelled: 0, ramps: 0, players: 0, stays: [] };
  /** Why nobody hears a note that's tried, if so. */
  unheard: Silent | undefined;
  /** After a fault: what it says once it's silenced. */
  quiet: Fault | undefined;
  number = 500;
  playback: Playback = { playing: false, turn: 1, place: { at: 0, running: 0 }, unheard: false };
  people: Someone[] = [{ id: "p1", name: "Anna", person: true }, { id: "a2", name: "Moss", person: false, is: "here" }];
  waiting: Whole["waiting"] = [];
  plays: Whole["plays"] = [];
  loop: Looping = {};
  playMarker: PlayMarker = { at: 0 };
  bars: NextBar[] | undefined;
  /** Also the soloed tracks that have been removed, which don't count until they're back. */
  soloed: Solo["tracks"] = [];
  #soloTold = JSON.stringify({ tracks: [], unheard: [] } satisfies Solo);
  exports: Exporting[] = [];
  /** The names of the folders that were picked for exports, the first one's number 1. */
  exportFolders: string[] = [];
  /** What the dialog for exports does next: a folder of this name is chosen, or it's refused, or cancelled. */
  dialog: { name: string } | { wrong: string; fix?: string } | { name?: never; wrong?: never } = { name: "Bounces" };
  pickExports() {
    const d = this.dialog;
    return "name" in d && d.name !== undefined ? { folder: this.exportFolders.push(d.name), name: d.name } : (d as { wrong?: string; fix?: string });
  }
  measured: Measuring | FindingPush | null = null;
  louder: Louder | null = null;
  /** The racks that are saved for every song. */
  savedRacks: Racks | null = null;
  /** What the next one that's saved is saved without. */
  savedWithout: SavedWithout[] = [];
  #removedRacks: SavedRack[] = [];
  /** By the number of each that was replaced: who has its name now, and what that one was called. */
  #replaced = new Map<number, { saved: number; was: string }>();
  saving: Whole["saving"] = { saving: "never" };
  troubles: Trouble[] = [];
  busy: Busy | null = null;
  volume: NonNullable<Whole["volume"]> = { db: -24 };
  next: Whole["next"] = {};
  /** What a hand holds. As it knows no curves, only for as long as that's on it. */
  moved: Whole["moved"] = [];
  taken: Whole["taken"] = [];
  recording: Whole["recording"] = null;
  /** What the answer to `record` off says: a test says what was recorded, and by which change. */
  wrote: { recorded: Recorded[]; number?: number } | undefined;
  players: PlayerNow[] = [];
  failed: Failed[] = []; // the nodes that failed and are off
  notLoaded: NotLoaded[] = []; // the samples that can't be heard. Say a new list as `not_loaded`
  tempoTaken: TempoTaken | null = null;
  turnedOn: TurnedOn[] = [];
  beside: Beside[] = [];
  happened: Whole["happened"]; // what it says of the changes before. Only what a test gives it
  gone: Whole["gone"]; // and of the tracks that are gone, the same
  older: Older = { happened: [], gone: {}, beside: [] }; // every line that `older` can give, oldest first. Only what a test gives it
  noteTools: readonly NoteTool[] = NOTE_TOOLS;
  sounds = SOUNDS;
  #nodes: readonly NodeInfo[];
  #all: Hears | undefined;
  #place: Hears | undefined;
  #waits: Ask[] = [];
  #ids = 9000;
  readonly #past: Edit[] = [];
  #sent: (Whole["answers"][number])[] = []; // the last answers
  #until = 0;

  constructor(song: readonly Thing[], nodes: readonly NodeInfo[]) {
    this.song = new Map(song.map((x) => [x.id, x]));
    this.#nodes = nodes;
  }

  connect: Connect = {
    all: (to) => this.#line(to, (m) => this.#hear(m as FromWindow), (now) => { this.#all = now; }),
    place: (to) => this.#line(to, (m) => { this.again.push(m as HelloAgain); }, (now) => { this.#place = now; }),
    file: (to) => {
      const it: Pretend["files"][number] = { open: true, pieces: [] }, end = () => { if (!it.open) return; it.open = false; queueMicrotask(() => to.closed()); };
      const size = () => it.pieces.reduce((n, p) => n + p.byteLength, 0), says = (...all: AboutFile[]) => { for (const m of all) if (it.open) to.heard(JSON.stringify(m)); };
      const reads = () => {
        if (size() !== it.hello!.file.bytes || this.keepsFiles) return;
        const file = "pretend.wav", name = it.hello!.file.name.replace(/\.\w+$/, "");
        this.#named = name;
        says(this.aboutFile ?? { is: "read", file, name });
      };
      this.files.push(it);
      queueMicrotask(() => { if (this.down) end(); else if (it.open) to.opened(this.secret); });
      return { close: end, send: (what) => {
        if (!it.open) return;
        if (typeof what !== "string") { it.pieces.push(what); says({ is: "took", bytes: size() }); return reads(); }
        it.hello = JSON.parse(what) as HelloFile;
        const there = JSON.parse(what) as HelloFile | HelloSound | HelloRack;
        if ("saved" in there) return this.#bringsRack(it, there, says, end);
        if ("sound" in there) { this.files.splice(this.files.indexOf(it), 1); return this.#bringsSound(there, says, end); }
        if (this.files.some((f) => f !== it && f.open && f.hello)) { says({ is: "no", version: this.version, why: "busy", wrong: "Another file from this window is still coming in", fix: "Wait for it, and then try again" }); return end(); }
        says({ is: "ready" });
        reads();
      } };
    },
    folders: (to) => this.folders(to),
  };
  /** The saved racks that windows asked for. */
  readonly broughtRacks: HelloRack[] = [];
  /** The sounds from folders that windows asked for. */
  readonly broughtSounds: HelloSound[] = [];
  #bringsRack(it: Pretend["files"][number], hello: HelloRack, says: (...all: AboutFile[]) => void, end: () => void) {
    this.files.splice(this.files.indexOf(it), 1);
    this.broughtRacks.push(hello);
    if (this.aboutFile) { says(this.aboutFile); return end(); }
    if (!this.keepsFiles) says({ is: "read", saved: hello.saved, name: "Rack" } as unknown as AboutFile);
  }
  #bringsSound(hello: HelloSound, says: (...all: AboutFile[]) => void, end: () => void) {
    this.broughtSounds.push(hello);
    this.#named = this.inFolders.find((s) => s.sound === hello.sound)?.name.replace(/\.[^.]*$/, "") ?? this.#recordings[hello.sound - 10001]?.split("\n")[1] ?? "Sound";
    if (this.aboutFile) { says(this.aboutFile); if (this.aboutFile.is !== "read") end(); return; }
    says({ is: "ready", bytes: 100 });
    if (!this.keepsFiles) says({ is: "took", bytes: 100 }, { is: "read", file: `${hello.sound}.wav`, name: this.#named });
  }
  /** The folders that were picked, with what's in each: an example of its messages, and no disk. Opening one reads it at once. */
  picked: PickedFolder[] = [];
  /** What's in them, in the order it's shown. */
  inFolders: SoundInFolder[] = [];
  /** The songs in them, in the order they're shown. A window is told of them and of the songs folder only if it asks. */
  songsInFolders: SongInFolder[] = [];
  #songsShown = false;
  #songsNamed = 0;
  /** For a folder in them that lies in another: that one, by the inner one's number. The others are right in a picked one. */
  folderIn: Record<number, { id: number; name: string }> = {};
  /** Why a song can't go into the Bin, by its name. */
  binCant?: Record<string, { wrong: string; fix?: string; why?: Why }>;
  readonly heardOfFolders: (HelloFolders | AskOfFolders | OnScreen)[] = [];
  #ofFolders: Hears | undefined;
  /** The connection for folders. */
  folders(to: Hears): Line { return this.#line(to, (m) => this.#hearOfFolders(m as HelloFolders | AskOfFolders | OnScreen), (now) => { this.#ofFolders = now; }); }
  sayOfFolders(...all: OfFolders[]) { for (const m of all) this.#ofFolders?.heard(JSON.stringify(m)); }
  /** How the folders are now. */
  picks(picked: PickedFolder[]) {
    this.picked = picked;
    const folders = this.#songsShown ? picked : picked.filter((f) => !f.own).map(({ songs: _, ...f }) => f);
    this.sayOfFolders({ is: "folders", folders, ...(this.#songsShown && this.#songsNamed && { named: this.#songsNamed }) });
  }
  #hearOfFolders(m: HelloFolders | AskOfFolders | OnScreen) {
    this.heardOfFolders.push(m);
    if (m.is === "hello") {
      this.#songsShown = !!m.songs;
      return this.picks(this.picked);
    }
    if (m.is === "on_screen") return;
    if (m.is === "inside") return this.#inside(m);
    if (m.is === "find_songs") {
      const words = (m.for ?? "").toLowerCase().split(/\s+/), read = this.picked.filter((f) => f.sounds !== undefined).map((f) => f.folder);
      const all = this.songsInFolders.filter((s) => read.includes(s.folder) && words.every((w) => `${s.name} ${s.in?.name ?? ""}`.toLowerCase().includes(w)));
      return this.sayOfFolders({ is: "songs_found", ask: m.ask, songs: all.slice(0, 200), all: all.length, not_read: this.picked.filter((f) => f.how === "not_read").length });
    }
    if (m.is === "rename_song") {
      const it = this.songsInFolders.find((s) => s.song === m.song);
      if (!it) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That song can't be found.", why: "not_there" });
      if (m.song === this.songNumber(this.called)) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That song is open", why: "open" });
      if (this.songsInFolders.some((s) => s !== it && s.folder === it.folder && s.in?.id === it.in?.id && s.name.toLowerCase() === m.name.toLowerCase())) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: `There's already a song called “${m.name}”.`, field: "name" });
      this.#numbered[m.song - 1] = m.name;
      this.songsInFolders = this.songsInFolders.map((s) => (s === it ? { ...s, name: m.name } : s));
      this.sayOfFolders({ is: "answer", ask: m.ask });
      this.#songsNamed++;
      return this.picks(this.picked);
    }
    if (m.is === "show_song" || m.is === "bin_song") {
      const it = this.songsInFolders.find((s) => s.song === m.song), open = m.song === this.songNumber(this.called);
      const why = m.is === "bin_song" ? this.binCant?.[this.#numbered[m.song - 1]!] : undefined;
      if (why) return this.sayOfFolders({ is: "refused", ask: m.ask, ...why });
      if (!it && !open) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That song can't be found.", why: "not_there" });
      if (m.is === "bin_song" && open) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That song is open", why: "open" });
      this.sayOfFolders({ is: "answer", ask: m.ask });
      if (m.is === "show_song") return;
      this.songsInFolders = this.songsInFolders.filter((s) => s !== it);
      this.#songsNamed++;
      return this.picks(this.picked.map((f) => (f.folder === it!.folder && f.songs !== undefined ? { ...f, songs: f.songs - 1 } : f)));
    }
    const at = m.folder === undefined ? undefined : this.picked.find((f) => f.folder === m.folder);
    if (m.folder !== undefined && !at) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That folder isn't in the list any more", fix: "Add it again", why: "not_there" });
    if (m.is === "rows") {
      // The folders a sound lies in, the outermost first.
      const way = (s: SoundInFolder | SongInFolder) => { const all = s.in ? [s.in] : []; while (all.length && this.folderIn[all[0]!.id]) all.unshift(this.folderIn[all[0]!.id]!); return all; };
      const its = [...(this.#songsShown ? this.songsInFolders : []), ...this.inFolders].filter((s) => s.folder === m.folder && at!.sounds !== undefined).map((s) => ({ s, way: way(s) }));
      const below = its.flatMap(({ way }) => (m.in === undefined ? [way[0]] : [way[way.findIndex((f) => f.id === m.in) + 1]].filter(() => way.some((f) => f.id === m.in)))).filter((f) => f !== undefined);
      if (m.in !== undefined && !its.some(({ way }) => way.some((f) => f.id === m.in))) return this.sayOfFolders({ is: "refused", ask: m.ask, wrong: "That folder isn't there now", fix: "Look again", why: "not_there" });
      const folders = [...new Map(below.map((f) => [f.id, f])).values()].sort((a, b) => a.name.localeCompare(b.name)).map((f) => {
        const below = its.filter(({ way }) => way.some((w) => w.id === f.id)), songs = below.filter(({ s }) => "song" in s).length;
        return { inner: f.id, name: f.name, sounds: below.length - songs, ...(songs && { songs }) };
      });
      const here = its.filter(({ s }) => s.in?.id === m.in).map(({ s }) => s);
      const all = [...here.filter((s) => "song" in s), ...folders, ...here.filter((s) => "sound" in s)], from = m.from ?? 0;
      return this.sayOfFolders({ is: "rows", ask: m.ask, rows: all.slice(from, from + 200), all: all.length });
    }
    if (m.is === "sounds") {
      const words = (m.for ?? "").toLowerCase().split(/\s+/), asked = at ? [at] : this.picked, read = asked.filter((f) => f.sounds !== undefined).map((f) => f.folder);
      const all = this.inFolders.filter((s) => read.includes(s.folder) && words.every((w) => `${s.name} ${s.in?.name ?? ""}`.toLowerCase().includes(w)));
      const from = m.from ?? 0;
      return this.sayOfFolders({ is: "sounds", ask: m.ask, sounds: all.slice(from, from + 200), all: all.length, not_read: asked.filter((f) => f.how === "not_read").length });
    }
    this.sayOfFolders({ is: "answer", ask: m.ask });
    if (m.is === "remove_folder") return this.picks(this.picked.filter((f) => f !== at));
    this.picks(this.picked.map((f) => (f === at ? this.#readFolder(f) : f)));
  }
  /** A folder once it's been read. */
  #readFolder({ folder, name, own }: PickedFolder): PickedFolder {
    const songs = this.songsInFolders.filter((s) => s.folder === folder).length;
    return { folder, name, how: "read", sounds: this.inFolders.filter((s) => s.folder === folder).length, ...(own && { own }), ...((songs || own) && { songs }) };
  }
  /** The files that windows brought, and those that still come. */
  readonly files: { hello?: HelloFile; open: boolean; pieces: ArrayBuffer[] }[] = [];
  /** What it says once it has a file, if that isn't that it can be used. */
  aboutFile: AboutFile | undefined;
  /** It says nothing once it has all of a file, so that one stays on its way. */
  keepsFiles = false;
  /** What the last file it has said `read` of would be called: one comes at a time. */
  #named = "Sound";
  #line(to: Hears, hear: (m: unknown) => void, set: (to: Hears | undefined) => void): Line {
    queueMicrotask(() => { if (this.down) return to.closed(); set(to); to.opened(this.told ?? this.secret); });
    return { send: (text) => { if (!this.down && !this.deaf) hear(JSON.parse(text as string)); }, close: () => { set(undefined); queueMicrotask(() => to.closed()); } }; // as in a browser, closing it says so too
  }

  say(...all: FromDawai[]) {
    for (const m of all) {
      this.#all?.heard(JSON.stringify(m));
      if (m.is === "change") this.#tellSolo(); // after the change, as dawai does
    }
  }
  /** Who's soloed, and as it knows no cables, every other track can't be heard. */
  get solo(): Solo {
    const tracks = this.soloed.filter((s) => this.#heard(s.track));
    const all = [...new Set([...[...this.song.values()].flatMap((x) => (x.kind === "track" && x.id !== "main" ? [x.id as Id] : [])), ...this.waiting.flatMap((w) => w.tracks)])];
    const unheard = tracks.length ? all.filter((id) => this.#heard(id) && !tracks.some((s) => s.track === id)) : [];
    return { tracks, unheard };
  }
  #tellSolo() {
    const solo = this.solo, says = JSON.stringify(solo);
    if (says !== this.#soloTold) { this.#soloTold = says; this.say({ is: "solo", solo }); }
  }
  /** How often Master has clipped, for the next `place`. */
  clipped = 0;
  /** The mix's loudness, for the next `place`. */
  loud?: number;
  /** On the second connection. */
  place(at: number, running = at, turn = this.playback.turn, levels: PlaceNow["levels"] = {}, moving: PlaceNow["moving"] = {}, movers: PlaceNow["movers"] = {}, waits?: PlaceNow["waits"], swings?: PlaceNow["swings"], readings?: PlaceNow["readings"]) { this.#place?.heard(JSON.stringify({ is: "place", turn, place: { at, running, ...(this.playback.place.tempo !== undefined && { tempo: this.playback.place.tempo }) }, levels, clipped: this.clipped, ...(this.loud !== undefined && { loud: this.loud }), moving, movers, ...(waits && { waits }), ...(swings && { swings }), ...(readings && { readings }) } satisfies PlaceNow)); }

  /** What has the tempo, and what's heard of it. */
  #tempo(taken: TempoTaken | null, heard?: number) {
    const { tempo: _, ...place } = this.playback.place;
    this.playback = { ...this.playback, place: { ...place, ...(heard !== undefined && { tempo: heard }) } };
    if (JSON.stringify(taken) !== JSON.stringify(this.tempoTaken)) this.say({ is: "tempo_taken", tempo_taken: (this.tempoTaken = taken) });
    this.place(place.at, place.running);
  }

  /** Automation was turned back on. */
  turnsOn(what: Omit<TurnedOn, "id" | "after">) {
    const one = { id: this.turnedOn.length + 1, after: this.number, ...what };
    this.turnedOn = [...this.turnedOn, one];
    this.say({ is: "turned_on", turned_on: [one] });
  }

  /** An agent saved a rack to the browser. The line stays with the song, so it's still there after `restart`. */
  savesRack(by: string, saved_rack: string, name?: string) {
    const one = { id: this.beside.length + 1, by, ...(name && { name }), after: this.number, date: Date.now(), saved_rack };
    this.beside = [...this.beside, one];
    this.say({ is: "beside", beside: [one] });
  }

  /** Which nodes failed and are off now. */
  fails(...failed: Id[]) { this.say({ is: "failed", failed: (this.failed = failed.map((node) => this.failed.find((f) => f.node === node) ?? { node, nth: ++this.#failures })) }); }
  #failures = 0;
  /** Which box on Master makes it louder. */
  louderIs(louder: Louder | null) { this.say({ is: "louder", louder: (this.louder = louder) }); }
  /** The list of saved racks is this now. */
  racksSaved(racks: SavedRack[]) { this.say({ is: "racks", racks: (this.savedRacks = { how: "read", racks }) }); }
  /** How the measurement is now. */
  measuring(measured: Measuring | FindingPush | null) { this.say({ is: "measuring", measuring: (this.measured = measured) }); }
  /** How the exports are now. */
  exporting(exports: Exporting[]) { this.say({ is: "exports", exports: (this.exports = exports) }); }

  /** The connection breaks. What it heard before still counts. */
  cut(down = false) {
    this.down = down;
    const [a, b] = [this.#all, this.#place];
    this.#all = this.#place = undefined;
    this.#letsGo();
    a?.closed();
    b?.closed();
  }
  /** The connection for folders breaks. */
  cutFolders() {
    const to = this.#ofFolders;
    this.#ofFolders = undefined;
    to?.closed();
  }
  /** It stopped, and everything with it. */
  restart(song: readonly Thing[]) {
    this.run += "+";
    this.secret += "+";
    this.#past.length = 0;
    this.song = new Map(song.map((x) => [x.id, x]));
    this.#waits = []; this.#sent = []; this.#until = 0; this.moved = []; this.taken = []; this.recording = null; this.players = []; this.turnedOn = [];
    this.cut();
  }

  get called() { return (this.song.get("song") as { name?: string } | undefined)?.name ?? ""; }
  /** How the last song that was opened at a version took it. */
  atVersion: AtVersion | undefined;
  /** Another song in place of this one, with the same things in it but for its name. */
  opens(name: string, by = "You", notes: string[] = [], at?: AtVersion) {
    this.started ??= this.run;
    this.atVersion = at;
    [this.openedBy, this.before, this.notes] = [by, this.called, notes];
    this.others = [...this.others.filter((o) => o !== name), this.called];
    this.playback = { ...this.playback, playing: false };
    this.song.set("song", { ...this.song.get("song")!, name } as Thing);
    this.restart([...this.song.values()]);
  }

  #hear(m: FromWindow) {
    if (m.is === "here") return void this.here++;
    if (m.is === "chosen") return void this.chosen.push(m);
    if (m.is === "watches") return void (this.watched = m.nodes); // it says where cables swing only when `place` is given it
    this.heard.push(m);
    if (m.is === "hello") return this.#greet(m);
    this.#until = m.ask;
    this.#waits.push(m);
    if (this.holding) return;
    if (this.delay) setTimeout(() => { if (!this.holding) this.answer(); }, this.delay); else this.answer();
  }

  /** Only the first connection. */
  #close() { const to = this.#all; this.#all = undefined; to?.closed(); }
  #greet({ back, secret }: WindowHello) {
    if (secret !== this.secret) { this.say({ is: "no", version: this.version, wrong: "That's not the secret", fix: "Look it up again" }); return this.#close(); }
    const known = back?.run === this.run && !this.forgets;
    this.say({ is: "hello", version: this.version, run: this.run, started: this.started ?? this.run, ...(this.openedBy && { opened_by: this.openedBy }), ...(this.before && { before: this.before }), ...(this.notes.length && { notes: this.notes }), ...(this.atVersion && { at_version: this.atVersion }), song: this.songNumber(this.called), window: "w1", you: "p1", takes: this.takes, ...(known && { back: { until: this.#until } }) }, { is: "nodes", nodes: [...this.#nodes], note_tools: [...this.noteTools], sounds: [...this.sounds] });
    if (this.breaks) { this.breaks--; return this.#close(); }
    this.whole(known ? this.#sent.filter((a) => a.ask > back!.answered) : []);
  }
  whole(answers: Whole["answers"] = []) {
    const {
      number,
      playback,
      people,
      waiting,
      plays,
      loop,
      playMarker,
      solo,
      bars,
      saving,
      troubles,
      busy,
      volume,
      next,
      moved,
      taken,
      tempoTaken,
      happened,
      exports,
    } = this;
    this.#soloTold = JSON.stringify(solo);
    this.say({
      is: "whole",
      number,
      recording: this.recording,
      your_name: this.yourName,
      song_in: this.folderOf(this.called),
      song_number: this.songNumber(this.called),
      song: [...this.song.values()],
      people,
      waiting,
      plays,
      loop,
      play_marker: playMarker,
      solo,
      bars,
      playback,
      saving,
      troubles,
      busy,
      volume,
      next,
      moved,
      taken,
      tempo_taken: tempoTaken,
      turned_on: this.turnedOn,
      beside: this.beside,
      players: this.players,
      not_loaded: this.notLoaded,
      failed: this.failed,
      exports,
      louder: this.louder,
      racks: this.savedRacks,
      measuring: this.measured,
      ...(happened && { happened, gone: this.gone }),
      answers,
    });
    if (this.takes.includes("versions")) this.versioned();
  }

  versioned(versions = this.versions, on = this.versionOn) {
    this.say({ is: "versions", versions: (this.versions = versions), ...((this.versionOn = on) && { on }) });
  }

  /** The song as it is becomes a version, unless the open one has it already. */
  #version(name?: string): { version: number; same?: true } {
    if (this.versionOn && !this.versionOn.changed) return { version: this.versionOn.version, same: true };
    const version = 1 + Math.max(0, ...this.versions.map((v) => v.version));
    this.versioned([{ version, ...(name !== undefined && { name }), date: Date.now(), by: "You" }, ...this.versions], { version, changed: false });
    return { version };
  }

  /** The requests that change the song. A drag is one: where a hand is before it lets go is no change yet. */
  get changes() { return this.heard.filter((m) => m.is === "edit" || (m.is === "let_go" && !("back" in m))); }
  /** How many requests have no answer yet. The next step of a drag is asked for within the answer to the last, so at 0 it's over. */
  get unanswered() { return this.#waits.length; }
  /** Answers the oldest requests, or all. */
  answer(many = Infinity) { for (const ask of this.#waits.splice(0, many)) this.#do(ask); }

  #do(m: Ask) {
    const refused = this.refusal, done = (a: Whole["answers"][number]) => { this.#sent.push(a); return a; };
    this.refusal = undefined;
    if (refused) return this.say(done({ is: "refused", ask: m.ask, ...refused }));
    if (m.is === "save" && this.saving.saving === "failing") return this.say(done({ is: "refused", ask: m.ask, wrong: this.saving.why }));
    if (m.is === "new_version") {
      if (this.saving.saving === "failing") return this.say(done({ is: "refused", ask: m.ask, wrong: this.saving.why }));
      const made = this.#version(m.name);
      return this.say(done({ is: "answer", ask: m.ask, ...made }));
    }
    if (m.is === "save_as") {
      const folder = m.at && "save_in" in m.at ? this.saveFolders[m.at.save_in - 1]! : this.saveFolders[this.savedIn - 1]!;
      if ([...this.others, this.called].some((o) => o.toLowerCase() === m.name.toLowerCase() && this.folderOf(o) === folder)) return this.say(done({ is: "refused", ask: m.ask, wrong: `There's already a song called “${m.name}”.`, field: "name" }));
      this.#savingAs = m;
      if (this.copying === undefined) return this.savedAs();
      return this.copied(this.copying);
    }
    if (m.is === "stop_save_as") {
      const was = this.#savingAs;
      this.#savingAs = undefined;
      if (was) this.say(done({ is: "refused", ask: was.ask, wrong: "Stopped" }));
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "name_version") {
      const name = m.name.trim() || undefined; // an empty one takes the name away
      this.versioned(this.versions.map((v) => { const { name: was, ...rest } = v; return v.version !== m.version ? v : { ...rest, ...(name && { name }) }; }));
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "open_version") {
      if (this.saving.saving === "failing") return this.say(done({ is: "refused", ask: m.ask, wrong: this.saving.why }));
      const kept = !this.versionOn || this.versionOn.changed ? this.#version().version : undefined;
      this.versioned(this.versions, { version: m.version, changed: false });
      return this.say(done({ is: "answer", ask: m.ask, change: ++this.number, ...(kept !== undefined && { made_version: kept }) }));
    }
    if (m.is === "songs") return this.say(done({ is: "answer", ask: m.ask, songs: [...this.others, this.called].filter((n) => this.folderOf(n) === this.saveFolders[0] && !this.missing.has(n)).sort().map((name) => ({ name, ...(name === this.called && { open: true as const }) })) }));
    if (m.is === "export") { // it's taken on, and waits until the test says how it goes
      const folder = m.folder === undefined ? undefined : this.exportFolders[m.folder - 1];
      if (m.folder !== undefined && folder === undefined) return this.say(done({ is: "refused", ask: m.ask, wrong: "That folder isn't known any more", fix: "Choose it again", why: "not_there", field: "folder" }));
      const id = 1 + Math.max(0, ...this.exports.map((e) => e.export)), name = m.name ?? this.called;
      this.exporting([...this.exports, { export: id, name: m.stems ? `${name} stems` : `${name}.wav`, by: "p1", ...(m.bars && { bars: m.bars }), ...(folder !== undefined && { folder }), how: "waiting" }]);
      return this.say(done({ is: "answer", ask: m.ask, export: id }));
    }
    if (m.is === "cut") { // it finds no hits: these are two made-up places and the start
      const s = this.song.get(m.sample) as unknown as { frames: number };
      const parts = m.into === "hits" ? 0 : m.into, places = parts ? Array.from({ length: parts }, (_, i) => Math.round((i * s.frames) / parts)) : [0, Math.round(s.frames * 0.3), Math.round(s.frames * 0.7)];
      const old = [...this.song.values()].filter((t) => t.kind === "entry" && t.in === m.sample && t.list === "slices") as Extract<Thing, { kind: "entry" }>[];
      const made = places.filter((at) => !old.some((e) => e.set?.at === at)).map((at): Fact => ({ made: { id: `n${this.#ids++}` as Id, kind: "entry", in: m.sample, list: "slices", set: { at } } as Thing }));
      made.forEach((f) => this.#apply(f));
      const did = [...made, ...old.filter((e) => !places.includes(e.set?.at as number)).flatMap((e) => this.#remove(e.id))];
      const change = this.#log("p1", did, "cut a sample", []);
      this.say({ is: "change", change });
      return this.say(done({ is: "answer", ask: m.ask, number: change.edit, sample: m.sample, ...(this.says && { notes: this.says }) }));
    }
    if (m.is === "make_sample") {
      const id = `a${this.#ids++}` as Id, made = { id, kind: "sample", name: m.bars ? `Sample of bars ${m.bars.first}-${m.bars.last}` : "Once round", file: `${id}.wav`, rate: 48000, frames: 48000, channels: 2 } as Thing;
      this.#apply({ made });
      const change = this.#log("p1", [{ made }], "made a sample", []);
      this.say({ is: "change", change });
      return this.say(done({ is: "answer", ask: m.ask, number: change.edit, sample: id, ...(this.says && { notes: this.says }) }));
    }
    if (m.is === "measure") { // the same
      const number = 1 + (this.measured?.measuring ?? 0);
      if (m.what === "push") this.measuring({ measuring: number, what: "push", aim: (this.song.get("song") as { aim?: number } | undefined)?.aim ?? 0, bars: { first: 1, last: 8 }, after: this.number, how: "waiting" });
      else this.measuring({ measuring: number, what: m.what, bars: { first: 1, last: m.what === "song" ? 8 : 4 }, after: this.number, how: "waiting" });
      return this.say(done({ is: "answer", ask: m.ask, measuring: number }));
    }
    if (m.is === "cancel_measure") {
      const is = this.measured;
      if (is?.measuring !== m.measuring) return this.say(done({ is: "refused", ask: m.ask, wrong: "That measurement isn't there any more", why: "not_there" }));
      const { measuring, bars, after } = is;
      if (is.what === "push" && is.how !== "failed") this.measuring({ measuring, what: "push", aim: is.aim, bars, after, how: "cancelled" });
      else if (is.what !== "push" && (is.how === "waiting" || is.how === "going")) this.measuring({ measuring, what: is.what, bars, after, how: "cancelled" });
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "set_push") {
      const is = this.measured, no = is?.what !== "push" || is.measuring !== m.measuring || is.how !== "found" ? "What was found isn't there any more" : is.after !== this.number ? "The song has changed meanwhile" : undefined;
      if (no || is?.how !== "found" || !this.louder) return this.say(done({ is: "refused", ask: m.ask, wrong: no ?? "There's no limiter on Master", fix: "Try again" }));
      const change = this.#edit("p1", [{ ...this.louder, now: is.found.push }], {});
      done({ is: "answer", ask: m.ask, number: change.edit });
      return this.say({ is: "change", change, answer: { ask: m.ask } });
    }
    if (m.is === "cancel_export") {
      if (!this.exports.some((e) => e.export === m.export)) return this.say(done({ is: "refused", ask: m.ask, wrong: "That export isn't there any more", why: "not_there" }));
      this.exporting(this.exports.map((e) => (e.export === m.export && (e.how === "waiting" || e.how === "going") ? { export: e.export, name: e.name, by: e.by, how: "cancelled" } : e)));
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "save_rack" || m.is === "remove_rack" || m.is === "bring_back_rack") {
      const all = this.savedRacks?.how === "read" ? this.savedRacks.racks : [];
      if (m.is === "save_rack") {
        const own = (this.song.get(m.id) as { name: string }).name, beside = all.find((r) => r.name.toLowerCase() === own.toLowerCase());
        const name = beside ? `${own} 2` : own, saved = 1 + Math.max(0, ...all.map((r) => r.saved));
        const holds = [...this.song.values()].flatMap((t) => (t.kind === "node" && t.rack === m.id ? [t.name ?? this.#nodes.find((n) => n.id === t.is)?.name ?? t.is] : []));
        this.racksSaved([...all, { saved, name, sort: "effect", holds }]);
        return this.say(done({ is: "answer", ask: m.ask, saved, name, ...(beside && { beside: beside.saved }), ...(this.savedWithout.length && { without: this.savedWithout }) }));
      }
      if (m.is === "remove_rack") {
        this.#removedRacks.push(...all.filter((r) => r.saved === m.saved));
        this.racksSaved(all.filter((r) => r.saved !== m.saved));
      } else {
        const by = this.#replaced.get(m.saved);
        this.racksSaved([...all.map((r) => (r.saved === by?.saved ? { ...r, name: by.was } : r)), ...this.#removedRacks.filter((r) => r.saved === m.saved)]);
      }
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "rename_rack" || m.is === "replace_rack") {
      const all = this.savedRacks?.how === "read" ? this.savedRacks.racks : [];
      if (m.is === "rename_rack") {
        const beside = all.find((r) => r.saved !== m.saved && r.name.toLowerCase() === m.name.toLowerCase());
        if (beside) return this.say(done({ is: "refused", ask: m.ask, wrong: `“${beside.name}” is taken already`, fix: "Choose another name", field: "name", beside: beside.saved }));
        this.racksSaved(all.map((r) => (r.saved === m.saved ? { ...r, name: m.name } : r)));
      } else {
        const old = all.find((r) => r.saved === m.beside)!;
        this.#replaced.set(m.beside, { saved: m.saved, was: all.find((r) => r.saved === m.saved)!.name });
        this.#removedRacks.push(old);
        this.racksSaved(all.filter((r) => r !== old).map((r) => (r.saved === m.saved ? { ...r, name: old.name } : r)));
      }
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "record") {
      this.records(m.set === "on" ? { by: "p1", writing: [] } : null);
      return this.say(done({ is: "answer", ask: m.ask, ...(m.set === "off" && { recorded: [], ...this.wrote }) }));
    }
    if (m.is === "your_name") {
      if (this.nameUnwritten) return this.say(done({ is: "refused", ask: m.ask, wrong: this.nameUnwritten }));
      if (m.name.trim() !== this.yourName) this.say({ is: "your_name", your_name: (this.yourName = m.name.trim()) });
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "older") return this.say(done({ is: "answer", ask: m.ask, older: this.#older(m) }));
    if (m.is === "find") return this.say(done({ is: "answer", ask: m.ask, found: this.#find(m.for, m.kind), more: 0 }));
    // A name is taken only within its own folder. Only numbered folders that were picked are known.
    const inFolder = (at?: InFolder) => (at && "save_in" in at ? at.save_in : this.savedIn), all = () => [...this.others, this.called];
    const taken = (name: string, folder: string) => all().some((o) => o.toLowerCase() === name.toLowerCase() && this.folderOf(o) === folder);
    if (m.is === "free_name") {
      const folder = this.saveFolders[inFolder(m.at) - 1]!;
      const base = m.for === "new" ? "New song" : this.called.replace(/ \d+$/, "");
      let name = base;
      // "Save as" gives no two songs one name, whatever their folders.
      for (let n = 2; m.for === "new" ? taken(name, folder) : all().includes(name); n++) name = `${base} ${n}`;
      return this.say(done({ is: "answer", ask: m.ask, free_name: { name, in: folder } }));
    }
    if (m.is === "recent_songs") return this.say(done({ is: "answer", ask: m.ask, recent_songs: { songs: [this.called, ...this.others].slice(0, this.newest).map((name) => ({ song: this.songNumber(name), name, in: this.folderOf(name) })), save_in: { save_in: this.savedIn, name: this.saveFolders[this.savedIn - 1]! } } }));
    if (m.is === "new_song") {
      const folder = this.saveFolders[inFolder(m.at) - 1]!;
      if (taken(m.name, folder)) return this.say(done({ is: "refused", ask: m.ask, wrong: `There's already a song called “${m.name}”.`, field: "name" }));
      this.savedIn = inFolder(m.at);
      this.albums.set(m.name, folder);
      return this.opens(m.name);
    }
    if (m.is === "open_song") {
      const name = "name" in m ? m.name : this.#numbered[m.song - 1];
      if (name === undefined || this.missing.has(name)) return this.say(done({ is: "refused", ask: m.ask, wrong: "That song can't be found.", why: "not_there" }));
      if ("song" in m && m.instead !== undefined) this.others = this.others.filter((o) => this.songNumber(o) !== m.instead);
      if (!("song" in m) || m.version === undefined) return this.opens(name);
      // At a version: its versions are those of the song from now on, with the work until then as one more.
      const held = this.insides.get(name), why = held?.cannot?.[m.version], had = held?.versions ?? [];
      const made = 1 + Math.max(0, ...had.map((v) => v.version));
      this.versions = why || !held?.changed ? had : [{ version: made, date: Date.now(), by: "You" }, ...had];
      this.versionOn = why ? undefined : { version: m.version, changed: false };
      return this.opens(name, "You", [], why ? { version: m.version, why } : { version: m.version, change: ++this.number, ...(held?.changed && { made_version: made }) });
    }
    // A new name for the song is checked as dawai does. The one it has already is no change.
    const named = m.is === "edit" ? m.steps.find((s) => "set" in s && s.set === "song" && s.field === "name") as { now: string } | undefined : undefined;
    if (named) {
      const to = named.now.trim(), no = !to ? "Give it a name" : this.others.some((o) => o.toLowerCase() === to.toLowerCase()) ? `There's already a song called “${to}” in this folder` : undefined;
      if (no) return this.say(done({ is: "refused", ask: m.ask, wrong: no, ...(to && { fix: "Give another name" }) }));
      if (to === this.called) return this.say(done({ is: "answer", ask: m.ask }));
    }
    // As dawai does, it says nothing of where a hand has what's gone from the song.
    if (m.is === "turn" && m.all.some((to) => this.song.has(to.set))) {
      for (const { set, field, now } of m.all) if (this.song.has(set)) this.moved = [...this.moved.filter((x) => x.set !== set || x.field !== field), { set, field, now, by: "p1", does: "hand", on: true, back: "song" }];
      this.say({ is: "moved", moved: this.moved });
    }
    if (m.is === "let_go") this.moved = this.moved.filter((x) => !m.all.some((to) => x.set === to.set && x.field === to.field));
    if (m.is === "let_go" && "back" in m) this.say({ is: "moved", moved: this.moved });
    const off = m.is === "let_go" && !("back" in m) ? m.all.filter((to) => this.song.has(to.set)) : [];
    if (m.is === "let_go" && !("back" in m) && !off.length) return this.say(done({ is: "answer", ask: m.ask })); // gone from the song: the hand keeps it, and that's no edit
    const back = m.is === "edit" && m.again ? this.#takenBack(m.group) : [];
    const sound = m.is === "edit" && m.steps.find((s) => "do" in s && s.do === "add_sound");
    const brought = m.is === "edit" && m.steps.find((s) => "do" in s && s.do === "add_sample");
    const track = m.is === "edit" ? m.steps.find((s) => "do" in s && s.do === "add_track") as { name?: string } | undefined : undefined;
    // A sound that goes on a track of the same edit: that's a new track, with the name it's given.
    if (brought) this.#sample((brought as { file: string }).file, sound ? { ...(sound as unknown as { sample?: string; to?: string }), ...(track && { to: undefined, called: track.name }) } : undefined);
    else if (sound && !("saved" in sound)) this.#sound(sound as unknown as { sound?: string; sample?: string; to?: string; instead?: true });
    const clip = m.is === "edit" && m.steps.find((s) => "do" in s && s.do === "put_clip");
    if (clip && !this.acts) this.#clip(clip as unknown as { name: string; loop: number; from: number; to: { in: Id; row: string }; notes: { at: number; pitch: number; len: number; vel: number }[] });
    const node = m.is === "edit" && m.steps.find((s) => "do" in s && s.do === "add_node");
    if (node && !this.acts) this.#node(node as unknown as { is: string; in?: Id; after?: Id });
    if (sound && "saved" in sound && !this.acts) return this.say(done({ is: "answer", ask: m.ask }));
    // What racks come to is dawai's to work out: unless a test says, it's answered and nothing changes.
    if (m.is === "edit" && !this.acts && m.steps.some((s) => "do" in s && RACKS.includes(s.do))) return this.say(done({ is: "answer", ask: m.ask }));
    if (m.is === "edit" && m.steps.some((s) => "do" in s)) return this.#act(m.ask, m.group, back, this.#called(m.steps));
    if (m.is === "edit" || (m.is === "let_go" && !("back" in m))) {
      const ids: Record<MadeUp, Id> = {}, change = this.#edit("p1", m.is === "edit" ? m.steps : off, ids, m.group, back);
      done({ is: "answer", ask: m.ask, number: change.edit, ids });
      this.say({ is: "change", change, answer: { ask: m.ask, ids } });
      if (m.is === "let_go") this.say({ is: "moved", moved: this.moved });
      return;
    }
    if (m.is === "undo") {
      const change = this.#undo(m.number);
      if (change === "already") return this.say(done({ is: "refused", ask: m.ask, wrong: "It's already undone", why: "already_undone" }));
      if (change) { done({ is: "answer", ask: m.ask, number: change.edit }); return this.say({ is: "change", change, answer: { ask: m.ask } }); }
    }
    if (this.quiet && m.is === "pause") return this.say(done({ is: "answer", ask: m.ask }), this.quiet);
    if (m.is === "play" || m.is === "pause" || m.is === "jump") {
      const { place, unheard, by, stopped_by, stopped } = this.playback;
      // Play begins at the play marker, unless it's to go on from where the song stands. What plays goes on as it was.
      const from = m.is === "jump" ? m.at : m.is === "play" && !m.going_on && !this.playback.playing ? this.playMarker.at : undefined;
      this.playback = { playing: m.is === "jump" ? this.playback.playing : m.is === "play", turn: this.playback.turn + 1, place: from !== undefined ? { ...place, at: from } : place, unheard: m.is === "play" ? false : unheard, ...(m.is === "jump" && { by, stopped_by, stopped }) };
      this.say({ is: "playback", playback: this.playback });
    }
    // A player: at once, whether it starts or stops.
    if (m.is === "start" || (m.is === "stop" && "player" in m)) {
      const is: PlayerNow = m.is === "start" ? { player: m.player, state: "running", by: "p1" } : { player: (m as { player: Id }).player, state: "stopped" };
      this.say({ is: "players", players: (this.players = this.players.map((p) => (p.player === is.player ? is : p))) });
      return this.say(done({ is: "answer", ask: m.ask }));
    }
    if (m.is === "launch" || m.is === "stop" || m.is === "back") return void this.say(done({ is: "answer", ask: m.ask, number: this.#cue(m) }));
    if (m.is === "ramp") return void this.say(done({ is: "answer", ask: m.ask, number: this.#ramp(m) }));
    if (m.is === "restart" && this.playback.playing) this.fails(...this.failed.flatMap((f) => (f.node === m.node ? [] : f.node))); // it runs
    if (m.is === "stop_ramp") { // where it is, and it stays there
      const running = this.playback.place.running;
      if ("tempo" in m) { if (this.tempoTaken?.does === "ramp") this.#tempo({ ...this.tempoTaken, ends: running }, this.playback.place.tempo); }
      else this.say({ is: "taken", taken: (this.taken = this.taken.map((t) => (t.set === m.set && t.field === m.field && t.does === "ramp" ? { ...t, ends: running } : t))) });
    }
    if (m.is === "give_back") { // at once, and what a hand is on stays
      const off = "all" in m ? this.taken.filter((t) => t.back === "curve") : [], held = off.filter((t) => t.does === "hand" && t.on), of = ({ set, field, by }: Taken) => ({ set, field, by });
      // A player with `on` its own setting stops, and any other goes on.
      const ended = off.flatMap((t): TurnedOn["ended"] => (t.does === "ramp" && t.ends > this.playback.place.running ? [{ ...of(t), was: "ramp" }] : t.does === "player" && t.player && (this.song.get(t.player) as { on?: string } | undefined)?.on === t.set ? [{ ...of(t), was: "player" }] : []));
      this.taken = this.taken.filter((t) => ("all" in m ? t.back !== "curve" || (t.does === "hand" && t.on) : t.set !== m.set || t.field !== m.field));
      this.say({ is: "taken", taken: this.taken });
      const moved = this.moved.filter((x) => x.on || x.back !== "curve" || !("all" in m || (x.set === m.set && x.field === m.field)));
      if (moved.length < this.moved.length) this.say({ is: "moved", moved: (this.moved = moved) });
      if (off.length) this.turnsOn({ by: "p1", ended, left: held.map(of) });
    }
    if (m.is === "try_note" || m.is === "try_sound") return this.say(done({ is: "answer", ask: m.ask, ...(this.unheard && { silent: this.unheard }) }));
    if (m.is === "volume") this.say({ is: "volume", volume: (this.volume = { ...this.volume, db: m.to, moved: true }) });
    // It knows no tempo map and glides nothing: the number is heard at once.
    if (m.is === "turn_tempo") this.#tempo({ by: "p1", does: "hand", on: true }, m.now);
    if (m.is === "let_go_tempo" && this.tempoTaken?.does === "hand") this.#tempo({ ...this.tempoTaken, on: false }, this.playback.place.tempo);
    if (m.is === "give_tempo_back") this.#tempo(null);
    if (m.is === "solo" || m.is === "unsolo") { // at once
      const rest = "all" in m ? [] : this.soloed.filter((s) => s.track !== m.track);
      this.soloed = m.is === "solo" ? [...rest, { track: m.track, by: "p1" }] : rest;
      this.#tellSolo();
    }
    if (m.is === "play_marker") this.say({ is: "play_marker", play_marker: (this.playMarker = { at: m.at }) });
    if (m.is === "loop") { // at once, wherever the song is
      const { now } = this.loop, on = "set" in m ? m.set === "on" : true;
      if ("from" in m) this.say({ is: "play_marker", play_marker: (this.playMarker = { at: m.from }) }); // as dawai does
      this.looping("from" in m ? { now: { from: m.from, to: m.to, on, by: "p1", switched_by: "p1" } } : m.set === "remove" || !now ? {} : { now: { ...now, on, switched_by: "p1" } });
    }
    if (m.is === "cancel" && this.loop.waiting?.number === m.number) this.looping({ now: this.loop.now });
    if (m.is === "cancel") {
      const edit = this.waiting.some((w) => w.number === m.number && !w.cue);
      this.say({ is: "waiting", waiting: (this.waiting = this.waiting.filter((w) => w.number !== m.number)) });
      const change = edit ? this.#undo(m.number) : undefined; // an edit that waits is in the song already, so it's undone
      if (change && change !== "already") {
        done({ is: "answer", ask: m.ask, number: change.edit });
        return this.say({ is: "change", change, answer: { ask: m.ask } });
      }
    }
    if (m.is === "new_key") {
      [this.key, this.newKey, this.made] = [`${this.key}-2`, false, Date.now()];
      this.people = this.people.map((p) => (p.is ? { ...p, old_key: true as const } : p));
      this.say({ is: "people", people: this.people });
    }
    this.say(done({ is: "answer", ask: m.ask, ...((m.is === "address" || m.is === "new_key") && { address: `http://127.0.0.1:7373/mcp/${this.key}`, key: this.key, instructions: INSTRUCTIONS, ...(this.newKey && { new_key: true }), ...(this.made !== undefined && { made: this.made }) }), ...((m.is === "would_keep" || m.is === "keep") && this.keeping?.(m)), ...(m.is === "stop_agents" && { stopped: this.stopping }) }));
  }

  /** 200 of those a test gave it. */
  #older({ before = Infinity, who }: Asks["older"]): Older {
    const all = this.older.happened.filter(({ change }) => change.edit < before && (who === undefined || change.who === who)), happened = all.slice(-200), more = all.length > 200;
    const beside = this.older.beside.filter((b) => b.after < before && (!more || b.after >= happened[0]!.change.edit) && (who === undefined || b.by === who));
    return { happened, gone: this.older.gone, beside, ...(more && { more }) };
  }
  /** By name only. */
  #find(text: string, kind?: FoundKind): Found[] {
    const named = (is: FoundKind, { id, name }: { id: string; name?: unknown }) => ({ is, id, name: String(name) });
    const all = [...this.#nodes.map((n) => named("node", n)), ...this.noteTools.map((t) => named("note tool", t)), ...this.sounds.filter((s) => !this.#nodes.some((n) => n.id === s.id)).map((s) => named("sound", s)), ...[...this.song.values()].flatMap((x) => (x.kind === "sample" ? [named("sample", x as { id: string; name?: unknown })] : []))];
    return all.filter((x) => (!kind || x.is === kind) && x.name.toLowerCase().includes(text.trim().toLowerCase()));
  }

  /** Launch, stop and "Back to the song": at once while nothing plays, where a launch starts the music. Otherwise it waits
   *  until the test says `land`. */
  #cue(m: Exclude<Extract<Ask, { is: "launch" | "stop" | "back" }>, { player: Id }>) {
    const all = [...this.song.values()], number = ++this.number;
    const does: Does[] = m.is === "launch" ? ("clip" in m ? [{ launch: m.clip }] : all.flatMap((x) => (x.kind === "clip" && x.row === m.row ? [{ launch: x.id as Id }] : [])))
      : m.is === "stop" ? ("all" in m ? all.flatMap((x) => (x.kind === "track" && x.id !== "main" ? [{ stop: x.id as Id }] : [])) : [{ stop: m.track }]) : [{ back: "all" in m ? "all" : m.track }];
    if (this.playback.playing) {
      const { at, running } = this.playback.place, tracks = does.flatMap((d) => ("launch" in d ? this.#trackOf(d.launch) : "stop" in d ? d.stop : d.back === "all" ? [] : d.back));
      this.say({ is: "waiting", waiting: (this.waiting = [...this.waiting, { number, who: "p1", title: m.is, tracks, cue: true, asked: m.when ?? "bar", lands: { at: at + 4, running: running + 4 }, held: false, needs: [], loading: [], does }]) });
    } else {
      if (m.is === "launch") this.say({ is: "playback", playback: (this.playback = { playing: true, turn: this.playback.turn + 1, place: this.playback.place, unheard: false }) });
      this.#land(does, "p1", this.playback.place);
    }
    return number;
  }
  /** A ramp waits, also while nothing plays, until the test says `land`. A bar is four quarters here. */
  #ramp(m: Extract<Ask, { is: "ramp" }>) {
    const number = ++this.number, { at, running } = this.playback.place, ahead = this.playback.playing ? 4 : 0;
    this.#ramps.set(number, { set: m.set, field: m.field });
    this.say({ is: "waiting", waiting: (this.waiting = [...this.waiting, { number, who: "p1", title: `Fade over ${m.bars} bars`, tracks: [], cue: true, asked: m.when ?? "bar", lands: { at: at + ahead, running: running + ahead }, ramp_ends: running + ahead + m.bars * 4, held: false, needs: [], loading: [] }]) });
    return number;
  }
  #ramps = new Map<number, { set: Id; field: string }>();
  /** All that's waiting for what tracks play, and every ramp, happens now. */
  land() {
    const due = this.waiting.filter((w) => w.does), ramps = this.waiting.filter((w) => this.#ramps.has(w.number));
    this.say({ is: "waiting", waiting: (this.waiting = this.waiting.filter((w) => !due.includes(w) && !ramps.includes(w))) });
    if (ramps.length) this.say({ is: "taken", taken: (this.taken = ramps.reduce((all, w) => {
      const what = this.#ramps.get(w.number)!;
      return [...all.filter((t) => t.set !== what.set || t.field !== what.field), { ...what, by: w.who, back: "song" as const, does: "ramp" as const, ends: w.ramp_ends! }];
    }, this.taken)) });
    if (due.length) for (const w of due) this.#land(w.does!, w.who, w.lands!);
  }
  #trackOf(clip: Id) { const c = this.song.get(clip); return c?.kind === "clip" ? [c.in as Id] : []; }
  #land(does: readonly Does[], by: string, { at, running: since }: { at: number; running: number }) {
    for (const d of does) {
      if ("launch" in d) for (const track of this.#trackOf(d.launch)) this.plays = [...this.plays.filter((p) => p.track !== track), { track, by, at, clip: d.launch, since }];
      else if ("stop" in d) this.plays = [...this.plays.filter((p) => p.track !== d.stop), { track: d.stop, by, at, nothing: true }];
      else this.plays = d.back === "all" ? [] : this.plays.filter((p) => p.track !== d.back);
    }
    this.say({ is: "plays", plays: this.plays });
  }

  looping(loop: Looping) { this.say({ is: "loop", loop: (this.loop = loop) }); }
  /** The connection of a window with a hand on something has broken. */
  #letsGo() {
    const all = this.moved.splice(0);
    for (const { set, field, now } of all) this.#edit("p1", [{ set, field, now }], {});
  }

  /** Someone else removes a track or a clip for later, with what's in it and its cables: it's out of the song at once, and waits to
   *  be heard. `cue`, `needs` and the like of the waiting change can be set in `more`. */
  later(who: string, lands: Place, gone: Id, more: Partial<Whole["waiting"][number]> = {}) {
    const its = new Set<unknown>([gone]), all = [...this.song.values()] as unknown as { id: Id; in?: Id; from?: Id; to?: Id; node?: Id }[];
    for (let size = 0; size < its.size; ) {
      size = its.size;
      for (const x of all) if ([x.in, x.node, x.from, x.to].some((id) => typeof id === "string" && its.has(id))) its.add(x.id);
    }
    const { name, kind, in: on } = this.song.get(gone) as { name: string; kind: string; in?: Id };
    this.say({ is: "waiting", waiting: (this.waiting = [...this.waiting, { number: this.number + 1, who, title: `removed ${name}`, tracks: [kind === "clip" ? on! : gone], cue: false, asked: "bar", lands, held: false, needs: [], loading: [], ...more }]) });
    this.by(who, ...[...its].map((id): Step => ({ remove: id as Id })));
  }
  /** A waiting change's moment comes: it's off the list, and what it removed is no longer heard, or soloed. */
  lands() {
    this.say({ is: "waiting", waiting: (this.waiting = []) });
    this.#tellSolo();
  }
  /** Someone else takes a waiting change back: dawai sends the list first, and then the change. */
  takesBack() {
    const { number } = this.waiting[0]!;
    this.say({ is: "waiting", waiting: (this.waiting = []) });
    this.say({ is: "change", change: this.#undo(number) as Edit });
  }
  /** Everything that's heard of a track: what's in the song, and what a change that waits has taken out of it. */
  #heard(id: Id) { return this.song.has(id) || this.waiting.some((w) => w.tracks.includes(id)); }


  /** The tracks that what someone else does is about. A test has to say. */
  about: Id[] = [];
  /** Someone else does something. */
  by(who: string, ...steps: Step[]) { this.say({ is: "change", change: this.#edit(who, steps, {}), tracks: this.about }); }

  /** The one action it knows: a track with a box, or a box on the track. */
  #sound({ sound, sample, to, instead, called }: { sound?: string; sample?: string; to?: string; instead?: true; called?: string }) {
    const all = [...this.song.values()], name = this.sounds.find((s) => s.id === sound)?.name ?? all.flatMap((t) => (t.id === sample && t.kind === "sample" ? [t.name] : []))[0] ?? "Sound";
    const track = (to ?? `t${this.#ids++}`) as Id, box = `n${this.#ids++}` as Id, mute = all.find((t) => t.kind === "node" && t.in === track && t.is === "mute");
    const wire = (from: Id, into: Id): Thing => ({ id: `w${this.#ids++}` as Id, kind: "cable", from, to: into, into: "sound" });
    // An effect goes between the mute and what came into it.
    if (this.sounds.find((s) => s.id === sound)?.sort === "effect") {
      const came = all.flatMap((t) => (t.kind === "cable" && t.to === mute?.id && t.into === "sound" ? [t] : []));
      const made: Fact[] = [{ made: { id: box, kind: "node", in: track, is: sound!, name, on: true, x: 0, y: 0 } }, ...came.map((c) => ({ set: c.id, field: "to", now: box })), ...(mute ? [{ made: wire(box, mute.id) }] : [])];
      this.acts = { did: made, ids: { "?new": box } };
      return;
    }
    const tracks = all.filter((t) => t.kind === "track"), taken = tracks.filter((t) => t.name === name || t.name.startsWith(`${name} `)).length;
    const new_: Thing[] = to ? [] : [{ id: track, kind: "track", name: called ?? (taken ? `${name} ${taken + 1}` : name), colour: 1 + (tracks.length % 12), order: tracks.length + 1 }];
    // In place of what makes sound there, with all that's in it or on it, and into what that went into.
    const makes = (is: string) => { const i = this.#nodes.find((n) => n.id === is); return !!i && (i.holds || (i.gives === "sound" && !i.inputs.includes("sound"))); };
    const old = new Set<string>(instead ? all.flatMap((t) => (t.kind === "node" && t.in === track && !t.own && makes(t.is) ? [t.id] : [])) : []);
    const into = [...new Set(all.flatMap((t) => (t.kind === "cable" && old.has(t.from) && t.into === "sound" ? [t.to as Id] : [])))];
    const names = ["in", "from", "to", "node"], hangs = (t: Thing) => names.some((n) => old.has((t as unknown as Record<string, string>)[n]!));
    for (let more = true; more;) { more = false; for (const t of all) if (!old.has(t.id) && hangs(t)) { old.add(t.id); more = true; } }
    const only = sound === "clap" ? { lowest: 39, highest: 39 } : undefined;
    const made: Thing[] = [...new_, { id: box, kind: "node", in: track, is: "notes", name, on: true, x: 0, y: 0, ...(only && { set: only }) }, ...(into.length ? into : mute ? [mute.id] : []).map((to) => wire(box, to))];
    this.acts = { did: [...all.filter((t) => old.has(t.id)).reverse().map((gone) => ({ gone })), ...made.map((thing) => ({ made: thing }))], ids: { "?new": track } };
  }

  /** A clip in a track's row, with its notes. "new": in a row that's made for it. */
  #clip({ name, loop, from, to, notes }: { name: string; loop: number; from: number; to: { in: Id; row: string }; notes: { at: number; pitch: number; len: number; vel: number }[] }) {
    const rows = [...this.song.values()].filter((t) => t.kind === "row").length;
    const row = (to.row === "new" ? `r${this.#ids++}` : to.row) as Id, clip = `c${this.#ids++}` as Id;
    const made: Thing[] = [
      ...(to.row === "new" ? [{ id: row, kind: "row", name: "", order: rows + 1 } as Thing] : []),
      { id: clip, kind: "clip", in: to.in, name, loop, from, row } as Thing,
      ...notes.map((n) => ({ id: `x${this.#ids++}` as Id, kind: "note", in: clip, ...n }) as Thing),
    ];
    this.acts = { did: made.map((thing) => ({ made: thing })), ids: { "?clip": clip } };
  }

  /** One node where it was asked for: before what holds it ends, or right after a node. A source on a track gets a box. */
  #node({ is, in: into, after }: { is: string; in?: Id; after?: Id }) {
    const all = [...this.song.values()], info = this.#nodes.find((n) => n.id === is)!;
    const nodes = all.filter((t) => t.kind === "node"), cables = all.flatMap((t) => (t.kind === "cable" && t.into !== "trigger" ? [t] : []));
    let holder = into ?? nodes.find((n) => n.id === after)!.in as Id;
    const made: Fact[] = [], name = info.name, node = `n${this.#ids++}` as Id;
    const make = (id: Id, is: string, within: Id, name: string) => made.push({ made: { id, kind: "node", in: within, is, name, on: true, x: 0, y: 0 } });
    /** Where sound ends up in there: the mute of a track, or the box. */
    const end = (within: Id) => nodes.find((n) => n.in === within && n.is === "mute")?.id ?? within;
    const wire = (from: Id, to: Id) => made.push({ made: { id: `w${this.#ids++}` as Id, kind: "cable", from, to, into: nodes.some((n) => n.id === to && n.is === "notes") ? "out" : "sound" } });
    const source = info.gives === "sound" && !info.inputs.includes("sound") && !info.holds;
    if (source && !nodes.some((n) => n.id === holder)) {
      const box = `n${this.#ids++}` as Id;
      make(box, "notes", holder, "Notes");
      wire(box, end(holder));
      nodes.push({ id: box, kind: "node", in: holder, is: "notes" } as (typeof nodes)[number]);
      holder = box;
    }
    make(node, is, holder, name);
    if (info.gives === "sound") {
      if (source || info.holds) wire(node, end(holder));
      else if (after) { for (const c of cables.filter((c) => c.from === after)) made.push({ set: c.id, field: "from", was: after, now: node }); wire(after, node); }
      else { for (const c of cables.filter((c) => c.to === end(holder))) made.push({ set: c.id, field: "to", was: c.to, now: node }); wire(node, end(holder)); }
    }
    this.acts = { did: made, ids: { "?node": node } };
  }

  /** Recording goes on or off: asked for here, by another window, or by itself. */
  records(recording: Whole["recording"]) { this.say({ is: "recording", recording: (this.recording = recording ?? null) as Recording | null }); }

  /** A recording of a file that was brought, and with `sound` the track it's put on. */
  #sample(file: string, sound?: { sample?: string; to?: string; called?: string }) {
    const id = `s${this.#ids++}` as Id;
    const made = { id, kind: "sample", name: this.#named, file, rate: 48000, frames: 48000, channels: 2 } as Thing;
    this.#apply({ made });
    if (sound) this.#sound({ ...sound, sample: id });
    else this.acts = { did: [], ids: {} };
    this.acts = { did: [{ made }, ...this.acts!.did], ids: { ...this.acts!.ids, "?sample": id } };
  }

  /** What there is to say of the next samples that are made. */
  says?: string[];
  /** What a request with an action in it comes to, which the test says: nothing here works that out. */
  acts: { did: Fact[]; ids?: Record<MadeUp, Id>; outcome?: WhatItDid } | undefined;
  /** dawai's own title for an action, where counting what it did would say something else. Looked at before it's done. */
  #called([step, ...more]: readonly Step[]) {
    return step && !more.length && "do" in step && step.do === "ungroup" ? `ungrouped ${(this.song.get(step.id as Id) as { name?: string } | undefined)?.name}` : undefined;
  }
  #act(ask: number, group?: string, back: Fact[] = [], title?: string) {
    if (!this.acts) throw new Error("the test has to say in `acts` what this action comes to");
    const { did, ids, outcome } = this.acts;
    this.acts = undefined;
    for (const fact of did) this.#apply(fact);
    const change = this.#log("p1", [...back, ...did], title ?? `changed ${did.length} things`, [], this.#group("p1", group)), answer = { ask, ...(ids && { ids }), ...(outcome && { outcome }) };
    this.#sent.push({ is: "answer", number: change.edit, ...answer });
    this.say({ is: "change", change, answer });
  }

  #group(who: string, name?: string): Edit["group"] {
    return name ? { first: this.#past.find((e) => e.who === who && e.group?.name === name)?.edit ?? this.number + 1, name, place: 1 } : undefined;
  }
  /** `again`: what the person's group has done is taken back first, and that's part of the change that then comes. */
  #takenBack(name?: string): Fact[] {
    const gone = this.#undone(), did = this.#past.filter((e) => e.who === "p1" && e.group?.name === name && !gone.has(e.edit)).reverse().flatMap((e) => inverse(e.did));
    did.forEach((f) => this.#apply(f));
    return did;
  }

  #edit(who: string, steps: readonly Step[], ids: Record<MadeUp, Id>, group?: string, back: Fact[] = []): Edit {
    const real = <T>(x: T): T => (typeof x === "string" && x in ids ? (ids[x as unknown as MadeUp] as T) : x), did: Fact[] = [];
    for (const s of steps) {
      if ("do" in s) throw new Error("only the person's window asks for actions");
      if ("make" in s) {
        const id = `${LETTERS[s.make.kind] ?? "n"}${this.#ids++}` as Id;
        ids[s.make.id as MadeUp] = id;
        did.push({ made: Object.fromEntries(Object.entries({ ...s.make, id }).map(([k, v]) => [k, real(v)])) as unknown as Thing });
      } else if ("remove" in s) {
        did.push(...this.#remove(real(s.remove) as Id));
        continue;
      } else {
        const id = real(s.set) as Id, x = this.song.get(id)! as unknown as { [k: string]: unknown; set?: Record<string, unknown> };
        did.push({ set: id, field: s.field, was: (s.field.startsWith("set.") ? x.set?.[s.field.slice(4)] : x[s.field]) as never, now: s.now as never });
      }
      this.#apply(did.at(-1)!);
    }
    return this.#log(who, [...back, ...did], `changed ${steps.length} ${steps.length === 1 ? "thing" : "things"}`, [], this.#group(who, group));
  }
  /** A thing goes, and with a slice the lines of lists that play it, as dawai does. */
  #remove(id: Id): Fact[] {
    const names = (t: Thing) => t.kind === "entry" && typeof t.set?.sample === "object" && (t.set.sample as { id?: Id }).id === id;
    const all: Fact[] = [...[...this.song.values()].filter(names), this.song.get(id)!].map((gone) => ({ gone }));
    all.forEach((f) => this.#apply(f));
    return all;
  }
  #apply(f: Fact) {
    if ("made" in f) this.song.set(f.made.id, f.made);
    else if ("gone" in f) this.song.delete(f.gone.id);
    else {
      const x = structuredClone(this.song.get(f.set)!) as unknown as { [k: string]: unknown; set?: Record<string, unknown> };
      if (f.field.startsWith("set.")) x.set = { ...x.set, [f.field.slice(4)]: f.now }; else x[f.field] = f.now;
      this.song.set(f.set, x as unknown as Thing);
    }
  }
  #log(who: string, did: Fact[], title: string, undoes: number[], group?: Edit["group"]): Edit {
    const change: Edit = { edit: ++this.number, after: this.number - 1, who, date: Date.now(), bar: 1, title, lines: [], ...(group && { group }), undoes, did };
    this.#past.push(change);
    if (who === "p1") this.say({ is: "next", next: (this.next = this.#nextOf()) }); // before the answer, like all that a request causes
    return change;
  }

  /** The person undoes a change with its whole group. Nothing if it knows no such change. */
  #undo(number: number): Edit | "already" | undefined {
    const it = this.#past.find((e) => e.edit === number);
    if (!it) return undefined;
    const gone = this.#undone(), all = this.#past.filter((e) => (e === it || (it.group && e.who === it.who && e.group?.first === it.group.first)) && !gone.has(e.edit)).reverse();
    if (!all.length) return "already";
    const did = all.flatMap((e) => inverse(e.did));
    did.forEach((f) => this.#apply(f));
    return this.#log("p1", did, `undid: ${it.title}`, all.map((e) => e.edit));
  }
  #undone() {
    const gone = new Set<number>();
    for (const e of [...this.#past].reverse()) if (!gone.has(e.edit)) e.undoes.forEach((n) => gone.add(n));
    return gone;
  }
  /** The person's newest change that counts, and their newest undo if they've changed nothing since. */
  #nextOf(): Whole["next"] {
    const gone = this.#undone(), undoes = (e?: Edit): boolean => !!e?.undoes.length && !undoes(this.#past.find((o) => o.edit === e.undoes[0]));
    const mine = this.#past.filter((e) => e.who === "p1" && !gone.has(e.edit)), undo = mine.findLast((e) => !undoes(e))?.edit, last = mine.findLast((e) => undoes(e) || !e.undoes.length);
    return { ...(undo && { undo }), ...(last && undoes(last) && { redo: last.edit }) };
  }
}

/** What takes these back, in the order to do it. */
const inverse = (did: readonly Fact[]): Fact[] => [...did].reverse().map((f): Fact => ("made" in f ? { gone: f.made } : "gone" in f ? { made: f.gone } : { ...f, was: f.now, now: f.was }));
