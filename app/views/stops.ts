// The places that Back and On go to: the start of the song and of each section, or without sections every 8 bars. While some
// bars go round, their start is one too.
import { barAt, startOf } from "./bars.ts";
import type { Song } from "./model.ts";

type Stopped = Pick<Song, "time" | "sections" | "bars" | "loop">;
export interface Stop { at: number; bar: number; name?: string }

const STEP = 8; // bars, in a song without sections

/** In order. `upTo`: the last bar that a step of 8 may start in. */
function stops(song: Stopped, upTo = song.bars): Stop[] {
  const all = new Map<number, string | undefined>([[1, undefined]]);
  if (song.sections.length) for (const s of song.sections) all.set(s.bar + 1, s.name);
  else for (let bar = 1 + STEP; bar <= upTo; bar += STEP) all.set(bar, undefined);
  const round = song.loop?.now;
  if (round?.on) { const bar = barAt(song, round.from); if (!all.has(bar)) all.set(bar, undefined); }
  return [...all].sort(([a], [b]) => a - b).map(([bar, name]) => ({ bar, at: startOf(song, bar), name }));
}

/** The very start of the song. */
export const first = (song: Stopped): Stop => stops(song)[0]!;

/** From that beat: the start of the place it's in. At that start, or less than a bar in while it plays, the one before. Never
 *  out of the bars that go round, so that pressing it again and again doesn't turn the loop off. */
export function back(song: Stopped, beat: number, playing: boolean): Stop {
  const bar = barAt(song, Math.max(0, beat)), all = stops(song, Math.max(song.bars, bar));
  const to = all.findLast((s) => (playing ? s.bar < bar : s.at < beat - 1e-4)) ?? all[0]!;
  const round = song.loop?.now;
  return round?.on && beat >= round.from - 1e-4 && beat < round.to && to.at < round.from - 1e-4 ? all.find((s) => s.bar === barAt(song, round.from))! : to;
}

/** The next place, if there's one. */
export const on = (song: Stopped, beat: number) => stops(song).find((s) => s.at > beat + 1e-4);

/** "Main, bar 17", or "Bar 9". */
export const said = ({ name, bar }: Stop) => (name === undefined ? `Bar ${bar}` : `${name}, bar ${bar}`);
/** "“Main”, bar 17", or "bar 9". */
export const named = ({ name, bar }: Stop) => (name === undefined ? `bar ${bar}` : `“${name}”, bar ${bar}`);
