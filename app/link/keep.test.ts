// "Keep what I'm hearing" as the window asks for it, and what it says.
import assert from "node:assert/strict";
import { test } from "node:test";
import { NODES, Writing } from "./songs.ts";
import { acting } from "./act.ts";
import { noLongerClips } from "./keep.ts";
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
  assert.equal(notice!.text, "Captured the last 8 bars as bars 15–22. They replaced 3 clips.");
  assert.deepEqual([notice!.kept, notice!.actions!.map((a) => a.name)], ["7", ["Undo"]]);
});

test("the notice's last sentence is about Clips only while a clip plays from the grid, and the rest is left as it is", () => {
  const said = "Captured the last 8 bars as bars 15–22. They replaced 3 clips.";
  assert.equal(noLongerClips(`${said} You’re still hearing Clips.`), said);
  assert.equal(noLongerClips(said), said);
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
  assert.equal(says.at(-1), "Bars 15–18. No clips are replaced.");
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
    "Bars 15–22. No clips are replaced. Bass: Cutoff stays where it is, with its new automation off.",
    "Captured the last 8 bars as bars 15–22. Bass: Cutoff stays where it is, with its new automation off.",
  ]);
  const [, notice] = await says([cut, { node: energy, setting: "value" }, level]);
  assert.equal(notice, "Captured the last 8 bars as bars 15–22. 3 settings stay where they are, with their new automation off: Bass: Cutoff, Energy and Hats: Level.");
  // Two that would read the same say which box.
  const [, two] = await says([cut, { node: second, setting: "cutoff" }]);
  assert.match(two!, /: Bass: Filter cutoff and Bass: Dark cutoff\.$/);
});

test("the newest bars are offered by name, say what they cost, and are asked for by their place", async () => {
  const long = "Reply to the reply that came back from the other side";
  let ids!: { clip: Id; bass: Id };
  const { pretend, act, kept } = await start((w, bass) => (ids = { bass, clip: w.clip(bass, long, { at: 0 }).clip }));
  pretend.keeping = () => ({ keep: kept(8, { newer: 3, round: ids.clip }) });
  const first = await act.wouldKeep!({ bars: 8 });
  const name = "“Reply to the reply that came back from…”";
  assert.deepEqual(first.newest, { starts: `where ${name} does`, middle: `${name} starts in the middle of its loop.` });
  assert.match(first.says!, /Starts where “Reply to .*…” does, so the newest 3 bars are left out\.$/);

  pretend.keeping = () => ({ keep: kept(8, { from: 68, to: 100, replaces: [{ track: ids.bass, clips: 3 }] }) });
  const chosen = await act.wouldKeep!({ bars: 8, newest: first.newest });
  assert.deepEqual(pretend.heard.at(-1), { is: "would_keep", ask: 2, bars: 8, newest: true });
  assert.deepEqual(chosen, { says: `Bars 18–25. ${name} starts in the middle of its loop. Replaces 3 clips on Bass.`, jumped: false });
  await act.keep({ bars: 8, newest: first.newest });
  assert.deepEqual(pretend.heard.at(-1), { is: "keep", ask: 3, bars: 8, newest: true });

  // Opened on the newest, before their names are known: the usual ones are asked about first, which says them.
  pretend.keeping = (m) => ({ keep: "newest" in m ? kept(8, { from: 68, to: 100 }) : kept(8, { newer: 3, round: ids.clip }) });
  const opened = await act.wouldKeep!({ bars: 8, newest: true });
  assert.deepEqual(opened, { says: `Bars 18–25. ${name} starts in the middle of its loop. No clips are replaced.`, jumped: false, newest: first.newest });
});

test("Hear it asks to go back to the song, then to the bar, then to play, and leaves out what isn't needed", async () => {
  const { pretend, act, said, bass } = await start();
  const asked = () => pretend.heard.splice(0).filter((m) => m.is === "back" || m.is === "jump" || m.is === "play").map(({ ask: _, ...m }) => m);
  const playing = (is: boolean, silent?: boolean) => { pretend.playback = { ...pretend.playback, playing: is, turn: pretend.playback.turn + 1, ...(silent && { silent }) }; pretend.say({ is: "playback", playback: pretend.playback }); };
  const launched = () => pretend.say({ is: "plays", plays: (pretend.plays = [{ track: bass.track, by: "p1", at: 0, nothing: true }]) });

  asked();
  launched();
  assert.equal(await act.hearIt!(56), true);
  assert.deepEqual(asked(), [{ is: "back", all: true }, { is: "jump", at: 56 }, { is: "play" }]);

  // It plays by now, and every track follows the song: only the jump. With the sound off, Play turns it on.
  pretend.say({ is: "plays", plays: (pretend.plays = []) });
  await act.hearIt!(56);
  assert.deepEqual(asked(), [{ is: "jump", at: 56 }]);
  playing(true, true);
  await act.hearIt!(56);
  assert.deepEqual(asked(), [{ is: "jump", at: 56 }, { is: "play" }]);

  // Refused, it stops there and says so.
  launched();
  playing(false);
  pretend.refusal = { wrong: "Not now" };
  assert.equal(await act.hearIt!(56), undefined);
  assert.deepEqual([asked(), said.at(-1)!.text], [[{ is: "back", all: true }], "“Back to Song” wasn’t done. Not now."]);
});

test("after Undo the notice has Start for the players that are back", async () => {
  const { pretend, act, said, kept, bass } = await start();
  const one = { id: "y1" as Id, track: bass.track }, two = { id: "y2" as Id, track: bass.track };
  for (const players of [[one], [one, two]]) {
    pretend.keeping = () => ({ number: 7, keep: kept(8, { players }) });
    await act.keep();
    said.at(-1)!.actions![0]!.onPress();
    await settled();
    const [button] = said.at(-1)!.actions!;
    assert.deepEqual([button!.name, button!.label], players.length === 1 ? ["Start", "Start A player on Bass"] : ["Start them", undefined]);
    pretend.heard.splice(0);
    button!.onPress();
    await settled();
    assert.deepEqual(pretend.heard.map((m) => m.is === "start" && "player" in m && m.player), players.map((p) => p.id));
  }
});
