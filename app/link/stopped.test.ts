// What the notice says after "Stop agents". The words are plan/look.md's.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap } from "../time/map.ts";
import type { Stopped, Waiting } from "./messages.ts";
import { stoppedSays } from "./stopped.ts";

const NOTHING: Stopped = { cancelled: 0, ramps: 0, players: 0, song: false, stays: [] };
type Known = Parameters<typeof stoppedSays>[1];
const music = { time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) } as unknown as NonNullable<Known["music"]>;
const waits = (number: number, title: string, more: Partial<Waiting> = {}): Waiting => ({ number, who: "a2", title, tracks: [], cue: false, asked: "bar", held: false, needs: [], loading: [], ...more });
/** While it plays, with bars 17–20 looping, turned on by `by`. */
const known = (by?: string, playing = true, waiting: Waiting[] = []): Known => ({
  music, waiting, people: [{ id: "p1", name: "Anna", person: true }, { id: "a2", name: "Moss", person: false }],
  playback: { playing, turn: 1, place: { at: 0, running: 0 }, unheard: false },
  loop: by ? { now: { from: 64, to: 80, on: true, by: "p1", switched_by: by } } : {},
});

test("it counts what ended, leaves out what there was none of, and says what goes on", () => {
  const says = (more: Partial<Stopped>, k = known()) => stoppedSays({ ...NOTHING, ...more }, k);
  assert.equal(says({ players: 2, ramps: 1, cancelled: 3 }), "Stopped 2 players and 1 ramp, and cancelled 3 changes. Clips keep playing.");
  assert.equal(says({ ramps: 1 }), "Stopped 1 ramp. Clips keep playing.");
  assert.equal(says({ cancelled: 1 }, known(undefined, false)), "Cancelled 1 change.");
  assert.equal(says({ players: 1, cancelled: 2 }, known("a2")), "Stopped 1 player and cancelled 2 changes. Clips keep playing, and bars 17–20 keep looping.");
  // A person's own loop isn't news to them.
  assert.equal(says({ cancelled: 1 }, known("p1")), "Cancelled 1 change. Clips keep playing.");
  assert.equal(says({}), "Agents had nothing running.");
});

test("a song that played with the sound off stops, and then no clips keep playing", () => {
  const says = (more: Partial<Stopped>, k: Known) => stoppedSays({ ...NOTHING, song: true, ...more }, k);
  assert.equal(says({ players: 2, ramps: 1, cancelled: 3 }, known(undefined, false)), "Stopped 2 players and 1 ramp, and cancelled 3 changes. Stopped the song too. It was playing with the sound off.");
  assert.equal(says({}, known(undefined, false)), "Stopped the song. It was playing with the sound off.");
  assert.equal(says({}, known("a2", false)), "Stopped the song. It was playing with the sound off. Bars 17–20 still loop.");
});

test("each change that stays is named, with when it will be heard", () => {
  const all = [waits(412, "add Rain chords", { lands: { at: 16, running: 16 } }), waits(413, "open the filter", { held: true, loading: ["rain.wav"] }), waits(500, "another's", {})];
  const says = (stays: number[], k = known(undefined, false, all)) => stoppedSays({ ...NOTHING, cancelled: 2, stays }, k);
  assert.equal(says([412]), "Cancelled 2 changes. 1 change stays, because something of yours needs it: “add Rain chords” at bar 5.");
  assert.equal(says([412, 413]), "Cancelled 2 changes. 2 changes stay, because something of yours needs them: “add Rain chords” at bar 5 and “open the filter” once its sound has loaded.");
  // One that isn't listed is never heard.
  assert.equal(says([999]), "Cancelled 2 changes.");
  assert.equal(stoppedSays({ ...NOTHING, stays: [412] }, known(undefined, false, all)), "1 change stays, because something of yours needs it: “add Rain chords” at bar 5.");
});
