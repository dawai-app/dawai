// The mark after a track's name, on a song that dawai sends: it comes once the change is heard, and goes 4 played bars later.
import assert from "node:assert/strict";
import { test } from "node:test";
import { heard, justChanged } from "./changed.ts";
import { Dawai } from "./dawai.ts";
import type { Playing, Step, Waiting } from "./messages.ts";
import { marksOf, peopleOf, Shapes } from "./now.ts";
import { Pretend } from "./pretend.ts";
import type { Id } from "./records.ts";
import { NODES, small } from "./songs.ts";

const { song, bass, filter } = small(), MOSS = "a2", BAR = 4; // quarter notes
const settled = () => new Promise<void>((r) => setImmediate(r));
const cutoff = (now: number): Step => ({ set: filter, field: "set.cutoff", now });

/** It plays from bar 3, and time only goes by when `bars` says so. */
async function start() {
  let now = 0;
  const pretend = new Pretend(song, NODES), dawai = new Dawai(pretend.connect, { now: () => now, later: () => () => {} });
  await settled();
  pretend.about = [bass as Id];
  const plays = (playing: boolean, place: Playing) => { pretend.playback = { ...pretend.playback, playing, turn: pretend.playback.turn + 1, place }; pretend.say({ is: "playback", playback: pretend.playback }); };
  const long = dawai.known().music!.time.seconds(960 * BAR) * 1000; // one bar, in milliseconds
  plays(true, { at: 8, running: 8 });
  const shapes = new Shapes(), marks = () => [...marksOf(dawai.justChanged(), peopleOf(dawai.known(), shapes))].map(([track, m]) => [track, m.by.name, m.what]);
  const waits = (...numbers: number[]) => pretend.say({ is: "waiting", waiting: numbers.map((number): Waiting => ({ number, who: MOSS, title: "", tracks: [bass as Id], cue: false, asked: "bar", held: false, needs: [], loading: [] })) });
  return { pretend, dawai, plays, waits, marks, shows: () => marks().length > 0, bars: (n: number) => { now += n * long; } };
}

test("it's there at 3 bars and gone at 4, and says who did what", async () => {
  const { pretend, marks, shows, bars } = await start();
  pretend.by(MOSS, cutoff(900));
  const [[track, who, what]] = marks() as [string[]];
  assert.deepEqual([track, who], [bass, "Moss"]);
  assert.match(what!, /^Moss: .+, bar \d+$/);
  bars(3);
  assert.ok(shows());
  bars(0.999);
  assert.ok(shows());
  bars(0.002);
  assert.ok(!shows());
});

test("a pause doesn't count, however long", async () => {
  const { pretend, dawai, plays, shows, bars } = await start();
  pretend.by(MOSS, cutoff(900));
  bars(3);
  plays(false, { at: dawai.beat(), running: dawai.running() });
  bars(500);
  assert.ok(shows());
  plays(true, { at: dawai.beat(), running: dawai.running() });
  bars(0.9);
  assert.ok(shows());
  bars(0.2);
  assert.ok(!shows());
});

test("going round and jumping back count as playing on", async () => {
  const { pretend, dawai, plays, shows, bars } = await start();
  pretend.by(MOSS, cutoff(900));
  bars(3);
  plays(true, { at: 0, running: dawai.running() });
  assert.ok(shows());
  bars(1.01);
  assert.ok(dawai.beat() < 8 && !shows());
});

test("one that waits has no mark until it lands, and its 4 bars begin then", async () => {
  const { pretend, waits, shows, bars } = await start(), next = pretend.number + 1;
  waits(next);
  pretend.by(MOSS, cutoff(900));
  bars(6);
  assert.ok(!shows());
  waits();
  bars(3.9);
  assert.ok(shows());
  bars(0.2);
  assert.ok(!shows());
});

test("your own shows none, and leaves someone else's", async () => {
  const { pretend, marks } = await start();
  pretend.by("p1", cutoff(700));
  assert.deepEqual(marks(), []);
  pretend.by(MOSS, cutoff(900));
  pretend.by("p1", cutoff(700));
  assert.deepEqual(marks().map((m) => m[1]), ["Moss"]);
});

