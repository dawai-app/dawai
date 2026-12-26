// Where each box's sound goes, as the Sound tab gets it: the ways in a box's panel, and the cables of the patch.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Held } from "./held.ts";
import { Shown } from "./shown.ts";
import { NODES, Writing } from "./songs.ts";

function shown(w: Writing) {
  const held = new Held();
  held.whole(w.song);
  return new Shown(held, NODES).music().tracks[0]!;
}

/** The boxes whose sound cable is drawn into this one. */
function into(track: ReturnType<typeof shown>, id: string) {
  const i = track.nodes.findIndex((n) => n.id === id), n = track.nodes[i]!;
  return [...(i === 0 || n.apart ? [] : [track.nodes[n.after ?? i - 1]!.id]), ...(n.fed ?? [])].sort();
}

test("two ways out, two ways in, a sound into a knob, and none at all", () => {
  const w = new Writing(), bass = w.track("Bass", 1), saw = w.node(bass.track, "saw"), noise = w.node(bass.track, "noise"), mod = w.node(bass.track, "sampler");
  const filter = w.node(bass.track, "filter"), lone = w.node(bass.track, "echo");
  w.cable(saw, filter); w.cable(saw, bass.mute); w.cable(noise, filter); w.cable(filter, bass.mute); w.cable(mod, filter, "cutoff", { amount: 12 });
  const track = shown(w), box = (id: string) => track.nodes.find((n) => n.id === id)!, says = (id: string) => box(id).ways!.map((x) => x.says);
  assert.deepEqual(says(saw), ["Filter", "The mixer"]);
  assert.deepEqual(says(noise), ["Filter"]);
  assert.deepEqual(says(mod), ["Filter cutoff"]);
  assert.deepEqual([box(mod).ways![0]!.knob!.text, box(mod).moving, box(mod).state], ["up to +12 semitones", [filter], "No recording"], "a box that only moves a knob is joined up: it only says what it lacks");
  assert.deepEqual(says(lone), []);
  // Each sound cable is drawn: into the filter from both, and into the mixer from both. The knob's is no sound into it.
  assert.deepEqual(into(track, filter), [saw, noise].sort());
  assert.deepEqual([...(track.alsoMixes ?? []), track.nodes[track.mixes!]!.id].sort(), [saw, filter].sort());
  assert.equal(box(mod).fed, undefined);
});

test("in a Notes box the way out is by the box's name, and all that goes out is drawn into what comes after", () => {
  const w = new Writing(), bass = w.track("Bass", 1), notes = w.node(bass.track, "notes", { name: "Voice" }), one = w.node(notes, "saw"), mod = w.node(notes, "noise"), two = w.node(notes, "sampler"), echo = w.node(bass.track, "echo");
  const filter = w.node(notes, "filter");
  w.cable(one, notes, "out"); w.cable(two, notes, "out"); w.cable(filter, notes, "out"); w.cable(mod, filter, "cutoff", { amount: 7 }); w.cable(notes, echo); w.cable(echo, bass.mute);
  const track = shown(w), box = (id: string) => track.nodes.find((n) => n.id === id)!;
  assert.deepEqual(box(one).ways!.map((x) => [x.says, x.to]), [["Out of Voice", notes]]);
  assert.deepEqual(into(track, echo), [one, two, filter].sort(), "not from the one that only moves a knob");
});
