// "Move it to…" and "New track with Room": the one edit each asks for, and what's said when someone else was quicker.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { sending, SOUNDS, NODES } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

async function start() {
  // Bass goes to Master and to Room.
  const s = sending(), pretend = Object.assign(new Pretend(s.song, NODES), { sounds: SOUNDS }), dawai = new Dawai(pretend.connect);
  await settled();
  const said: Said[] = [];
  const act = acting(dawai, { say: (m) => said.push(m), unsay: () => {}, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const steps = () => pretend.heard.flatMap((m) => (m.is !== "hello" && (m as Ask).is === "edit" ? [(m as Extract<Ask, { is: "edit" }>).steps] : []));
  const goes = dawai.known().music!.tracks.find((t) => t.id === s.bass)!.goes!, to = (id: string) => goes.find((g) => g.to === id)!.id;
  return { s, pretend, act, said, steps, master: to("main"), toRoom: to(s.room) };
}

test("a move is one edit: the cable to Master goes elsewhere, and a send that was there ends", async () => {
  const { s, pretend, act, said, steps, master, toRoom } = await start(), there = (to: string) => ({ set: master, field: "to", now: to });
  const check = (to: string) => [{ do: "send", from: s.bass, to, as: "?check" }, { remove: "?check" }];
  pretend.acts = { did: [], ids: { "?track": "t900" } };
  assert.deepEqual(await act.moveOn(s.bass, "new"), { to: "t900" });
  pretend.acts = { did: [] };
  await act.moveOn(s.bass, s.echo);
  pretend.acts = { did: [] };
  await act.moveOn(s.bass, s.room);
  assert.deepEqual(steps(), [
    [{ do: "add_track", as: "?track" }, there("?track")],
    [...check(s.echo), there(s.echo)],
    [{ remove: toRoom }, ...check(s.room), there(s.room)],
  ]);
  assert.equal(said.at(-1)!.text, "Bass now goes to Room, not straight to Master.");
  assert.deepEqual(said.at(-1)!.actions!.map((a) => a.name), ["Undo"]);
});

test("a track that someone has just taken off Master isn't moved, and it says who", async () => {
  const { s, pretend, act, said, master } = await start();
  pretend.holding = true;
  const moved = act.moveOn(s.bass, s.echo);
  pretend.by("a2", { remove: master as never });
  pretend.holding = false;
  pretend.refusal = { wrong: `there's nothing called ${master}`, why: "not_there" };
  pretend.answer();
  assert.deepEqual(await moved, { refused: "other", text: "Moss just took Bass off Master, so it wasn’t moved." });
  assert.equal(said.length, 0);
});

test("a new track with Room has it with all of the sound through it, in the same edit as the send", async () => {
  const { s, pretend, act, steps } = await start();
  pretend.acts = { did: [], ids: { "?track": "t900" } };
  assert.deepEqual(await act.sendOn(s.bass, "new", -12, "room"), { to: "t900" });
  assert.deepEqual(steps(), [[
    { do: "add_track", as: "?track", name: "Room" }, { do: "add_node", as: "?effect", is: "room", in: "?track" },
    { set: "?effect", field: "set.mix", now: 100 }, { do: "send", from: s.bass, to: "?track", level: -12 },
  ]]);
});
