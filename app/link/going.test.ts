// A track that's removed for later is kept beside the song, and never in it, for as long as that waits.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai } from "./dawai.ts";
import { keptOf } from "./going.ts";
import { comingOf, peopleOf, Shapes, songOf } from "./now.ts";
import { Pretend } from "./pretend.ts";
import { runs, withGone } from "../views/model.ts";
import { mastered, NODES, sending, small } from "./songs.ts";
import type { Step } from "./messages.ts";
import type { Edit, Id } from "./records.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));
const { song: SONG, bass } = small();

async function start(song = SONG) {
  const pretend = new Pretend(song, NODES), waits: (() => void)[] = [];
  pretend.people = [...pretend.people, { id: "a2", name: "Moss", person: false, is: "here" }];
  // Only what's to happen later, which the test says when.
  const dawai = new Dawai(pretend.connect, { now: () => 0, later: (run) => { waits.push(run); return () => {}; } });
  await settled();
  const kept = () => dawai.known().going.map((g) => g.track.name), inSong = () => dawai.known().music!.tracks.map((t) => t.name);
  const seen = () => { const known = dawai.known(), who = peopleOf(known, new Shapes()); return songOf(known, comingOf(known.waiting, who, known.music!, 0, 0), new Map(), who); };
  const again = () => waits.splice(0).forEach((run) => run());
  return { pretend, dawai, kept, inSong, seen, again, landed: () => { pretend.lands(); again(); } };
}
const lands = { at: 76, running: 76 };

test("it's kept while it waits, beside the song, and goes when that lands", async () => {
  const { pretend, dawai, kept, inSong, seen, landed } = await start(), all = inSong();
  pretend.later("a2", lands, bass);
  assert.deepEqual([kept(), inSong().includes("Bass"), dawai.song.is(bass, "track")], [["Bass"], false, undefined]);
  const [going] = seen().going!, others = seen().tracks.map((t) => t.name);
  assert.deepEqual(others, all.filter((n) => n !== "Bass"), "what's done to the song, such as Cmd A, doesn't get it");
  assert.deepEqual([going!.leaving!.words, going!.leaving!.who.name, going!.leaving!.more, going!.clips.length > 0, going!.levelAt], ["Goes at bar 20", "Moss", false, true, undefined]);
  assert.equal(going!.leaving!.before, seen().tracks[all.indexOf("Bass")]?.id, "in its own place");
  landed();
  assert.deepEqual([kept(), seen().going], [[], undefined]);
});

test("a removal that lands at once isn't kept, nor a track that nobody has heard", async () => {
  const { pretend, dawai, kept } = await start();
  pretend.by("p1", { remove: bass });
  assert.deepEqual(kept(), []);
  // A change that still waits made it.
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ number: 90, who: "a2", title: "added Rain", tracks: ["t77"], makes: ["t77"], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
  pretend.by("a2", { make: { id: "?t", kind: "track", name: "Rain", colour: 5, order: 9 } });
  const rain = [...pretend.song.values()].find((x) => x.kind === "track" && x.name === "Rain")!.id as Id;
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ ...pretend.waiting[0]!, makes: [rain] }]) });
  // Nor a clip on such a track, which the list doesn't name by itself.
  pretend.by("a2", { make: { id: "?c", kind: "clip", in: rain, name: "Drops", loop: 4, from: 0, at: 80, for: 8 } });
  pretend.later("a2", lands, [...pretend.song.values()].find((x) => x.kind === "clip" && x.name === "Drops")!.id as Id);
  assert.deepEqual(dawai.known().goingClips, []);
  // As dawai tells it: the list comes before the change, and no longer names what that takes out of the song.
  pretend.waiting = [{ ...pretend.waiting[0]!, makes: undefined }];
  pretend.later("a2", lands, rain);
  assert.deepEqual(kept(), []);
});

