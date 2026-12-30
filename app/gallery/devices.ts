// Each device with a small picture, with its knobs as dawai has them (crates/nodes/src/all), and a song that has them all:
// ?graph&pretend=pictures. The made-up devices in link/songs.ts have only a few of their settings.
import type { NodeInfo, SettingInfo } from "../link/messages.ts";
import type { Id } from "../link/records.ts";
import { NODES, Writing } from "../link/songs.ts";

type Knob = [id: string, unit: SettingInfo["unit"], low: number, high: number, start: number] | [id: string, unit: "choice", choices: string[], start: string];
const setting = (k: Knob): SettingInfo => {
  const id = k[0], name = id[0]!.toUpperCase() + id.slice(1).replaceAll("_", " "), base = { id, name, help: "", fast: false, automates: true };
  if (k.length === 4) return { ...base, unit: "choice", moves: "never", choices: k[2], start: k[3] };
  const [, unit, low, high, start] = k, moves = unit === "hz" ? "semitones" : unit === "ms" || unit === "beats" || unit === "ratio" ? "times" : "evenly";
  const most = moves === "times" ? high / low : Number((moves === "semitones" ? 12 * Math.log2(high / low) : high - low).toPrecision(6));
  return { ...base, unit, moves, low, high, start, amount: { low: moves === "times" ? 1 / most : -most, high: most } };
};
const device = (id: string, name: string, takes: NodeInfo["inputs"], gives: NodeInfo["gives"], settings: Knob[]): NodeInfo =>
  ({ id, name, about: "", inputs: takes, notes: false, gives, once: false, holds: false, settings: settings.map(setting), add: name });

/** What three of them show of themselves. */
const turns = (id: "turned_down" | "shut"): NodeInfo["shows"] => [{ id, help: "", ...(id === "shut" ? { unit: "percent", low: 0, high: 100 } : { unit: "db", low: 0, high: 24 }) }];

