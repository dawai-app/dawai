// Starts our program, says where it is, and stops it. It knows nothing about Electron.
import { spawn, type ChildProcess } from "node:child_process";
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { VERSION, type AboutFolder, type FromDawai, type HelloApp, type PickFor, type Saving } from "../link/messages.ts";
import { PAGE, type Places } from "./ours.ts";

/** What the program ends with when it couldn't start, and when that's only because the last song can't be opened: see
 *  crates/dawai/src/main.rs. */
const REFUSED = 2, LAST_SONG = 3;
/** By itself it takes 20 seconds at most, on a slow disk. */
const STOPS_WITHIN = 30_000;
/** Where "Open…" starts: beside the open song, or else where dawai keeps new ones, so the person's songs are in front of them
 *  whatever the last dialog was for. Nothing if neither is there. */
export const opensIn = (open: string | undefined, songs: string) => [open && dirname(open), songs].find((f) => f && existsSync(f));
/** What the program says goes in this file in dawai's own folder. Not to us: if this app crashes, the program plays on. */
export const LOG = "dawai.log";
const MOST_LOG = 1 << 20;
/** How it begins what it says in the end, on the last line or the one before. */
const NOT_STARTED = "dawai didn't start: ", EXACTLY = "What's wrong exactly: ", NOT_SAVED = "dawai stopped, and not everything is saved: ";

/** The page hears it from /where. `first_song`: only the last song is the trouble. `exactly`: what's wrong, for whoever repairs it.
 *  `ended`: it had a song, and then stopped by itself. */
export interface Trouble { wrong?: string; first_song?: boolean; exactly?: string; ended?: boolean }

/** Where the program says that it is. After a crash that's no longer true. `app`: the secret for bringing a folder. It stays in
 *  this file: no page, log or error ever gets it. */
interface Where { port: number; secret: string; app?: string; pid?: number }
function line(data: string): Where | undefined {
  try {
    const { window_port: port, window_secret: secret, app_secret: app, pid } = JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as Record<string, unknown>;
    return typeof port === "number" && typeof secret === "string" ? { port, secret, ...(typeof app === "string" && { app }), ...(typeof pid === "number" && { pid }) } : undefined;
  } catch {
    return undefined;
  }
}

/** Listens to the dawai that answers there, to the secret that only it and this user have. The promise says whether one does. */
function listen(at: Where | undefined, hears: (m: FromDawai) => void = () => {}): { there: Promise<boolean>; close: () => void } {
  if (!at) return { there: Promise.resolve(false), close: () => {} };
  const socket = new WebSocket(`ws://127.0.0.1:${at.port}/`);
  const there = new Promise<boolean>((done) => {
    const late = setTimeout(over, 3_000, false);
    function over(is: boolean) { clearTimeout(late); done(is); if (!is) socket.close(); }
    socket.onopen = () => socket.send(JSON.stringify({ is: "hello", version: VERSION, secret: at.secret }));
    socket.onmessage = (e) => {
      try {
        const m = JSON.parse(String(e.data)) as FromDawai;
        if (m.is === "hello") over(true);
        hears(m);
      } catch { over(false); }
    };
    socket.onclose = socket.onerror = () => over(false);
  });
  return { there, close: () => socket.close() };
}
async function answers(at: Where | undefined) {
  const { there, close } = listen(at), is = await there;
  close();
  return is;
}

/** What /pick is answered: the number of the folder or the song and what it's called, or what's wrong, for a person. Never where the folder is. Nothing was chosen: 204. */
export interface PickAnswer { status: 200 | 204 | 400 | 409 | 422 | 503; body?: { folder: number; name: string } | { song: number; name: string } | { wrong: string; fix: string } }
const NOT_NOW: PickAnswer = { status: 503, body: { wrong: "dawai can't take a folder right now", fix: "Quit dawai, open it again, and then choose the folder" } };
/** Its disk may be slow, or never answer. */
const LOOKS_WITHIN = 10_000;
const SLOW: PickAnswer = { status: 503, body: { wrong: "The disk with that folder isn't answering", fix: "See whether it's connected, and choose the folder again" } };

const PICKS: PickFor[] = ["browse", "exports", "save_in", "song"];
/** What a page wants a folder for. Whatever else it says, such as where one is, is no request for one. */
function wants(asked: string): PickFor | undefined {
  try {
    const all = JSON.parse(asked) as unknown;
    if (typeof all !== "object" || !all || Object.keys(all).join() !== "for") return undefined;
    const { for: what } = all as { for: unknown };
    return PICKS.find((one) => one === what);
  } catch {
    return undefined;
  }
}

