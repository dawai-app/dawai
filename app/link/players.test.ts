// The list of players on a real song, and Start and Stop on its rows.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { peopleOf, rowNames, Shapes, songOf } from "./now.ts";
import { Pretend } from "./pretend.ts";
import type { Id } from "./records.ts";
import { NODES, Writing } from "./songs.ts";

const settled = () => new Promise((done) => setTimeout(done, 0));

async function start() {
  const w = new Writing(), hats = w.track("Hats", 1), filter = w.node(hats.track, "filter");
  const clip = (id: string, name: string) => w.song.push({ id: id as Id, kind: "clip", in: hats.track, name, loop: 4, from: 0, at: 0, for: 16 });
  const player = (id: string, name: string, on: string, more = {}) => w.song.push({ id: id as Id, kind: "player", name, on: on as Id, code: "", seed: 1, by: "Moss", ...more });
  clip("c900", "Offbeat"); clip("c901", "Fill");
  player("y1", "Hat variations", "c900");
  player("y2", "Hat variations", "c901");
  player("y3", "Breathing", filter, { setting: "cutoff" });
  player("y4", "Slow build", "song");
  player("y5", "Ghost notes", "song", { by: "Fern" }); // who isn't here
  const pretend = new Pretend(w.song, NODES);
  pretend.people = [{ id: "p1", name: "You", person: true }, { id: "a2", name: "Moss", person: false }];
  pretend.players = [{ player: "y1" as Id, state: "running", by: "p1" }, { player: "y2" as Id, state: "stopped" }, { player: "y3" as Id, state: "starting", by: "a2" }, { player: "y4" as Id, state: "waiting", by: "p1" }, { player: "y5" as Id, state: "stopped" }];
  const dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { ready: { vary: "VARY", repeat: "REPEAT" }, say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const rows = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).players.map((p) => [p.who.name, p.text, p.when, p.running]);
  const notes = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).players.map((p) => p.note);
  const lines = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes()), undefined, new Map(), undefined, rowNames(dawai)).players.map((p) => [p.note, p.unheard, p.still?.text, p.still?.again]);
  return { dawai, pretend, act, rows, notes, said, lines, filter, hats: hats.track, waits: () => songOf(dawai.known(), [], new Map(), new Map()).playerWaits };
}

test("each player has who, what and where, and one that waits to start isn't listed", async () => {
  const { rows, waits } = await start();
  assert.deepEqual(waits(), ["y4"]);
  assert.deepEqual(rows(), [
    ["You", "Hat variations on “Offbeat”, Hats", "every loop", true],
    ["Moss", "Hat variations on “Fill”, Hats", "Stopped", false],
    ["Moss", "Breathing on Hats: Cutoff", "starting", true],
    ["Fern", "Ghost notes on the song", "Stopped", false],
  ]);
});

test("a row's button stops one that runs and starts one that's stopped", async () => {
  const { pretend, act, rows } = await start();
  act.player("y1");
  act.player("y2");
  await settled();
  assert.deepEqual(pretend.heard.flatMap((m) => (m.is === "start" || m.is === "stop" ? [[m.is, "player" in m && m.player]] : [])), [["stop", "y1"], ["start", "y2"]]);
  assert.deepEqual(rows().slice(0, 2).map((r) => r[3]), [false, true]);
});

test("a row says why it stopped or isn't heard, and one that's stopped can be removed", async () => {
  const { pretend, act, rows, notes, said } = await start();
  pretend.say({ is: "players", players: [
    { player: "y1" as Id, state: "running", by: "p1", late: true },
    { player: "y2" as Id, state: "stopped", why: "Failed: it ran out of memory.", failed: true },
    { player: "y3" as Id, state: "running", by: "a2", late: true },
    { player: "y9" as Id, state: "running", by: "a2", name: "Fills", track: "Hats" },
    { player: "y4" as Id, state: "resting" as "stopped" },
  ] });
  await settled();
  assert.deepEqual(notes(), ["Late. The written notes played.", "Failed: it ran out of memory.", "Late. Its settings stayed where they were.", undefined, undefined]);
  // One that's on its way out can still be stopped, and a state that isn't known reads as stopped.
  assert.deepEqual(rows().slice(3), [["Moss", "Fills on Hats", "until it’s removed", true], ["Moss", "Slow build on the song", "Stopped", false]]);
  act.player("y9");
  act.removePlayer("y2");
  await settled();
  assert.ok(pretend.heard.some((m) => m.is === "stop" && "player" in m && m.player === "y9"));
  assert.ok(pretend.heard.some((m) => m.is === "edit" && m.steps.some((s) => "remove" in s && s.remove === "y2")));
  assert.deepEqual(said.map((s) => s.text), ["Removed “Hat variations”."]);
});

