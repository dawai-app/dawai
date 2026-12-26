// What the window shows and asks when a box has failed while the song played.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { brokeOf, inWords, type Broke } from "./failed.ts";
import { Pretend } from "./pretend.ts";
import type { Id } from "./records.ts";
import { NODES, Writing } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start(playing = true) {
  const w = new Writing(), bass = w.track("Bass", 1), notes = w.node(bass.track, "notes", { name: "Keys" }), saw = w.node(notes, "sampler", { name: "Saw" }), filter = w.node(bass.track, "filter", { name: "Filter" }), lfo = w.node(bass.track, "lfo", { name: "Wobble" });
  w.cable(saw, notes, "out"); w.cable(notes, filter); w.cable(filter, bass.mute); w.cable(lfo, filter, "cutoff", { amount: 7 });
  const pretend = new Pretend(w.song, NODES);
  pretend.playback = { ...pretend.playback, playing };
  const dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const track = () => dawai.known().music!.tracks[0]!, state = (id: Id) => [...track().nodes, ...track().controls].find((n) => n.id === id)?.state;
  return { pretend, dawai, act, said, state, track, ids: { ...bass, notes, saw, filter, lfo } };
}

test("a box says that it failed for as long as it's off, and only that one is made again", async () => {
  const { pretend, state, track, ids } = await start(), before = track(), moves = state(ids.lfo);
  pretend.fails(ids.filter, ids.lfo);
  assert.deepEqual([state(ids.filter), state(ids.lfo), state(ids.notes)], ["Failed, switched off", "Failed, switched off", undefined]);
  assert.equal(track().nodes.find((n) => n.id === ids.notes), before.nodes.find((n) => n.id === ids.notes));
  pretend.by("a2", { set: ids.filter, field: "on", now: false });
  assert.equal(state(ids.filter), "Off"); // by hand, so that's what it is
  pretend.fails();
  assert.deepEqual([state(ids.filter), state(ids.lfo)], ["Off", moves]);
  pretend.fails(ids.filter);
  pretend.whole(); // a window that comes back is told anew
  pretend.by("a2", { set: ids.filter, field: "on", now: true });
  assert.equal(state(ids.filter), "Failed, switched off");
});

test("a source and a Notes box go silent, an effect lets the sound through, and what has no box is a part of its track", async () => {
  const { dawai, ids } = await start(), of = (id: Id) => { const b = brokeOf(dawai, id); return b && [b.name, b.track?.name, !!b.box, !!b.makes]; };
  assert.deepEqual([ids.notes, ids.saw, ids.filter, ids.lfo].map(of), [["Keys", "Bass", true, true], ["Saw", "Bass", true, true], ["Filter", "Bass", true, false], ["Wobble", "Bass", true, false]]);
  assert.deepEqual([ids.mute, ids.track].map(of), [["Part of Bass", "Bass", false, false], ["Part of Bass", "Bass", false, false]]);
  assert.equal(of("n9999"), undefined);
  const [notes, filter, mute] = [ids.notes, ids.filter, ids.mute].map((id) => brokeOf(dawai, id)!) as [Broke, Broke, Broke];
  assert.deepEqual([inWords([filter]), inWords([notes]), inWords([mute]), inWords([filter, notes, mute])], [
    { failed: "Filter on Bass failed.", text: "It’s switched off, and the rest plays on." },
    { failed: "Keys on Bass failed.", text: "It’s switched off and makes no sound until it’s started again. The rest plays on." },
    { failed: "Part of Bass failed.", text: "It’s switched off, and the rest plays on." },
    { failed: "Filter on Bass and 2 more failed.", text: "They’re switched off, and the rest plays on." },
  ]);
});

test("“Start it again” asks dawai, and says so only when it has to wait for Play", async () => {
  for (const playing of [true, false]) {
    const { pretend, act, said, state, ids } = await start(playing);
    assert.equal(act.cannot?.has("restart"), false);
    pretend.fails(ids.filter);
    void act.box(ids.track, ids.filter, "restart");
    await settled();
    assert.deepEqual(pretend.heard.at(-1), { is: "restart", ask: 1, node: ids.filter });
    assert.equal(state(ids.filter), playing ? undefined : "Failed, switched off");
    assert.deepEqual(said.map((m) => m.text), playing ? [] : ["Filter starts again with the next Play."]);
  }
});
