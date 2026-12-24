// The note editor's rows, boxes and repeats, and where notes are cut. No browser needed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { evenBars } from "../look/grid.ts";
import { heard } from "../look/heard.ts";
import { nearest, type Clip, type Track } from "../views/model.ts";
import { boxes, firstTop, many, mostRows, openHigh, repeats, rowHigh, rowsOf } from "../views/rows.ts";

const note = (at: number, pitch: number, long = 1) => ({ at, pitch, long, loud: 1 });
const near = (list: number[]) => list.map((n) => Math.round(n * 1000) / 1000);

test("boxes start afresh in each bar, and its end cuts the last one", () => {
  const four = evenBars([0, 8]), sevens = evenBars([0, 7], 3.5, 0.5), at = (all: ReturnType<typeof boxes>) => near(all.map((b) => b.at));
  assert.equal(boxes(four, 0.25, 0, 8, 50).length, 32);
  assert.deepEqual(at(boxes(four, 1, 2, 6, 50)), [2, 3, 4, 5]);
  assert.deepEqual(at(boxes(four, 1 / 3, 0, 1.5, 50)), [0, 0.333, 0.667, 1, 1.333]);
  assert.deepEqual(near(boxes(four, 1 / 3, 0, 1.5, 50).map((b) => b.long)), [0.333, 0.333, 0.333, 0.333, 0.167], "the clip's end cuts it too");
  assert.deepEqual(at(boxes(sevens, 1, 0, 7, 50)), [0, 1, 2, 3, 3.5, 4.5, 5.5, 6.5]);
  assert.equal(near(boxes(sevens, 1, 0, 7, 50).map((b) => b.long))[3], 0.5);
  assert.deepEqual(at(boxes(sevens, "bar", 0, 7, 50)), [0, 3.5]);
  assert.deepEqual(boxes(four, 0, 0, 8, 50), []);
  assert.equal(boxes(four, 0.25 / 1.5, 0, 4, 50).filter((b) => b.strong).length, 4, "also with triplets, every beat is one");
  assert.equal(boxes(sevens, 0.25, 0, 3.5, 50).filter((b) => b.strong).length, 7);
  assert.deepEqual([28, 27].map((beat) => boxes(four, 0.25, 0, 8, beat).length), [32, 0], "none under 7 pixels");
  const mixed = [...four.slice(0, 1), { ...four[1]!, length: 2 }];
  assert.deepEqual(at(boxes(mixed, "bar", 0, 8, 2)), [0], "bars too, each by its own length");
});

test("a line where the loop starts again, and none where the clip starts", () => {
  const clip = { from: 66, until: 92, into: 3, every: 8 };
  assert.deepEqual(repeats(clip, [0, 200]), [71, 79, 87]);
  assert.deepEqual(repeats(clip, [72, 87]), [79]);
  assert.deepEqual(repeats({ from: 0, until: 16, into: 0, every: 8 }, [0, 16]), [8], "nor at its end");
  assert.deepEqual(repeats({ from: 0, until: 8, into: 0, every: 8 }, [0, 8]), []);
  assert.equal(repeats({ from: 0, until: 1e6, into: 0, every: 4 }, [999_000, 999_008]).length, 2, "it doesn't count from the start");
});

test("rows: how many, how high, and where it opens", () => {
  const kit = (...notes: number[]) => notes.map((k, i) => ({ name: `Drum ${i}`, note: k }));
  const drums = [{ name: "Kick", note: 42 }, { name: "Rim", note: 36 }], well = [note(0, 36), note(1, 42)], stray = [...well, note(2, 38), note(3, 0)];
  assert.deepEqual(rowsOf(drums, well).notes.map((n) => n.pitch), [0, 1], "by the note of each row, whatever their order");
  assert.equal(rowsOf(drums, well).notes, rowsOf(drums, well).notes, "the same list, so nothing is drawn again");
  assert.equal(well[0]!.pitch, 36, "the clip's own notes stay as they are");
  const with3 = rowsOf(drums, stray);
  assert.deepEqual([with3.names, many(with3), with3.notes.map((n) => n.pitch)], [["Kick", "Rim", "Other notes"], 3, [0, 1, -1, -1]]);
  const drumsOf = (n: number) => rowsOf(kit(...Array(n).keys()), []);
  assert.deepEqual([2, 6, 7, 8, 9, 10, 16].map((n) => [openHigh(drumsOf(n)), rowHigh(drumsOf(n), openHigh(drumsOf(n)))]), [[88, 44], [264, 44], [266, 38], [264, 33], [270, 30], [255, 30], [255, 30]]);
  assert.deepEqual([2, 6, 20].map((n) => rowHigh(drumsOf(n), 250)), [48, 41, 30]);
  assert.deepEqual([openHigh(drumsOf(3), 4), rowHigh(drumsOf(3), 176, 4), rowHigh(drumsOf(5), 176, 5)], [176, 44, 35], "as high as the largest clip needs, and more rows share it");
  const clip = (notes: ReturnType<typeof note>[]): Clip => ({ name: "", beats: 4, notes }), most = (clips: (Clip | undefined)[], placed: Clip[], rows: Track["rows"] | null = drums) => mostRows({ rows: rows ?? undefined, clips, placed: placed.map((c) => ({ clip: c, from: 0, beats: 4 })) });
  assert.deepEqual([most([], []), most([undefined, clip(well)], []), most([clip(stray)], [clip(well)]), most([], [clip(stray)]), most([clip(stray)], [], null)], [2, 2, 3, 3, 128]);
  const keys = (...pitches: number[]) => rowsOf(undefined, pitches.map((p) => note(0, p)));
  assert.deepEqual([openHigh(keys()), rowHigh(keys(), 500)], [216, 12]);
  assert.equal(firstTop(keys(), 216), (127 - 60) * 12 + 6 - 108, "middle C");
  assert.equal(firstTop(keys(40, 50), 216), (127 - 45) * 12 + 6 - 108);
  assert.deepEqual([firstTop(keys(127), 216), firstTop(keys(0), 216), firstTop(with3, 60)], [0, 128 * 12 - 216, 0]);
});

test("notes end where their loop does, and none starts after it", () => {
  const all = [note(0, 1), note(3, 2, 2), note(4, 3), note(6, 4)], cut = heard(all, 4);
  assert.deepEqual(cut.map((n) => [n.at, n.long, n.pitch]), [[0, 1, 1], [3, 1, 2]]);
  assert.equal(all[1]!.long, 2, "the clip's own notes stay as they are");
  assert.equal(heard(all, 4), cut, "the same list, so nothing is drawn again");
  assert.equal(heard(all, 8), all);
  assert.equal(heard(all, 4.5).length, 3, "another loop length counts at once");
});

test("an open track shows the clip in sight that's nearest the playhead", () => {
  const clip = { name: "A", beats: 4, notes: [] } as unknown as Clip, at = (from: number, waiting?: true) => ({ clip, from, beats: 8, waiting });
  const t = { placed: [at(0), at(8), at(32), at(48, true)] } as unknown as Track, from = (beat: number, left: number, right: number) => nearest(t, beat, [left, right])?.from;
  assert.deepEqual([from(4, 0, 16), from(8, 0, 16)], [0, 8], "the one under it");
  assert.equal(from(4, 10, 40), 8, "under it, but out of sight");
  assert.deepEqual([from(22, 0, 64), from(26, 0, 64)], [8, 32]);
  assert.equal(from(4, 16, 32), undefined, "both only touch the edge");
  assert.equal(from(50, 45, 60), undefined, "it hasn't landed yet");
});
