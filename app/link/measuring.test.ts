// What the window makes of measurements: which earlier one "was" comes from, and whether the song has changed since.
import assert from "node:assert/strict";
import { test } from "node:test";
import { kept, NOTHING_MEASURED, was, type Done, type MeasureState } from "../views/measured.ts";
import { measurementsOf, pushSays } from "./measuring.ts";
import type { FoundPush } from "./messages.ts";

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

test("what setting Push did is never rounded to look like the aim", () => {
  const says = (found: FoundPush, isNew = true) => pushSays({ measuring: 1, bars: { first: 1, last: 8 }, after: 0, what: "push", aim: -9, how: "found", found }, isNew);
  assert.equal(says({ push: -2, loudness: -9.06, reached: true }), "Push is −2 dB now. The song reaches −9.1 LUFS.");
  assert.equal(says({ push: 0, loudness: -9, reached: true }, false), "Push is right as it is. The song reaches −9.0 LUFS.");
  assert.equal(says({ push: -12, loudness: -7.5, reached: false, end: "down" }), "With Push all the way down, the song is still at −7.5 LUFS, not −9.");
  assert.equal(says({ push: 3.1, loudness: -8.8, reached: false }), "Push is +3.1 dB now. The nearest to −9 that was found is −8.8 LUFS.");
  assert.equal(says({ push: 24, loudness: -9.04, reached: false, end: "up" }), "With Push all the way up, the song reaches −9.04 LUFS, not −9.");
});

test("the whole song's number has a time only if this window saw it come", () => {
  let state = told(NOTHING_MEASURED, "0 a", done(1, "song"));
  assert.equal(state.songAt, undefined, "it was there before");
  state = told(state, "0 a", done(2, "song"));
  assert.equal(state.songAt?.measuring, 2);
  state = told(state, "0 a", done(3, "4 bars"));
  assert.equal(state.songAt?.measuring, 2);
});
