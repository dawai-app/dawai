// What the note editor asks of dawai and says of it, and its sums.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { barFoot, barHigh, barsOf, chosenIn, copiedTo, loudAt, pastedAt, spanOf, edgeAt, inBox, inLoop, moved, ownBars, repeatsIn, stretched } from "../views/notes.ts";
import { Kept } from "../views/kept.ts";
import { snapTo } from "../views/snap.ts";
import { clipBars } from "../views/kept.ts";
import { TimeMap } from "../time/map.ts";
import { acting } from "./act.ts";
import { wentText } from "./notes.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES, Writing } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start() {
  const w = new Writing(), bass = w.track("Bass", 1), { clip, notes } = w.clip(bass.track, "Rolling", { loop: 8, at: 0, for: 16 }, [[0, 40], [2, 43]]);
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.flatMap((m) => (m.is === "edit" ? [(m as Extract<Ask, { is: "edit" }>).steps] : []));
  return { pretend, act, said, asked, clip, first: notes[0]!, second: notes[1]! };
}

test("notes are added, changed and removed, each in one edit, and a new one's id is found by where it is", async () => {
  const { pretend, act, asked, clip, first, second } = await start();
  pretend.acts = { did: [{ made: { id: "x900", kind: "note", in: clip, at: 4, pitch: 41, len: 1, vel: 96 } as never }] };
  assert.deepEqual(await act.putNotes(clip, [{ at: 4, pitch: 41, long: 1, loud: 96 / 127 }]), ["x900"]);
  // One moves, one only gets longer, and one that's gone is left out.
  pretend.acts = { did: [] };
  await act.changeNotes(clip, [{ id: first, at: 1, pitch: 40, long: 0.5 }, { id: second, at: 2, pitch: 43, long: 1.5 }, { id: "x1", at: 0, pitch: 1, long: 1 }]);
  await act.removeNotes(clip, [first, "x1", second]);
  assert.deepEqual(asked(), [
    [{ do: "put_notes", in: clip, notes: [{ at: 4, pitch: 41, len: 1, vel: 96 }] }],
    [{ do: "move_notes", moves: [{ id: first, at: 1, pitch: 40 }] }, { set: second, field: "len", now: 1.5 }],
    [{ remove: first }, { remove: second }],
  ]);
});

test("a change that's refused names the clip", async () => {
  const { pretend, act, said, clip, first } = await start();
  pretend.refusal = { wrong: "Moss is changing it right now", fix: "Try again in a moment" };
  await act.removeNotes(clip, [first]);
  assert.deepEqual(said.map((m) => m.text), ["“Rolling” wasn’t changed. Moss is changing it right now. Try again in a moment."]);
});

test("a press in any repeat is a place in the loop, and a clip in 7/8 has its own bars", () => {
  const loop = { from: 10, into: 3, every: 8 }; // it starts at beat 10, three beats into its loop
  assert.deepEqual([inLoop(10, loop), inLoop(15, loop), inLoop(27.5, loop)], [3, 0, 4.5]); // the third repeat begins at 23
  assert.deepEqual(repeatsIn(loop, [24, 30]), [15, 23]); // and the one before, in case a note goes on into it
  const song = { time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) };
  const own = ownBars(song, { name: "Seven", beats: 7, notes: [], bar: { length: 3.5, beat: 0.5 } });
  assert.deepEqual([snapTo(own, 3.4, 1, true), snapTo(own, 3.6, 1, true), snapTo(own, 5, "bar")], [3, 3.5, 3.5]);
  // Without its own, it has the song's where it starts on the timeline.
  const sevens = new TimeMap([{ at: 0, top: 4, bottom: 4 }, { at: 16 * 960, top: 7, bottom: 8 }], [{ at: 0, bpm: 120, glides: false }]);
  const later = { name: "Later", beats: 7, notes: [] };
  assert.deepEqual(clipBars({ time: sevens, tracks: [{ placed: [{ clip: later, from: 16, beats: 7 }] }] as never }, later), { long: 7, bar: 3.5, beat: 0.5 });
});

