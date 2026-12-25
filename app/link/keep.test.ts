// "Keep what I'm hearing" as the window asks for it, and what it says.
import assert from "node:assert/strict";
import { test } from "node:test";
import { NODES, Writing } from "./songs.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { Pretend } from "./pretend.ts";
import type { Ask, Kept } from "./messages.ts";
import type { Id } from "./records.ts";
import type { Said } from "../views/model.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start(more?: (w: Writing, bass: Id) => void) {
  const w = new Writing(), bass = w.track("Bass", 1);
  more?.(w, bass.track);
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const kept = (bars: number, more: Partial<Kept> = {}): Kept => ({ moment: 40, bars, from: 56, to: 56 + bars * 4, replaces: [], ...more });
  return { pretend, act, said, kept, bass };
}

test("a press keeps 8 bars, says what was replaced, and Change and Undo are there", async () => {
  const { pretend, act, said, kept, bass } = await start();
  pretend.keeping = () => ({ number: 7, keep: kept(8, { replaces: [{ track: bass.track, clips: 3 }] }) });
  assert.equal(await act.keep(), undefined);
  assert.deepEqual(pretend.heard.at(-1), { is: "keep", ask: 1, bars: 8 });
  const [notice] = said;
  assert.equal(notice!.text, "Kept the last 8 bars as bars 15–22. They replaced 3 clips.");
  assert.deepEqual([notice!.kept, notice!.actions!.map((a) => a.name)], ["7", ["Undo"]]);
});

test("after a jump the press says where it was, and the box sends that moment", async () => {
  const { pretend, act, said, kept } = await start();
  pretend.refusal = { wrong: "The song jumped", needs_place: true, moment: 214.5 };
  assert.deepEqual(await act.keep(), { place: 8, moment: 214.5 });
  assert.deepEqual(said, []);
  pretend.keeping = () => ({ number: 8, keep: kept(4) });
  await act.keep({ bars: 4, from: 3, moment: 214.5 });
  assert.deepEqual(pretend.heard.at(-1), { is: "keep", ask: 2, bars: 4, at: 8, moment: 214.5 });
});

test("while one question has no answer only the newest typed waits, and its answer is the last word", async () => {
  const { pretend, act, kept } = await start();
  pretend.keeping = (m: Ask) => ({ keep: kept((m as { bars: number }).bars) });
  pretend.holding = true;
  const all = [1, 16, 4].map((bars) => Promise.resolve(act.wouldKeep!({ bars })));
  pretend.answer();
  await settled();
  pretend.answer();
  const says = (await Promise.all(all)).map((w) => w.says);
  // 16 was never sent: 4 took its place. The box takes only what the last call gives.
  assert.deepEqual(pretend.heard.flatMap((m) => (m.is === "would_keep" ? [m.bars] : [])), [1, 4]);
  assert.equal(says.at(-1), "Bars 15–18. Nothing is there now.");
});

test("the box and the notice name the settings that stay where they are", async () => {
  let ids!: Record<"filter" | "second" | "energy" | "hats", Id>;
  const { pretend, act, said, kept } = await start((w, bass) => {
    ids = { filter: w.node(bass, "filter"), second: w.node(bass, "filter", { name: "Dark" }), energy: w.node("song" as Id, "macro", { name: "Energy" }), hats: w.track("Hats", 2).level };
  });
  const { filter, second, energy, hats } = ids;
  const cut = { node: filter, setting: "cutoff" }, level = { node: hats, setting: "level" };
  const says = async (still: Kept["still"]) => {
    pretend.keeping = () => ({ number: 7, keep: kept(8, { still }) });
    const box = (await act.wouldKeep!({ bars: 8 })).says!;
    await act.keep();
    return [box, said.at(-1)!.text];
  };
  assert.deepEqual(await says([cut]), [
    "Bars 15–22. Nothing is there now. Bass: Cutoff stays where it is, with its new automation off.",
    "Kept the last 8 bars as bars 15–22. Bass: Cutoff stays where it is, with its new automation off.",
  ]);
  const [, notice] = await says([cut, { node: energy, setting: "value" }, level]);
  assert.equal(notice, "Kept the last 8 bars as bars 15–22. 3 settings stay where they are, with their new automation off: Bass: Cutoff, Energy and Hats: Level.");
  // Two that would read the same say which box.
  const [, two] = await says([cut, { node: second, setting: "cutoff" }]);
  assert.match(two!, /: Bass: Filter cutoff and Bass: Dark cutoff\.$/);
});
