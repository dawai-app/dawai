// Where a song's bars and beats are, in quarter notes: what the views draw in. app/time works it out, in ticks.
import type { BarStart } from "../look/index.ts";
import { TICKS_PER_QUARTER as TICKS } from "../time/map.ts";
import type { Song } from "./model.ts";

const ticks = (beat: number) => Math.floor(beat * TICKS + 0.0001);

/** The bar it's in, from 1. */
export const barAt = (song: Song, beat: number) => song.time.barAt(ticks(beat));

/** Where a bar starts. The one after the last is the end of the song. */
export const startOf = (song: Song, bar: number) => song.time.ticksAtBarBeat(Math.max(1, bar), 1) / TICKS;

/** How far through its bar it is, from 0 to 1. Before the song starts, 0. */
export const through = (song: Song, beat: number) => {
  if (beat < 0) return 0;
  const bar = barAt(song, beat), from = startOf(song, bar);
  return (beat - from) / (startOf(song, bar + 1) - from);
};

/** "21.2": bar 21, its second beat. */
export const position = (song: Song, beat: number) => `${barAt(song, beat)}.${Math.floor(song.time.beatAt(ticks(beat)))}`;

/** So many bars at a time, always the same ones: with 4, bars 1 to 4, then 5 to 8. */
export const page = (song: Song, beat: number, bars: number): [number, number] => {
  const first = Math.floor((barAt(song, beat) - 1) / bars) * bars + 1;
  return [startOf(song, first), startOf(song, first + bars)];
};

/** The next beat, or the one before. */
export const beatFrom = (song: Song, beat: number, way: 1 | -1) => {
  const now = ticks(beat);
  if (way > 0) return song.time.next("beat", now + 1) / TICKS;
  const here = song.time.bars(now, now + 1)[0]!, into = Math.floor((beat - here.at) / here.beat);
  if (into > 0) return here.at + (into - 1) * here.beat;
  const before = song.time.bars(here.at * TICKS - 1, here.at * TICKS)[0]!;
  return before.at + (Math.ceil(before.length / before.beat) - 1) * before.beat;
};

/** Every bar in a stretch. The last answer is kept, because every track asks for the same one on every frame. */
export function barsIn(song: Song, [from, to]: [number, number]): readonly BarStart[] {
  if (last.time !== song.time || last.from !== from || last.to !== to) last = { time: song.time, from, to, bars: song.time.bars(ticks(from), Math.ceil(to * TICKS)) };
  return last.bars;
}
let last: { time?: Song["time"]; from: number; to: number; bars: readonly BarStart[] } = { from: 0, to: 0, bars: [] };
