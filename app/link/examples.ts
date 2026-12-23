// Songs for the tests, as dawai would send them. It's here to be read as records, not to be heard.
import { readFileSync } from "node:fs";
import type { FromDawai, NodeInfo, SettingInfo, Whole } from "./messages.ts";
import type { Id, Thing } from "./records.ts";

/** One of crates/link/messages/. */
export const example = <T extends FromDawai>(name: string) => JSON.parse(readFileSync(new URL(`../../crates/link/messages/${name}.json`, import.meta.url), "utf8")) as T;

const setting = (id: string, unit: SettingInfo["unit"], moves: SettingInfo["moves"], more: Partial<SettingInfo> = {}): SettingInfo => ({ id, name: id[0]!.toUpperCase() + id.slice(1), help: "", unit, moves, fast: false, automates: true, ...more });
const node = (id: string, settings: SettingInfo[], more: Partial<NodeInfo> = {}): NodeInfo => ({ id, name: id, about: "", inputs: ["sound"], notes: false, gives: "sound", once: false, holds: false, settings, ...more });
export const NODES: NodeInfo[] = [
  node("in", []), node("out", []), node("mute", [setting("mute", "switch", "never", { start: false })]),
  node("level", [setting("level", "level", "evenly", { low: -60, high: 6, start: 0 }), setting("pan", "percent", "evenly", { low: -100, high: 100, start: 0 })]),
  node("filter", [setting("kind", "choice", "never", { choices: ["Low", "Band", "High"], start: "Low" }), setting("cutoff", "hz", "semitones", { low: 20, high: 20000, start: 1000 })]),
  node("compressor", [setting("threshold", "db", "evenly", { low: -60, high: 0, start: -18 })], { inputs: ["sound", "trigger"] }),
  node("sampler", [setting("tune", "semitones", "evenly", { low: -48, high: 48, start: 0 })], { inputs: [], notes: true }),
  node("notes", [], { notes: true, holds: true }),
  node("lfo", [setting("depth", "percent", "evenly", { low: 0, high: 100, start: 100 })], { gives: "control", inputs: [] }),
  node("macro", [setting("value", "percent", "evenly", { low: 0, high: 100, start: 0 })], { gives: "control", inputs: [], once: true }),
];

/** Makes records, with ids that go up. */
export class Writing {
  readonly song: Thing[] = [{ id: "song", kind: "song", name: "Rain song", key: "F minor" }, { id: "b1", kind: "tempo", at: 0, bpm: 120, then: "hold" }, { id: "g1", kind: "signature", at: 0, top: 4, bottom: 4 }];
  #n = 100;
  add<K extends Thing["kind"]>(kind: K, letter: string, fields: object): Id {
    const id = `${letter}${this.#n++}` as Id;
    this.song.push({ id, kind, ...fields } as Thing);
    return id;
  }
  node(inside: Id, is: string, more: object = {}) { return this.add("node", "n", { in: inside, is, name: is[0]!.toUpperCase() + is.slice(1), on: true, ...more }); }
  cable(from: Id, to: Id, into = "sound", more: object = {}) { return this.add("cable", "w", { from, to, into, ...more }); }
  /** A track with its own four, joined up. `level` is what comes before its mute. */
  track(name: string, order: number, id?: Id) {
    const track = id ?? this.add("track", "t", { name, colour: 1 + (order % 12), order });
    if (id) this.song.push({ id, kind: "track", name, colour: 1, order });
    const [inside, mute, level, out] = ["in", "mute", "level", "out"].map((is) => this.node(track, is, { own: true })) as [Id, Id, Id, Id];
    this.cable(inside, mute); this.cable(mute, level); this.cable(level, out);
    return { track, inside, mute, level, out };
  }
  clip(track: Id, name: string, fields: object, notes: [at: number, pitch: number][] = []) {
    const clip = this.add("clip", "c", { in: track, name, loop: 16, from: 0, ...fields });
    return { clip, notes: notes.map(([at, pitch]) => this.add("note", "x", { in: clip, at, pitch, len: 0.5, vel: 127 })) };
  }
}

/** 30 tracks and 6,000 notes, with 8 boxes and a curve on each track. */
export function large() {
  const w = new Writing(), main = w.track("Master", 0, "main");
  void main;
  const row = Array.from({ length: 8 }, (_, i) => w.add("row", "r", { name: `Row ${i + 1}`, order: i }));
  const first = { note: "x0" as Id, level: "n0" as Id, clip: "c0" as Id };
  for (let t = 0; t < 30; t++) {
    const { track, mute, level } = w.track(`Track ${t + 1}`, t + 1);
    let last: Id | undefined, filter: Id | undefined;
    for (let k = 0; k < 8; k++) {
      const n = w.node(track, k ? "filter" : "sampler", k ? { set: { cutoff: 800 + k } } : {});
      if (last) w.cable(last, n);
      last = n;
      filter = n;
    }
    w.cable(last!, mute);
    w.cable(track, "main", undefined, { tap: "after" });
    for (let c = 0; c < 10; c++) {
      const { clip, notes } = w.clip(track, `Part ${c + 1}`, c < 5 ? { row: row[c] } : { at: (c - 5) * 32, for: 32 }, Array.from({ length: 20 }, (_, i) => [i * 0.75, 40 + ((i * 7) % 24)]));
      if (!t && c === 5) Object.assign(first, { note: notes[3], level, clip });
    }
    const curve = w.add("curve", "v", { node: filter, setting: "cutoff" });
    for (let p = 0; p < 20; p++) w.add("point", "p", { in: curve, at: p * 8, value: 400 + p * 31, then: "line" });
  }
  return { song: w.song, first };
}

export const whole = (song: Thing[], more: Partial<Whole> = {}): Whole => ({ ...example<Whole>("dawai-whole"), waiting: [], song, ...more });
