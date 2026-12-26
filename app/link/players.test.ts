// The list of players on a real song, and Start and Stop on its rows.
import assert from "node:assert/strict";
import { test } from "node:test";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import { peopleOf, Shapes, songOf } from "./now.ts";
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
  const act = acting(dawai, { say: () => {}, unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const rows = () => songOf(dawai.known(), [], new Map(), peopleOf(dawai.known(), new Shapes())).players.map((p) => [p.who.name, p.text, p.when, p.running]);
  return { pretend, act, rows, waits: () => songOf(dawai.known(), [], new Map(), new Map()).playerWaits };
}

test("each player has who, what and where, and one that waits to start isn't listed", async () => {
  const { rows, waits } = await start();
  assert.equal(waits(), true);
  assert.deepEqual(rows(), [
    ["You", "Hat variations on “Offbeat”, Hats", "every loop", true],
    ["Moss", "Hat variations on “Fill”, Hats", "every loop", false],
    ["Moss", "Breathing on Hats: Cutoff", "starting", true],
    ["Fern", "Ghost notes on the song", "every 4 bars", false],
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
