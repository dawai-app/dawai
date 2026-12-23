import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { nextWhole, TimeError, TimeMap, type BarStart, type Line, type SignatureChange, type TempoChange } from "./map.ts";

interface Place { ticks: number; bar: number; beat: number; seconds: number }
interface Example {
  name: string;
  signatures: SignatureChange[];
  tempos: TempoChange[];
  places: Place[];
  "between ticks": { ticks: number; seconds: number }[];
  next: ({ from: number } & Record<"beat" | "bar" | "2 bars" | "4 bars", number>)[];
  "no such place": { bar: number; beat: number; says: string }[];
}

// The same file the Rust tests run, so the window and the engine can't drift apart.
const examples: { songs: Example[]; refused: (Example & { says: string })[] } =
  JSON.parse(readFileSync(new URL("../../crates/time/examples.json", import.meta.url), "utf8"));

const close = (found: number, expected: number, within: number, about: string) =>
  assert.ok(Math.abs(found - expected) <= within, `${about}: found ${found}, expected ${expected}`);

const refuses = (ask: () => unknown, says: string) =>
  assert.throws(ask, (e: unknown) => e instanceof TimeError && e.message === says, says);

const lines: [keyof Example["next"][number], Line][] = [["beat", "beat"], ["bar", "bar"], ["2 bars", 2], ["4 bars", 4]];

for (const song of examples.songs) {
  test(`crates/time's example: ${song.name}`, () => {
    const map = new TimeMap(song.signatures, song.tempos);
    for (const { ticks, bar, beat, seconds } of song.places) {
      assert.deepEqual([map.barAt(ticks), map.beatAt(ticks)], [bar, beat], `bar and beat of tick ${ticks}`);
      assert.equal(map.ticksAtBarBeat(bar, beat), ticks);
      close(map.seconds(ticks), seconds, 1e-9, `seconds of tick ${ticks}`);
      close(map.ticksAtSeconds(seconds), ticks, 1e-6, `ticks at ${seconds} s`);
    }
    for (const { ticks, seconds } of song["between ticks"]) {
      close(map.seconds(ticks), seconds, 1e-9, `seconds of tick ${ticks}`);
      close(map.ticksAtSeconds(seconds), ticks, 1e-6, `ticks at ${seconds} s`);
    }
    for (const next of song.next) {
      for (const [name, line] of lines) assert.equal(map.next(line, next.from), next[name], `next ${name} from ${next.from}`);
    }
    for (const { bar, beat, says } of song["no such place"]) refuses(() => map.ticksAtBarBeat(bar, beat), says);
  });
}

test("crates/time's examples of songs that aren't allowed", () => {
  for (const { signatures, tempos, says } of examples.refused) refuses(() => new TimeMap(signatures, tempos), says);
});

// Two bars of 4/4 at 120, three of 7/8 while the tempo glides down to 60, then 4/4 again.
const there = () => new TimeMap(
  [{ at: 0, top: 4, bottom: 4 }, { at: 17760, top: 4, bottom: 4 }, { at: 7680, top: 7, bottom: 8 }],
  [{ at: 7680, bpm: 120, glides: true }, { at: 0, bpm: 120, glides: false }, { at: 17760, bpm: 60, glides: false }],
);

test("from 4/4 to 7/8 and back, with a glide", () => {
  const map = there();
  // The glide takes 10080 ticks to halve the tempo, so ln(2) x 10080 / 960 seconds. Halfway, the tempo is 90.
  const down = (bpm: number) => 4 + 10.5 * Math.log(120 / bpm);
  const places: Place[] = [
    { ticks: 3840, bar: 2, beat: 1, seconds: 2 },
    { ticks: 7680, bar: 3, beat: 1, seconds: 4 },
    { ticks: 11040, bar: 4, beat: 1, seconds: down(100) },
    { ticks: 12720, bar: 4, beat: 4.5, seconds: down(90) },
    { ticks: 17760, bar: 6, beat: 1, seconds: down(60) },
    { ticks: 21600, bar: 7, beat: 1, seconds: down(60) + 4 },
  ];
  for (const { ticks, bar, beat, seconds } of places) {
    assert.deepEqual([map.barAt(ticks), map.beatAt(ticks)], [bar, beat], `bar and beat of tick ${ticks}`);
    assert.equal(map.ticksAtBarBeat(bar, beat), ticks);
    close(map.seconds(ticks), seconds, 1e-9, `seconds of tick ${ticks}`);
    close(map.ticksAtSeconds(seconds), ticks, 1e-6, `ticks at ${seconds} s`);
  }
  const bar = (n: number, at: number, length: number, beat: number, since: number): BarStart => ({ bar: n, at, length, beat, since });
  assert.deepEqual(map.bars(0, 21600), [
    bar(1, 0, 4, 1, 0), bar(2, 4, 4, 1, 1),
    bar(3, 8, 3.5, 0.5, 0), bar(4, 11.5, 3.5, 0.5, 1), bar(5, 15, 3.5, 0.5, 2),
    bar(6, 18.5, 4, 1, 0),
  ]);
});