test("notes moved or stretched together stop at the edges and keep their distances", () => {
  const a = { id: "a", at: 1, long: 1, pitch: 2, loud: 1 }, b = { id: "b", at: 6, long: 0.5, pitch: 120, loud: 1 };
  assert.deepEqual(moved([a, b], -5, -9, 8).map((n) => [n.at, n.pitch]), [[0, 0], [5, 118]]);
  assert.deepEqual(moved([a, b], 9, 30, 8).map((n) => [n.at, n.pitch]), [[2.96875, 9], [7.96875, 127]]);
  assert.deepEqual(stretched([a, b], "end", 4, 8).map((n) => n.long), [2.5, 2]); // the second reaches the loop's end
  assert.deepEqual(stretched([a, b], "end", -4, 8).map((n) => n.long), [1 / 32, 1 / 32]);
  assert.deepEqual(stretched([a, b], "start", -3, 8).map((n) => [n.at, n.long]), [[0, 2], [5, 1.5]]);
  assert.deepEqual([edgeAt(30, 40), edgeAt(36, 40), edgeAt(3, 40), edgeAt(3, 12), edgeAt(6, 12)], [undefined, "end", "start", undefined, "end"]);
});

test("what's chosen is of one clip", () => {
  const kept = new Kept();
  kept.put("notes", { clip: "c1", ids: new Set(["x1"]), drafts: [] });
  assert.deepEqual([[...chosenIn(kept, "c1").ids], [...chosenIn(kept, "c2").ids]], [["x1"], []]);
});

test("copies that would start past the loop's end are left out, and a box takes notes of the repeat where it began", () => {
  const n = (id: string, at: number) => ({ id, at, long: 1, pitch: 40, loud: 1 });
  assert.deepEqual(copiedTo([n("a", 2), n("b", 5)], 6, 8), [{ at: 6, long: 1, pitch: 40, loud: 1 }]);
  const box = { from: 8.5, to: 11, low: 40, high: 40 }; // in the second time round a loop of 8
  assert.deepEqual(inBox([n("a", 0), n("b", 2.5), n("c", 6)], box, 8, 0, 16), ["a", "b"]);
  assert.deepEqual(inBox([n("a", 0)], box, 0, 0, 16), []); // the first time round is outside it
});

test("at one start a selected note's bar shows, then the highest. A paste leaves out and cuts short what's past the end", () => {
  const n = (id: string, at: number, pitch: number, long = 1) => ({ id, at, pitch, long, loud: 1 });
  const chord = [n("a", 0, 40), n("b", 0, 43), n("c", 0, 47), n("d", 2, 30)];
  assert.deepEqual(barsOf(chord, new Set()).map((x) => x.id), ["c", "d"]);
  assert.deepEqual(barsOf(chord, new Set(["a", "b"])).map((x) => x.id), ["b", "d"]);
  assert.deepEqual([loudAt(barFoot - barHigh(0.5)), loudAt(-40), loudAt(99)], [0.5, 1, 1 / 127]);
  // Copied from 4/4 they're in beats, so in 7/8 they land on the same ones. Three of five have no room.
  const copied = copiedTo([n("e", 5, 36), n("f", 5.5, 36), n("g", 6.5, 36), n("h", 7, 36), n("i", 8, 36)], 0, Infinity);
  assert.deepEqual(spanOf(copied), [0, 4]);
  assert.deepEqual(pastedAt(copied, 2, 3.5).map((x) => [x.at, x.long, x.id]), [[2, 1, undefined], [2.5, 1, undefined]]);
  assert.deepEqual(pastedAt(copied, 2.75, 3.5).map((x) => [x.at, x.long]), [[2.75, 0.75], [3.25, 0.25]]);
});

test("a note tool is sent with the selected notes, a stretch or neither, and the notice counts the notes that went", async () => {
  const { pretend, act, said, asked, clip, first, second } = await start(), snap = { id: "snap", name: "Snap to grid" };
  pretend.acts = { did: [] };
  await act.shape(clip, snap, { grid: "1/16" }, { notes: [first] });
  pretend.acts = { did: [] };
  await act.shape(clip, { id: "reverse", name: "Reverse" }, {}, { from: 0, until: 2 });
  assert.equal(said.length, 0); // none went
  const gone = pretend.song.get(second as never)!;
  pretend.acts = { did: [{ gone }] };
  await act.shape(clip, snap, { grid: "1/8" }, { notes: [first] }); // the chosen one landed on one that wasn't
  assert.deepEqual(asked(), [
    [{ do: "shape", in: clip, tool: "snap", with: { grid: "1/16" }, notes: [first] }],
    [{ do: "shape", in: clip, tool: "reverse", from: 0, until: 2 }],
    [{ do: "shape", in: clip, tool: "snap", with: { grid: "1/8" }, notes: [first] }],
  ]);
  assert.deepEqual(said.map((m) => [m.text, m.actions?.map((a) => a.name)]), [["Snapped 1 note. 1 landed on another and was removed.", ["Undo"]]]);
  assert.equal(wentText("unheard_of", 16, 2), "Changed 16 notes. 2 landed on others and were removed.");
});

