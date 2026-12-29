// Older lines of History, and one person's, a page at a time.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai } from "./dawai.ts";
import { NODES, Writing } from "./songs.ts";
import type { Ask, Older } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { peopleOf, Shapes, songOf } from "./now.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));
const line = (edit: number, who = edit % 4 ? "p1" : "a2"): Older["happened"][number] => ({ change: { edit, who, date: 0, bar: 1, title: `did ${edit}`, undoes: [] } });
const upTo = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, n) => line(from + n));

/** A window on a song with `count` lines, the newest 200 of which came with it. */
async function start(count = 500, older = upTo(1, count), takes?: (all: string[]) => string[]) {
  const w = new Writing(), bass = w.track("Bass", 1);
  const pretend = new Pretend(w.song, NODES);
  pretend.people = [...pretend.people, { id: "a2", name: "Moss", person: false, is: "here" }];
  pretend.number = count;
  pretend.happened = upTo(Math.max(1, count - 199), count);
  pretend.older = { happened: older, gone: {}, beside: [] };
  if (takes) pretend.takes = takes(pretend.takes);
  const dawai = new Dawai(pretend.connect);
  await settled();
  const edits = () => dawai.known().happened.map((h) => h.change.edit);
  const asked = () => pretend.heard.flatMap((m) => (m.is === "older" ? [(({ ask: _, is: __, ...rest }) => rest)(m as Ask & { is: "older" })] : []));
  const change = (who: string) => pretend.by(who, { set: bass.track, field: "name", now: `Bass ${pretend.number}` });
  return { pretend, dawai, history: dawai.history, edits, asked, change };
}

test("two pages are joined with none twice, one at a time, and new ones still come in at the top", async () => {
  const { dawai, history, edits, asked, change } = await start();
  assert.equal(dawai.known().history.more, true);
  const both = [history.older(), history.older()];
  assert.equal(asked().length, 1, "the next is never asked for before the last has come");
  await Promise.all(both);
  await history.older();
  await history.older();
  assert.deepEqual(asked(), [{ before: 301 }, { before: 101 }], "and none once there are no more");
  assert.deepEqual(edits(), upTo(1, 500).map((h) => h.change.edit).reverse());
  change("a2");
  assert.deepEqual([edits().length, edits()[0]], [501, 501], "what was loaded stays");
});

test("an undo the window had as a line of its own goes once the line it's about has come, and a later one marks it", async () => {
  const older = upTo(1, 500);
  older[9] = { ...line(10), undone: { by: 501, who: "p1" } };
  const { pretend, dawai, history, edits } = await start(500, older);
  pretend.say({ is: "change", change: { edit: 501, who: "p1", date: 0, bar: 1, title: "undid: did 10", undoes: [10], did: [] } as never, tracks: [] });
  assert.equal(edits()[0], 501, "it doesn't know what that was about yet");
  await history.older();
  await history.older();
  const of = (n: number) => dawai.known().happened.find((h) => h.change.edit === n);
  assert.deepEqual([of(501), of(10)!.undone], [undefined, { by: 501, who: "p1" }]);
  pretend.say({ is: "change", change: { edit: 502, who: "p1", date: 0, bar: 1, title: "undid: did 20", undoes: [20], did: [] } as never, tracks: [] });
  assert.deepEqual([of(502), of(20)!.undone?.by], [undefined, 502]);
});

test("one person's lines are asked for from the newest, and only theirs are added as changes come", async () => {
  const { dawai, history, asked, change } = await start(1000);
  history.pick("a2");
  assert.deepEqual([asked(), dawai.known().history.theirs], [[{ who: "a2" }], undefined]);
  await history.older();
  const theirs = () => dawai.known().history.theirs!.lines.map((h) => h.change.edit);
  assert.deepEqual([theirs().length, theirs()[0], theirs().at(-1), dawai.known().history.theirs!.more], [200, 1000, 204, true]);
  change("p1");
  change("a2");
  assert.deepEqual(theirs().slice(0, 2), [1002, 1000]);
  await history.older();
  assert.deepEqual([asked().at(-1), theirs().length, theirs().at(-1)], [{ who: "a2", before: 204 }, 251, 4]);
  // Your undo of one of theirs marks it, and is no line in their list.
  await dawai.ask("undo", { number: 1002 });
  assert.deepEqual([theirs()[0], dawai.known().history.theirs!.lines[0]!.undone?.who], [1002, "p1"]);
  history.pick();
  assert.deepEqual([dawai.known().history.theirs, dawai.known().history.who], [undefined, undefined]);
});

test("picking another while a page is on its way waits for it, and shows the one picked last", async () => {
  const { dawai, history, asked } = await start(1000);
  history.pick("a2");
  history.pick("p1");
  assert.equal(asked().length, 1);
  for (let i = 0; i < 4; i++) await settled();
  await history.older();
  assert.deepEqual([asked().slice(0, 2), dawai.known().history.theirs!.who], [[{ who: "a2" }, { who: "p1" }], "p1"]);
});

test("Show it loads up to the line, five pages at most", async () => {
  const near = await start(2000);
  near.history.pick("a2");
  assert.equal(await near.history.reveal(900), 900);
  assert.equal(near.dawai.known().history.who, undefined, "everyone's");
  const far = await start(2000);
  assert.equal(await far.history.reveal(700), undefined);
  assert.equal(far.asked().filter((a) => a.before !== undefined).length, 5);
});

test("a list from anew drops the older pages, and a connection with nothing missed keeps them", async () => {
  const { pretend, history, edits } = await start();
  await history.older();
  pretend.whole();
  assert.equal(edits().length, 400);
  pretend.number += 1;
  pretend.whole();
  assert.equal(edits().length, 200);
});

test("a page that a list from anew overtook still reads as on its way, so the next is asked for after it", async () => {
  const { pretend, dawai, history } = await start();
  const coming = history.older();
  pretend.number += 1;
  pretend.whole();
  const loading = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).paged!.loading;
  assert.equal(loading(), "older");
  await coming;
  assert.equal(loading(), undefined);
});

test("the menu has you first, then whoever has a line or is here", async () => {
  const { dawai } = await start();
  assert.deepEqual(songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).paged!.choices.map((c) => c.name), ["You", "Moss"]);
});

test("a dawai without older lines is asked for none, and has no menu", async () => {
  const { dawai, history, asked } = await start(500, upTo(1, 500), (all) => all.filter((t) => t !== "older"));
  history.pick("a2");
  await history.older();
  assert.deepEqual([asked(), songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).paged], [[], undefined]);
});