test("a row says what it isn't heard on and isn't moving, and Restart gives the settings back", async () => {
  const { pretend, act, lines, filter, hats } = await start();
  const set = filter as Id, field = "set.cutoff";
  pretend.say({ is: "players", players: [
    { player: "y1" as Id, state: "running", by: "p1", not_heard: [{ track: hats as Id, instead: "y4" as Id }, { set, field, instead: "y3" as Id }] },
    { player: "y3" as Id, state: "running", by: "a2", not_moving: [{ set, field, by: "p1" }] },
    { player: "y4" as Id, state: "running", by: "a2", not_moving: [{ set, field, by: "a2", held: true }, { set, field, by: "a2", held: true }] },
    { player: "y5" as Id, state: "stopped", took_back: "p1" },
  ] });
  await settled();
  assert.deepEqual(lines(), [
    [undefined, "Not heard on Hats. “Slow build”, by Moss, is newer. Not heard on Hats: Cutoff. “Breathing”, by Moss, comes first.", undefined, undefined],
    [undefined, undefined, "Not moving Hats: Cutoff. You took it back.", true],
    [undefined, undefined, "Not moving 2 settings. Moss moved them.", undefined],
    ["Stopped: you took its setting back.", undefined, undefined, undefined],
  ]);
  act.startPlayer("y3");
  await settled();
  assert.deepEqual(pretend.heard.flatMap((m) => (m.is === "start" && "player" in m ? [m.player] : [])), ["y3"]);
});

test("Add player adds it with Undo, starts it, and says why if it didn't", async () => {
  const { pretend, act, said } = await start();
  act.addPlayer("c900", "vary");
  await settled();
  const edit = pretend.heard.find((m) => m.is === "edit")!, added = pretend.heard.find((m) => m.is === "start" && "player" in m)!;
  const step = edit.is === "edit" ? edit.steps[0]! : undefined;
  assert.ok(step && "make" in step && step.make.kind === "player");
  assert.deepEqual([step.make.name, step.make.on, step.make.code, step.make.by], ["Vary the notes", "c900", "VARY", "You"]);
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.actions!.map((a) => a.name)], ["“Vary the notes” is on “Offbeat”. It takes over from Hat variations.", ["Undo"]]);
  pretend.say({ is: "players", players: [{ player: (added as { player: Id }).player, state: "stopped", why: "Didn’t start: it ran out of memory." }] });
  await settled();
  assert.equal(said.at(-1)!.text, "“Vary the notes” is on “Offbeat”, but it didn’t start: it ran out of memory.");
});

test("a row on its way out has no Restart, since it couldn't be started", async () => {
  const { pretend, lines, filter } = await start();
  pretend.say({ is: "players", players: [{ player: "y9" as Id, state: "running", by: "a2", name: "Fills", track: "Hats", not_moving: [{ set: filter as Id, field: "set.cutoff", by: "p1" }] }] });
  await settled();
  assert.deepEqual(lines(), [[undefined, undefined, "Not moving Hats: Cutoff. You took it back.", undefined]]);
});

test("Convert to notes is only for one that runs on a clip, and says what it did, with Undo", async () => {
  const { pretend, act, said, dawai } = await start();
  const on = songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).players.map((p) => p.onClip);
  assert.deepEqual(on, [true, undefined, undefined, undefined]);
  act.keepNotes("y1");
  await settled();
  assert.deepEqual(pretend.heard.flatMap((m) => (m.is === "keep_notes" ? [m.player] : [])), ["y1"]);
  assert.equal(said.at(-1)!.text, "Converted to notes in “Offbeat”. Hat variations has stopped.");
  pretend.refusal = { wrong: "It hasn’t finished a loop yet." };
  act.keepNotes("y1");
  await settled();
  assert.equal(said.at(-1)!.text, "It hasn’t finished a loop yet.");
});