/** Brings dawai a folder, on a connection that's only for this one. */
function bring(at: { port: number; app: string }, picked: HelloApp["picked"], within: number): Promise<PickAnswer> {
  const socket = new WebSocket(`ws://127.0.0.1:${at.port}/`);
  return new Promise<PickAnswer>((done) => {
    let open = false;
    const over = (answer: PickAnswer) => { clearTimeout(late); done(answer); socket.close(); };
    const late = setTimeout(() => over(open ? SLOW : NOT_NOW), within);
    socket.onopen = () => {
      open = true;
      const hello: HelloApp = { is: "hello", version: VERSION, secret: at.app, picked };
      socket.send(JSON.stringify(hello));
    };
    socket.onmessage = (e) => {
      try {
        const said = JSON.parse(String(e.data)) as AboutFolder;
        if (said.is === "picked" && typeof said.name === "string") {
          const { name, song, folder } = said;
          if (picked.for === "song" ? Number.isSafeInteger(song) : Number.isSafeInteger(folder)) return over({ status: 200, body: picked.for === "song" ? { song: song!, name } : { folder: folder!, name } });
        }
        if (said.is === "no" && "why" in said) return over({ status: 422, body: { wrong: said.wrong, fix: said.fix } });
      } catch { /* that's no dawai */ }
      over(NOT_NOW);
    };
    socket.onclose = socket.onerror = () => over(NOT_NOW);
  });
}

const isThere = (pid: number) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const pause = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** What the program has said since then. The file may be gone: somebody tidied up. */
function saidSince(file: string, from: number): string[] {
  try {
    return readFileSync(file).subarray(from).toString().trim().split("\n");
  } catch {
    return [""];
  }
}

export class Program {
  private program: string;
  private at: Places;
  private before: string[];
  private child?: ChildProcess;
  private over?: Promise<void>;
  private starting = false;
  private stopping = false;
  private trouble?: Trouble;
  private picking = false;

  /** `before`: words in front of ours, for a test's stand-in. */
  constructor(program: string, at: Places, before: string[] = []) {
    this.program = program;
    this.at = at;
    this.before = before;
  }

  /** `first`: with First song, whatever was open last. False if it runs already, also if that's one from before this app crashed. */
  async start(first = false): Promise<boolean> {
    if (this.child || this.starting || this.stopping) return false;
    this.starting = true;
    try {
      const runs = await answers(line(this.at.data));
      this.trouble = undefined;
      if (runs || this.stopping) return false;
      this.spawn(first);
      return true;
    } finally {
      this.starting = false;
    }
  }

  private spawn(first: boolean) {
    const { data, songs, agents, muted } = this.at, file = join(data, LOG);
    const words = ["--data", data, "--window-port", "0", "--window-page", PAGE, "--agents-port", String(agents), "--songs", songs, ...(first ? ["--first-song"] : []), muted ? "--muted" : "--aloud"];
    mkdirSync(data, { recursive: true });
    const had = statSync(file, { throwIfNoEntry: false })?.size ?? 0, from = had > MOST_LOG ? 0 : had, log = openSync(file, from ? "a" : "w", 0o600);
    // In a group of its own, so it plays on if this app crashes.
    const child = spawn(this.program, [...this.before, ...words], { stdio: ["ignore", log, log], cwd: data, detached: true });
    closeSync(log);
    this.child = child;
    this.over = new Promise((done) => {
      const over = async (code: number | null, why?: string) => {
        if (this.child !== child) return;
        const said = saidSince(file, from);
        if (said.some((l) => l.includes('"ready":true'))) this.trouble = { ended: true };
        // It never got as far as a song. Unless that's because another one runs in this folder, which was just starting.
        else if (!(code === REFUSED && await answers(line(data)))) {
          const exactly = said.at(-2)?.startsWith(EXACTLY) ? said.at(-2)!.slice(EXACTLY.length) : undefined;
          this.trouble = { wrong: (why ?? said.at(-1)!).replace(NOT_STARTED, "") || "It ended and didn't say why", first_song: code === LAST_SONG, ...(exactly && { exactly }) };
        }
        this.child = undefined;
        done();
      };
      child.once("error", (e) => void over(null, e.message));
      child.once("exit", (code) => void over(code));
    });
  }

