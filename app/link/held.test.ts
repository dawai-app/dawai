// The song this window holds: what dawai says, and the person's own requests over it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { example } from "./examples.ts";
import { Writing } from "./songs.ts";
import { Held, made, needs, renamed } from "./held.ts";
import type { Changed, Step, Whole } from "./messages.ts";
import type { Fact, Id } from "./records.ts";

/** Every record, by id, as the window shows them. */
const shows = (held: Held, ids: Iterable<string>) => Object.fromEntries([...ids].map((id) => [id, held.get(id as Id)]));
const start = () => { const held = new Held(), { song } = example<Whole>("dawai-whole"); held.whole(song); held.changes(); return { held, song }; };
const pitch = (held: Held, id = "x33") => held.is(id as Id, "note")?.pitch;
const set = (now: number, id = "x33" as Id): Step => ({ set: id, field: "pitch", now });

test("the whole song, then a change, gives the song as it is after that change", () => {
  const { held, song } = start(), { change } = example<Changed>("dawai-change");
  assert.deepEqual(shows(held, song.map((x) => x.id)), Object.fromEntries(song.map((x) => [x.id, x])));
  held.change(change);
  assert.equal(pitch(held), 45);
  assert.equal(held.get("x34"), undefined);
  assert.deepEqual(held.naming("c60", "note").map((n) => n.id), ["x61"]);
  assert.deepEqual([...held.changes().keys()].sort(), ["c60", "x33", "x34", "x61"]);
});

test("a setting changed, cleared and put back, and nothing given out is ever changed in place", () => {
  const { held } = start(), was = held.is("n21", "node")!, copy = structuredClone(was), did = (fact: Fact) => held.change({ did: [fact] });
  did({ set: "n21", field: "set.cutoff", was: 400, now: 900 });
  assert.deepEqual(held.is("n21", "node")!.set, { cutoff: 900, kind: "High" });
  did({ set: "n21", field: "set.kind", was: "High" });
  did({ set: "n21", field: "set.cutoff", was: 900 });
  assert.equal("set" in held.is("n21", "node")!, false, "as dawai writes it: no settings, no field");
  did({ set: "n21", field: "set.cutoff", now: 400 });
  did({ set: "n21", field: "set.kind", now: "High" });
  assert.deepEqual(was, copy);
  assert.equal(held.get("n21"), was, "the same again, so nothing is drawn for it");
  assert.equal(held.changes().size, 0);
});

test("a request shows at once, and its change takes its place with nothing to draw", () => {
  const { held } = start();
  held.ask(1, [set(50)]);
  assert.equal(pitch(held), 50);
  held.changes();
  held.change({ did: [{ set: "x33", field: "pitch", was: 44, now: 50 }] }, { ask: 1 });
  assert.equal(pitch(held), 50);
  assert.equal(held.changes().size, 0);
});

test("a refused request goes back to what dawai has, with everyone's changes since", () => {
  const { held } = start();
  held.ask(1, [set(50), { set: "x33", field: "vel", now: 1 }]);
  held.change({ did: [{ set: "x33", field: "vel", was: 96, now: 80 }] });
  assert.deepEqual([pitch(held), held.is("x33", "note")!.vel], [50, 1], "still shown as the person has it");
  held.drop(1);
  assert.deepEqual([pitch(held), held.is("x33", "note")!.vel], [44, 80]);
});

test("someone else removes what's being changed", () => {
  const { held } = start(), x = held.is("x33", "note")!;
  held.ask(1, [set(50)]);
  held.change({ did: [{ gone: x as never }] });
  assert.equal(held.get("x33"), undefined);
  assert.deepEqual(held.naming("c31", "note"), []);
  held.drop(1);
  assert.equal(held.get("x33"), undefined);
});