test("undone, it goes at once and the one before shows; brought back, it's there again", () => {
  type Did = Parameters<typeof heard>[5];
  let all: ReturnType<typeof heard> = [];
  const does = (edit: number, who: string, undoes: number[], running: number, tracks = ["t1"]) => { all = heard(all, [], "p1", running, BAR, { change: { edit, who, undoes, date: 0, bar: 1, title: "" }, tracks } as Did); };
  const last = (running: number, track = "t1") => justChanged(all, "p1", running).get(track)?.change.edit;
  does(1, "a2", [], 0, ["t1", "t2"]);
  does(2, "a3", [], 8);
  assert.deepEqual([last(8), last(8, "t2")], [2, 1]);
  does(3, "p1", [2], 9);
  assert.equal(last(9), 1);
  assert.equal(last(16), undefined, "the one before goes by its own 4 bars");
  does(4, "p1", [3], 10);
  assert.equal(last(10), 2);
  does(5, "a2", [4], 11); // an agent undoes that again
  assert.equal(last(11), 1, "and an undo has no mark of its own");
});

test("after a break it's still there if nothing was missed, and otherwise there's none", async () => {
  const { pretend, dawai, shows } = await start();
  pretend.by(MOSS, cutoff(900));
  pretend.whole();
  assert.ok(shows());
  pretend.number++;
  pretend.whole();
  assert.deepEqual([shows(), dawai.known().state], [false, "on"]);
});

test("a set value marks that setting only, each with whoever set it, and an undone one none", async () => {
  const { pretend, dawai } = await start(), settings = () => [...marksOf(dawai.justSet(), peopleOf(dawai.known(), new Shapes()))].map(([name, m]) => `${name}: ${m.by.name}`).sort();
  pretend.say({ is: "people", people: [...pretend.people, { id: "a3", name: "Juno", person: false, is: "here" }] });
  pretend.by(MOSS, cutoff(900));
  assert.deepEqual(settings(), [`${filter} cutoff: Moss`]);
  pretend.by("a3", { set: filter, field: "set.res", now: 0.5 });
  assert.deepEqual(settings(), [`${filter} cutoff: Moss`, `${filter} res: Juno`]);
  void dawai.ask("undo", { number: pretend.number });
  await settled();
  assert.deepEqual(settings(), [`${filter} cutoff: Moss`]);
});

test("your own takes the mark off the knob, also of what hasn't landed yet, and your undo brings it back", async () => {
  const { pretend, dawai, waits, marks } = await start(), knobs = () => [...dawai.justSet().keys()], theirs = [`${filter} cutoff`];
  const undo = async () => { void dawai.ask("undo", { number: pretend.number }); await settled(); };
  const track = () => assert.deepEqual(marks().map((m) => m[1]), ["Moss"]);
  pretend.by(MOSS, cutoff(900));
  pretend.by("p1", cutoff(700));
  assert.deepEqual(knobs(), []);
  track();
  await undo();
  assert.deepEqual(knobs(), theirs);
  track();
  // Theirs waits, you set it, and then their moment comes.
  const next = pretend.number + 1;
  waits(next);
  pretend.by(MOSS, cutoff(800));
  pretend.by("p1", cutoff(600));
  waits();
  assert.deepEqual(knobs(), []);
  track();
  // What they set after yours has its mark.
  pretend.by(MOSS, cutoff(500));
  assert.deepEqual(knobs(), theirs);
});

test("a new sound marks none of its knobs: a new box, or another in its place", async () => {
  const { pretend, dawai, marks } = await start();
  pretend.by(MOSS, { set: filter, field: "is", now: "sampler" }, cutoff(900));
  pretend.by(MOSS, { make: { id: "new" as never, kind: "node", in: bass, is: "filter", name: "Low", set: { cutoff: 200 } } as never }, { set: "new" as never, field: "set.cutoff", now: 300 });
  assert.deepEqual([...dawai.justSet().keys()], []);
  assert.equal(marks().length, 1, "the track still has its mark");
});
