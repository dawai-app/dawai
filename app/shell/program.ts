// Starts our program, says where it is, and stops it. It knows nothing about Electron.
import { spawn, type ChildProcess } from "node:child_process";
import { closeSync, mkdirSync, openSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { VERSION } from "../link/messages.ts";
import { PAGE, type Places } from "./ours.ts";

/** What the program ends with when it couldn't start, and when that's only because the last song can't be opened: see
 *  crates/dawai/src/main.rs. */
const REFUSED = 2, LAST_SONG = 3;
/** By itself it takes 20 seconds at most, on a slow disk. */
const STOPS_WITHIN = 30_000;
/** What the program says goes in this file in dawai's own folder. Not to us: if this app crashes, the program plays on. */
export const LOG = "dawai.log";
const MOST_LOG = 1 << 20;

/** `code`: 0 if everything went well, null if the system ended it. `said`: the last line of what it said. */
export interface Ended { code: number | null; said: string }

/** Where the program says that it is. After a crash that's no longer true. */
function line(data: string): { port: number; secret: string } | undefined {
  try {
    const { window_port: port, window_secret: secret } = JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as Record<string, unknown>;
    return typeof port === "number" && typeof secret === "string" ? { port, secret } : undefined;
  } catch {
    return undefined;
  }
}

/** Whether a dawai really answers there, to the secret that only it and this user have. */
const answers = (at: ReturnType<typeof line>) => !at ? Promise.resolve(false) : new Promise<boolean>((done) => {
  const socket = new WebSocket(`ws://127.0.0.1:${at.port}/`), over = (is: boolean) => { clearTimeout(late); done(is); socket.close(); };
  const late = setTimeout(over, 3_000, false);
  socket.onopen = () => socket.send(JSON.stringify({ is: "hello", version: VERSION, secret: at.secret }));
  socket.onmessage = (e) => { try { over((JSON.parse(String(e.data)) as { is?: unknown }).is === "hello"); } catch { over(false); } };
  socket.onclose = socket.onerror = () => over(false);
});

export class Program {
  private program: string;
  private at: Places;
  private before: string[];
  private child?: ChildProcess;
  private ended?: Promise<Ended>;
  private starting = false;
  private wrong?: { wrong: string; first_song: boolean };

  /** `before`: words in front of ours, for a test's stand-in. */
  constructor(program: string, at: Places, before: string[] = []) {
    this.program = program;
    this.at = at;
    this.before = before;
  }

  /** `first`: with First song, whatever was open last. False if it runs already, also if that's one from before this app crashed. */
  async start(first = false): Promise<boolean> {
    if (this.child || this.starting) return false;
    this.starting = true;
    try {
      const runs = await answers(line(this.at.data));
      this.wrong = undefined;
      if (runs) return false;
      this.spawn(first);
      return true;
    } finally {
      this.starting = false;
    }
  }

  private spawn(first: boolean) {
    const { data, songs, agents, muted } = this.at, file = join(data, LOG);
    const words = ["--data", data, "--window-port", "0", "--window-page", PAGE, "--agents-port", String(agents), "--songs", songs, ...(first ? ["--first-song"] : []), ...(muted ? ["--muted"] : [])];
    mkdirSync(data, { recursive: true });
    const had = statSync(file, { throwIfNoEntry: false })?.size ?? 0, from = had > MOST_LOG ? 0 : had, log = openSync(file, from ? "a" : "w", 0o600);
    // In a group of its own, so it plays on if this app crashes.
    const child = spawn(this.program, [...this.before, ...words], { stdio: ["ignore", log, log], cwd: data, detached: true });
    closeSync(log);
    this.child = child;
    this.ended = new Promise((done) => {
      const over = async (code: number | null, why?: string) => {
        if (this.child !== child) return;
        const all = readFileSync(file).subarray(from).toString().trim(), said = why ?? all.split("\n").at(-1)!;
        // It never got as far as a song. Unless that's because another one runs in this folder, which was just starting.
        if (!all.includes('"ready":true') && !(code === REFUSED && await answers(line(data)))) this.wrong = { wrong: said.replace(/^dawai didn't start: /, "") || "It ended and didn't say why", first_song: code === LAST_SONG };
        this.child = undefined;
        done({ code, said });
      };
      child.once("error", (e) => void over(null, e.message));
      child.once("exit", (code) => void over(code));
    });
  }

  /** What the page's /where is answered. */
  where(): { status: number; body: object } {
    if (this.wrong) return { status: 503, body: this.wrong };
    const at = line(this.at.data);
    return at ? { status: 200, body: at } : { status: 503, body: {} };
  }

  /** It saves first, and has all the time it needs for that. Nothing if this app didn't start one. */
  async stop(): Promise<Ended | undefined> {
    const { child, ended } = this;
    if (!child || !ended) return;
    child.kill("SIGTERM");
    const late = setTimeout(() => child.kill("SIGKILL"), STOPS_WITHIN);
    return ended.finally(() => clearTimeout(late));
  }
}