test("a change that's undone but still waits says who did, and neither it nor its undo has a mark, dashes or anything kept", async () => {
  const { pretend, dawai, kept, seen } = await start(), who = () => seen().coming.map((c) => [c.undone, c.undo]);
  const one = { tracks: [] as Id[], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] };
  const list = (waiting: Pretend["waiting"]) => pretend.say({ is: "waiting", waiting: (pretend.waiting = waiting) });
  pretend.by("a2", { make: { id: "?t", kind: "track", name: "Rain", colour: 5, order: 9 } });
  const rain = [...pretend.song.values()].find((x) => x.kind === "track" && x.name === "Rain")!.id as Id;
  const next = pretend.number + 1; // the undo, which removes the track
  const added = { ...one, number: next - 1, who: "a2", title: "added Rain", undone_by: { number: next, who: "p1" } };
  const undo = { ...one, number: next, who: "p1", title: "undid: added Rain", makes: [bass] };
  list([added, undo]);
  assert.deepEqual(who(), [["you", undefined], [undefined, true]]);
  assert.ok(dawai.known().music!.tracks.some((t) => t.id === bass), "what the undo brings back was heard all along");
  list([added]);
  pretend.later("p1", lands, rain, { title: undo.title });
  assert.deepEqual(kept(), [], "nobody has heard it, so it isn't kept as going");
  list([undo]); // the first has landed, so the undo is a change as any other
  assert.deepEqual(who(), [[undefined, undefined]]);
});

test("what's new is dashed until its line goes: a whole track, or the clip or box that's new on one that was there", async () => {
  const { pretend, dawai, seen } = await start(), one = { who: "a2", cue: false, asked: "bar", lands, held: false, needs: [], loading: [] };
  const list = (waiting: Pretend["waiting"]) => pretend.say({ is: "waiting", waiting: (pretend.waiting = waiting) });
  const named = (kind: string, name: string) => [...pretend.song.values()].find((x) => x.kind === kind && (x as { name?: string }).name === name)!.id as Id, track = (name: string) => seen().tracks.find((t) => t.name === name)!;
  const clip = (id: `?${string}`, on: Id | `?${string}`, name: string, more: object) => ({ make: { id, kind: "clip", in: on, name, loop: 4, from: 0, ...more } }) as Step;
  pretend.by("a2", { make: { id: "?t", kind: "track", name: "Rain", colour: 5, order: 9 } }, clip("?a", "?t", "Drops", { at: 80, for: 8 }), clip("?b", "?t", "Mist", { row: named("row", "Row 1") }));
  const rain = named("track", "Rain"), filter = named("node", "Filter"), reply = named("clip", "Reply"), before = track("Rain");
  assert.equal(before.coming, undefined);
  list([{ ...one, number: 90, title: "added Rain", tracks: [rain], makes: [rain] }, { ...one, number: 91, title: "added two things", tracks: [bass], makes: [filter, reply] }]);
  assert.deepEqual([track("Rain").coming!.whole, [...track("Rain").coming!.clips], track("Rain").placed.map((p) => p.waiting)], [true, [named("clip", "Mist")], [true]], "all of it");
  const { whole, clips, boxes } = track("Bass").coming!;
  assert.deepEqual([whole, [...clips], [...boxes].map(([id, b]) => [id, b.who.name, b.text])], [undefined, [reply], [[filter, "Moss", "bar 20"]]]);
  assert.equal(track("Chords").coming, undefined);
  list([]);
  assert.deepEqual([track("Rain").coming, track("Rain").placed.map((p) => p.waiting), track("Bass").coming], [undefined, [undefined], undefined]);
  // Undone while it waits, nothing of it has dashes.
  list([{ ...one, number: 91, title: "added Reply", tracks: [bass], makes: [reply], undone_by: { number: 92, who: "p1" } }]);
  assert.equal(track("Bass").coming, undefined);
  assert.ok(dawai.known().music);
});

