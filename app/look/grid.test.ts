import assert from "node:assert/strict";
import { test } from "node:test";
import { drawGrid, evenBars, type BarStart } from "./grid.ts";

/** Where the lines are, by how strong they are. The strongest are every fourth bar. */
function lines(w: number, view: [number, number], bars: readonly BarStart[]) {
  const found: Record<string, number[]> = {};
  const c = { globalAlpha: 1, fillStyle: "", fillRect(x: number) { (found[this.globalAlpha] ??= []).push(x); } };
  drawGrid(c as unknown as CanvasRenderingContext2D, { x: 0, y: 0, w, h: 10 }, view, bars);
  return { four: found[0.2] ?? [], bar: found[0.12] ?? [], beat: found[0.06] ?? [], part: found[0.03] ?? [] };
}

test("in 4/4: beats when there's room, then only bars, then only every fourth", () => {
  assert.deepEqual(lines(160, [0, 8], evenBars([0, 8])), { four: [0], bar: [80], beat: [20, 40, 60, 100, 120, 140], part: [] });
  assert.deepEqual(lines(100, [0, 20], evenBars([0, 20])), { four: [0, 80], bar: [20, 40, 60], beat: [], part: [] });
  assert.deepEqual(lines(64, [0, 32], evenBars([0, 32])), { four: [0, 32], bar: [], beat: [], part: [] });
  assert.deepEqual(lines(80, [1, 2], evenBars([1, 2])), { four: [], bar: [], beat: [0, 80], part: [20, 40, 60] });
});

test("from 4/4 to 7/8: shorter bars with seven beats, and the fours count again from the change", () => {
  const bars: BarStart[] = [
    { bar: 8, at: 28, length: 4, beat: 1, since: 7 }, { bar: 9, at: 32, length: 3.5, beat: 0.5, since: 0 }, { bar: 10, at: 35.5, length: 3.5, beat: 0.5, since: 1 },
  ];
  assert.deepEqual(lines(330, [28, 39], bars), { four: [120], bar: [0, 225], beat: [30, 60, 90, ...[1, 2, 3, 4, 5, 6].map((i) => 120 + 15 * i), ...[1, 2, 3, 4, 5, 6].map((i) => 225 + 15 * i)], part: [] });
});

test("a bar cut short by a change has no beats past its end", () => {
  assert.deepEqual(lines(100, [0, 5], [{ bar: 1, at: 0, length: 2, beat: 1, since: 0 }, { bar: 2, at: 2, length: 3, beat: 1, since: 0 }]), { four: [0, 40], bar: [], beat: [20, 60, 80], part: [] });
});
