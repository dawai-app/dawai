// The song's records as the views get them, and that a change makes again only what it touched.
import assert from "node:assert/strict";
import { test } from "node:test";
import { onRows, pitches } from "../views/model.ts";
import { example } from "./examples.ts";
import { NODES, Writing, large } from "./songs.ts";
import { Held } from "./held.ts";
import type { NodeList, Whole } from "./messages.ts";
import type { Fact, Id, Thing } from "./records.ts";
import { Shown } from "./shown.ts";

function shown(song: readonly Thing[], nodes = NODES) {
  const held = new Held();
  held.whole(song);
  const views = new Shown(held, nodes);
  return { held, now: () => views.music(), did: (...did: Fact[]) => { held.change({ did }); return views.music(); } };
}

test("the example song, as the views get it", () => {
  const { now } = shown(example<Whole>("dawai-whole").song, example<NodeList>("dawai-nodes").nodes), song = now(), bass = song.tracks[0]!;
  assert.deepEqual([song.name, song.key, song.tempo, song.metre, song.bars, song.sections], ["Rain song", "F minor", 122, "4/4", 24, [{ name: "Intro", bar: 0, bars: 24 }]]);
  assert.deepEqual(song.tracks.map((t) => t.name), ["Bass"], "the final mix isn't one of them");
  assert.deepEqual(bass.clips.map((c) => c?.name), ["Answer"]);
  assert.deepEqual(bass.clips[0]!.notes, [{ id: "x33", at: 2.5, long: 0.5, pitch: 44, loud: 96 / 127 }]);
  assert.deepEqual(bass.placed.map((p) => [p.clip.name, p.from, p.beats, p.into]), [["Long notes", 64, 32, 0]]);
  assert.deepEqual(bass.nodes.map((n) => [n.name, n.settings.map((s) => [s.name, s.text])]), [["Sampler", [["Tune", "0 st"]]], ["Filter", [["Kind", "High"], ["Cutoff", "400 Hz"], ["Resonance", "10 %"]]]]);
});

test("a track's level, mute, boxes, controls, macros and trigger", () => {
  const w = new Writing(), kick = w.track("Kick", 1), bass = w.track("Bass", 2);
  const a = w.node(bass.track, "sampler"), b = w.node(bass.track, "compressor"), c = w.node(bass.track, "filter", { on: false }), lfo = w.node(bass.track, "lfo"), macro = w.node("song", "macro", { name: "Energy", set: { value: 35 } }), other = w.node("song", "macro", { name: "Dirt" });
  w.cable(b, bass.mute); w.cable(a, c); w.cable(c, b); // made in another order than the sound goes
  w.cable(kick.track, b, "trigger", { tap: "raw" });
  w.cable(lfo, c, "cutoff", { amount: 7 }); w.cable(macro, b, "threshold", { amount: 6 }); w.cable(macro, other, "value", { amount: 50 });
  const { now, did } = shown(w.song), track = () => now().tracks[1]!;
  assert.deepEqual(track().nodes.map((n) => [n.name, n.state]), [["Sampler", undefined], ["Filter", "Off"], ["Compressor", undefined]]);
  assert.deepEqual(track().controls.map((k) => [k.name, k.moves]), [["Lfo", { node: 1, setting: 1 }]]);
  assert.equal(track().trigger, kick.track);
  assert.equal(track().nodes[2]!.settings[0]!.movedBy, "Energy");
  assert.deepEqual(now().macros.map((m) => [m.name, m.value, m.text, m.moves, m.movesMacros]), [["Energy", 0.35, "35 %", [{ track: bass.track, node: 2 }], [other]], ["Dirt", 0, "0 %", [], []]]);
  assert.deepEqual([track().muted, track().levelText, track().level], [false, "0 dB", 60 / 66]);
  did({ set: bass.level, field: "set.level", now: -60 }, { set: bass.mute, field: "set.mute", now: true });
  assert.deepEqual([track().muted, track().levelText, track().level], [true, "off", 0]);
  assert.deepEqual([now().tracks[0]!.noNotes, track().noNotes], [true, undefined]);
  did({ set: macro, field: "name", was: "Energy", now: "Fire" });
  assert.equal(track().nodes[2]!.settings[0]!.movedBy, "Fire", "its new name shows on what it moves");
  did({ gone: w.song.find((x) => x.id === macro) as Thing }, ...w.song.filter((x) => x.kind === "cable" && x.from === macro).map((gone): Fact => ({ gone })));
  assert.equal(track().nodes[2]!.settings[0]!.movedBy, undefined);
  assert.deepEqual(now().macros.map((m) => m.name), ["Dirt"]);
});