test("an undo of a group that has partly landed keeps what was heard of it, until the undo lands", async () => {
  const { pretend, dawai } = await start(), number = pretend.number + 3, one = { tracks: [] as Id[], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] };
  // The group's first change made Bass and has landed. Its second still waits.
  const undo = { edit: number, after: number - 1, who: "a2", date: 0, bar: 1, title: "undid 2 changes", lines: [], undoes: [number - 1, number - 2], did: [{ gone: pretend.song.get(bass)! }] } as Edit;
  const waiting = [{ ...one, number: number - 1, who: "a2", title: "a louder note", undone_by: { number, who: "a2" } }, { ...one, number, who: "a2", title: undo.title }];
  const kept = (all: typeof waiting) => keptOf(undo, all, dawai.known().music!.tracks, () => undefined).map((g) => g.track.name);
  assert.deepEqual(kept(waiting), ["Bass"], "it's heard until then");
  assert.deepEqual(kept([{ ...waiting[0]!, number: number - 2 }, ...waiting]), [], "both still wait, so nobody has heard it");
});

test("cancelled, it's back once and never twice, whichever message comes first", async () => {
  const one = await start();
  one.pretend.later("a2", lands, bass);
  one.pretend.holding = true;
  const cancelled = one.dawai.ask("cancel", { number: one.pretend.waiting[0]!.number }), seen: string[] = [];
  one.dawai.watch(() => seen.push(`${one.kept().includes("Bass") ? 1 : 0}${one.inSong().includes("Bass") ? 1 : 0}`));
  one.pretend.answer();
  await cancelled;
  assert.deepEqual([one.kept(), one.inSong().filter((n) => n === "Bass")], [[], ["Bass"]]);
  assert.deepEqual([...new Set(seen)].sort(), ["01", "10"], "the person's own Cancel never leaves it out for a moment, or draws it twice");
  // The change first, and the list after it.
  const two = await start();
  two.pretend.later("a2", lands, bass);
  await two.dawai.ask("undo", { number: two.pretend.waiting[0]!.number });
  assert.deepEqual([two.pretend.waiting.length, two.inSong().filter((n) => n === "Bass").length, two.seen().going], [1, 1, undefined], "the song wins");
  two.landed();
  assert.deepEqual(two.kept(), []);
});

test("a window that finds its way back keeps what still waits, and none of another song", async () => {
  const { pretend, kept, again } = await start();
  pretend.later("a2", lands, bass);
  pretend.cut();
  again();
  await settled();
  assert.deepEqual(kept(), ["Bass"]);
  pretend.cut();
  pretend.waiting = [];
  again();
  await settled();
  assert.deepEqual(kept(), []);
  const other = await start();
  other.pretend.later("a2", lands, bass);
  other.pretend.opens("Rain 2");
  other.again();
  await settled();
  assert.deepEqual(other.kept(), []);
});

test("what was soloed is only said to be removed once it goes", async () => {
  const { pretend, dawai, landed } = await start();
  await dawai.ask("solo", { track: bass });
  pretend.later("a2", lands, bass);
  assert.equal(dawai.known().lostSolo, undefined);
  assert.deepEqual(dawai.known().solo?.tracks.map((s) => s.track), [bass]);
  landed();
  assert.deepEqual(dawai.known().lostSolo?.tracks, [{ id: bass, name: "Bass" }]);
});

test("someone else takes it back: it never goes, and nothing is said, though the list comes first", async () => {
  const { pretend, dawai, kept, inSong, seen, again } = await start(), names: string[] = [];
  await dawai.ask("solo", { track: bass });
  pretend.later("a2", lands, bass);
  dawai.watch(() => names.push([...inSong(), ...(seen().going ?? [])].map((t) => (typeof t === "string" ? t : `${t.name}, ${t.leaving!.words.toLowerCase()}`)).filter((n) => n.startsWith("Bass")).join()));
  pretend.takesBack();
  again();
  assert.deepEqual([kept(), inSong().filter((n) => n === "Bass"), [...new Set(names)], dawai.known().lostSolo], [[], ["Bass"], ["Bass, goes at bar 20", "Bass"], undefined], "with the words it had, until it's the song's again");
});