test("the list of bars starts with the one `from` is in, stops before `to`, and shows a short bar", () => {
  const map = new TimeMap([{ at: 0, top: 4, bottom: 4 }, { at: 5760, top: 3, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]);
  const starts = (from: number, to: number) => map.bars(from, to).map((b) => [b.bar, b.at, b.length]);
  assert.deepEqual(starts(5000, 8640), [[2, 4, 2], [3, 6, 3]]);
  assert.deepEqual(starts(3839, 3841), [[1, 0, 4], [2, 4, 2]]);
  assert.deepEqual(starts(-1, 1), [[0, -4, 4], [1, 0, 4]]);
  assert.deepEqual(starts(5760, 5760), []);
});

test("before the song the first signature and tempo carry on backwards", () => {
  const map = new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: true }, { at: 3840, bpm: 60, glides: false }]);
  assert.deepEqual([map.barAt(-960), map.beatAt(-960)], [0, 4]);
  assert.equal(map.seconds(-960), -0.5);
  assert.equal(map.ticksAtSeconds(-0.5), -960);
  assert.equal(map.next("bar", -960), 0);
  assert.equal(map.next("beat", -961), -960);
});

test("lines are a whole number of bars apart, 1 or more", () => {
  const map = there();
  for (const bars of [0, -1, 1.5, NaN, Infinity]) refuses(() => map.next(bars, 100), `There is no line every ${bars} bars. It has to be a whole number of bars, 1 or more.`);
  assert.equal(map.next(1, 100), 3840);
});

test("a place on a line is still on it after going through seconds", () => {
  const map = new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 133.7, glides: false }]);
  for (let bar = 0; bar < 20_000; bar++) {
    const line = bar * 3840;
    assert.equal(map.next("bar", nextWhole(map.ticksAtSeconds(map.seconds(line)))), line);
  }
  assert.equal(nextWhole(3840 + 320 / 192_000), 3841);
});

/** The same numbers every run, so a failure can be found again. */
let seed = 1;
const whole = (low: number, high: number) => low + Math.floor(((seed = (seed * 48271) % 2147483647) / 2147483647) * (high - low + 1));

test("in random songs: there and back is the same place, and bars and lines match counting them out", () => {
  for (let n = 0; n < 600; n++) {
    const gap = [50, 5_000, 200_000, 5_000_000][n % 4]!;
    const places = () => Array.from({ length: whole(1, 12) }).reduce<number[]>((all) => [...all, all.at(-1)! + whole(1, gap)], [0]);
    const signatures = places().map((at) => ({ at, top: whole(1, 32), bottom: 2 ** whole(0, 5) }));
    const tempos = places().map((at) => ({ at, bpm: whole(20_000, 400_000) / 1000, glides: whole(0, 1) === 1 }));
    const map = new TimeMap(signatures, tempos);
    const length = Math.max(signatures.at(-1)!.at, tempos.at(-1)!.at) + gap;

    for (let i = 0; i < 20; i++) {
      const ticks = whole(0, length);
      assert.equal(map.ticksAtBarBeat(map.barAt(ticks), map.beatAt(ticks)), ticks);
      const back = map.ticksAtSeconds(map.seconds(ticks));
      close(back, ticks, 1e-5, `tick ${ticks} through seconds`);
      assert.equal(nextWhole(back), ticks);
    }

    // Count a stretch out bar by bar, as a person would.
    const from = whole(0, length), to = from + whole(1, 20_000);
    const counted: { at: number; end: number; beat: number; since: number }[] = [];
    for (const [i, s] of signatures.entries()) {
      const stop = signatures[i + 1]?.at ?? Infinity, beat = 3840 / s.bottom;
      // Skip the whole bars well before the stretch.
      const skipped = Math.max(0, Math.floor((Math.min(from, stop) - s.at) / (s.top * beat)) - 1);
      for (let since = skipped, at = s.at + since * s.top * beat; at < stop && at < to + 2_000_000; since++, at += s.top * beat) {
        counted.push({ at, end: Math.min(at + s.top * beat, stop), beat, since });
      }
    }
    const shown = counted.filter((b) => b.end > from && b.at < to);
    assert.deepEqual(
      map.bars(from, to).map((b) => [Math.round(b.at * 960), Math.round(b.length * 960), b.beat * 960, b.since]),
      shown.map((b) => [b.at, b.end - b.at, b.beat, b.since]),
    );
    const every = whole(1, 9), bar = counted.findIndex((b) => b.end > from);
    const first = (is: (b: (typeof counted)[number]) => boolean) => counted.slice(bar).find((b) => b.at >= from && is(b))!.at;
    assert.equal(map.next("bar", from), first(() => true));
    assert.equal(map.next(every, from), first((b) => b.since % every === 0));
    const now = counted[bar]!;
    assert.equal(map.next("beat", from), Math.min(now.at + Math.ceil((from - now.at) / now.beat) * now.beat, now.end));
  }
});