const DEVICES: NodeInfo[] = [
  { ...device("saw", "Saw", [], "sound", [["tune", "semitones", -48, 48, 0], ["level", "level", -60, 6, -6], ["copies", "count", 1, 7, 1], ["detune", "semitones", 0, 1, 0.2], ["spread", "percent", 0, 100, 70]]), notes: true },
  { ...device("tone", "Tone", [], "sound", [["wave", "choice", ["Sine", "Triangle", "Square"], "Sine"], ["tune", "semitones", -48, 48, 0], ["width", "percent", 5, 95, 50], ["phase", "percent", -400, 400, 0], ["level", "level", -60, 6, -6]]), notes: true },
  { ...device("fm", "FM pair", [], "sound", [["tune", "semitones", -48, 48, 0], ["ratio", "ratio", 0.25, 16, 2], ["fine", "semitones", -1, 1, 0], ["bite", "percent", 0, 100, 40], ["bite_decay", "ms", 1, 20000, 600], ["level", "level", -60, 6, -6]]), notes: true },
  { ...device("noise", "Noise", [], "sound", [["kind", "choice", ["White", "Pink", "Crackle"], "White"], ["level", "level", -60, 6, -12]]) },
  { ...device("kick", "Kick", [], "sound", [["tune", "hz", 20, 2000, 50], ["punch", "semitones", 0, 60, 30], ["tail", "ms", 10, 4000, 500], ["level", "level", -60, 6, -6]]), notes: true },
  { ...device("metal_noise", "Metal noise", [], "sound", [["tune", "semitones", -24, 24, 0], ["tone", "hz", 200, 16000, 7000], ["decay", "ms", 5, 5000, 60], ["level", "level", -60, 6, -6]]), notes: true },
  { ...device("pluck", "Pluck", [], "sound", [["tune", "semitones", -48, 48, 0], ["decay", "ms", 50, 20000, 2000], ["brightness", "percent", 0, 100, 50], ["position", "percent", 5, 50, 20], ["level", "level", -60, 6, -6]]), notes: true },
  { ...device("grains", "Grains", [], "sound", [["place", "percent", 0, 100, 20], ["scatter", "percent", 0, 100, 10], ["size", "ms", 5, 500, 80], ["level", "level", -60, 6, -6], ["density", "count", 2, 8, 2], ["width", "percent", 0, 100, 0]]), notes: true },
  { ...device("filter", "Filter", ["sound"], "sound", [["kind", "choice", ["Low", "Band", "High"], "Low"], ["cutoff", "hz", 20, 20000, 1000], ["resonance", "percent", 0, 100, 10]]) },
  { ...device("eq", "EQ", ["sound"], "sound", [["low_cut", "hz", 20, 1000, 20], ["low", "db", -15, 15, 0], ["low_at", "hz", 20, 1000, 100], ["low_mid", "db", -15, 15, 0], ["low_mid_at", "hz", 20, 20000, 400], ["low_mid_width", "semitones", 1, 48, 12], ["high_mid", "db", -15, 15, 0], ["high_mid_at", "hz", 20, 20000, 2500], ["high_mid_width", "semitones", 1, 48, 12], ["high", "db", -15, 15, 0], ["high_at", "hz", 1000, 20000, 8000]]) },
  { ...device("drive", "Drive", ["sound"], "sound", [["shape", "choice", ["Soft", "Hard", "Fold", "Crush"], "Soft"], ["amount", "db", 0, 36, 12], ["tone", "hz", 200, 20000, 20000], ["mix", "percent", 0, 100, 100], ["level", "level", -60, 6, -9]]) },
  { ...device("compressor", "Compressor", ["sound", "trigger"], "sound", [["threshold", "db", -60, 0, -18], ["ratio", "ratio", 1, 20, 4], ["attack", "ms", 0.1, 200, 10], ["release", "ms", 5, 2000, 120], ["makeup", "db", 0, 24, 0]]), shows: turns("turned_down") },
  { ...device("limiter", "Limiter", ["sound"], "sound", [["push", "db", -12, 24, 0], ["ceiling", "db", -24, 0, -1], ["release", "ms", 5, 1000, 80]]), shows: turns("turned_down") },
  { ...device("gate", "Gate", ["sound", "trigger"], "sound", [["threshold", "db", -60, 0, -30], ["attack", "ms", 0.1, 200, 1], ["hold", "ms", 0.1, 2000, 50], ["release", "ms", 5, 2000, 100]]), shows: turns("shut") },
  { ...device("delay", "Delay", ["sound"], "sound", [["time", "ms", 1, 500, 3.82226], ["feedback", "percent", -120, 120, 50], ["tone", "hz", 200, 20000, 20000]]) },
  { ...device("echo", "Echo", ["sound"], "sound", [["time", "beats", 0.03125, 4, 0.75], ["feedback", "percent", 0, 120, 50], ["tone", "hz", 200, 20000, 5000], ["sides", "percent", 0, 100, 0], ["motion", "choice", ["Slide", "Fade"], "Slide"], ["mix", "percent", 0, 100, 30]]) },
  { ...device("room", "Room", ["sound"], "sound", [["size", "percent", 0, 100, 50], ["decay", "ms", 100, 20000, 1800], ["tone", "hz", 500, 20000, 6000], ["wait", "ms", 0.1, 500, 10], ["mix", "percent", 0, 100, 30]]) },
  { ...device("chorus", "Chorus", ["sound"], "sound", [["time", "ms", 1, 30, 12], ["cycle", "beats", 0.0625, 64, 4], ["depth", "percent", 0, 100, 50], ["feedback", "percent", -90, 90, 0], ["mix", "percent", 0, 100, 50]]) },
  { ...device("phaser", "Phaser", ["sound"], "sound", [["centre", "hz", 50, 10000, 800], ["dips", "count", 1, 6, 2], ["feedback", "percent", -90, 90, 0], ["mix", "percent", 0, 100, 100]]) },
  { ...device("width", "Width", ["sound"], "sound", [["width", "percent", 0, 200, 100]]) },
  { ...device("stutter", "Stutter", ["sound"], "sound", [["slice", "beats", 0.03125, 4, 0.25], ["fade", "percent", 0, 100, 0]]) },
  { ...device("envelope", "Envelope", [], "control", [["attack", "ms", 0.1, 10000, 5], ["decay", "ms", 1, 20000, 300], ["sustain", "percent", 0, 100, 0], ["release", "ms", 1, 20000, 200], ["depth", "percent", 0, 100, 100]]), notes: true },
  { ...device("lfo", "LFO", [], "control", [["shape", "choice", ["Sine", "Triangle", "Saw", "Square"], "Sine"], ["cycle", "beats", 0.0625, 64, 4], ["start", "percent", 0, 100, 0], ["depth", "percent", 0, 100, 100]]) },
  { ...device("free_lfo", "Free LFO", [], "control", [["shape", "choice", ["Sine", "Triangle", "Saw", "Square"], "Sine"], ["speed", "hz", 0.01, 50, 5], ["start", "percent", 0, 100, 0], ["depth", "percent", 0, 100, 100]]) },
];

/** All that the pretend can add, with these in place of the made-up ones. */
export const WITH_DEVICES: NodeInfo[] = [...NODES.filter((n) => !DEVICES.some((d) => d.id === n.id)), ...DEVICES];