  /** What the page's /where is answered. */
  where(): { status: number; body: Trouble | Pick<Where, "port" | "secret"> } {
    if (this.trouble) return { status: 503, body: this.trouble };
    const at = line(this.at.data);
    return at ? { status: 200, body: { port: at.port, secret: at.secret } } : { status: 503, body: {} };
  }

  /** A page asks for a folder, and says only what for. `opens` shows the person the Mac's own dialog and gives the folder they chose,
   *  or nothing. It goes from here straight to dawai, and the page gets what this gives. `first`: none was ever chosen before. */
  async pick(asked: string, opens: (what: PickFor, first: boolean) => Promise<string | undefined>, within = LOOKS_WITHIN): Promise<PickAnswer> {
    const what = wants(asked), before = join(this.at.data, "window", "has-picked");
    if (!what) return { status: 400 };
    if (this.picking) return { status: 409 }; // the dialog is open already
    if (!line(this.at.data)?.app) return NOT_NOW; // before anyone chooses for nothing
    this.picking = true;
    try {
      const path = await opens(what, !existsSync(before));
      if (path === undefined) return { status: 204 };
      // Read again: dawai can have been started anew while the dialog was open.
      const at = line(this.at.data);
      if (!at?.app) return NOT_NOW;
      const answer = await bring({ port: at.port, app: at.app }, { for: what, path }, within);
      // Only that there was one, not which. If it can't be written, the next dialog opens in Music once more.
      if (answer.status === 200) try { writeFileSync(before, ""); } catch { /* as said */ }
      return answer;
    } finally {
      this.picking = false;
    }
  }

  /** Brings dawai a song that was opened in Finder, as one chosen in the dialog is. Nothing if no dawai can take it yet. */
  async brings(path: string, within = LOOKS_WITHIN): Promise<PickAnswer | undefined> {
    const at = line(this.at.data);
    if (!at?.app) return undefined;
    const answer = await bring({ port: at.port, app: at.app }, { for: "song", path }, within);
    return answer === NOT_NOW ? undefined : answer;
  }

  /** Says why saving fails, if it does, and `undefined` once it works again. `there`: it has said how it is, or doesn't answer. */
  watchSaving(tell: (why?: string) => void): { there: Promise<void>; close: () => void } {
    let known!: () => void;
    const heard = new Promise<void>((r) => { known = r; }), tells = (s?: Saving) => { tell(s?.saving === "failing" ? s.why : undefined); known(); };
    const { there, close } = listen(line(this.at.data), (m) => { if (m.is === "whole" || m.is === "saving") tells(m.saving); });
    return { there: Promise.race([heard, there.then((is) => (is ? pause(3_000) : undefined))]), close };
  }

  /** It was still there when `stop` gave up waiting, so it may still be saving. */
  stillRuns = false;

  /** Asks it to stop. It saves first, and has all the time it needs for that. Gives what couldn't be saved, if anything. */
  async stop(within = STOPS_WITHIN): Promise<string | undefined> {
    this.stopping = true;
    const file = join(this.at.data, LOG), size = statSync(file, { throwIfNoEntry: false })?.size ?? 0, { child, over } = this;
    let broke = false;
    if (child && over) {
      child.kill("SIGTERM");
      let forced = false;
      const late = setTimeout(() => { forced = child.kill("SIGKILL"); }, within);
      await over;
      clearTimeout(late);
      if (forced) return `dawai didn't answer for ${within / 1000} seconds.`;
      broke = child.exitCode !== 0 && !!this.trouble?.ended; // it had a song, so there was something to save
    } else {
      // One that this app didn't start. Only once it has answered to the secret in the same line is it certainly ours.
      const at = line(this.at.data);
      if (!at?.pid || !await answers(at)) return;
      try { process.kill(at.pid, "SIGTERM"); } catch { return; }
      this.stillRuns = false;
      for (let left = within; left > 0 && isThere(at.pid); left -= 50) await pause(50);
      if (isThere(at.pid)) {
        this.stillRuns = true;
        return `It hasn’t stopped after ${within / 1000} seconds, and may still be saving. Open dawai again to see whether everything is there.`;
      }
    }
    const last = saidSince(file, size).find((l) => l.startsWith(NOT_SAVED))?.slice(NOT_SAVED.length);
    return last ?? (broke ? "dawai stopped before it had saved everything." : undefined);
  }
}
