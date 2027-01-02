// The folders that a person picked, and the songs folder: the list, what's in them, adding one of their sounds to the song,
// renaming a song that's closed or putting it in the Bin, showing one in Finder, and what's inside a song that's opened up in the list. It has a
// connection of its own, see the end of messages.ts, and it outlives the browser and the song, as the connection does.
import { curly, reason } from "./act.ts";
import type { Brought } from "./bring.ts";
import type { Clock, Dawai, Line } from "./dawai.ts";
import { VERSION, type AskOfFolders, type AsksOfFolders, type HelloFolders, type OfFolders, type PickedFolder, type RowInFolder, type SongInFolder, type SoundInFolder, type SoundInSong, type Version } from "./messages.ts";
import { fromKey, keyOf } from "./folder-keys.ts";
import { insideKey, type FolderRows, type FromAFolder, type FoldersActs, type FoldersState, type FoldersWant, type FromFolder, type InsideNow, type Picking } from "../views/model.ts";

/** How many sounds one answer has at most. */
const PAGE = 200;
/** After a folder was read again dawai has forgotten how long its sounds are. It may have read it too fast to say anything, so
 *  what's on the screen is said again, after these many milliseconds too. */
const AGAIN = [300, 2000];
const TOLD = "dawai.folders.told";

type Reply = Extract<OfFolders, { is: "answer" | "sounds" | "songs_found" | "rows" | "inside" | "refused" }>;
/** A folder that's open in the list, as far as it has been asked for. `at`: by page, how new it was when it was asked. */
type Node = FolderRows & { at: readonly number[] };

export interface World {
  /** One edit that adds it, and says so. It answers as `addSound` does. */
  land: (what: FromFolder, to?: string, instead?: boolean, row?: string) => Promise<{ id?: string; wrong?: string } | void> | void;
  /** A notice. */
  say: (id: string, text: string) => void;
  /** The Mac's own dialog, in the Mac app only. */
  pick?: () => Promise<Picking>;
}

export class Folders {
  readonly #dawai: Dawai;
  readonly #clock: Clock;
  readonly #world: World;
  readonly #watching = new Set<() => void>();
  #line: Line | undefined;
  #ready = false;
  #uses = 0;
  #asks = 0;
  readonly #pending = new Map<number, (reply?: Reply) => void>();
  #state: FoldersState = { lengths: new Map(), coming: new Map(), tree: new Map(), unfolded: new Set(), inside: new Map() };
  /** What the browser shows now, how many rows of it are wanted, and what has changed since it was asked. */
  #want: FoldersWant | undefined;
  #limit = PAGE;
  /** Goes up whenever what's in a folder may be different: the pages asked for before are then asked for again. */
  #news = 1;
  /** Those that weren't read and were read because they stand open. */
  readonly #tried = new Set<number>();
  #stale = false;
  #asking = false;
  #shown: number[] = [];
  #sent = "";
  #queue: Promise<unknown> = Promise.resolve();
  readonly #stops = new Map<number, AbortController>();

  constructor(dawai: Dawai, clock: Clock, world: World) {
    this.#dawai = dawai;
    this.#clock = clock;
    this.#world = world;
  }

