// The song's records as the views get them, and that a change makes again only what it touched.
import assert from "node:assert/strict";
import { test } from "node:test";
import { lineOf, onLine, onRows, pitches } from "../views/model.ts";
import { example } from "./examples.ts";
import { NODES, Writing, large, mastered, recordings, sampled, unjoined } from "./songs.ts";
import { Held } from "./held.ts";
import type { NodeList, Taken, Whole } from "./messages.ts";
import type { Fact, Id, Kinds, Thing } from "./records.ts";
import { Shown, inSentence } from "./shown.ts";

function shown(song: readonly Thing[], nodes = NODES) {
  const held = new Held();
  held.whole(song);
  const views = new Shown(held, nodes);
  return { held, now: () => views.music(), did: (...did: Fact[]) => { held.change({ did }); return views.music(); } };
}

test("a setting's name starts small in a sentence, unless it starts with an abbreviation", () => {
  assert.deepEqual(["Cutoff", "Pre-delay", "FM amount", "set"].map(inSentence), ["cutoff", "pre-delay", "FM amount", "set"]);
});

test("the example song, as the views get it", () => {
  const { now } = shown(example<Whole>("dawai-whole").song, example<NodeList>("dawai-nodes").nodes), song = now(), bass = song.tracks[0]!;
  assert.deepEqual([song.name, song.key, song.tempos, song.signatures, song.bars, song.sections], ["Rain song", "F minor", [{ id: "b1", at: 0, bpm: 122, glides: false }], [{ id: "g1", at: 0, top: 4, bottom: 4 }], 24, [{ id: "s50", name: "Intro", at: 0, bar: 0, bars: 24 }]]);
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
  assert.deepEqual(track().nodes.map((n) => [n.name, n.state]), [["Sampler", "No sample"], ["Filter", "Off"], ["Compressor", undefined]]);
  assert.deepEqual(track().controls.map((k) => [k.name, k.moves]), [["Lfo", { node: 1, setting: 1 }]]);
  assert.deepEqual(track().nodes[2]!.hears, { from: [kick.track], tap: "raw", sound: true });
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

/** As dawai and agents make them: a node that nobody named is called by its short id. */
const plain = (w: Writing, inside: Id, is: string, more: Partial<Kinds["node"]> = {}) => w.node(inside, is, { name: is, ...more });

test("what's inside a Notes box comes after it, in the order the sound goes, and before the effects", () => {
  const w = new Writing(), kick = w.track("Kick", 1), bass = w.track("Bass", 2), drive = plain(w, bass.track, "compressor"), notes = plain(w, bass.track, "notes");
  const filter = plain(w, notes, "filter", { set: { cutoff: 400 } }), saw = plain(w, notes, "sampler"), lfo = plain(w, notes, "lfo"), energy = w.node("song", "macro", { name: "Energy" });
  const idle = plain(w, notes, "lfo"), driver = plain(w, notes, "lfo"); // one moves nothing, and one only another LFO
  w.cable(driver, lfo, "depth", { amount: 5 });
  w.cable(drive, bass.mute); w.cable(notes, drive); w.cable(filter, notes, "out"); w.cable(saw, filter);
  w.cable(lfo, drive, "threshold"); w.cable(lfo, filter, "cutoff", { amount: 7 }); w.cable(energy, filter, "cutoff", { amount: 24 }); w.cable(kick.track, drive, "trigger", { tap: "raw" });
  const { now, did } = shown(w.song), track = () => now().tracks[1]!;
  assert.deepEqual(track().nodes.map((n) => [n.name, n.id, n.holds, n.inside]), [["Notes box", notes, true, undefined], ["Sampler", saw, undefined, notes], ["Filter", filter, undefined, notes], ["Compressor", drive, undefined, undefined]]);
  assert.deepEqual(track().controls.map((k) => [k.name, k.id, k.moves, k.state, k.inside]), [["LFO", idle, undefined, "Not mapped", notes], ["LFO", driver, undefined, "Moves Notes box, LFO depth", notes], ["LFO", lfo, { node: 2, setting: 1 }, undefined, undefined]], "once, under the first thing it moves. One that only moves another says so");
  assert.deepEqual(track().nodes.map((n) => n.hears?.from), [undefined, undefined, undefined, [kick.track]]);
  assert.deepEqual([now().macros[0]!.moves, track().nodes[2]!.settings[1]!.movedBy], [[{ track: bass.track, node: 2 }], "Energy"]);
  assert.deepEqual(onLine(track()).map((x) => x.at), [0, 1, 2, 3], "with one Notes box, Sound shows it all");
  const was = track();
  did({ set: filter, field: "set.cutoff", was: 400, now: 1000 });
  assert.deepEqual([track().nodes[2]!.settings[1]!.text, track().nodes.map((n, i) => n === was.nodes[i])], ["1 kHz", [true, true, false, true]]);
  did({ set: filter, field: "name", was: "filter", now: "Growl" }, { set: saw, field: "on", was: true, now: false });
  assert.deepEqual(track().nodes.map((n) => [n.name, n.state]), [["Notes box", undefined], ["Sampler", "Off"], ["Growl", undefined], ["Compressor", undefined]]);
});

test("several Notes boxes: in Sound each is one box, with a name of its own", () => {
  const w = new Writing(), kit = w.track("Drums", 1), energy = w.node("song", "macro", { name: "Energy" }), made: Record<string, [box: Id, plays: Id, filter: Id]> = {};
  const bus = plain(w, kit.track, "compressor"), duck = plain(w, kit.track, "lfo");
  for (const name of ["Kick", "Hats", "notes"]) {
    const box = plain(w, kit.track, "notes", { name }), plays = plain(w, box, "sampler"), filter = plain(w, box, "filter");
    w.cable(plays, filter); w.cable(filter, box, "out"); w.cable(box, bus);
    made[name] = [box, plays, filter];
  }
  w.cable(bus, kit.mute); w.cable(duck, made.Hats![2], "cutoff"); w.cable(energy, made.Hats![2], "cutoff"); w.cable(energy, made.Hats![1], "tune");
  const { now } = shown(w.song), [track] = now().tracks as [ReturnType<typeof now>["tracks"][number]];
  assert.deepEqual(track.nodes.map((n) => n.name), ["Kick", "Sampler", "Filter", "Hats", "Sampler", "Filter", "Sampler", "Sampler", "Filter", "Compressor"], "the one without a name goes by what's first heard in it");
  assert.deepEqual(onLine(track).map(({ node, at, inside }) => [node.name, at, inside.map((n) => n.name)]), [["Kick", 0, ["Sampler", "Filter"]], ["Hats", 3, ["Sampler", "Filter"]], ["Sampler", 6, ["Sampler", "Filter"]], ["Compressor", 9, []]]);
  assert.deepEqual(now().macros[0]!.moves.map((m) => [m.node, lineOf(track, m.node)]), [[5, 3], [4, 3]], "what's moved inside Hats is found at Hats");
  assert.deepEqual(track.controls.map((k) => k.moves), [{ node: 5, setting: 1 }], "from outside the box");
});

test("a setting says that something moves it, a macro or an LFO, and only then", () => {
  const w = new Writing(), kit = w.track("Drums", 1), box = plain(w, kit.track, "notes"), lfo = plain(w, kit.track, "lfo"), drive = w.node("song", "macro", { name: "Drive" });
  w.cable(box, kit.mute); w.cable(drive, box, "decay", { amount: 1 }); const wobble = w.cable(lfo, box, "release", { amount: 1 });
  const { now, did } = shown(w.song), moved = () => now().tracks[0]!.nodes[0]!.settings.filter((s) => s.moved).map((s) => [s.name, s.movedBy]);
  assert.deepEqual(moved(), [["Decay", "Drive"], ["Release", undefined]]);
  did({ set: wobble, field: "into", was: "release", now: "attack" });
  assert.deepEqual(moved(), [["Attack", undefined], ["Decay", "Drive"]]);
});

test("two that play side by side in a Notes box are apart, and what they both go into isn't", () => {
  const w = new Writing(), bass = w.track("Bass", 1), notes = plain(w, bass.track, "notes"), one = plain(w, notes, "sampler"), two = plain(w, notes, "sampler"), filter = plain(w, notes, "filter"), drive = plain(w, bass.track, "compressor");
  w.cable(one, filter); const joined = w.cable(two, filter); w.cable(filter, notes, "out"); w.cable(notes, drive); w.cable(drive, bass.mute);
  const { now, did } = shown(w.song), apart = () => now().tracks[0]!.nodes.map((n) => [n.id, !!n.apart]);
  assert.deepEqual(apart(), [[notes, false], [one, false], [two, true], [filter, false], [drive, false]]);
  did({ set: joined, field: "to", was: filter, now: one });
  assert.deepEqual(apart(), [[notes, false], [two, false], [one, false], [filter, false], [drive, false]], "one into the other");
});

test("what comes after a box stands right after it, and what plays beside it comes later", () => {
  const w = new Writing(), chord = w.track("Chord", 1), box = plain(w, chord.track, "notes"), made = (is: string, name: string) => w.node(box, is, { name });
  const [leftSaw, rightSaw, left, right, filter, low, high] = [made("sampler", "Left saw"), made("sampler", "Right saw"), made("level", "Left"), made("level", "Right"), made("filter", "Filter"), made("filter", "Low"), made("filter", "High")] as [Id, Id, Id, Id, Id, Id, Id];
  w.cable(rightSaw, right); w.cable(leftSaw, left); w.cable(right, filter); w.cable(left, filter); w.cable(filter, high); w.cable(filter, low); w.cable(low, box, "out"); w.cable(high, box, "out"); w.cable(box, chord.mute);
  const [, ...inside] = shown(w.song).now().tracks[0]!.nodes;
  assert.deepEqual(inside.map((n) => n.name), ["Left saw", "Left", "Right saw", "Right", "Filter", "Low", "High"], "and one that goes into several has them in their order");
  assert.deepEqual(inside.filter((n) => n.apart).map((n) => n.name), ["Right saw", "High"]);
  // Two sounds join at the filter, so neither side of that has one to change places with. It goes into two, so nor has that.
  assert.deepEqual(inside.map((n) => n.order), [undefined, { later: null }, undefined, { later: null }, { earlier: null }, {}, {}]);
});

/** Each node by its name, with what the tab draws: where its cable comes from if it has one, and what it says. */
const joins = (t: ReturnType<ReturnType<typeof shown>["now"]>["tracks"][number]) => t.nodes.map((n, i) => [n.name, i === 0 || n.apart ? "" : t.nodes[n.after ?? i - 1]!.name, n.state ?? ""]);

test("what nobody has joined up comes last and says so, and takes its place once it's joined", () => {
  const { song, bass, mute, notes, duck, inside, added, off, last } = unjoined(), { now, did } = shown(song), track = () => now().tracks.find((t) => t.id === bass)!;
  const mixes = () => track().nodes[track().mixes!]?.name;
  assert.deepEqual(joins(track()), [["Bass synth", "", ""], ["Saw", "Bass synth", "No sample"], ["Filter", "Saw", ""], ["Inner filter", "", "Not connected"], ["Duck", "Filter", ""], ["New filter", "", "Not connected"], ["Squash", "", "Off, not connected"]]);
  const line = () => onLine(track()).map((x) => x.node.name);
  assert.deepEqual([line(), [0, 2, 3, 4, 5, 6].map((at) => lineOf(track(), at))], [["Bass synth", "Saw", "Filter", "Duck"], [0, 2, -1, 4, -1, -1]], "Sound's row shows only what's heard");
  assert.deepEqual([mixes(), track().nodes.map((n) => n.loose), track().nodes.at(-1)!.off], ["Duck", [undefined, undefined, undefined, "out", undefined, "out", "out"], true]);
  assert.deepEqual(now().tracks.filter((t) => t.id !== bass).flatMap((t) => t.nodes.filter((n) => n.loose || n.apart || n.after !== undefined).map((n) => n.name)), ["Right saw"], "the rest are all joined up");
  // Two that are joined to each other only.
  did({ made: { id: "w900" as Id, kind: "cable", from: added, to: off, into: "sound" } as Thing });
  assert.deepEqual(joins(track()).slice(-2), [["New filter", "", "Not connected"], ["Squash", "New filter", "Off, not connected"]]);
  // Into the mixer isn't enough while nothing comes in.
  did({ made: { id: "w901" as Id, kind: "cable", from: off, to: mute, into: "sound" } as Thing });
  assert.deepEqual([track().nodes.slice(-2).map((n) => n.loose), mixes()], [["in", "in"], "Duck"]);
  did({ set: last, field: "to", was: mute, now: added });
  assert.deepEqual(joins(track()).slice(4), [["Duck", "Filter", ""], ["New filter", "Duck", ""], ["Squash", "New filter", "Off"]]);
  assert.equal(mixes(), "Squash");
  assert.deepEqual(line(), ["Bass synth", "Saw", "Filter", "Duck", "New filter", "Squash"]);
  did({ made: { id: "w902" as Id, kind: "cable", from: inside, to: notes, into: "out" } as Thing });
  assert.equal(track().nodes[3]!.loose, "in");
  did({ set: last, field: "to", was: added, now: inside });
  assert.ok(track().nodes.every((n) => n.id !== duck || !n.loose), "what goes into something elsewhere is used");
});

test("what another track uses, or listens to, is joined up, and so is a circle that gets out", () => {
  const w = new Writing(), a = w.track("One", 1), b = w.track("Two", 2), play = (track: Id, name: string) => w.node(track, "sampler", { name });
  const sends = play(a.track, "Sends"), pushes = play(a.track, "Pushes"), nowhere = play(a.track, "Nowhere"), echo = w.node(b.track, "filter", { name: "Echo" }), dip = w.node(b.track, "compressor", { name: "Dip" });
  w.cable(sends, b.track); w.cable(pushes, dip, "trigger"); w.cable(b.inside, echo); w.cable(echo, dip); w.cable(dip, echo); w.cable(dip, b.mute);
  const [one, two] = shown(w.song).now().tracks;
  assert.deepEqual(one!.nodes.map((n) => [n.id, n.loose]), [[sends, undefined], [pushes, undefined], [nowhere, "out"]]);
  assert.equal(one!.mixes, -1, "none of them goes to this track's own mixer");
  assert.deepEqual(two!.nodes.map((n) => n.loose), two!.nodes.map(() => undefined));
});

test("a Notes box that isn't joined up comes last with all that's in it, and only it says so", () => {
  const w = new Writing(), { track, mute } = w.track("Drums", 1), made = ["Kick", "Hat"].map((name) => { const box = w.node(track, "notes", { name }), sound = w.node(box, "sampler", { name: `${name} sound` }), filter = w.node(box, "filter", { name: `${name} filter` }); w.cable(sound, filter); w.cable(filter, box, "out"); return box; });
  w.cable(made[1]!, mute);
  const [drums] = shown(w.song).now().tracks;
  assert.deepEqual(joins(drums!), [["Hat", "", ""], ["Hat sound", "Hat", "No sample"], ["Hat filter", "Hat sound", ""], ["Kick", "", "Not connected"], ["Kick sound", "Kick", "No sample"], ["Kick filter", "Kick sound", ""]]);
  assert.equal(drums!.nodes[drums!.mixes!]!.name, "Hat filter");
  assert.deepEqual([onLine(drums!).map((x) => x.node.name), lineOf(drums!, 4)], [["Hat", "Hat sound", "Hat filter"], -1], "Sound's row leaves out all of it, so there's one Notes box and what's in it");
  const hat = drums!.nodes[0]!.id as Id, deep = w.node(hat, "notes", { name: "Deep" }), low = w.node(deep, "sampler", { name: "Low" }); w.cable(low, deep, "out");
  const [again] = shown(w.song).now().tracks;
  assert.ok(again!.nodes.some((n) => n.name === "Low"));
  assert.deepEqual(onLine(again!).map((x) => x.node.name), ["Hat", "Hat sound", "Hat filter"], "nor one in a box in a box");
});

test("a track says when no sound gets to its level, whether it has boxes or not", () => {
  const w = new Writing(), a = w.track("One", 1), b = w.track("Two", 2), play = w.node(a.track, "sampler");
  const { now, did } = shown(w.song), unreached = () => now().tracks.map((t) => !!t.unreached);
  assert.deepEqual(unreached(), [true, true]);
  did({ made: { id: "w900" as Id, kind: "cable", from: play, to: a.mute, into: "sound" } as Thing });
  assert.deepEqual(unreached(), [false, true]);
  const on = { id: "w901" as Id, kind: "cable", from: a.track, to: b.track, tap: "after" } as Thing; // to a track, so without `into`, as dawai keeps it
  did({ made: on });
  assert.deepEqual(unreached(), [false, false], "it passes on the other's sound");
});

test("a recording or some words in a setting are words, and nothing to turn", () => {
  const { song, vox, sample, slice, full, empty, cut } = recordings(), { now, did } = shown(song), says = () => now().tracks.find((t) => t.id === vox)!.nodes.map((n) => n.settings.map((s) => [s.name, s.text, !!s.words]));
  assert.deepEqual(says(), [[["Sample", "Break 1", true], ["Size", "80 ms", false], ["Remark", "Slow and wide", true]], [["Sample", "Nothing", true], ["Size", "80 ms", false], ["Remark", "Nothing", true]], [["Sample", "Amen break, resampled at 174 and cut", true], ["Size", "80 ms", false], ["Remark", "Nothing", true]]]);
  did({ set: empty, field: "set.sample", was: undefined, now: { id: sample } }, { set: full, field: "set.remark", was: "Slow and wide", now: "  " }, { set: cut, field: "set.sample", was: undefined, now: { id: slice } });
  assert.deepEqual(says().map(([a, , c]) => [a![1], c![1]]), [["Break 1", "Nothing"], ["Break 1", "Nothing"], ["Slice 1 of Amen break, resampled at 174 and cut", "Nothing"]]);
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

test("drums: every Notes box's rows, in the order Sound has the boxes, and each note once", () => {
  const w = new Writing(), { track, mute } = w.track("Hats and claps", 1), clap = plain(w, track, "notes"), hat = plain(w, track, "notes"), bus = plain(w, track, "compressor");
  const row = (box: Id, name: string, note: number, order: number) => w.add("entry", "i", { in: box, list: "rows", order, set: { name, note } });
  row(hat, "Open hat", 46, 2); row(hat, "Hat", 42, 1); const named = row(clap, "Clap", 39, 1); row(hat, "Also clap", 39, 3);
  w.cable(clap, bus); w.cable(hat, bus); w.cable(bus, mute);
  w.clip(track, "Beat", { at: 0, for: 16 }, [[0, 39], [1, 42], [2, 46]]);
  const { now, did } = shown(w.song), kit = now().tracks[0]!, { notes } = kit.placed[0]!.clip;
  assert.deepEqual(kit.nodes.filter((n) => n.holds).map((n) => n.id), [clap, hat]);
  assert.deepEqual(kit.rows, [{ name: "Clap", note: 39 }, { name: "Hat", note: 42 }, { name: "Open hat", note: 46 }]);
  assert.deepEqual(onRows(kit, notes).map((n) => n.pitch), [2, 1, 0], "every note is on a row of its own");
  assert.equal(did({ set: bus, field: "set.threshold", was: -18, now: -20 }).tracks[0]!.rows, kit.rows, "the same list while no row changes");
  assert.deepEqual(did({ set: named, field: "set.name", was: "Clap", now: "Snap" }).tracks[0]!.rows!.map((r) => r.name), ["Snap", "Hat", "Open hat"]);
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
  assert.deepEqual([now().bars, now().sections], [10, [{ id: "s116", name: "Intro", at: 0, bar: 0, bars: 4 }, { id: "s115", name: "Drop", at: 16, bar: 4, bars: 6 }]]);
  const { time } = now();
  did({ set: "g1", field: "top", was: 4, now: 2 });
  assert.notEqual(now().time, time);
  assert.deepEqual([now().signatures, now().bars, now().sections.map((s) => s.bar)], [[{ id: "g1", at: 0, top: 2, bottom: 4 }], 20, [0, 8]]);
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

test("a level or a pan says what else moves it, and Master has a level of its own", () => {
  const w = new Writing(), bass = w.track("Bass", 1), main = w.track("Main", 0, "main"), energy = w.node("song", "macro", { name: "Energy" });
  const { now, did } = shown(w.song), track = () => now().tracks[0]!;
  const by = () => [track().levelBy, track().panBy, now().master!.levelBy];
  assert.deepEqual([track().pan, track().panText, now().master!.levelText, ...by()], [0.5, "Centre", "0 dB", undefined, undefined, undefined]);
  did({ set: bass.level, field: "set.pan", now: -20 });
  assert.equal(track().panText, "20 % left");
  const curve = w.add("curve", "v", { node: bass.level, setting: "level" });
  did({ made: w.song.find((x) => x.id === curve)! });
  assert.deepEqual(by(), ["automation", undefined, undefined]);
  for (const [to, into] of [[bass.level, "level"], [bass.level, "pan"], [main.level, "level"]] as const) { const wire = w.cable(energy, to, into, { amount: 6 }); did({ made: w.song.find((x) => x.id === wire)! }); }
  assert.deepEqual(by(), ["2 things", "Energy", "Energy"]);
});

test("every setting a line can move: a box, a send, a macro and Master, with their lines", () => {
  const nodes = [...NODES, { ...NODES.find((n) => n.id === "level")!, id: "feed", name: "Feed" }, { ...NODES.find((n) => n.id === "level")!, id: "limiter", name: "Limiter", settings: [{ ...NODES.find((n) => n.id === "lfo")!.settings[0]!, id: "push", name: "Push" }] }];
  const w = new Writing(); w.track("Main", 0, "main"); const bass = w.track("Bass", 1), reverb = w.track("Reverb", 2);
  const filter = w.node(bass.track, "filter"), second = w.node(bass.track, "filter"), sampler = w.node(bass.track, "sampler"), send = w.node(bass.track, "feed"), energy = w.node("song", "macro", { name: "Energy" });
  w.node("main", "limiter", { name: "Master limiter" });
  w.cable(sampler, filter); w.cable(filter, second); w.cable(second, bass.mute); w.cable(bass.level, send); w.cable(send, reverb.track);
  const { clip } = w.clip(bass.track, "Answer", { at: 0, for: 32 });
  const curve = w.add("curve", "v", { node: filter, setting: "cutoff" }), inClip = w.add("curve", "v", { node: filter, setting: "cutoff", in: clip }), on = w.add("curve", "v", { node: bass.mute, setting: "mute" });
  const first = w.add("point", "p", { in: curve, at: 8, value: 20000, then: "hold" });
  w.add("point", "p", { in: curve, at: 0, value: 20, then: "line" }); w.add("point", "p", { in: inClip, at: 0, value: 200, then: "line" }); w.add("point", "p", { in: on, at: 0, value: true, then: "line" });
  const { now, did } = shown(w.song, nodes), of = () => now().tracks[0]!.automation!;
  assert.deepEqual(of().map((a) => [a.name, a.group]), [
    ["Level", "Track"], ["Pan", "Track"], ["Mute", "Track"],
    ["Sampler: Tune", "Sampler"], ["Filter: Kind", "Filter"], ["Filter: Cutoff", "Filter"], ["Filter 2: Kind", "Filter 2"], ["Filter 2: Cutoff", "Filter 2"],
    ["Reverb: Level", "Sends"], ["Reverb: Pan", "Sends"],
  ]);
  assert.deepEqual(now().shared!.map((a) => [a.name, a.group]), [["Energy", "Macros"]]);
  assert.deepEqual(now().master!.automation!.map((a) => [a.name, a.group]), [["Level", "Master"], ["Pan", "Master"], ["Mute", "Master"], ["Master limiter: Push", "Master limiter"]]);
  assert.equal(now().shared![0]!.id, `${energy} value`);
  const cutoff = of()[5]!;
  assert.deepEqual([cutoff.id, cutoff.steps, of()[2]!.steps], [`${filter} cutoff`, undefined, true]);
  assert.deepEqual(cutoff.song!.map((p) => [p.at, p.value, p.text, p.then]), [[0, 0, "20 Hz", "line"], [8, 1, "20 kHz", "hold"]]);
  assert.deepEqual([...cutoff.clips!].map(([id, points]) => [id, points.map((p) => p.text)]), [[clip, ["200 Hz"]]]);
  const was = of(), shared = now().shared!;
  did({ set: first, field: "value", was: 20000, now: 2000 });
  assert.equal(of()[5]!.song![1]!.text, "2 kHz");
  assert.deepEqual([of().map((a, i) => a === was[i]), of()[5]!.clips!.get(clip) === was[5]!.clips!.get(clip), now().shared === shared], [was.map((_, i) => i !== 5), true, true]);
  did({ set: reverb.track, field: "name", was: "Reverb", now: "Hall" });
  assert.deepEqual(of().slice(-2).map((a) => a.name), ["Hall: Level", "Hall: Pan"]);
});

test("a macro's list says what it moves and how far, a track's own level too", () => {
  const w = new Writing(), drums = w.track("Drums", 1), energy = w.node("song", "macro", { name: "Energy" }), dirt = w.node("song", "macro", { name: "Dirt" });
  const [hat, open] = ["Hat", "Open hat"].map((name) => { const box = w.node(drums.track, "notes", { name }), filter = plain(w, box, "filter"); w.cable(filter, box, "out"); w.cable(box, drums.mute); return { box, filter }; });
  w.cable(energy, dirt, "value", { amount: 45 }); w.cable(energy, hat!.filter, "cutoff", { amount: 12 }); w.cable(energy, open!.filter, "cutoff", { amount: -3 });
  w.cable(energy, hat!.box, "decay", { amount: 2 }); w.cable(energy, drums.level, "level", { amount: 6 });
  const { now, did } = shown(w.song), links = () => now().macros[0]!.links;
  assert.deepEqual(links().map((l) => [l.says, l.text, l.macro]), [
    ["Dirt", "up to +45 %", dirt], ["Drums: Hat, Filter cutoff", "up to +12 semitones", undefined], ["Drums: Open hat, Filter cutoff", "up to −3 semitones", undefined],
    ["Drums: Hat decay", "up to ×2", undefined], ["Drums: level", "up to +6 dB", undefined]]);
  assert.equal(links()[1]!.value, 0.5 + 12 / 2 / links()[1]!.scale!.high);
  did({ set: drums.track, field: "name", was: "Drums", now: "Kit" });
  assert.equal(links()[4]!.says, "Kit: level");
});

test("a sound that goes back through a Delay keeps every box, in the order the sound goes, and says which cable goes back", () => {
  const w = new Writing(), t = w.track("Bass", 1);
  // The Level is only on the way back. The Duck is made before the Delay, so the oldest isn't first.
  const saw = w.node(t.track, "sampler"), duck = w.node(t.track, "compressor"), echo = w.node(t.track, "delay"), level = w.node(t.track, "filter");
  w.cable(saw, echo); w.cable(echo, duck); w.cable(duck, t.mute); w.cable(duck, level);
  const { now, did } = shown(w.song), track = () => now().tracks[0]!;
  const back = "w900" as Id;
  did({ made: { id: back, kind: "cable", from: level, to: echo, into: "sound" } as Thing });
  assert.deepEqual(track().nodes.map((n) => [n.id, n.loose]), [saw, echo, duck, level].map((id) => [id, undefined]));
  assert.deepEqual([track().mixes, track().goesBack], [2, [{ id: back, from: level, to: echo, delays: [echo] }]]);
  did({ gone: { id: back, kind: "cable", from: level, to: echo, into: "sound" } as Thing });
  assert.deepEqual([track().goesBack, track().nodes.find((n) => n.id === level)!.loose], [undefined, "out"]);
});

test("Master has its boxes as a track does, what's after its level comes after the mixer, and it's not one of the tracks", () => {
  const { eq, limiter, song } = mastered(), { now, did } = shown(song), master = () => now().master!;
  assert.ok(!now().tracks.some((t) => t.id === "main"));
  assert.deepEqual([master().id, master().name, master().nodes.map((n) => n.id), master().mixes, master().late], ["main", "Master", [eq, limiter], 0, 1]);
  assert.deepEqual(master().nodes.map((n) => [n.apart, n.loose]), [[undefined, undefined], [undefined, undefined]]);
  assert.deepEqual(master().nodes[1]!.settings.map((s) => [s.name, s.text]), [["Push", "0 dB"], ["Ceiling", "−1 dB"]]);
  assert.deepEqual(["colour", "free", "noNotes", "goes", "unreached"].filter((k) => k in master()), []);
  assert.ok(master().automation!.length, "it has lanes of its own");
  const bass = now().tracks[1];
  did({ set: limiter, field: "set.push", now: 6 });
  assert.equal(master().nodes[1]!.settings[0]!.text, "6 dB");
  assert.equal(now().tracks[1], bass, "no track is made again for it");
  // An effect is added before its level, so before this limiter. A macro moves its boxes as it does a track's.
  assert.equal(master().limited, true);
  const energy = song.find((t) => t.kind === "node" && t.is === "macro")!.id;
  did({ made: { id: "w999" as Id, kind: "cable", from: energy as Id, to: limiter as Id, into: "push", amount: 6 } });
  assert.deepEqual(now().macros[0]!.moves.filter((v) => v.track === "main"), [{ track: "main", node: 1 }]);
  did({ set: limiter as Id, field: "is", now: "compressor" });
  assert.equal(master().limited, undefined);
});

test("what a file has otherwise than what's heard: the words for its value, and which of them are Master's", () => {
  const w = new Writing(), master = w.track("Master", 0, "main" as Id).level, bass = w.track("Bass", 1), filter = w.node(bass.track, "filter", { set: { cutoff: 400 } }), energy = w.node("song", "macro", { name: "Energy", set: { value: 35 } });
  const held = new Held(), views = new Shown((held.whole(w.song), held), NODES);
  const ramp = { by: "a2", does: "ramp", ends: 4 } as const, takes = (...all: Taken[]) => { views.takes(all, "p1", () => "Moss"); return views.music().apart; };
  assert.deepEqual(takes({ ...ramp, set: filter, field: "set.cutoff", back: "curve", file: "curve" }, { ...ramp, set: energy, field: "set.value", back: "song", file: "song" }, { ...ramp, set: master, field: "set.level", back: "curve", file: "song" }),
    [{ name: "Bass cutoff" }, { name: "Energy", has: "35 %" }, { name: "Master level", has: "0 dB", master: true }]);
  // A ramp that ended on what's stored can still be given back, and the file sounds the same.
  assert.deepEqual(takes({ ...ramp, set: energy, field: "set.value", back: "song" }), []);
});

test("a control that moves much is there once, under the first box, and lists all of it", () => {
  const w = new Writing(), bass = w.track("Bass", 1), filter = plain(w, bass.track, "filter"), comp = plain(w, bass.track, "compressor");
  const lfo = plain(w, bass.track, "lfo"), wobble = plain(w, bass.track, "lfo", { name: "Wobble" }), fade = plain(w, bass.track, "lfo", { name: "Fade", on: false });
  w.cable(filter, comp); w.cable(comp, bass.mute);
  w.cable(lfo, comp, "threshold", { amount: 6 }); w.cable(lfo, filter, "cutoff", { amount: 24 }); w.cable(lfo, wobble, "depth", { amount: 20 }); w.cable(lfo, bass.level, "level", { amount: -3 });
  w.cable(fade, bass.level, "pan", { amount: 10 });
  const { now, did } = shown(w.song), controls = () => now().tracks[0]!.controls, of = (id: Id) => controls().find((k) => k.id === id)!;
  assert.deepEqual(controls().map((k) => k.id).sort(), [lfo, wobble, fade].sort());
  assert.deepEqual([of(lfo).moves, of(lfo).also], [{ node: 0, setting: 1 }, [1]]);
  assert.deepEqual(of(lfo).links!.map((l) => [l.says, l.text, l.to]), [["Compressor threshold", "up to +6 dB", comp], ["Filter cutoff", "up to +24 semitones", filter], ["Wobble depth", "up to +20 %", wobble], ["Level", "up to −3 dB", bass.track]]);
  assert.deepEqual([of(wobble).state, of(fade).state, of(fade).links!.map((l) => l.says)], ["Not mapped", "Off, moves the pan", ["Pan"]]);
  did({ set: filter, field: "name", was: "filter", now: "Growl" });
  assert.equal(of(lfo).links![1]!.says, "Growl cutoff");
});

test("automation that comes back by itself says where, and nobody has to turn it on", () => {
  const w = new Writing(), bass = w.track("Bass", 1), filter = w.node(bass.track, "filter", { set: { cutoff: 400 } });
  const held = new Held(), views = new Shown((held.whole(w.song), held), NODES);
  const says = (comes_back?: { at?: number }) => {
    views.takes([{ set: filter, field: "set.cutoff", by: "p1", does: "hand", on: false, back: "curve", ...(comes_back && { comes_back }) }], "p1", () => "Moss");
    const { tracks, off } = views.music();
    return [tracks[0]!.nodes.flatMap((n) => n.settings).find((s) => s.back)!.back!.again, off?.length ?? 0];
  };
  assert.deepEqual(says({ at: 64 }), ["at bar 17", 0]);
  assert.deepEqual(says({}), ["at the next Play", 0]);
  assert.deepEqual(says(), [undefined, 1]);
});

test("a macro on the tempo has a row for it, last, that says what doesn't move it", () => {
  const w = new Writing(), bass = w.track("Bass", 1), energy = w.node("song", "macro", { name: "Energy" });
  w.cable(energy, bass.level, "level", { amount: 6 });
  const { now, did } = shown(w.song), macro = () => now().macros[0]!;
  const before = macro().links.length;
  did({ set: energy, field: "tempo", now: -20 });
  const { scale: _, ...row } = macro().links.at(-1)!;
  assert.deepEqual([macro().links.length, row], [before + 1, { id: `tempo ${macro().id}`, says: "Tempo", to: "song", setting: "tempo", value: 1 / 3, text: "up to −20 bpm" }]);
  did({ made: { id: "v900", kind: "curve", node: energy, setting: "value" } as Thing });
  assert.equal(macro().links.at(-1)!.note, "Its automation doesn’t move the tempo.");
});

test("samples that can't be heard are said on their track and on the box that plays them", () => {
  const s = sampled(), held = new Held();
  held.whole(s.song);
  const views = new Shown(held, NODES), of = () => views.music().tracks.map((t) => [t.lack?.says, t.lack?.all, t.nodes[0]!.state]);
  const whole = views.music();
  assert.deepEqual(of(), [[undefined, undefined, undefined], [undefined, undefined, undefined]]);
  views.lacks([{ sample: s.hat, how: "missing" }, { sample: s.voice, how: "cant_be_read", why: "This file is damaged." }]);
  assert.deepEqual(of(), [["1 sample missing", undefined, "1 sample missing"], ["Sample can’t be read", true, "Sample can’t be read"]]);
  assert.equal(views.music().tracks[1]!.lack!.why, "“Voice.wav” can’t be read: This file is damaged.");
  // One is read again and two still can't be: each says its name, and the word is for more than one reason.
  views.lacks([{ sample: s.kick, how: "doesnt_fit", needs: 90e6, used: 3950e6, limit: 4e9 }, { sample: s.hat, how: "missing" }, { sample: s.snare, how: "loading" }]);
  assert.deepEqual(of(), [["2 samples not heard", true, "2 samples not heard"], [undefined, undefined, undefined]]);
  assert.equal(views.music().tracks[0]!.lack!.why, "“Kick.wav”: not enough memory. It needs 90 MB, and 50 MB is free.\n“Hat.wav” is missing");
  assert.deepEqual(views.music().loading, { done: 3, of: 4 });
  views.lacks([{ sample: s.voice, how: "loading" }]);
  assert.deepEqual(of(), [[undefined, undefined, undefined], ["Loading", true, "Loading"]]);
  assert.equal(views.music().tracks[1]!.lack!.wrong, undefined, "loading isn't red");
  views.lacks([]);
  assert.deepEqual([of(), views.music().loading], [[[undefined, undefined, undefined], [undefined, undefined, undefined]], undefined]);
  assert.deepEqual(views.music().tracks.map((t) => t.nodes), whole.tracks.map((t) => t.nodes), "and then it's as it was");
});

test("on Master an effect steps past the level, and not where two sounds join before it", () => {
  const { eq, limiter, song } = mastered(), { now, did } = shown(song), order = (id: string) => now().master!.nodes.find((n) => n.id === id)!.order!;
  const own = (is: string) => song.find((t) => t.kind === "node" && t.in === "main" && t.is === is)!.id as Id, [inside, level] = [own("in"), own("level")];
  assert.deepEqual([order(eq).later, order(eq).past], [level, { later: level }]);
  assert.deepEqual([order(limiter).earlier, order(limiter).past], [level, { earlier: eq }]);
  assert.deepEqual([order(eq).earlier, order(limiter).later], [undefined, undefined]);
  // With nothing else before the level, an effect steps back to right after `in`.
  did({ set: "w900" as Id, field: "to", now: own("mute") }, { gone: { id: "w901" as Id, kind: "cable", from: eq as Id, to: own("mute"), into: "sound" } as Thing }, { gone: { id: eq as Id, kind: "node", in: "main", is: "eq" } as Thing });
  assert.deepEqual(order(limiter).past, { earlier: inside });
  did({ made: { id: "n950" as Id, kind: "node", in: "main", is: "filter", name: "Filter", on: true, x: 0, y: 0 } as Thing }, { made: { id: "w950" as Id, kind: "cable", from: "n950" as Id, to: own("mute"), into: "sound" } as Thing });
  did({ made: { id: "w951" as Id, kind: "cable", from: inside as Id, to: "n950" as Id, into: "sound" } as Thing });
  assert.deepEqual([order("n950").later, order(limiter).earlier], [null, null]);
});

test("a send's device says where it goes, unless a person named it", () => {
  const w = new Writing(), bass = w.track("Bass", 1), room = w.track("Room", 2);
  const sends = ["Feed", "Room", "Room 2", "Wash"].map((name) => { const n = w.node(bass.track, "feed", { name }); w.cable(n, room.track); return n; });
  const { now } = shown(w.song, [...NODES, { ...NODES.find((n) => n.id === "level")!, id: "feed", name: "Feed" }]);
  const names = now().tracks[0]!.nodes.filter((n) => sends.includes(n.id as Id)).map((n) => [n.name, n.short]);
  assert.deepEqual(names.sort(), [["Send to Room", "Send"], ["Send to Room", "Send"], ["Send to Room", "Send"], ["Wash", undefined]]);
});

test("a knob that counts over a short range moves one for each arrow key", () => {
  const w = new Writing(), lead = w.track("Lead", 1), box = w.node(lead.track, "notes");
  const { now } = shown(w.song), voices = now().tracks[0]!.nodes.find((n) => n.id === box)!.settings[0]!;
  assert.deepEqual([voices.name, voices.steps, voices.notches], ["Voices", undefined, undefined], "1 to 64: a hundredth is nearly one");
  const short = NODES.map((n) => ({ ...n, settings: n.settings.map((s) => (s.id === "voices" ? { ...s, low: 1, high: 7 } : s)) }));
  const copies = shown(w.song, short).now().tracks[0]!.nodes[0]!.settings[0]!;
  assert.deepEqual([copies.steps, copies.notches], [6, undefined]);
});
