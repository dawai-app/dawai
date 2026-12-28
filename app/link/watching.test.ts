import assert from "node:assert/strict";
import { test } from "node:test";
import { wanted } from "./watching.ts";

test("the open panel first, then Pinned, the mixer, and the rest from the left, each device once and 64 at most", () => {
  const at = (device: string, rank: number, left: number) => ({ device, rank, left, top: 0 });
  assert.deepEqual(wanted([at("right", 3, 900), at("left", 3, 100), at("mixer", 2, 500), at("panel", 0, 700), at("pinned", 1, 20), at("mixer", 3, 0)]), ["panel", "pinned", "mixer", "left", "right"]);
  const many = wanted(Array.from({ length: 70 }, (_, i) => at(`n${i}`, 3, 70 - i)));
  assert.deepEqual([many.length, many[0], many.includes("n5"), many.includes("n6")], [64, "n69", false, true]);
});