  get canPick() { return !!this.#world.pick; }
  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  state = () => this.#state;
  #tell(more: Partial<FoldersState>) {
    this.#state = { ...this.#state, ...more };
    for (const look of this.#watching) look();
  }

  /** The browser shows it, so it's connected, and stays so. */
  use = () => {
    this.#uses++;
    if (!this.#line) this.#open();
    return () => { this.#uses--; };
  };

  #open() {
    let over = false;
    const closed = () => {
      if (over) return;
      over = true;
      if (this.#line !== line) return;
      this.#line = undefined;
      this.#ready = false;
      this.#sent = "";
      // The numbers of the folders in a picked one are good only as long as dawai runs.
      this.#tried.clear();
      this.#news++;
      // A song's number is another's once dawai starts again, so nothing that holds one stays.
      this.#tell({ tree: new Map(), unfolded: new Set(), inside: new Map(), found: undefined, dropped: (this.#state.dropped ?? 0) + 1 });
      for (const done of [...this.#pending.values()]) done();
      this.#pending.clear();
      this.#clock.later(() => { if (this.#uses && !this.#line) this.#open(); }, 1000);
    };
    const line = this.#dawai.folders({
      opened: (secret) => line.send(JSON.stringify({ is: "hello", version: VERSION, secret, folders: true, ...(this.#dawai.known().takes.has("songs_in_folders") && { songs: true as const }) } satisfies HelloFolders)),
      heard: (text) => { if (!over && this.#line === line) this.#hear(JSON.parse(text) as OfFolders); },
      closed,
    });
    this.#line = line;
  }

  #hear(m: OfFolders) {
    switch (m.is) {
      case "folders": return this.#folders(m.folders, m.named, m.wrong, m.fix);
      case "lengths": return this.#tell({ lengths: this.#lengths(m.lengths.map((l) => [l.sound, l.length])) });
      case "answer": case "sounds": case "songs_found": case "rows": case "inside": case "refused": {
        const done = this.#pending.get(m.ask);
        this.#pending.delete(m.ask);
        return done?.(m);
      }
      // With the wrong secret, or from another version, the window hears of that on its first connection.
      case "no": return;
    }
  }

  #lengths(more: [number, number][]) {
    if (!more.length) return this.#state.lengths;
    return new Map([...this.#state.lengths, ...more]);
  }

  /** Goes up whenever a song may have got another name. */
  #named: number | undefined;

  #folders(list: PickedFolder[], named?: number, wrong?: string, fix?: string) {
    const first = !this.#ready, had = this.#state.list ?? [];
    this.#ready = true;
    const read = list.some((f) => f.how === "read" && had.find((h) => h.folder === f.folder)?.how !== "read");
    const marks = (all: readonly PickedFolder[]) => all.map((f) => `${f.folder} ${f.how} ${f.sounds} ${f.songs} ${"so_far" in f ? f.so_far : ""}`).join();
    if (first || named !== this.#named || marks(list) !== marks(had)) { this.#stale = true; this.#news++; }
    this.#named = named;
    this.#tell({ list, wrong, fix });
    if (read) this.#resend();
    this.#readOpen();
    this.#pump();
  }

  #ask<A extends keyof AsksOfFolders>(is: A, more: AsksOfFolders[A]): Promise<Reply | undefined> {
    if (!this.#line || !this.#ready) return Promise.resolve(undefined);
    const ask = ++this.#asks;
    return new Promise((done) => {
      this.#pending.set(ask, done);
      this.#line!.send(JSON.stringify({ is, ask, ...more } as AskOfFolders));
    });
  }

  /** Opens or folds something in a song that's shown: a row, a group in it, or "Show 7 more". By a name of the row's own. */
  unfold = (key: string, open: boolean) => {
    if (this.#state.unfolded.has(key) === open) return;
    const unfolded = new Set(this.#state.unfolded);
    if (open) unfolded.add(key);
    else unfolded.delete(key);
    this.#tell({ unfolded });
  };
  #inside(key: string, now: InsideNow) {
    this.#tell({ inside: new Map(this.#state.inside).set(key, now) });
  }
  /** Reads what's in a song, or the sounds that one of its versions uses. What was read before stays until the answer. */
  look = (song: number, version?: number) => {
    const key = insideKey(song, version), had = this.#state.inside.get(key);
    if (had?.reading) return;
    const mine: InsideNow = { ...had, reading: true };
    this.#inside(key, mine);
    void (async () => {
      const sounds: SoundInSong[] = [];
      let versions: readonly Version[] = [];
      for (;;) {
        const got = await this.#ask("inside", { song, ...(version !== undefined && { version }), ...(sounds.length && { from: sounds.length }) });
        // Not connected. A broken connection has taken it all; if not, it isn't being read, and can be asked for again.
        if (!got) {
          if (this.#state.inside.get(key) !== mine) return;
          const inside = new Map(this.#state.inside);
          inside.delete(key);
          return this.#tell({ inside });
        }
        if (got.is === "refused") return this.#inside(key, { why: curly(reason(got)), ...(got.versions && { versions: got.versions }) });
        if (got.is !== "inside") return;
        if (!sounds.length) versions = got.versions;
        sounds.push(...got.sounds);
        if (!got.sounds.length || sounds.length >= got.all) return this.#inside(key, { sounds, versions });
      }
    })();
  };

  /** What the browser shows: what a search finds, or the folders that stand open and which of their pages are in sight.
   *  Without it, nothing is looked for. */
  show = (want: FoldersWant | undefined) => {
    if (JSON.stringify(want) === JSON.stringify(this.#want)) return;
    if (want?.for !== this.#want?.for) this.#limit = PAGE;
    this.#want = want;
    // What was folded is asked for afresh when it's opened again.
    if (want?.open) {
      const open = new Set(want.open), tree = this.#state.tree;
      if ([...tree.keys()].some((k) => !open.has(k))) this.#tell({ tree: new Map([...tree].filter(([k]) => open.has(k))) });
    }
    this.#readOpen();
    this.#pump();
  };
  /** The end of a search's rows is in sight, so the next ones are wanted. */
  more = () => {
    const found = this.#state.found;
    if (!found || found.sounds.length >= found.all || this.#limit > found.sounds.length) return;
    this.#limit = found.sounds.length + PAGE;
    this.#pump();
  };

  /** One that stands open from before, and wasn't read since dawai started, is read now that it's shown. */
  #readOpen() {
    if (!this.#ready) return;
    for (const key of this.#want?.open ?? []) {
      const { folder, names } = fromKey(key);
      if (names.length || this.#tried.has(folder) || this.#state.list?.find((f) => f.folder === folder)?.how !== "not_read") continue;
      this.#tried.add(folder);
      void this.#read(folder, "open_folder");
    }
  }

  // One at a time, and then only for what stands there by now: dawai answers in order.
  #pump() {
    if (this.#asking || !this.#ready || !this.#want) return;
    void (this.#want.for === undefined ? this.#rows(this.#want) : this.#search(this.#want.for));
  }

  async #search(text: string) {
    const had = this.#state.found, whole = !had || had.for !== text || this.#stale;
    if (!whole && had.sounds.length >= Math.min(this.#limit, had.all)) return;
    this.#asking = true;
    this.#stale = false;
    const sounds: SoundInFolder[] = whole ? [] : [...had.sounds], lengths: [number, number][] = [];
    let all = 0, notRead = 0, ok = false;
    do {
      const got = await this.#ask("sounds", { for: text, ...(sounds.length && { from: sounds.length }) });
      if (got?.is !== "sounds") break;
      ok = true;
      ({ all, not_read: notRead } = got);
      if (!got.sounds.length) { all = sounds.length; break; }
      sounds.push(...got.sounds);
      for (const s of got.sounds) if (s.length !== undefined) lengths.push([s.sound, s.length]);
    } while (whole && sounds.length < Math.min(this.#limit, all));
    // The songs come in one answer, the first 200 of them.
    let songs: readonly SongInFolder[] = whole ? [] : had.songs, allSongs = whole ? 0 : had.allSongs;
    if (!whole) notRead = had.notRead;
    else if (ok && this.#dawai.known().takes.has("songs_in_folders")) {
      const got = await this.#ask("find_songs", { for: text });
      if (got?.is === "songs_found") {
        ({ songs, all: allSongs } = got);
        notRead = Math.max(notRead, got.not_read);
      } else ok = false;
    }
    this.#asking = false;
    // Those of the search before stay until this one is answered.
    if (ok && this.#want?.for !== undefined) this.#tell({ found: { for: text, sounds, all, songs, allSongs, notRead }, lengths: this.#lengths(lengths) });
    if (ok) this.#pump();
  }

  /** The next page to ask for: of the outermost folder first, since a folder in it is found by its name there. */
  #next(want: Extract<FoldersWant, { open: unknown }>): { key: string; folder: number; inner?: number; page: number } | undefined {
    if (!this.#dawai.known().takes.has("folder_rows")) return undefined;
    const open = [...want.open].sort((a, b) => fromKey(a).names.length - fromKey(b).names.length);
    for (const key of open) {
      const { folder, names } = fromKey(key);
      if (!this.#state.list?.some((f) => f.folder === folder)) continue;
      // Its number, by way of the folders it lies in, each of which has to be open and listed.
      let inner: number | undefined, up = keyOf(folder, []), there = true;
      for (const [n, name] of names.entries()) {
        const node = this.#state.tree.get(up) as Node | undefined;
        const found = want.open.includes(up) ? node?.rows.find((r) => r && "inner" in r && r.name === name) : undefined;
        if (found && "inner" in found) { inner = found.inner; up = keyOf(folder, names.slice(0, n + 1)); continue; }
        there = false;
        // The folders come first, so it may be on a later page than those that were asked for.
        if (node && want.open.includes(up)) {
          for (let page = 0; page * PAGE < node.all; page++) {
            if (node.at[page] !== this.#news) return { key: up, folder, inner, page };
            const last = node.rows[Math.min((page + 1) * PAGE, node.all) - 1];
            if (last && "sound" in last) break;
          }
        }
        break;
      }
      if (!there) continue;
      const node = this.#state.tree.get(key) as Node | undefined;
      const page = [0, ...want.pages.flatMap(([k, page]) => (k === key ? [page] : []))].find((p) => node?.at[p] !== this.#news && (p === 0 || p * PAGE < (node?.all ?? 0)));
      if (page !== undefined) return { key, folder, inner, page };
    }
    return undefined;
  }

  async #rows(want: Extract<FoldersWant, { open: unknown }>) {
    const next = this.#next(want);
    if (!next) return;
    this.#asking = true;
    const news = this.#news, { key, folder, inner, page } = next;
    const got = await this.#ask("rows", { folder, ...(inner !== undefined && { in: inner }), ...(page && { from: page * PAGE }) });
    this.#asking = false;
    if (got?.is === "rows" || got?.is === "refused") {
      const had = this.#state.tree.get(key) as Node | undefined;
      // One that isn't there now shows nothing, until there's news again.
      const all = got.is === "rows" ? got.all : 0, rows = got.is === "rows" ? got.rows : [];
      const now: (RowInFolder | undefined)[] = had ? had.rows.slice(0, all) : [];
      now.length = all;
      for (let i = page * PAGE; i < Math.min((page + 1) * PAGE, all); i++) now[i] = rows[i - page * PAGE];
      const at = had ? [...had.at] : [];
      at[page] = news;
      const lengths = rows.flatMap((r): [number, number][] => ("sound" in r && r.length !== undefined ? [[r.sound, r.length]] : []));
      // Folded meanwhile: it's not kept.
      if (!this.#want?.open || this.#want.open.includes(key)) this.#tell({ tree: new Map(this.#state.tree).set(key, { rows: now, all, at } as Node), lengths: this.#lengths(lengths) });
      this.#pump();
    } else if (this.#ready) this.#pump();
  }

  /** The sounds whose rows are on the screen. */
  screen = (sounds: number[]) => {
    this.#shown = sounds.slice(0, PAGE);
    const says = JSON.stringify(this.#shown);
    if (says === this.#sent || !this.#line || !this.#ready) return;
    this.#sent = says;
    this.#line.send(JSON.stringify({ is: "on_screen", sounds: this.#shown }));
  };
  #resend = () => {
    this.#sent = "";
    if (this.#shown.length) this.screen(this.#shown);
  };

  #refused(folder: number, got: Reply | undefined) {
    this.#tell({ refused: got?.is === "refused" ? { folder, text: reason(got) } : undefined });
  }
  async #read(folder: number, is: "open_folder" | "look_again") {
    this.#tell({ refused: undefined });
    const got = await this.#ask(is, { folder });
    this.#refused(folder, got);
    this.#stale = true;
    this.#news++;
    this.#pump();
    this.#resend();
    for (const ms of AGAIN) this.#clock.later(this.#resend, ms);
  }
  /** A person opens a picked folder in the list: it's read. */
  open = (folder: number) => {
    this.#tried.add(folder);
    void this.#read(folder, "open_folder");
  };
  lookAgain = (folder: number) => void this.#read(folder, "look_again");
  /** Gives a closed song another name. It gives back why it couldn't, if it couldn't. */
  renameSong = async (song: number, name: string): Promise<string | void> => {
    const got = await this.#ask("rename_song", { song, name });
    if (!got) return "The connection to dawai broke, so that may not have happened.";
    if (got.is === "refused") return curly(reason(got));
    this.#stale = true;
    this.#news++;
    this.#pump();
  };
  /** Puts a closed song into the Mac's Bin, and says so. It gives back why it couldn't, if it couldn't. */
  binSong = async (song: number, name: string): Promise<string | void> => {
    const got = await this.#ask("bin_song", { song });
    if (!got) return "The connection to dawai broke, so that may not have happened.";
    if (got.is === "refused") return curly(reason(got));
    this.#world.say("binned", `“${curly(name)}” is in the Bin.`);
    this.#stale = true;
    this.#news++;
    this.#pump();
  };
  /** Shows a song's folder in Finder. It gives back why it couldn't, if it couldn't. */
  showSong = async (song: number): Promise<string | void> => {
    const got = await this.#ask("show_song", { song });
    if (!got) return "The connection to dawai broke.";
    if (got.is === "refused") return curly(reason(got));
  };
  /** "Read them": those that weren't since dawai started. */
  readAll = () => { for (const f of this.#state.list ?? []) if (f.how === "not_read") void this.#read(f.folder, "open_folder"); };
  remove = async (folder: number) => {
    const name = this.#state.list?.find((f) => f.folder === folder)?.name ?? "";
    this.#tell({ refused: undefined });
    const got = await this.#ask("remove_folder", { folder });
    this.#refused(folder, got);
    if (got?.is === "answer") this.#world.say("removed folder", `Removed “${curly(name)}” from the browser. Its files are untouched.`);
    this.#stale = true;
    this.#news++;
    this.#pump();
    return got?.is === "answer";
  };

  pick = async () => {
    if (!this.#world.pick || this.#state.picking) return;
    // The songs folder is in the list without anybody having picked it.
    const had = this.#state.list?.filter((f) => !f.own).length;
    this.#tell({ picking: true, unpicked: undefined });
    const got = await this.#world.pick().catch((): Picking => ({ wrong: "dawai couldn't open the Mac's dialog", fix: "Try again" }));
    this.#tell({ picking: false, unpicked: got.wrong ? reason({ wrong: got.wrong, fix: got.fix }) : undefined });
    if (got.folder === undefined || had !== 0 || stored()) return;
    this.#world.say("first folder", "dawai only changes its own songs there.");
  };
  unpickedClosed = () => this.#tell({ unpicked: undefined });
  refusedClosed = () => this.#tell({ refused: undefined });

  #coming(sound: number, now: FromAFolder | undefined) {
    const coming = new Map(this.#state.coming);
    if (now) coming.set(sound, now);
    else coming.delete(sound);
    this.#tell({ coming });
  }
  /** Adds a sound to the song: dawai reads it, and then one edit uses it. One at a time, as dawai takes them. */
  add = (sound: number, name: string, to?: string, instead?: boolean, row?: string): Promise<{ id?: string } | void> => {
    const now = this.#state.coming.get(sound);
    if (now && now.wrong === undefined) return Promise.resolve();
    const stop = new AbortController(), songs = this.#dawai.songs;
    this.#stops.set(sound, stop);
    this.#coming(sound, { name, waits: true });
    const here = () => !stop.signal.aborted && this.#dawai.songs === songs;
    const done = this.#queue.then(async (): Promise<{ id?: string } | void> => {
      // Cancelled, or another song is open: its row went then, and there may be another for this sound by now.
      if (!here()) return;
      this.#coming(sound, { name, done: 0 });
      const got: Brought = await this.#dawai.bringSound(sound, name, { signal: stop.signal, far: (part) => {
        const done = Math.floor(part * 100) / 100;
        if (done !== this.#state.coming.get(sound)?.done) this.#coming(sound, { name, done });
      } });
      if (!here()) return got.is === "read" ? got.done() : undefined;
      if (got.is === "no") return this.#coming(sound, { name, wrong: `${curly(reason(got))} Nothing was ${instead ? "changed" : "added"}.` });
      this.#coming(sound, { name, done: 1, landing: true, instead });
      const made = await this.#world.land({ file: got.file, name: got.name, same: got.same }, to, instead, row);
      got.done();
      if (made?.wrong) return this.#coming(sound, { name, wrong: `${made.wrong} Nothing was ${instead ? "changed" : "added"}.` });
      this.#coming(sound, undefined);
      return made || undefined;
    });
    this.#queue = done.catch(() => {});
    return done;
  };
  /** Stops one that's on its way, or takes away why one didn't come. */
  close = (sound: number) => {
    this.#stops.get(sound)?.abort();
    this.#coming(sound, undefined);
  };
  /** Another song is open. Nothing more of the last one's comes in. */
  moved() {
    for (const stop of this.#stops.values()) stop.abort();
    this.#stops.clear();
    // The open song is another one, and what was read of it as a closed one may be old.
    this.#tell({ unfolded: new Set(), inside: new Map(), ...(this.#state.coming.size && { coming: new Map() }) });
  }

  acts(): FoldersActs {
    const { canPick, use, show, more, screen, open, lookAgain, readAll, remove, renameSong, binSong, showSong, unfold, look, pick, unpickedClosed, refusedClosed, add, close } = this;
    return { canPick, use, show, more, screen, open, lookAgain, readAll, remove, renameSong, binSong, showSong, unfold, look, pick, unpickedClosed, refusedClosed, add, close };
  }
}

/** Whether it has been said once that dawai only reads. If it hasn't, from now on it has. */
function stored() {
  try {
    if (localStorage.getItem(TOLD)) return true;
    localStorage.setItem(TOLD, "1");
  } catch { /* then it's said again another time */ }
  return false;
}
