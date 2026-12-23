// Songs as large as they may get, to see that they draw smoothly: ?view=Song&state=big and ?view=Clips&state=long.
import type { Clip, Song, Track } from "../views/model.ts";

const BARS = 300, TRACKS = 30;

/** The same numbers every time, from 0 up to 1. */
function dice(seed: number) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

function clip(name: string, beats: number, count: number, roll: () => number, rows?: number): Clip {
  const notes = Array.from({ length: count }, (_, i) => ({ at: (i * beats) / count, long: 0.1 + roll() * 0.6, pitch: rows ? Math.floor(roll() * rows) : 40 + Math.floor(roll() * 30), loud: 0.3 + roll() * 0.7 }));
  return { name, beats, notes };
}

const track = (i: number, clips: Clip[], placed: Track["placed"], more: Partial<Track> = {}): Track => ({
  id: "t" + i, name: `Track ${i + 1}`, colour: i, rows: i % 4 === 0 ? ["Kick", "Rim", "Closed", "Open"] : undefined, clips, placed,
  level: 0.7, levelText: "−4.8 dB", nodes: [], controls: [], fills: [], ...more,
});

/** 30 tracks, 300 bars, 1,000 clips and 50,000 notes, about 110,000 with repeats. */
export function big(): Pick<Song, "bars" | "sections" | "tracks" | "macros" | "coming"> {
  const roll = dice(7);
  const tracks = Array.from({ length: TRACKS }, (_, i) => {
    const many = i < 10 ? 34 : 33, edge = (k: number) => Math.round((k * BARS) / many) * 4;
    const placed = Array.from({ length: many }, (_, k) => ({ clip: clip(`Part ${k + 1}`, 16, 50, roll, i % 4 ? undefined : 4), from: edge(k), beats: edge(k + 1) - edge(k) }));
    return track(i, placed.slice(0, 8).map((p) => p.clip), placed);
  });
  const sections = Array.from({ length: 15 }, (_, i) => ({ name: `Part ${i + 1}`, bar: i * 20, bars: 20 }));
  return { bars: BARS, sections, tracks, macros: [], coming: [] };
}

/** 30 tracks of 8 clips, with 2,000 notes in each. All of one row plays. */
export function long(): Track[] {
  const roll = dice(11);
  return Array.from({ length: TRACKS }, (_, i) => track(i, Array.from({ length: 8 }, (_, k) => clip(`Take ${k + 1}`, 256, 2000, roll, i % 4 ? undefined : 4)), [], { launched: 0 }));
}

/** Which beats Song shows: `zoom` goes in and out, `scroll` goes along at one size, and `part` stays between two beats. */
export function showing(move: string | null): (() => [number, number]) | undefined {
  const all = BARS * 4;
  let step = 0, last = -1;
  const next = () => { // once a frame, however many ask
    const now = document.timeline.currentTime as number;
    if (now !== last) step++;
    last = now;
    return step;
  };
  if (move === "zoom") return () => { const wide = all * (0.55 + 0.45 * Math.cos(next() / 20)), from = (all - wide) * 0.4; return [from, from + wide]; };
  if (move === "scroll") return () => { const from = all * 0.25 * (1 + Math.sin(next() / 40)); return [from, from + all / 2]; };
  if (move === "part") return () => [130.3, 371.9];
  return undefined;
}
