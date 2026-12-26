// What the window makes of measurements: which earlier one "was" comes from, and whether the song has changed since.
import assert from "node:assert/strict";
import { test } from "node:test";
import { kept, NOTHING_MEASURED, was, type Done, type MeasureState } from "../views/measured.ts";
import { measurementsOf } from "./measuring.ts";

const done = (measuring: number, what: Done["what"]): Done => ({ measuring, what, bars: { first: 1, last: 4 }, after: 0, how: "done", found: { loudness: -measuring, peak: -1, over: 0, balance: [], tracks: [] } });
const told = (state: MeasureState, of: string, ...all: Done[]) => all.reduce((s, now) => kept(s, { of, newest: 0, now }), state);

test("“was” is never from the other length or another song", () => {
  const whole = done(1, "song"), four = done(2, "4 bars"), again = done(3, "song");
  let state = told(NOTHING_MEASURED, "0 a", whole, four);
  assert.equal(was(state, whole), undefined);
  assert.equal(was(state, four), undefined);
  state = told(state, "0 a", again);
  assert.equal(was(state, again), whole);
  assert.equal(kept(state, { of: "0 a", newest: 0, now: again }), state); // the same one said again is nothing new
  // Kept to compare with: the later ones are compared with it, and only those of its length.
  state = { ...state, pinned: { song: whole } };
  state = told(state, "0 a", done(4, "song"), done(5, "4 bars"));
  assert.equal(was(state, state.latest.song!), whole);
  assert.equal(was(state, state.latest["4 bars"]!), four);
  // Another song, or dawai started again: its numbers begin anew.
  const other = done(1, "song");
  state = told(state, "1 a", other);
  assert.equal(was(state, other), undefined);
  assert.equal(state.last, other);
});

test("the song has changed since if there's a later change, also an undo, but not if an earlier one lands", () => {
  const line = (edit: number, more?: object) => ({ change: { edit }, ...more }) as never;
  const changed = (...happened: never[]) => measurementsOf({ takes: new Set(["measure"]), songs: 0, run: "a", happened })!.newest > 7; // measured after change 7
  assert.equal(changed(line(5), line(7)), false);
  assert.equal(changed(line(8), line(7)), true);
  assert.equal(changed(line(3, { undone: { by: 9 } })), true);
  assert.equal(changed(line(3, { redone: 9 })), true);
  const did = (...fields: string[]) => ({ change: { edit: 8, did: fields.map((field) => ({ set: "song", field })) } }) as never;
  assert.equal(changed(did("about")), false); // it sounds no different
  assert.equal(changed(did("about", "key")), true);
});
