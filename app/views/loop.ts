// The bars that go round: what they're called, which ones L takes, and what's heard next. dawai keeps the loop and says where it
// goes back. Here are only the words, and which bars a person means.
import { barAt, startOf, through } from "./bars.ts";
import { notYet, type Act, type Ahead, type Band, type Now, type Song } from "./model.ts";

type Timed = Pick<Song, "time">;

/** The first and the last of its bars. */
export const barsOf = (song: Timed, { from, to }: Band): [number, number] => { const first = barAt(song, from); return [first, Math.max(first, barAt(song, to) - 1)]; };
/** "17–20", or "17". */
export const inNumbers = (song: Timed, band: Band) => { const [a, b] = barsOf(song, band); return a === b ? `${a}` : `${a}–${b}`; };
/** "bars 17–20", or "bar 17". */
export const inWords = (song: Timed, band: Band) => { const [a, b] = barsOf(song, band); return a === b ? `bar ${a}` : `bars ${a}–${b}`; };
/** To be read out: "bars 17 to 20". */
export const aloud = (song: Timed, band: Band) => { const [a, b] = barsOf(song, band); return a === b ? `bar ${a}` : `bars ${a} to ${b}`; };

export const bandOf = (song: Timed, first: number, last: number): Band => ({ from: startOf(song, first), to: startOf(song, last + 1) });

/** What L loops when there's no band yet: the section that beat is in. Without one, or after the song's last clip, four bars. */
export function bandAt(song: Song, beat: number): Band & { section?: string } {
  const bar = barAt(song, Math.max(0, beat)), s = bar > song.bars ? undefined : song.sections.findLast((x) => x.bar < bar && x.bars > 0);
  return s && bar <= s.bar + s.bars ? { ...bandOf(song, s.bar + 1, s.bar + s.bars), section: s.name } : bandOf(song, bar, bar + 3);
}

/** Whether the band is over exactly these bars: the one that's waiting to start, or else the one that's there. */
export function bandIsOver({ loop }: Pick<Song, "loop">, { from, to }: Band) {
  const band = loop?.waiting ?? loop?.now;
  return !!band && Math.abs(band.from - from) < 1e-4 && Math.abs(band.to - to) < 1e-4;
}

/** On or off. One that's still waiting to start is cancelled. `bars`: the selected ones, which loop instead if the band isn't
 *  over them already. */
export function pressLoop(song: Song, act: Act, beat: number, bars?: Band) {
  const { now, waiting } = song.loop ?? {};
  if (notYet(act, "loop")) return;
  if (bars && !bandIsOver(song, bars)) act.loop(bars.from, bars.to);
  else if (waiting) act.cancel(waiting.id);
  else if (now) act.switchLoop(!now.on);
  else { const { from, to } = bandAt(song, beat); act.loop(from, to); }
}

/** The bar line nearest to a beat, by its number. */
export const nearestLine = (song: Timed, beat: number) => { const bar = barAt(song, Math.max(0, beat)); return through(song, Math.max(0, beat)) >= 0.5 ? bar + 1 : bar; };

/** The bars after this one, one after the other. */
const straight = (song: Timed, beat: number, many: number): Ahead[] => { const bar = barAt(song, beat); return Array.from({ length: many }, (_, i) => ({ bar: bar + 1 + i })); };

/** The next bars as they'll be heard, and how far through the one before them it is, from 0 to 1. */
export const nextBars = (song: Timed, now: Now, many: number) => now.ahead?.() ?? { into: through(song, now.beat()), bars: straight(song, now.beat(), many) };

/** The bar the song is in after so many more. dawai tells the next eight, and after those it's round and round, or straight on. */
export function barAfter(song: Pick<Song, "time" | "loop">, now: Now, many: number): number {
  if (many <= 0) return barAt(song, now.beat());
  const { bars } = nextBars(song, now, many), last = bars.at(-1)?.bar ?? barAt(song, now.beat());
  if (many <= bars.length) return bars[many - 1]!.bar;
  const bar = last + many - bars.length, round = song.loop?.now, [a, b] = round ? barsOf(song, round) : [0, 0];
  return round?.on && last >= a && last <= b ? a + ((bar - a) % (b - a + 1)) : bar;
}
