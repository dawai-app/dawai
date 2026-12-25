// A sound file on its way into dawai: in pieces, cancelled, refused, and one after another.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Dawai, type Clock } from "./dawai.ts";
import type { Bringing, FileHere } from "./bring.ts";
import { example } from "./examples.ts";
import { PIECE, type NoFile, type Whole } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES } from "./songs.ts";

const turn = () => new Promise<void>((r) => setImmediate(r));
const settled = async () => { for (let i = 0; i < 20; i++) await turn(); };

async function start() {
  const later = new Set<() => void>(), clock: Clock = { now: () => 0, later: (run) => { later.add(run); return () => { later.delete(run); }; } };
  const pretend = new Pretend(example<Whole>("dawai-whole").song, NODES), dawai = new Dawai(pretend.connect, clock);
  await settled();
  later.clear();
  const passes = async () => { const all = [...later]; later.clear(); all.forEach((run) => run()); await settled(); };
  return { pretend, dawai, passes, bring: (file: FileHere, how?: Bringing) => dawai.bring(file, how) };
}
const bytes = Uint8Array.from({ length: 2 * PIECE + 5 }, (_, i) => (i * 7) % 251), file = new File([bytes], "break 120bpm.wav");

test("all of a file comes over in pieces, and it's held until it's done with", async () => {
  const { pretend, bring } = await start(), far: number[] = [];
  const brought = await bring(file, { far: (part) => far.push(part) });
  assert.ok(brought.is === "read");
  assert.deepEqual([brought.file, brought.name], ["pretend.wav", "break 120bpm"]);
  const [its] = pretend.files;
  assert.deepEqual(its!.hello, { is: "hello", version: 1, secret: "secret", window: "w1", file: { name: "break 120bpm.wav", bytes: bytes.length } });
  assert.deepEqual(its!.pieces.map((p) => p.byteLength), [PIECE, PIECE, 5]);
  assert.ok(Buffer.concat(its!.pieces.map((p) => Buffer.from(p))).equals(Buffer.from(bytes)));
  assert.deepEqual([far.length, far.at(-1), its!.open], [3, 1, true]);
  brought.done();
  assert.equal(its!.open, false);
});

test("cancelled, its connection closes at once and nothing more is sent", async () => {
  const { pretend, bring } = await start(), stop = new AbortController();
  const brought = await bring(file, { signal: stop.signal, far: () => stop.abort() });
  assert.ok(brought.is === "no" && brought.why === "cancelled");
  await settled();
  assert.deepEqual([pretend.files[0]!.open, pretend.files[0]!.pieces.length], [false, 1]);
  const never = await bring(file, { signal: stop.signal });
  assert.deepEqual([never.is, pretend.files.length], ["no", 1], "also before it began");
});

test("it says why a file can't come, whoever finds out", async () => {
  const { pretend, bring } = await start(), no = example<NoFile>("dawai-no-file");
  pretend.aboutFile = no;
  assert.deepEqual(await bring(file), { is: "no", why: no.why, wrong: no.wrong, fix: no.fix });
  const folder: FileHere = { name: "Drums", size: 96, slice: () => ({ arrayBuffer: () => Promise.reject(new Error("it's a folder")) }) };
  const brought = await bring(folder);
  assert.ok(brought.is === "no" && brought.why === "unreadable" && brought.wrong.startsWith("Drums "));
  pretend.down = true;
  const cut = await bring(file);
  assert.ok(cut.is === "no" && cut.why === "stopped");
  assert.ok(pretend.files.every((f) => !f.open));
});

test("the next waits for the last to be done with", async () => {
  const { pretend, passes, bring } = await start(), first = await bring(file);
  let second: string | undefined;
  void bring(file).then((b) => { second = b.is; });
  await settled();
  await passes();
  assert.equal(second, undefined);
  assert.ok(first.is === "read");
  first.done();
  await passes();
  assert.deepEqual([second, pretend.files.length], ["read", 4]);
});
