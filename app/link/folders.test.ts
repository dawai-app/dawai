// The folders of sounds, against a program that stands in for dawai: what's asked, one at a time, and what a sound that's added
// becomes.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai, type Clock } from "./dawai.ts";
import { Folders } from "./folders.ts";
import { example } from "./examples.ts";
import type { AskOfFolders, SoundInFolder, Whole } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES } from "./songs.ts";
import type { FromFolder } from "../views/model.ts";

const turn = () => new Promise<void>((r) => setImmediate(r));
const settled = async () => { for (let i = 0; i < 20; i++) await turn(); };

const sounds = (n: number, folder = 1): SoundInFolder[] => Array.from({ length: n }, (_, i) => ({ sound: i + 1, folder, name: `Take ${i + 1}.wav` }));

async function start(inFolders = sounds(3)) {
  const later = new Set<() => void>(), clock: Clock = { now: () => 0, later: (run) => { later.add(run); return () => { later.delete(run); }; } };
  const pretend = new Pretend(example<Whole>("dawai-whole").song, NODES), dawai = new Dawai(pretend.connect, clock);
  pretend.inFolders = inFolders;
  pretend.picked = [{ folder: 1, name: "Loops", how: "read", sounds: inFolders.length }, { folder: 2, name: "Later", how: "not_read" }];
  await settled();
  const landed: [FromFolder, string | undefined, boolean | undefined][] = [], said: string[] = [];
  const folders = new Folders(dawai, clock, { land: (what, to, instead) => { landed.push([what, to, instead]); return Promise.resolve({ id: "a9" }); }, say: (_, text) => said.push(text) });
  folders.use();
  await settled();
  later.clear();
  const passes = async () => { const all = [...later]; later.clear(); all.forEach((run) => run()); await settled(); };
  const of = <A extends "sounds" | "rows">(is: A) => () => pretend.heardOfFolders.filter((m): m is Extract<AskOfFolders, { is: A }> => m.is === is);
  return { pretend, folders, passes, asked: of("sounds"), rows: of("rows"), landed, said };
}

test("a search is sent once the one before is answered, and then only for what stands there by now", async () => {
  const { folders, asked } = await start();
  for (const text of ["t", "ta", "tak", "take 2"]) folders.show({ for: text });
  await settled();
  assert.deepEqual(asked().map((m) => m.for), ["t", "take 2"]);
  assert.deepEqual(folders.state().found?.sounds.map((s) => s.sound), [2]);
});

test("a search's next sounds are asked for when the end is reached, 200 at a time, and all again when a folder changes", async () => {
  const { pretend, folders, asked } = await start(sounds(450));
  folders.show({ for: "take" });
  await settled();
  assert.equal(folders.state().found?.sounds.length, 200);
  folders.more();
  folders.more(); // twice as it scrolls
  await settled();
  assert.deepEqual(asked().map((m) => m.from), [undefined, 200]);
  assert.equal(folders.state().found?.sounds.length, 400);
  pretend.inFolders = sounds(500);
  pretend.picks([{ folder: 1, name: "Loops", how: "read", sounds: 500 }]);
  await settled();
  assert.deepEqual(asked().slice(2).map((m) => m.from), [undefined, 200]);
  assert.equal(folders.state().found?.sounds.length, 400);
  assert.equal(folders.state().found?.all, 500);
});

const top = '[1]', kicks = '[1,"Kicks"]';
const inKicks = (n: number): SoundInFolder[] => sounds(n).map((s) => ({ ...s, in: { id: 7, name: "Kicks" } }));

