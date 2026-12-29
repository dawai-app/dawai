// The song's end as the window has it: what's heard while a change waits, what's asked for, and what's said when something
// lands after it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES, small } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start() {
  const { song, bass } = small(), pretend = new Pretend(song, NODES), dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: (id) => { const i = said.findIndex((m) => m.id === id); if (i >= 0) said.splice(i, 1); }, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").map(({ ask: _, ...a }) => a);
  return { pretend, dawai, act, said, asked, bass, end: () => dawai.known().music!.end };
}
const waits = (p: Pretend, is: number | null, to: number | null) => p.place(9, 9, undefined, {}, {}, {}, { song: { end: { is, next: { change: 7, to } } } });

test("the end is set, moved and taken away as edits", async () => {
  const { act, asked, end } = await start();
  act.setEnd(64);
  await settled();
  assert.equal(end(), 64);
  act.setEnd(undefined);
  await settled();
  assert.equal(end(), undefined);
  assert.deepEqual(asked(), [{ is: "edit", steps: [{ set: "song", field: "end", now: 64 }] }, { is: "edit", steps: [{ set: "song", field: "end" }] }]);
});

test("while a change to the end waits, the end that's heard shows, and what's coming beside it", async () => {
  const { pretend, dawai, end } = await start(), coming = () => dawai.known().endWaits;
  pretend.by("a2", { set: "song", field: "end", now: 32 });
  waits(pretend, null, 32); // none was set
  assert.deepEqual([end(), coming()], [undefined, { at: 32 }]);
  waits(pretend, 64, 32);
  assert.deepEqual([end(), coming()], [64, { at: 32 }]);
  pretend.by("a2", { set: "song", field: "end" });
  waits(pretend, 64, null); // it will be taken away
  assert.deepEqual([end(), coming()], [64, {}]);
  pretend.place(9, 9); // it has landed
  assert.deepEqual([end(), coming()], [undefined, undefined]);
});

test("a clip that lands after the end without being dragged is told of, and the end can be taken away there", async () => {
  const { pretend, act, said, bass, end } = await start(), words = () => said.filter((m) => m.id === "after end").map((m) => m.text);
  act.setEnd(32);
  await settled();
  const put = async (id: string, at: number) => {
    pretend.acts = { did: [{ made: { id: id as "c900", kind: "clip", in: bass, name: "New", loop: 4, from: 0, at, for: 4 } }], ids: { "?clip": id as "c900" } };
    await act.newClip(bass, { at, long: 4, loop: 4 });
  };
  await put("c900", 28);
  assert.deepEqual(words(), []);
  await put("c901", 32);
  assert.deepEqual(words(), ["It’s after the song’s end, so it isn’t heard."]);
  pretend.acts = undefined;
  said.find((m) => m.id === "after end")!.actions![0]!.onPress();
  await settled();
  assert.deepEqual([end(), words()], [undefined, []]);
});
