// Which tracks the stems form says will get a file.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai } from "./dawai.ts";
import { ExportFolder, stemsOf } from "./exports.ts";
import { Pretend } from "./pretend.ts";
import { NODES } from "./songs.ts";
import { example } from "./examples.ts";
import type { Whole } from "./messages.ts";

test("a muted, silent or unconnected track gets no file, and one that goes to another track is in that one's", () => {
  const track = (id: string, name: string, more: object = {}) => ({ id, name, placed: [{}], ...more });
  const tracks = [track("t1", "Drums"), track("t2", "Hats", { muted: true }), track("t3", "Perc"), track("t4", "Room", { placed: [] }), track("t5", "Empty", { placed: [] }), track("t6", "Loose"), track("t7", "Claps", { muted: true })];
  const nodes: Record<string, { in: string }> = { n1: { in: "t1" }, n2: { in: "n1" }, n3: { in: "t3" } };
  const cables = [["n2", "main"], ["t2", "main", "after"], ["n3", "t4"], ["t4", "main"], ["t5", "main"], ["n1", "n2"], ["t7", "main", "before"]].map(([from, to, tap]) => ({ from, to, tap }));
  const song = { all: () => cables, is: (id: string, kind: string) => (kind === "node" ? nodes[id] : tracks.find((t) => t.id === id)) };
  assert.deepEqual(stemsOf({ song, known: () => ({ music: { tracks } }) } as unknown as Parameters<typeof stemsOf>[0]), {
    files: 3, // Drums, Room with what Perc sends it, and Claps, which is taken before its mute
    without: [{ name: "Hats", why: "muted" }, { name: "Perc", why: "in", into: ["Room"] }, { name: "Empty", why: "silent" }, { name: "Loose", why: "nowhere" }],
  });
});

test("the folder chosen for exports is kept until an export fails in it or dawai starts again", async () => {
  let known = { started: "s1", exports: [] as object[] }, look = () => {}, folders = 0;
  const dawai = { known: () => known, watch: (f: () => void) => { look = f; return () => {}; } } as unknown as ConstructorParameters<typeof ExportFolder>[0];
  const into = new ExportFolder(dawai, async () => ({ folder: ++folders, name: "Bounces" }));
  into.attend();
  const ended = (id: number, how: string) => { known = { ...known, exports: [{ export: id, how }] }; look(); };
  await into.choose();
  into.sent(1, 1);
  ended(1, "done");
  assert.equal(into.state().chosen?.folder, 1);
  // One that failed in a folder that isn't chosen any more leaves the new one alone.
  await into.choose();
  into.sent(2, 1);
  ended(2, "failed");
  assert.equal(into.state().chosen?.folder, 2);
  into.sent(3, 2);
  ended(3, "failed");
  assert.equal(into.state().chosen, undefined);
  // Also when it had failed before the answer to it was read.
  await into.choose();
  ended(4, "failed");
  into.sent(4, 3);
  assert.equal(into.state().chosen, undefined);
  await into.choose();
  known = { started: "s2", exports: [] };
  look();
  assert.equal(into.state().chosen, undefined);
});

test("a cancelled or refused dialog keeps the folder from before", async () => {
  let got: object = { folder: 1, name: "Bounces" };
  const dawai = { known: () => ({ started: "s1", exports: [] }), watch: () => () => {} } as unknown as ConstructorParameters<typeof ExportFolder>[0];
  const into = new ExportFolder(dawai, async () => got);
  await into.choose();
  for (const next of [{}, { wrong: "That's not a folder for exports" }]) {
    got = next;
    await into.choose();
    assert.deepEqual(into.state(), { picking: false, chosen: { folder: 1, name: "Bounces" } });
  }
});

test("the chosen folder is kept when another song is opened, and not when dawai starts again", async () => {
  const p = new Pretend(example<Whole>("dawai-whole").song, NODES), dawai = new Dawai(p.connect);
  const into = new ExportFolder(dawai, async () => ({ folder: 1, name: "Bounces" }));
  into.attend();
  const until = async (is: () => boolean) => { while (!is()) await new Promise((r) => setTimeout(r)); };
  await until(() => dawai.known().state === "on");
  await into.choose();
  const run = dawai.known().run;
  p.opens("Night");
  await until(() => dawai.known().state === "on" && dawai.known().run !== run);
  assert.equal(into.state().chosen?.name, "Bounces");
  dawai.close();
});