test("something new is there once: before its answer by its made-up name, after it by its own", () => {
  const { held } = start(), clip = { kind: "clip", in: "t10", name: "Reply", loop: 8, from: 0, at: 96, for: 16 } as const, names = () => held.naming("t10", "clip").map((c) => c.id).sort();
  held.ask(1, [{ make: { id: "?1", ...clip } }, { make: { id: "?2", kind: "note", in: "?1", at: 0, pitch: 46, len: 1, vel: 100 } }]);
  held.ask(2, [{ set: "?1", field: "name", now: "Again" }, { make: { id: "?3", kind: "note", in: "?1", at: 1, pitch: 40, len: 1, vel: 100 } }]);
  assert.deepEqual(names(), ["?1", "c31", "c32"]);
  assert.equal(held.is("?1", "clip")!.name, "Again");
  held.change({ did: [{ made: { id: "c60", ...clip } }, { made: { id: "x61", kind: "note", in: "c60", at: 0, pitch: 46, len: 1, vel: 100 } }] }, { ask: 1, ids: { "?1": "c60", "?2": "x61" } });
  assert.deepEqual(names(), ["c31", "c32", "c60"]);
  assert.equal(held.is("c60", "clip")!.name, "Again", "what's still asked about it stays on it");
  assert.deepEqual(held.naming("c60", "note").map((n) => n.id).sort(), ["?3", "x61"]);
  held.drop(2);
  assert.equal(held.is("c60", "clip")!.name, "Reply");
  assert.deepEqual(held.naming("c60", "note").map((n) => n.id), ["x61"]);
});

test("removing takes along what's in it and what names it, and a refusal brings all of it back", () => {
  const { held, song } = start(), before = shows(held, song.map((x) => x.id)), left = () => song.filter((x) => held.get(x.id)).length;
  held.ask(1, [{ remove: "t10" }]);
  for (const id of ["t10", "c31", "x33", "n20", "i22", "w15", "w19", "v24", "p25"] as const) assert.equal(held.get(id), undefined, id);
  assert.ok(held.get("a40") && held.get("r30") && held.get("main"));
  assert.ok(left() < song.length);
  held.drop(1);
  assert.deepEqual(shows(held, song.map((x) => x.id)), before);
  assert.equal(held.changes().size, 0);
});

test("what has moved somewhere else stays when the place it was in is removed", () => {
  const { held } = start();
  held.change({ did: [{ set: "x33", field: "in", was: "c31", now: "c60" }] });
  assert.deepEqual([held.naming("c31", "note").some((n) => n.id === "x33"), held.naming("c60", "note").some((n) => n.id === "x33")], [false, true]);
  held.ask(1, [{ remove: "c31" }]);
  assert.deepEqual([held.get("c31"), held.is("x33", "note")?.in], [undefined, "c60"]);
});

test("the same number again takes the place of what it asked: a drag shows only its newest", () => {
  const { held } = start();
  held.ask(1, [set(50)]);
  held.ask(1, [{ set: "x33", field: "vel", now: 1 }]);
  assert.deepEqual([pitch(held), held.is("x33", "note")!.vel], [44, 1]);
});

test("the whole song can come at any time, and what's the same is kept", () => {
  const { held, song } = start(), was = held.get("x33");
  held.ask(5, [set(50)]);
  held.ask(6, [set(60, "x34")]);
  held.changes();
  const next = structuredClone(song).filter((x) => x.id !== "p26").map((x) => (x.id === "x33" ? { ...x, pitch: 50 } : x)) as typeof song;
  held.whole(next, [{ ask: 5 }]);
  assert.deepEqual([pitch(held), pitch(held, "x34")], [50, 60], "one is answered in it, the other isn't yet");
  assert.deepEqual([...held.changes().keys()], ["p26"]);
  held.drop(6);
  held.whole(song);
  assert.equal(pitch(held, "x34"), 41);
  assert.deepEqual(held.get("x33"), was);
});

test("what a request needs an answer for first", () => {
  const make = (id: `?${string}`, inside: `?${string}` | Id): Step => ({ make: { id, kind: "note", in: inside, at: 0, pitch: 60, len: 1, vel: 100 } });
  assert.deepEqual([...needs([make("?2", "?1"), { set: "?2", field: "pitch", now: 3 }])], ["?1"]);
  assert.deepEqual([...needs([{ remove: "?7" }, { set: "n1", field: "set.sample", now: { id: "?8" } }, { set: "c1", field: "row", now: "?9" }])], ["?7", "?8", "?9"]);
  assert.deepEqual([...needs([{ set: "c1", field: "name", now: "?what" }])], [], "a name can be anything");
});

test("an action shows nothing before its answer, and what's asked about its new things goes by their ids after it", () => {
  const { held } = start(), clip = { kind: "clip", in: "t10", name: "Long notes", loop: 8, from: 0, at: 128, for: 32 } as const, names = () => held.naming("t10", "clip").map((c) => c.id).sort();
  held.ask(1, [{ do: "copy_clips", as: ["?1"], copies: [{ id: "c32", to: { in: "t10", at: 128 } }] }, { remove: "c31" }]);
  held.ask(2, [{ set: "?1", field: "name", now: "Again" }]);
  assert.deepEqual(names(), ["c31", "c32"], "nor do the plain steps beside it");
  held.change({ did: [{ made: { id: "c60", ...clip } }] }, { ask: 1, ids: { "?1": "c60" } });
  assert.deepEqual([names(), held.is("c60", "clip")!.name], [["c31", "c32", "c60"], "Again"]);
});

