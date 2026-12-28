// Where a song's bars and beats are, in quarter notes: what the views draw in. app/time works it out, in ticks.
import type { BarStart } from "../look/index.ts";
import { TICKS_PER_QUARTER as TICKS, TimeMap } from "../time/map.ts";
import type { Song } from "./model.ts";

type Timed = Pick<Song, "time">;
const ticks = (beat: number) => Math.floor(beat * TICKS + 0.0001);

/** The bar it's in, from 1. */
export const barAt = (song: Timed, beat: number) => song.time.barAt(ticks(beat));

/** Where a bar starts. The one after the last is the end of the song. */
export const startOf = (song: Timed, bar: number) => song.time.ticksAtBarBeat(Math.max(1, bar), 1) / TICKS;

/** How far through its bar it is, from 0 to 1. Before the song starts, 0. */
export const through = (song: Timed, beat: number) => {
  if (beat < 0) return 0;
  const bar = barAt(song, beat), from = startOf(song, bar);
  return (beat - from) / (startOf(song, bar + 1) - from);
};

/** "21.2": bar 21, its second beat. */
export const position = (song: Timed, beat: number) => `${barAt(song, beat)}.${Math.floor(song.time.beatAt(ticks(beat)))}`;

/** How long after the song's start, by its tempos. */
export const seconds = (song: Timed, beat: number) => song.time.seconds(ticks(beat));

/** So many bars at a time, always the same ones: with 4, bars 1 to 4, then 5 to 8. */
export const page = (song: Timed, beat: number, bars: number): [number, number] => {
  const first = Math.floor((barAt(song, beat) - 1) / bars) * bars + 1;
  return [startOf(song, first), startOf(song, first + bars)];
};

/** The next beat, or the one before. */
export const beatFrom = (song: Timed, beat: number, way: 1 | -1) => {
  const now = ticks(beat);
  if (way > 0) return song.time.next("beat", now + 1) / TICKS;
  const here = song.time.bars(now, now + 1)[0]!, into = Math.floor((beat - here.at) / here.beat);
  if (into > 0) return here.at + (into - 1) * here.beat;
  const before = song.time.bars(here.at * TICKS - 1, here.at * TICKS)[0]!;
  return before.at + (Math.ceil(before.length / before.beat) - 1) * before.beat;
};

/** Every bar in a stretch. It makes a new list each time: while drawing, ask a `Stretch` in timeline.ts, which keeps it. */
export const barsIn = (song: Timed, [from, to]: readonly [number, number]): readonly BarStart[] => song.time.bars(ticks(from), Math.ceil(to * TICKS));

/** The change that holds at a beat: the last one that starts there or before, or else the first. */
export const holds = <T extends { at: number }>(changes: readonly T[], beat: number) => changes.findLast((c) => c.at <= beat + 0.0001) ?? changes[0]!;

/** The tempo at a beat. One that glides goes in a straight line, by beats, to the next. */
export function tempoAt(tempos: Song["tempos"], beat: number) {
  const a = holds(tempos, beat), b = tempos[tempos.indexOf(a) + 1];
  return a.glides && b && beat > a.at ? a.bpm + ((b.bpm - a.bpm) * (beat - a.at)) / (b.at - a.at) : a.bpm;
}

/** Where a change made from here on goes: this bar if it's paused exactly on its line, otherwise the next one. */
export function changeBar(song: Timed, beat: number, paused: boolean) {
  const here = barAt(song, beat), bar = paused && Math.abs(startOf(song, here) - beat) < 0.001 ? here : here + 1;
  return { bar, at: startOf(song, bar) };
}

/** The bars that a moved signature can land on: as they'd be without it, since it moves the lines after it. */
export function landsWithout(song: Pick<Song, "time" | "tempos" | "signatures">, signature?: string): Timed {
  if (signature === undefined) return song;
  const inTicks = <T extends { at: number }>(all: readonly T[]) => all.map((x) => ({ ...x, at: ticks(x.at) }));
  return { time: new TimeMap(inTicks(song.signatures.filter((s) => s.id !== signature)), inTicks(song.tempos)) };
}
