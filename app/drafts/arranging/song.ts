// A made-up song with odd bars, and the sums the mock-ups need. The real ones are the core's.
import { useSyncExternalStore } from "react";
import type { Note } from "../../look/index.ts";
import { bass, chords, drums, hats, kick, tune } from "../../gallery/song.ts";

export interface Clip { id: string; track: string; name: string; notes: Note[]; loop: number; from: number; at: number; long: number; waiting?: "new" | "going" }
export interface Track { id: string; name: string; colour: number; rows?: string[] }
export interface Signature { at: number; top: number; bottom: number }
export interface Tempo { at: number; bpm: number; then: "hold" | "line" }
export interface Section { at: number; name: string }
export interface Bar { at: number; long: number; number: number; short?: boolean }

export const tracks: Track[] = [
  { id: "kick", name: "Kick", colour: 0, rows: ["Kick", "Rim"] }, { id: "hats", name: "Hats", colour: 1, rows: ["Closed", "Open"] },
  { id: "bass", name: "Bass", colour: 3 }, { id: "chords", name: "Chords", colour: 4 }, { id: "lead", name: "Lead", colour: 5 }, { id: "dust", name: "Dust", colour: 6 },
];
// 4/4, then 7/8 from bar 9 (beat 32), then 4/4 again from bar 17 (beat 60).
export let signatures: Signature[] = [{ at: 0, top: 4, bottom: 4 }, { at: 32, top: 7, bottom: 8 }, { at: 60, top: 4, bottom: 4 }];
export let tempos: Tempo[] = [{ at: 0, bpm: 122, then: "hold" }, { at: 60, bpm: 122, then: "line" }, { at: 76, bpm: 140, then: "hold" }];
export const sections: Section[] = [{ at: 0, name: "Intro" }, { at: 32, name: "Sevens" }, { at: 60, name: "Drop" }, { at: 92, name: "Outro" }];

/** One of 12 notes and one of seven modes, or no key at all. */
export interface Key { note: string; mode: string }
export let key: Key | undefined = new URLSearchParams(location.search).has("nokey") ? undefined : { note: "F", mode: "minor" };

// The panel in the top bar changes these three. Everything that draws them calls `useTimes`.
let changes = 0;
const told = new Set<() => void>();
export interface Times { signatures: Signature[]; tempos: Tempo[]; key: Key | undefined }
export const times = (): Times => ({ signatures, tempos, key });
export function setTimes(next: Partial<Times>) { ({ signatures, tempos, key } = { ...times(), ...next }); changes++; told.forEach((f) => f()); }
export const useTimes = () => useSyncExternalStore((f) => (told.add(f), () => told.delete(f)), () => changes);
/** The tempo at a beat, partway through a glide too. */
export function tempoAt(beat: number) {
  const i = Math.max(0, tempos.findLastIndex((t) => t.at <= beat + 1e-6)), a = tempos[i]!, b = tempos[i + 1];
  return a.then === "line" && b ? a.bpm + ((b.bpm - a.bpm) * (beat - a.at)) / (b.at - a.at) : a.bpm;
}

let made = 0;
const clip = (track: string, name: string, notes: Note[], loop: number, at: number, long: number, more: Partial<Clip> = {}): Clip => ({ id: "c" + ++made, track, name, notes, loop, from: 0, at, long, ...more });
const line = tune("0,20,.5 1.5,18,.5 3,15,1 6,18,.5 7.5,20,1.5 10,23,.5 11.5,20,.5 13,18,2");
export const clips: Clip[] = [
  clip("kick", "Four floor", kick, 4, 8, 24), clip("kick", "Sevens", drums("x...x...x.x...", "......o......."), 3.5, 32, 28), clip("kick", "Four floor", kick, 4, 60, 40),
  clip("hats", "Sparse", drums("....o.......o...", "..............x."), 4, 0, 16), clip("hats", "Sevens", drums("x.o.x.o.x.o.oo", "............x."), 3.5, 32, 28), clip("hats", "Sixteens", hats, 4, 60, 32),
  clip("bass", "Answer", bass, 16, 8, 24), clip("bass", "Seven steps", tune("0,3,.4 1,3,.4 2,6,.9 3,1,.4"), 3.5, 32, 28), clip("bass", "Answer", bass, 16, 60, 32),
  clip("chords", "Four chords", chords, 16, 0, 32), clip("chords", "Four chords", chords, 16, 60, 32),
  clip("lead", "Bell line", line, 16, 16, 16), clip("lead", "Bell line", line, 16, 68, 24, { waiting: "new" }),
  clip("dust", "Rain on tin", tune("0,10,7.8 8,12,7.8"), 16, 0, 60),
];

/** Thirty tracks and a thousand clips, from the same parts. */
export function full() {
  const many = Array.from({ length: 30 }, (_, i): Track => ({ ...tracks[i % 6]!, id: "t" + i, name: `${tracks[i % 6]!.name} ${i + 1}${i % 7 ? "" : ", the second take"}`, colour: i }));
  return { tracks: many, clips: many.flatMap((t, i) => Array.from({ length: 34 }, (_, k) => { const same = clips.filter((x) => x.track === tracks[i % 6]!.id), c = same[k % same.length]!; return { ...c, id: t.id + k, track: t.id, at: k * 34 + (i % 3) * 4, long: k % 5 ? 28 : 8, waiting: undefined }; })) };
}

export const endOf = (list: Clip[]) => Math.max(0, ...list.map((c) => c.at + c.long));

/** Every bar until `to`. A signature always starts a new one, so the bar before may be short. */
export function barsUntil(to: number, list = signatures): Bar[] {
  const bars: Bar[] = [];
  list.forEach((s, i) => {
    const long = (s.top * 4) / s.bottom, end = list[i + 1]?.at ?? to;
    for (let at = s.at; at < Math.min(end, to); at += long) bars.push({ at, long: Math.min(long, end - at), number: bars.length + 1, short: at + long > end && i < list.length - 1 });
  });
  return bars;
}
export const barAt = (bars: Bar[], beat: number) => bars.findLast((b) => b.at <= beat + 1e-6) ?? bars[0]!;

const around = (n: number, loop: number) => ((n % loop) + loop) % loop;
let cuts = 0;
/** What's left of a clip between two places. The pattern carries on as if nothing had been cut. */
const piece = (c: Clip, from: number, to: number, id = c.id): Clip => ({ ...c, id, at: from, long: to - from, from: around(c.from + from - c.at, c.loop) });
export const trim = (c: Clip, from: number, to: number) => piece(c, from, to);
export const split = (c: Clip, at: number): Clip[] => (at > c.at && at < c.at + c.long ? [piece(c, c.at, at), piece(c, at, c.at + c.long, c.id + "x" + ++cuts)] : [c]);

/** Puts clips down. They win: what's under them is trimmed, split or removed. */
export function put(list: Clip[], down: Clip[]): Clip[] {
  const ids = new Set(down.map((c) => c.id));
  let rest = list.filter((c) => !ids.has(c.id));
  for (const d of down) rest = rest.flatMap((c) => {
    const end = c.at + c.long, stop = d.at + d.long;
    if (c.track !== d.track || end <= d.at || c.at >= stop) return [c];
    return [...(c.at < d.at ? [piece(c, c.at, d.at)] : []), ...(end > stop ? [piece(c, stop, end, c.at < d.at ? c.id + "x" + ++cuts : c.id)] : [])];
  });
  return [...rest, ...down];
}

export const GRIDS = [["1/2", 2], ["1/4", 1], ["1/8", 0.5], ["1/16", 0.25], ["1/32", 0.125]] as const;
