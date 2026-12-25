import assert from "node:assert/strict";
import { test } from "node:test";
import { FRAME, layOut, type Joined, type Placed } from "./places.ts";

const size = () => ({ w: 100, h: 60 }), sound = (from: string, to: string): Joined => ({ kind: "sound", from, to }), control = (from: string, to: string): Joined => ({ kind: "control", from, to });
const at = (boxes: Placed[], cables: Joined[]) => { const p = layOut(boxes, cables, size); return (id: string) => p.get(id)!; };

test("sound goes left to right, and a control sits under what it moves", () => {
  const p = at([{ id: "mix" }, { id: "lfo" }, { id: "saw" }, { id: "filter" }], [sound("saw", "filter"), sound("filter", "mix"), control("lfo", "filter")]);
  assert.ok(p("saw").x + 100 < p("filter").x && p("filter").x + 100 < p("mix").x);
  assert.equal(p("lfo").x, p("filter").x);
  assert.ok(p("lfo").y >= p("filter").y + 60);
});

test("a frame holds its boxes, and what comes after it starts past its edge", () => {
  const p = at([{ id: "notes", frame: "" }, { id: "saw", in: "notes" }, { id: "filter", in: "notes" }, { id: "echo" }], [sound("saw", "filter"), sound("filter", "notes"), sound("notes", "echo")]);
  assert.deepEqual(p("saw"), { x: FRAME.side, y: FRAME.head });
  assert.ok(p("echo").x > p("filter").x + 100 + FRAME.side);
});

test("two sources stand one above the other, and never touch", () => {
  const p = at([{ id: "a" }, { id: "lfo" }, { id: "b" }, { id: "mix" }], [sound("a", "mix"), sound("b", "mix"), control("lfo", "a")]);
  assert.equal(p("a").x, p("b").x);
  assert.ok(p("b").y > p("lfo").y + 60);
});

test("what goes round through a Delay stands where the sound first gets to it, with no gaps", () => {
  const boxes = ["mix", "drive", "filter", "delay", "saw"].map((id) => ({ id })), way = [sound("saw", "delay"), sound("delay", "filter"), sound("filter", "drive"), sound("drive", "mix")];
  const straight = at(boxes, way), round = at(boxes, [sound("drive", "delay"), ...way]);
  for (const { id } of boxes) assert.deepEqual(round(id), straight(id), id);
});

test("a circle doesn't hang, and everything has a place", () => {
  const p = layOut([{ id: "a" }, { id: "b" }, { id: "x" }, { id: "y" }], [sound("a", "b"), sound("b", "a"), control("x", "y"), control("y", "x")], size);
  assert.equal(p.size, 4);
});