test("drums: each row by its note, in its order", () => {
  const w = new Writing(), { track } = w.track("Kit", 1), box = w.node(track, "notes");
  const row = (name: string, note: number, order: number) => w.add("entry", "i", { in: box, list: "rows", order, set: { name, note } });
  row("Kick", 36, 3); const hat = row("Hat", 42, 1); row("Snare", 38, 2);
  w.clip(track, "Beat", { at: 0, for: 16 }, [[0, 36], [1, 38], [2, 42], [3, 50]]);
  const { now, did } = shown(w.song), kit = now().tracks[0]!, { notes } = kit.placed[0]!.clip;
  assert.deepEqual(kit.rows, [{ name: "Hat", note: 42 }, { name: "Snare", note: 38 }, { name: "Kick", note: 36 }]);
  assert.deepEqual(notes.map((n) => n.pitch), [36, 38, 42, 50], "a note keeps its own pitch");
  assert.deepEqual([onRows(kit, notes).map((n) => n.pitch), pitches(kit, notes)], [[0, 1, 2, -1], [0, 2]]);
  const after = did({ set: hat, field: "set.note", was: 42, now: 50 }).tracks[0]!;
  assert.deepEqual(onRows(after, notes).map((n) => n.pitch), [0, 1, -1, 2]);
  assert.equal(after.placed, kit.placed);
});

test("the grid's rows, clips in the song, bars, sections and other signatures", () => {
  const w = new Writing(), { track } = w.track("Bass", 1), rows = [3, 1, 2].map((order) => w.add("row", "r", { name: `Row ${order}`, order }));
  w.clip(track, "Third", { row: rows[0] }); w.clip(track, "First", { row: rows[1], top: 7, bottom: 8 });
  w.clip(track, "Late", { at: 32, for: 8, loop: 4, from: 9 }); w.clip(track, "Early", { at: 0, for: 16 });
  w.add("section", "s", { at: 16, name: "Drop" }); w.add("section", "s", { at: 0, name: "Intro" });
  const { now, did } = shown(w.song), { clips, placed } = now().tracks[0]!;
  assert.deepEqual(clips.map((c) => c?.name), ["First", undefined, "Third"]);
  assert.deepEqual(clips[0]!.bar, { length: 3.5, beat: 0.5 });
  assert.deepEqual(placed.map((p) => [p.clip.name, p.from, p.beats, p.into]), [["Early", 0, 16, 0], ["Late", 32, 8, 1]], "what's left after whole loops");
  assert.deepEqual([now().bars, now().sections], [10, [{ name: "Intro", bar: 0, bars: 4 }, { name: "Drop", bar: 4, bars: 6 }]]);
  const { time } = now();
  did({ set: "g1", field: "top", was: 4, now: 2 });
  assert.notEqual(now().time, time);
  assert.deepEqual([now().metre, now().bars, now().sections.map((s) => s.bar)], ["2/4", 20, [0, 8]]);
});

test("each change makes again only what it touched", () => {
  const { song, first } = large(), { now, did, held } = shown(song), was = now(), other = (a = now(), b = was) => a.tracks.every((t, i) => i === 0 || t === b.tracks[i]);
  assert.deepEqual([was.tracks.length, held.all("note").length, was.tracks[0]!.nodes.length], [30, 6000, 8]);
  assert.equal(now(), was, "nothing changed, so it's the very same");
  did({ set: first.level, field: "set.level", now: -6 });
  assert.ok(other());
  const [a, b] = [was.tracks[0]!, now().tracks[0]!];
  assert.notEqual(a, b);
  for (const part of ["clips", "placed", "nodes", "controls", "rows"] as const) assert.equal(a[part], b[part], part);
  assert.deepEqual([now().time === was.time, now().sections === was.sections], [true, true]);
  const { placed } = did({ set: first.note, field: "pitch", now: 99 }).tracks[0]!;
  assert.ok(other());
  assert.deepEqual(placed.map((p, i) => p === a.placed[i]), [false, true, true, true, true]);
  assert.equal(now().tracks[0]!.clips, a.clips);
  const moved = did({ set: first.clip, field: "at", now: 1 }).tracks[0]!.placed[0]!;
  assert.deepEqual([moved.from, moved.clip.notes === placed[0]!.clip.notes], [1, true], "a clip that only moves keeps its notes");
});

test("a clip that hasn't landed is waiting, until it has", () => {
  const { song, first } = large(), held = new Held();
  held.whole(song);
  const views = new Shown(held, NODES), waits = (...ids: Id[]) => { const { tracks } = views.music(new Set(ids)); return tracks.flatMap((t) => t.placed.filter((p) => p.waiting).map((p) => p.clip.id)); };
  assert.deepEqual([waits(), waits(first.clip), waits(first.clip), waits()], [[], [first.clip], [first.clip], []]);
  const was = views.music();
  assert.equal(views.music(new Set()), was);
});

test("a note put in another clip, and a track removed", () => {
  const { song, first } = large(), { now, did } = shown(song), to = now().tracks[1]!.placed[0]!.clip;
  did({ set: first.note, field: "in", was: first.clip, now: to.id as Id });
  assert.deepEqual([0, 1].map((i) => now().tracks[i]!.placed[0]!.clip.notes.length), [19, 21]);
  const id = now().tracks[0]!.id as Id;
  did({ gone: song.find((x) => x.id === id)! });
  assert.deepEqual([now().tracks.length, now().tracks[0]!.name], [29, "Track 2"]);
});