test("landed while the connection was breaking, no row is left, and what was soloed is still said", async () => {
  const { pretend, dawai, kept, again } = await start();
  await dawai.ask("solo", { track: bass });
  pretend.later("a2", lands, bass);
  pretend.say({ is: "waiting", waiting: (pretend.waiting = []) });
  pretend.cut();
  again();
  await settled();
  assert.deepEqual(kept(), []);
  assert.deepEqual(dawai.known().lostSolo?.tracks, [{ id: bass, name: "Bass" }]);
});

test("a hand can still turn its level: what's kept shows where it has it, and stays there", async () => {
  const { pretend, dawai, seen } = await start(), strip = [...pretend.song.values()].find((x) => x.kind === "node" && x.in === bass && x.own && x.is === "level")!.id as Id;
  pretend.later("a2", lands, bass);
  const level = () => seen().going![0]!.level, was = level();
  let up!: () => void;
  const made = dawai.turn([{ set: strip, field: "set.level", now: -20 }], "g", new Promise<undefined>((r) => { up = () => r(undefined); }));
  assert.ok(level() < was, "at once");
  const held = level();
  up();
  await made;
  assert.deepEqual([level(), pretend.changes.length], [held, 1], "held where it was left, and no edit");
  await dawai.turn([{ set: strip, field: "set.level", now: -40 }], "h", Promise.resolve("back" as const));
  await settled();
  assert.equal(level(), held, "a hand that gives up leaves it as it was");
});

test("a level that something else has had stays still: what shows may not be what's heard", async () => {
  const strip = [...SONG.values()].find((x) => x.kind === "node" && x.in === bass && x.own && x.is === "level")!.id as Id;
  const flags = (t: { levelStill?: true; panStill?: true } | undefined) => [t?.levelStill, t?.panStill];
  const curved = await start();
  curved.pretend.by("p1", { make: { id: "?c", kind: "curve", node: strip, setting: "level" } });
  const curve = [...curved.pretend.song.values()].find((x) => x.kind === "curve" && x.node === strip)!.id;
  curved.pretend.by("p1", { make: { id: "?p", kind: "point", in: curve as Id, at: 0, value: -60, then: "line" } });
  curved.pretend.later("a2", lands, bass);
  assert.deepEqual(flags(curved.seen().going![0]), [true, undefined]);
  const ramped = await start();
  ramped.pretend.place(0, 0, undefined, {}, { [strip]: { pan: -30 } });
  ramped.pretend.later("a2", lands, bass);
  assert.deepEqual(flags(ramped.seen().going![0]), [undefined, true]);
});

test("a hand in another window shows on what's kept, and one that's on a level something else had lets it be turned", async () => {
  const { pretend, seen } = await start(), strip = [...pretend.song.values()].find((x) => x.kind === "node" && x.in === bass && x.own && x.is === "level")!.id as Id;
  pretend.by("p1", { make: { id: "?c", kind: "curve", node: strip, setting: "level" } });
  const curve = [...pretend.song.values()].find((x) => x.kind === "curve" && x.node === strip)!.id;
  pretend.by("p1", { make: { id: "?p", kind: "point", in: curve as Id, at: 0, value: -60, then: "line" } });
  pretend.later("a2", lands, bass);
  const kept = () => seen().going![0]!, was = [kept().level, kept().pan];
  assert.equal(kept().levelStill, true);
  const hand = (field: string, now: number, on: boolean) => ({ set: strip, field, now, by: "p2", does: "hand" as const, on, back: field === "set.level" ? ("curve" as const) : ("song" as const) });
  pretend.say({ is: "moved", moved: [hand("set.level", -20, true), hand("set.pan", -100, true)] });
  assert.ok(kept().level < was[0]! && kept().pan! < was[1]!, `${kept().level}, ${kept().pan}`);
  assert.deepEqual([kept().levelText, kept().levelStill], ["−20 dB", undefined]);
  const held = [kept().level, kept().pan];
  pretend.say({ is: "moved", moved: [hand("set.level", -20, false), hand("set.pan", -100, false)] });
  assert.deepEqual([kept().level, kept().pan, kept().levelStill], [...held, undefined], "the hand let go, and dawai holds it there");
  // Without a hand there, the window knows no more where the automation has it.
  pretend.say({ is: "moved", moved: [] });
  assert.deepEqual([kept().level, kept().pan, kept().levelStill], [...was, true]);
});