test("a note tool that's refused says why", async () => {
  const { pretend, act, said, clip } = await start();
  pretend.refusal = { wrong: "2 notes would be too high", fix: "Move them down first" };
  await act.shape(clip, { id: "octave_up", name: "Octave up" }, {});
  assert.deepEqual(said.map((m) => m.text), ["“Rolling” wasn’t changed. 2 notes would be too high. Move them down first."]);
});

const SWING = { id: "swing", name: "Swing" };

test("a panel's let-gos are one group, which starts again from the second, and Escape asks for one undo", async () => {
  const { pretend, act, said, clip, first, second } = await start();
  const sent = () => pretend.heard.flatMap((m) => (m.is === "edit" ? [[(m as Extract<Ask, { is: "edit" }>).group, (m as { again?: true }).again]] : []));
  const panel = act.shaping(clip, SWING, { notes: [first] });
  pretend.acts = { did: [{ set: first as never, field: "at", was: 0, now: 0.1 }] };
  await panel.letGo({ percent: 55 });
  pretend.acts = { did: [{ gone: pretend.song.get(second)! }] };
  await panel.letGo({ percent: 60 });
  const [a, b] = sent();
  assert.deepEqual([b![0], a![1], b![1]], [a![0], undefined, true]);
  assert.ok(a![0]);
  panel.back();
  panel.close();
  await settled();
  assert.equal(pretend.heard.filter((m) => m.is === "undo").length, 1);
  assert.ok(pretend.song.get(second), "the note is back");
  assert.equal((pretend.song.get(first) as { at: number }).at, 0);
  assert.deepEqual(said, []);
});

test("notes that went are said once, as the panel closes, with one Undo for all of it", async () => {
  const { pretend, act, said, clip, first, second } = await start();
  const panel = act.shaping(clip, SWING, { notes: [first] });
  pretend.acts = { did: [{ gone: pretend.song.get(second)! }] };
  await panel.letGo({ percent: 60 });
  assert.equal(said.length, 0);
  panel.close();
  await settled();
  assert.deepEqual(said.map((m) => [m.text, m.actions?.map((a) => a.name)]), [["Swung 1 note. 1 landed on another and was removed.", ["Undo"]]]);
});

test("refused because someone changed a note: it says who, and the next let-go is a new group. Escape refused says so", async () => {
  const { pretend, act, said, clip, first } = await start();
  const panel = act.shaping(clip, SWING);
  const groups = () => pretend.heard.flatMap((m) => (m.is === "edit" ? [[(m as { group?: string }).group, (m as { again?: true }).again]] : []));
  pretend.acts = { did: [] };
  await panel.letGo({ percent: 55 });
  const theirs = { why: "changed_since" as const, wrong: "Moss changed it", causes: [{ who: "a2" }] };
  pretend.refusal = theirs;
  assert.deepEqual(await panel.letGo({ percent: 60 }), { is: "changed", by: "Moss", text: "Moss changed these notes too, so your last change wasn’t made. The next one starts from how they are now." });
  pretend.acts = { did: [] };
  await panel.letGo({ percent: 52 });
  const [a, , c] = groups();
  assert.deepEqual([c![0] === a![0], c![1]], [false, undefined]);
  pretend.refusal = theirs;
  panel.back();
  panel.close();
  await settled();
  assert.deepEqual(said.map((m) => [m.text, m.actions]), [["Moss changed these notes too, so Swing couldn’t be taken back. They stay as they are.", undefined]]);
  // With none of the notes left, the panel is told to close.
  const gone = act.shaping(clip, SWING, { notes: [first] });
  pretend.by("a2", { remove: first });
  pretend.refusal = { why: "gone_since", wrong: "Moss removed it", causes: [{ who: "a2" }] };
  assert.deepEqual(await gone.letGo({ percent: 60 }), { is: "no notes" });
  assert.equal(said.at(-1)!.text, "Moss removed these notes, so Swing was closed.");
});

test("a panel on bars with no notes says what dawai said, not that notes were removed", async () => {
  const { pretend, act, said, clip } = await start();
  const panel = act.shaping(clip, SWING, { from: 1000, until: 1001 });
  pretend.refusal = { wrong: "there are no notes there" };
  assert.deepEqual(await panel.letGo({ percent: 60 }), { is: "not taken" });
  assert.equal(said.length, 1);
  assert.doesNotMatch(said[0]!.text, /removed/);
});
