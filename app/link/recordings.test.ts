import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { Pretend } from "./pretend.ts";
import type { Id } from "./records.ts";
import { freeKey, ownKey } from "./recordings.ts";
import { NODES, Writing } from "./songs.ts";

test("a new recording gets a key that no other plays on, or goes before them on one of its own", () => {
  assert.equal(freeKey([[0, 59]]), 60);
  assert.equal(freeKey([[60, 127]]), 59);
  assert.equal(freeKey([[0, 127]]), undefined);
  assert.equal(ownKey([[0, 127]]), 36);
  assert.equal(ownKey([[36, 36], [37, 37], [0, 127]]), 38);
});

const settled = () => new Promise<void>((r) => setImmediate(r));

test("adding, changing and removing a recording are each one request", async () => {
  const w = new Writing(), keys = w.track("Keys", 1), sampler = w.node(keys.track, "sampler");
  const [rain, snare] = ["rain on tin", "Snare"].map((name) => w.add("sample", "s", { name, file: `${name}.wav`, rate: 48000, frames: 48000, channels: 1 })) as [Id, Id];
  w.cable(sampler, keys.mute);
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [], act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const lines = () => dawai.known().music!.tracks[0]!.nodes[0]!.recordings!;
  const steps = () => pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : []));

  const first = (await act.addRecording!(sampler, rain))!;
  assert.deepEqual(steps().at(-1), [{ make: { id: "?line", kind: "entry", in: sampler, list: "samples", order: 1, set: { sample: { id: rain } } } }]);
  // Every key is taken, so it goes first, on a key of its own, and the notice says so.
  const second = (await act.addRecording!(sampler, snare))!;
  assert.deepEqual(steps().at(-1), [{ make: { id: "?line", kind: "entry", in: sampler, list: "samples", order: 0, set: { sample: { id: snare }, lowest: 36, highest: 36, follow: false } } }]);
  assert.equal(said.at(-1)!.text, "Snare plays on C2 now, in place of rain on tin.");
  assert.deepEqual(lines().map((r) => [r.id, r.plays, r.low, r.high]), [[second, "Snare", 36, 36], [first, "rain on tin", 0, 127]]);

  act.setRecording!(first, "trim", 0.25);
  assert.deepEqual(steps().at(-1), [{ set: first, field: "set.trim", now: -12 }]);
  act.useRecording!(first, snare);
  await settled();
  assert.deepEqual([lines()[1]!.plays, lines()[1]!.settings.find((s) => s.name === "Level")!.text], ["Snare", "-12 dB"]);

  await act.removeRecording!(sampler, second);
  assert.deepEqual([steps().at(-1), lines().length, said.at(-1)!.text], [[{ remove: second }], 1, "Removed Snare from the Sampler."]);
});
