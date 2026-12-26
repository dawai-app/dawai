import assert from "node:assert/strict";
import { test } from "node:test";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { Pretend } from "./pretend.ts";
import { NODES, recordings } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

test("Grains and a Sampler say when they have no recording, and choosing one for Grains is one request", async () => {
  const { song, vox, sample, empty } = recordings();
  const pretend = new Pretend(song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const act = acting(dawai, { say: () => {}, unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const nodes = () => dawai.known().music!.tracks.find((t) => t.id === vox)!.nodes;
  const node = (name: string) => nodes().find((n) => n.name === name)!;
  assert.deepEqual([node("Cloud").state, node("Cloud").settings[0]!.recording, node("Dust").state, node("Dust").settings[0]!.recording], [undefined, { id: sample }, "No recording", {}]);

  act.useRecording!(empty, sample);
  await settled();
  assert.deepEqual(pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])), [[{ set: empty, field: "set.sample", now: { id: sample } }]]);
  assert.deepEqual([node("Dust").state, node("Dust").settings[0]!.recording], [undefined, { id: sample }]);

  await act.addNode!("sampler", "Sampler", { in: vox }, "Vox");
  await settled();
  assert.equal(nodes().find((n) => n.recordings)!.state, "No recording");
});