test("a clip that's removed for later is kept beside its track until it goes, and never where something has taken its place", async () => {
  const { pretend, dawai, seen, again, landed } = await start();
  const clip = [...pretend.song.values()].find((x) => x.kind === "clip" && x.in === bass && x.row)!.id as Id;
  const track = () => seen().tracks.find((t) => t.id === bass)!, ids = () => [...track().clips, ...track().placed.map((p) => p.clip)].map((c) => c?.id);
  const slot = track().clips.findIndex((c) => c?.id === clip);
  pretend.later("a2", lands, clip);
  const [kept] = track().lingering!;
  assert.deepEqual([ids().includes(clip), kept!.clip.id, kept!.slot, kept!.leaving.words, kept!.leaving.who.name], [false, clip, slot, "Goes at bar 20", "Moss"], "what's done to the song doesn't get it");
  assert.equal(dawai.song.is(clip, "clip"), undefined);
  // Taken back, the list comes first: it stays, and then it's the song's again, once.
  pretend.takesBack();
  again();
  assert.deepEqual([track().lingering, ids().filter((id) => id === clip).length], [undefined, 1]);
  pretend.later("a2", lands, clip);
  landed();
  assert.deepEqual([track().lingering, dawai.known().goingClips], [undefined, []]);
});

test("a clip and then its track, both waiting: the track that's kept still shows the clip", async () => {
  const { pretend, seen } = await start();
  const clip = [...pretend.song.values()].find((x) => x.kind === "clip" && x.in === bass && x.row)!.id as Id;
  pretend.later("a2", lands, clip);
  pretend.later("a2", lands, bass);
  const [going] = seen().going!;
  assert.deepEqual([going!.lingering!.map((l) => l.clip.id), going!.clips.some((c) => c?.id === clip)], [[clip], false]);
});

test("a launched clip that goes plays on in its slot, by name", async () => {
  const { pretend, seen } = await start();
  const clip = [...pretend.song.values()].find((x) => x.kind === "clip" && x.in === bass && x.row) as { id: Id; name: string };
  const track = () => seen().tracks.find((t) => t.id === bass)!, slot = track().clips.findIndex((c) => c?.id === clip.id);
  pretend.say({ is: "plays", plays: (pretend.plays = [{ track: bass, by: "p1", at: 0, clip: clip.id, since: 0 }]) });
  pretend.later("a2", lands, clip.id);
  assert.deepEqual([track().launched, runs(track(), 0)?.name], [slot, clip.name]);
});

const boxesOf = () => [...SONG.values()].filter((x) => x.kind === "node" && x.in === bass && !x.own) as { id: Id; name: string }[];
const chain = () => {
  const cables = [...SONG.values()].filter((x) => x.kind === "cable") as { id: Id; from: Id; to: Id }[], mine = new Set(boxesOf().map((b) => b.id));
  const out = cables.find((c) => mine.has(c.from) && mine.has(c.to))!, into = out.from;
  return { into, next: out.to, out: out.id };
};