test("the made-up names in an action: those it needs, those it makes, and none in its words", () => {
  const put: Step = { do: "put_clip", as: "?2", name: "?name", loop: 4, from: 0, notes: [], curves: [{ node: "?3", setting: "depth", points: [{ at: 0, value: "?word", then: "hold" }] }], to: { in: "?1", row: "?4" } };
  const all: Step[] = [put, { do: "reorder", id: "t1", place: { after: "?5" } }, { do: "clear", tracks: ["?6", "?2"], from: 0, until: 4 }];
  assert.deepEqual([...needs(all)].sort(), ["?1", "?3", "?4", "?5", "?6"]);
  assert.deepEqual(made(all), ["?2"]);
  const fill: Step = { do: "hold_switch", as: "?7", in: "?1", is: "?is", name: "?name", switch: "?switch", with: { slice: "?with" }, from: 0, until: 4 };
  const more: Step[] = [fill, { do: "shape", in: "?2", tool: "?tool", with: { grid: "?with" }, notes: ["?8"] }, { do: "move_row", settings: [{ id: "?9", field: "?field" }], to: 40 }, { do: "remove_points", ids: ["?10"] }];
  assert.deepEqual([[...needs(more)].sort(), made(more)], [["?1", "?10", "?2", "?8", "?9"], ["?7"]]);
  const now = JSON.stringify(renamed(put, { "?1": "t7", "?2": "c1", "?3": "n8", "?4": "r9", "?name": "x1", "?word": "x2" }));
  for (const [part, is] of [['"in":"t7"', true], ['"node":"n8"', true], ['"row":"r9"', true], ['"as":"?2"', true], ['"name":"?name"', true], ['"value":"?word"', true]] as const) assert.equal(now.includes(part), is, part);
});

test("a thousand changes and requests, in any order, never leave the two apart", () => {
  let seed = 11;
  const dice = (n: number) => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return Math.floor((seed / 2 ** 32) * n); };
  const w = new Writing(), { track } = w.track("Bass", 1), clips = [0, 1, 2].map((i) => w.clip(track, `C${i}`, { at: i * 16, for: 16 }).clip);
  const held = new Held(), truth = new Map(w.song.map((x) => [x.id as string, x as unknown as Record<string, unknown>])), open: number[] = [];
  held.whole(w.song);
  for (let i = 0; i < 1000; i++) {
    const notes = [...truth.values()].filter((x) => x.kind === "note"), on = notes[dice(notes.length || 1)], does = dice(6);
    if (does === 0) { const made = { id: `x${1000 + i}`, kind: "note", in: clips[dice(3)], at: dice(64), pitch: dice(128), len: 1, vel: 100 }; truth.set(made.id, made); held.change({ did: [{ made: made as never }] }); }
    else if (does === 1 && on) { truth.delete(on.id as string); held.change({ did: [{ gone: on as never }] }); }
    else if (does === 2 && on) { const now = dice(128); truth.set(on.id as string, { ...on, pitch: now }); held.change({ did: [{ set: on.id as Id, field: "pitch", now }] }); }
    else if (does === 3) { held.ask(i, [on && dice(2) ? { set: on.id as Id, field: "pitch", now: dice(128) } : dice(2) && on ? { remove: on.id as Id } : { make: { id: `?${i}`, kind: "note", in: clips[dice(3)]!, at: 0, pitch: 1, len: 1, vel: 1 } }]); open.push(i); }
    else if (open.length) held.drop(open.splice(dice(open.length), 1)[0]!);
    if (dice(20) === 0) held.whole([...truth.values()] as never);
    if (open.length) continue;
    assert.deepEqual(Object.fromEntries(held.all("note").map((n) => [n.id, n])), Object.fromEntries([...truth].filter(([, x]) => x.kind === "note")));
    for (const c of clips) assert.deepEqual(held.naming(c, "note").map((n) => n.id as string).sort(), [...truth.values()].filter((x) => x.in === c).map((x) => x.id as string).sort());
  }
});