test("only the first page of an open folder and the pages in sight are asked for, and again after news", async () => {
  const { pretend, folders, rows } = await start(inKicks(1000));
  folders.show({ open: [top, kicks], pages: [[kicks, 3]] });
  await settled();
  // The picked folder first: the one in it is found by its name there.
  assert.deepEqual(rows().map((m) => [m.folder, m.in, m.from]), [[1, undefined, undefined], [1, 7, undefined], [1, 7, 600]]);
  const node = folders.state().tree.get(kicks)!;
  assert.equal(node.all, 1000);
  assert.deepEqual([node.rows[0], node.rows[250], node.rows[600]].map((r) => r && "sound" in r && r.sound), [1, undefined, 601]);
  pretend.inFolders = inKicks(1001);
  pretend.picks([{ folder: 1, name: "Loops", how: "read", sounds: 1001 }]);
  await settled();
  assert.deepEqual(rows().slice(3).map((m) => m.from), [undefined, undefined, 600]);
  assert.equal(folders.state().tree.get(kicks)!.all, 1001);
  // Folded, what was in it is let go.
  folders.show({ open: [top], pages: [] });
  await settled();
  assert.deepEqual([...folders.state().tree.keys()], [top]);
});

test("a folder that stands open is read when it wasn't since dawai started, once", async () => {
  const { pretend, folders } = await start();
  const opens = () => pretend.heardOfFolders.flatMap((m) => (m.is === "open_folder" ? [m.folder] : []));
  folders.show({ open: ['[2]'], pages: [] });
  await settled();
  folders.show({ open: ['[2]'], pages: [['[2]', 0]] });
  await settled();
  assert.deepEqual(opens(), [2]);
  assert.equal(folders.state().list?.[1]?.how, "read");
});

test("what's on the screen is said again once a folder is read, since dawai has forgotten how long its sounds are", async () => {
  const { pretend, folders, passes } = await start();
  const screens = () => pretend.heardOfFolders.flatMap((m) => (m.is === "on_screen" ? [m.sounds] : []));
  folders.screen([1, 2]);
  folders.screen([1, 2]);
  assert.deepEqual(screens(), [[1, 2]]);
  pretend.picks([{ folder: 1, name: "Loops", how: "reading", so_far: 1 }]);
  await settled();
  assert.equal(screens().length, 1);
  pretend.picks([{ folder: 1, name: "Loops", how: "read", sounds: 3 }]);
  await settled();
  assert.deepEqual(screens(), [[1, 2], [1, 2]]);
  // Read again so fast that dawai may have said nothing of it.
  folders.lookAgain(1);
  await settled();
  const before = screens().length;
  await passes();
  assert.ok(screens().length > before);
});

test("a sound from a folder is brought in and then added, one at a time, and Add on a free track puts it there", async () => {
  const { pretend, folders, landed } = await start();
  const both = [folders.add(1, "Take 1.wav", "a1"), folders.add(2, "Take 2.wav", "a2", true)];
  assert.deepEqual([...folders.state().coming.values()].map((c) => c.waits), [true, true]);
  assert.deepEqual(await Promise.all(both), [{ id: "a9" }, { id: "a9" }]);
  assert.deepEqual(landed, [[{ file: "1.wav", name: "Take 1", same: undefined }, "a1", undefined], [{ file: "2.wav", name: "Take 2", same: undefined }, "a2", true]]);
  assert.deepEqual(pretend.broughtSounds.map((h) => h.sound), [1, 2]);
  assert.equal(folders.state().coming.size, 0);
});

test("why a sound didn't come in stays with it, and one that's cancelled isn't added", async () => {
  const { pretend, folders, landed } = await start();
  pretend.aboutFile = { is: "no", version: 1, why: "gone", wrong: "That sound isn't there now", fix: "Look again" };
  await folders.add(1, "Take 1.wav");
  assert.equal(folders.state().coming.get(1)?.wrong, "That sound isn’t there now. Look again. Nothing was added.");
  folders.close(1);
  assert.equal(folders.state().coming.size, 0);
  pretend.aboutFile = undefined;
  pretend.keepsFiles = true;
  const coming = folders.add(2, "Take 2.wav");
  await settled();
  folders.close(2);
  await coming;
  assert.deepEqual(landed, []);
  assert.equal(folders.state().coming.size, 0);
});
