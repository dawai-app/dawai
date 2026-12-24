// What holds a tab's things while it's away, and drawing that can go wrong. No browser needed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import { apart } from "../views/apart.ts";
import { Keeping } from "../views/kept.ts";
import type { Clip, Song, Track } from "../views/model.ts";
import { listed } from "../views/slot.ts";

/** As much of a canvas as keeps a state: everything that's set, and `save` and `restore`. */
function canvas() {
  let now = { miterLimit: 10, globalAlpha: 1, clip: "all" };
  const under: (typeof now)[] = [];
  return {
    get miterLimit() { return now.miterLimit; }, set miterLimit(to) { now.miterLimit = to; },
    get globalAlpha() { return now.globalAlpha; }, set globalAlpha(to) { now.globalAlpha = to; },
    clip() { now.clip = "a corner"; }, save() { under.push({ ...now }); }, restore() { now = under.pop() ?? now; }, beginPath() {},
    seen: () => ({ ...now, saves: under.length }),
  };
}

test("a drawing leaves the canvas as it was, however it ends", () => {
  const reported: unknown[] = [];
  (globalThis as { reportError?: unknown }).reportError = (e: unknown) => reported.push(e);
  const usual = { miterLimit: 10, globalAlpha: 1, clip: "all", saves: 0 }, who = {};
  const spoil = (c: ReturnType<typeof canvas>, saves: number) => { for (let i = 0; i < saves; i++) c.save(); c.clip(); c.globalAlpha = 0.1; };
  const run = (draw: (c: ReturnType<typeof canvas>) => void, by = who) => { const c = canvas(), worked = apart(c as unknown as CanvasRenderingContext2D, by, () => draw(c)); assert.deepEqual(c.seen(), usual); return worked; };
  for (const saves of [0, 1, 7]) {
    assert.equal(run((c) => spoil(c, saves)), true);
    assert.equal(run((c) => { spoil(c, saves); throw new Error("halfway"); }), false);
  }
  assert.equal(run((c) => { c.globalAlpha = 0.1; c.restore(); c.restore(); }), true, "one `restore` too many");
  assert.equal(reported.length, 3, "once each time it goes wrong after it went well");
  for (let i = 0; i < 60; i++) run(() => { throw new Error("again"); });
  assert.equal(reported.length, 4, "and not on every frame");
});

const song = (bars: number, time = new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }])) => ({ bars, time }) as Song;
const clip = (name: string, beats = 16, more: Partial<Clip> = {}): Clip => ({ name, beats, notes: [], ...more });
const track = (id: string, ...clips: Clip[]) => ({ id, clips }) as unknown as Track;

test("what a tab keeps is there when it's back, for each track by itself", () => {
  const keeping = new Keeping();
  let told = 0;
  const stop = keeping.of("sound", "bass").watch(() => told++);
  assert.equal(keeping.of("sound", "bass").get("zoom", 1), 1);
  keeping.of("sound", "bass").put("zoom", 2);
  assert.equal(told, 0, "nothing is drawn again while it moves");
  keeping.of("sound", "bass").set("box", "filter");
  assert.equal(told, 1);
  stop();
  assert.deepEqual([keeping.of("sound", "bass").get("zoom", 1), keeping.of("sound", "bass").get("box", "")], [2, "filter"]);
  assert.deepEqual([keeping.of("sound", "lead").get("zoom", 1), keeping.of("notes", "bass").get("zoom", 1)], [1, 1]);
});

test("where a clip's beats are: always the same one for a clip, whatever is edited", () => {
  const keeping = new Keeping(), first = clip("Answer"), line = keeping.clip(song(8), track("bass", first), first);
  line.wide = 800;
  line.show(4, 8);
  const edited = { ...first, name: "Reply", notes: [{ at: 0, long: 1, pitch: 40, loud: 1 }] };
  assert.equal(keeping.clip(song(8), track("bass", edited), edited), line, "the same place in the grid");
  assert.notEqual(keeping.clip(song(8), track("lead", edited), edited), line, "another track");
  const longer = clip("Answer", 32);
  assert.equal(keeping.clip(song(8), track("bass", longer), longer), line, "it keeps its zoom");
  const other = keeping.clip(song(8), track("keys", longer), longer);
  assert.deepEqual([other.view, other.wide], [[0, 32], 800], "as wide as the last from the start");
  const odd = clip("Answer", 16, { bar: { length: 3.5, beat: 0.5 } });
  assert.equal(keeping.clip(song(8), track("odd", odd), odd).bars()[1]!.at, 3.5);
  const sevens = song(8, new TimeMap([{ at: 0, top: 7, bottom: 8 }, { at: 3360 * 4, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]));
  assert.equal(keeping.clip(sevens, track("sevens", first), first).bars()[1]!.at, 3.5, "without bars of its own it has the song's first");
});

test("the song's bars round the playhead: 16 at a time, and a tab can look elsewhere until the next 16", () => {
  const keeping = new Keeping(), made = song(80), near = keeping.near(made, 70);
  assert.deepEqual(near.view, [64, 128]);
  near.show(0, 16);
  keeping.step(made, 100);
  assert.deepEqual(near.view, [0, 16]);
  keeping.step(made, 128);
  assert.deepEqual(near.view, [128, 192]);
  assert.equal(keeping.near(made, 128), near);
  assert.notEqual(keeping.near(song(80), 128), near, "its bars may have changed");
});

test("files are known by their names, and come in the order they ask for", () => {
  assert.deepEqual(listed({ "./tabs/zebra.tsx": { order: 1 }, "./tabs/b.tsx": { order: 2 }, "./tabs/a.ts": { order: 2 } }).map((x) => x.id), ["zebra", "a", "b"]);
});