test("a box that's removed for later is kept in its place, and a box added meanwhile shows too", async () => {
  const { pretend, seen, landed, again } = await start(), { into } = chain(), track = () => seen().tracks.find((t) => t.id === bass)!;
  const all = track().nodes.map((n) => n.id);
  pretend.later("a2", lands, into);
  const [kept] = track().lingeringBoxes!;
  assert.deepEqual([track().nodes.some((n) => n.id === into), kept!.node.name, kept!.leaving.words, kept!.node.settings], [false, boxesOf().find((b) => b.id === into)!.name, "Goes at bar 20", []]);
  assert.deepEqual(withGone(track().nodes.map((n) => ({ id: n.id, is: n.id })), [kept!], (b) => b.node.id), all, "where it stood");
  pretend.by("p1", { make: { id: "?n", kind: "node", in: bass, is: "delay", name: "Echo", on: true, x: 0, y: 0 } });
  assert.ok(track().nodes.some((n) => n.name === "Echo") && track().lingeringBoxes, "the song of now, with it put back");
  pretend.takesBack();
  again();
  assert.deepEqual([track().lingeringBoxes, track().nodes.filter((n) => n.id === into).length], [undefined, 1]);
  pretend.later("a2", lands, into);
  landed();
  assert.equal(track().lingeringBoxes, undefined);
});

test("what its removal joined up: kept while the song still has that, and not once someone has rewired it", async () => {
  const { pretend, seen } = await start(), { next } = chain(), track = () => seen().tracks.find((t) => t.id === bass)!;
  const { into: before, out } = chain();
  pretend.by("p1", { remove: out }, { make: { id: "?n", kind: "node", in: bass, is: "delay", name: "Middle", on: true, x: 0, y: 0 } });
  const source = track().nodes.find((n) => n.name === "Middle")!.id as Id;
  pretend.by("p1", { make: { id: "?a", kind: "cable", from: before, to: source } }, { make: { id: "?b", kind: "cable", from: source, to: next } });
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ number: pretend.number + 1, who: "a2", title: "removed it", tracks: [bass], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
  pretend.by("a2", { remove: source }, { make: { id: "?c", kind: "cable", from: before, to: next } });
  assert.equal(track().lingeringBoxes?.length, 1);
  assert.equal(track().lingeringBoxes![0]!.leaving.more, false, "joining its ends up is part of removing it");
  const joined = [...pretend.song.values()].find((x) => x.kind === "cable" && x.from === before && x.to === next)!.id as Id;
  pretend.by("p1", { remove: joined });
  assert.equal(track().lingeringBoxes, undefined, "the song wins");
});

test("two boxes next to each other, both waiting, are both put back in order", async () => {
  const { pretend, seen } = await start(), { into, next } = chain(), track = () => seen().tracks.find((t) => t.id === bass)!;
  const all = track().nodes.map((n) => n.id);
  pretend.later("a2", lands, into);
  pretend.later("a2", lands, next);
  assert.deepEqual(withGone(track().nodes.map((n) => ({ id: n.id, is: n.id })), track().lingeringBoxes!, (b) => b.node.id), all);
});

test("a box is kept when the same change sets something else too", async () => {
  const { pretend, seen } = await start(), { into, next } = chain(), track = () => seen().tracks.find((t) => t.id === bass)!;
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ number: pretend.number + 1, who: "a2", title: "changed Bass", tracks: [bass], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
  pretend.by("a2", { remove: into }, { set: next, field: "set.cutoff", now: 900 });
  assert.equal(track().lingeringBoxes?.length, 1);
});

test("a send that's removed for later leaves no box behind", async () => {
  const sent = sending(), { pretend, seen } = await start(sent.song);
  pretend.later("a2", lands, sent.first.feed as Id);
  assert.ok(seen().tracks.every((t) => !t.lingeringBoxes));
});

test("a box removed from Master for later is kept on it, after its Mixer, until it goes", async () => {
  const m = mastered(), { pretend, seen, landed } = await start(m.song);
  pretend.later("a2", lands, m.limiter);
  const master = seen().master!, [kept] = master.lingeringBoxes!;
  assert.deepEqual([master.nodes.some((n) => n.id === m.limiter), kept!.node.name, kept!.leaving.words], [false, "Limiter", "Goes at bar 20"]);
  const row = [...master.nodes.map((n) => n.id), "mixer"].map((id) => ({ id, is: id }));
  assert.deepEqual(withGone(row, master.lingeringBoxes!, (b) => b.node.id).slice(-2), ["mixer", m.limiter]);
  landed();
  assert.equal(seen().master!.lingeringBoxes, undefined);
});
