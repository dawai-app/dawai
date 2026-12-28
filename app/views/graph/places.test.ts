import assert from "node:assert/strict";
import { test } from "node:test";
import type { Channel, Node } from "../model.ts";
import { NEW, placeOf, places } from "./places.ts";

const node = (id: string, more: Partial<Node> = {}): Node => ({ id, name: id, settings: [], takes: true, ...more });
const source = (id: string, more: Partial<Node> = {}): Node => ({ ...node(id, more), takes: undefined });
const said = (track: Channel, id: string) => places(track, id).map((p) => `${p.late ? "late " : ""}${p.on}:${p.before ?? "end"}`);

test("an effect goes after what makes the sound, also in a Notes box", () => {
  const track = { id: "t", name: "Bass", nodes: [source("box", { holds: true }), source("saw", { inside: "box" }), node("low", { inside: "box" }), node("eq"), node("echo")] } as unknown as Channel;
  assert.deepEqual(said(track, "echo"), ["box:low", "box:end", "t:eq", "t:end"]);
  assert.deepEqual(placeOf(track, "eq"), { on: "t", before: "echo" });
  assert.deepEqual(placeOf(track, "low"), { on: "box", before: undefined });
});

test("a Notes box doesn't go into itself, and what isn't joined up has no place", () => {
  const track = { id: "t", name: "Bass", nodes: [source("box", { holds: true }), source("saw", { inside: "box" }), node("eq"), node("spare", { loose: "in" })] } as unknown as Channel;
  assert.deepEqual(said(track, "box"), ["t:eq", "t:end"]);
  assert.equal(placeOf(track, "spare"), undefined);
});

test("on Master a device can stand either side of the level", () => {
  const master = { id: "main", name: "Master", late: 2, nodes: [node("eq"), node("drive"), node("limiter")] } as unknown as Channel;
  assert.deepEqual(said(master, "eq"), ["main:drive", "main:end", "late main:limiter", "late main:end"]);
  assert.deepEqual(placeOf(master, "limiter"), { on: "main", before: undefined, late: true });
});

test("a new effect has the places a moved one would, though it's on no track yet", () => {
  const track = { id: "t", name: "Bass", nodes: [source("box", { holds: true }), source("saw", { inside: "box" }), node("eq")] } as unknown as Channel;
  assert.deepEqual(said(track, NEW), ["box:end", "t:eq", "t:end"]);
});

test("there's no place inside a folded rack, and there is inside an open one", () => {
  const track = { id: "t", name: "Bass", nodes: [source("saw"), node("eq", { rack: "r" }), node("echo", { rack: "r" }), node("duck")] } as unknown as Channel;
  assert.deepEqual(said(track, "duck"), ["t:eq", "t:end"]);
  assert.deepEqual(places(track, "duck", () => true).map((p) => p.before ?? "end"), ["eq", "echo", "end"]);
  // One in an open rack can be moved in it and out of it.
  assert.deepEqual(places(track, "eq", () => true).map((p) => p.before ?? "end"), ["echo", "duck", "end"]);
});
