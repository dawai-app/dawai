// "Turn into a sample": which bars it takes, what it asks dawai for, and what's said of it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Clip, Said, Track } from "../views/model.ts";
import { barsToTake } from "../views/totake.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { NODES, small } from "./songs.ts";
import { Pretend } from "./pretend.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

test("it takes the selected bars, or else the ones of the clip that's shown, or else the loop", () => {
  const clip = (id: string) => ({ id }) as Clip, track = { placed: [{ clip: clip("c1"), from: 32, beats: 64 }] } as Track;
  const song = (on: boolean) => ({ loop: { now: { from: 8, to: 16, on } } });
  assert.deepEqual(barsToTake(song(true), [0, 4], { track, clip: clip("c1") }), { from: 0, to: 4 });
  assert.deepEqual(barsToTake(song(true), undefined, { track, clip: clip("c1") }), { from: 32, to: 96 });
  assert.deepEqual(barsToTake(song(true), undefined, { track }), { from: 8, to: 16 });
  assert.deepEqual(barsToTake(song(true)), { from: 8, to: 16 });
  assert.match((barsToTake(song(true), undefined, { track, clip: clip("c2") }) as { why: string }).why, /isn’t in the song yet/);
  for (const none of [song(false), {}]) assert.match((barsToTake(none) as { why: string }).why, /turn on the loop/);
});

test("it asks for whole bars, says so while it's made, and what was made can be undone", async () => {
  const { song, bass } = small(), pretend = new Pretend(song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [], gone: string[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: (id) => gone.push(id), refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  pretend.says = ["What Riff plays live isn't in it"];
  // From within bar 9 to within bar 12.
  act.sample(bass, 33, 47);
  await settled();
  const asked = pretend.heard.at(-1)!;
  assert.deepEqual(asked, { is: "make_sample", ask: "ask" in asked && asked.ask, of: bass, bars: { first: 9, last: 12 } });
  assert.deepEqual(said.map((m) => m.text), ["Recording bars 9–12 of Bass…", "Made “Sample of bars 9-12”. It’s in the browser. What Riff plays live isn’t in it."]);
  assert.equal(said[0]!.id, said[1]!.id, "one takes the other's place");
  assert.equal([...pretend.song.values()].filter((t) => t.kind === "sample").length, 1);
  said[1]!.actions!.find((a) => a.name === "Undo")!.onPress();
  await settled();
  assert.equal([...pretend.song.values()].filter((t) => t.kind === "sample").length, 0);
  act.sample(bass, 32, 48, "wrap");
  await settled();
  const wrapped = pretend.heard.at(-1)!;
  assert.equal("tail" in wrapped && wrapped.tail, "wrap");

  // A clip of the grid or a row, once round: there are no bars to ask for.
  act.sampleRound("c1", "Riff", "keep");
  await settled();
  const round = pretend.heard.at(-1)!;
  assert.deepEqual(round, { is: "make_sample", ask: "ask" in round && round.ask, of: "c1", tail: "keep" });
  assert.deepEqual(said.slice(-2).map((m) => m.text.split("”")[0]), ["Recording “Riff", "Made “Once round"]);

  gone.length = 0;
  pretend.refusal = { wrong: "Nothing comes out of Bass in bar 1. Use bars where something plays through it." };
  act.sample(bass, 0, 4);
  assert.equal(said.at(-1)!.text, "Recording bar 1 of Bass…");
  await settled();
  assert.deepEqual(gone, [said[0]!.id], "nothing is being recorded any more");
  assert.equal(said.at(-1)!.text, "“Bass” wasn’t turned into a sample. Nothing comes out of Bass in bar 1. Use bars where something plays through it.");
});