/** Five tracks, with every one of them on one or another. `filter` is on the first, to move it from a test. */
export function pictured() {
  const w = new Writing();
  w.track("Master", 0, "main");
  const made: Record<string, Id> = {};
  const track = (name: string, order: number, chain: [is: string, set?: object][]) => {
    const t = w.track(name, order);
    let last: Id | undefined;
    for (const [is, set] of chain) {
      const n = w.node(t.track, is, { name: DEVICES.find((d) => d.id === is)!.name, ...(set && { set }) });
      made[is] = n;
      if (last) w.cable(last, n);
      last = n;
    }
    w.cable(last!, t.mute);
    w.cable(t.track, "main", undefined, { tap: "after" });
    return t.track;
  };
  const bass = track("Bass", 1, [["saw", { copies: 3, detune: 0.4 }], ["filter", { cutoff: 700, resonance: 55 }], ["drive", { amount: 18 }], ["compressor", { threshold: -24, ratio: 6 }]]);
  const lfo = w.node(bass, "lfo", { name: "LFO", set: { depth: 70 } }), envelope = w.node(bass, "envelope", { name: "Envelope", set: { attack: 40, sustain: 40 } });
  w.cable(lfo, made.filter!, "cutoff", { amount: 12 });
  w.cable(envelope, made.filter!, "resonance", { amount: 20 });
  track("Chords", 3, [["tone", { wave: "Square", width: 30 }], ["eq", { low: 6, low_mid: -8, high_mid: 5, high: -6 }], ["chorus"], ["phaser", { dips: 3, feedback: 40 }], ["width", { width: 140 }]]);
  track("Lead", 5, [["fm"], ["echo"], ["room"], ["delay", { time: 60, feedback: -70 }]]);
  track("Drums", 7, [["kick"], ["metal_noise"], ["noise", { kind: "Crackle" }], ["gate"], ["limiter", { push: 8 }]]);
  track("Strings", 9, [["pluck"], ["grains"], ["stutter"]]);
  return { song: w.song, bass, filter: made.filter!, drive: made.drive! };
}

/** Draft for #2135, never merged: a made-up song with one busy track. */
export function busy() {
  const w = new Writing(), eight = [0, 1, 2, 3, 4, 5, 6, 7], main = (t: Id) => w.cable(t, "main", undefined, { tap: "after" });
  w.track("Master", 0, "main");
  w.add("section", "s", { at: 0, name: "Intro" }); w.add("section", "s", { at: 32, name: "Drop" }); w.add("section", "s", { at: 96, name: "Break" });
  const rows = [1, 2, 3].map((order) => w.add("row", "r", { name: `Row ${order}`, order }));
  const chain = (t: { track: Id; mute: Id }, all: [is: string, set?: object, name?: string][]) => {
    const made = all.map(([is, set, name]) => w.node(t.track, is, { name: name ?? DEVICES.find((d) => d.id === is)!.name, ...(set && { set }) }));
    [...made, t.mute].reduce((a, b) => (w.cable(a, b), b)); main(t.track); return made;
  };
  const drums = w.track("Drums", 1); chain(drums, [["kick"], ["compressor"], ["limiter"]]);
  const beat = [...eight.map((i): [number, number] => [i, 36]), ...eight.map((i): [number, number] => [i + 0.5, 42]), [1, 38], [3, 38], [5, 38], [7, 38]] as [number, number][];
  w.clip(drums.track, "Four floor", { row: rows[0], loop: 8 }, beat); w.clip(drums.track, "Four floor", { at: 0, for: 96, loop: 8 }, beat);
  const bass = w.track("Bass", 3);
  const [, filter] = chain(bass, [["saw", { copies: 3, detune: 0.4 }], ["filter", { cutoff: 700, resonance: 55 }], ["eq", { low: 6, low_mid: -8, high_mid: 5, high: -6 }], ["drive", { amount: 18 }], ["compressor", { threshold: -24, ratio: 6 }], ["echo", { mix: 25 }], ["room"]]);
  const lfo = w.node(bass.track, "lfo", { name: "LFO", set: { depth: 70 } }); w.cable(lfo, filter!, "cutoff", { amount: 12 });
  const low = [0.5, 1.5, 2.75, 4.5, 5.5, 7.25, 8.5, 9.5, 10.75, 12.5, 13.5, 15.25].map((at, i): [number, number] => [at, 36 + [0, 0, 3, 0, 0, -2, 0, 0, 5, 3, 0, -2][i]!]);
  w.clip(bass.track, "Answer", { row: rows[0] }, low); w.clip(bass.track, "Reply", { row: rows[1], loop: 8 }, low.filter(([at]) => at < 8)); w.clip(bass.track, "Answer", { at: 32, for: 64 }, low);
  const chords = w.track("Chords", 5); chain(chords, [["tone"], ["chorus"]]);
  const four = [0, 4, 8, 12].flatMap((at) => [48, 51, 55].map((p): [number, number] => [at, p + (at % 8 ? -2 : 0)]));
  w.clip(chords.track, "Four chords", { row: rows[1] }, four); w.clip(chords.track, "Four chords", { at: 32, for: 96 }, four);
  return { song: w.song, bass: bass.track };
}
