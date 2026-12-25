// A track that's removed for later is kept beside the song, and never in it, for as long as that waits.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai } from "./dawai.ts";
import { comingOf, peopleOf, Shapes, songOf } from "./now.ts";
import { Pretend } from "./pretend.ts";
import { NODES, small } from "./songs.ts";
import type { Id } from "./records.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));
const { song: SONG, bass } = small();

async function start() {
  const pretend = new Pretend(SONG, NODES), waits: (() => void)[] = [];
  pretend.people = [...pretend.people, { id: "a2", name: "Moss", person: false, is: "here" }];
  // Only what's to happen later, which the test says when.
  const dawai = new Dawai(pretend.connect, { now: () => 0, later: (run) => { waits.push(run); return () => {}; } });
  await settled();
  const kept = () => dawai.known().going.map((g) => g.track.name), inSong = () => dawai.known().music!.tracks.map((t) => t.name);
  const seen = () => { const known = dawai.known(), who = peopleOf(known, new Shapes()); return songOf(known, comingOf(known.waiting, who, known.music!, 0, 0), new Map(), who); };
  return { pretend, dawai, kept, inSong, seen, again: () => waits.splice(0).forEach((run) => run()) };
}
const lands = { at: 76, running: 76 };
const landed = (p: Pretend) => p.say({ is: "waiting", waiting: (p.waiting = []) });

test("it's kept while it waits, beside the song, and goes when that lands", async () => {
  const { pretend, dawai, kept, inSong, seen } = await start(), all = inSong();
  pretend.later("a2", lands, bass);
  assert.deepEqual([kept(), inSong().includes("Bass"), dawai.song.is(bass, "track")], [["Bass"], false, undefined]);
  const [going] = seen().going!, others = seen().tracks.map((t) => t.name);
  assert.deepEqual(others, all.filter((n) => n !== "Bass"), "what's done to the song, such as Cmd A, doesn't get it");
  assert.deepEqual([going!.leaving!.words, going!.leaving!.who.name, going!.leaving!.more, going!.clips.length > 0, going!.levelAt], ["Goes at bar 20", "Moss", false, true, undefined]);
  assert.equal(going!.leaving!.before, seen().tracks[all.indexOf("Bass")]?.id, "in its own place");
  landed(pretend);
  assert.deepEqual([kept(), seen().going], [[], undefined]);
});

test("a removal that lands at once isn't kept, nor a track that nobody has heard", async () => {
  const { pretend, kept } = await start();
  pretend.by("p1", { remove: bass });
  assert.deepEqual(kept(), []);
  // A change that still waits made it.
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ number: 90, who: "a2", title: "added Rain", tracks: ["t77"], makes: ["t77"], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
  pretend.by("a2", { make: { id: "?t", kind: "track", name: "Rain", colour: 5, order: 9 } });
  const rain = [...pretend.song.values()].find((x) => x.kind === "track" && x.name === "Rain")!.id as Id;
  pretend.say({ is: "waiting", waiting: (pretend.waiting = [{ ...pretend.waiting[0]!, makes: [rain] }]) });
  pretend.later("a2", lands, rain);
  assert.deepEqual(kept(), []);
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
  landed(two.pretend);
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
  const { pretend, dawai } = await start();
  await dawai.ask("solo", { track: bass });
  pretend.later("a2", lands, bass);
  assert.equal(dawai.known().lostSolo, undefined);
  assert.deepEqual(dawai.known().solo?.tracks.map((s) => s.track), [bass]);
  landed(pretend);
  assert.deepEqual(dawai.known().lostSolo?.tracks, [{ id: bass, name: "Bass" }]);
});
