// The words of the notice after "Record moves", one for each row of the designer's table.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Recorded } from "./messages.ts";
import type { Id } from "./records.ts";
import { recordedSays } from "./record.ts";

const NAMES: Record<string, string> = { "set.cutoff": "Filter: Cutoff", "set.reso": "Filter: Reso", "set.drive": "Drive: Amount", c1: "Answer", c2: "Rise" };
const says = (...lines: Recorded[]) => recordedSays(lines, { setting: (_, field) => NAMES[field]!, clip: (id) => NAMES[id]!, bar: (beat) => Math.floor(beat / 4) + 1 });
/** From the start of bar `from` to the end of bar `to`. */
const line = (field: string, from: number, to: number, more: { in?: string; first?: true } = {}): Recorded => ({ set: "n1" as Id, field, parts: [{ from: (from - 1) * 4, until: to * 4 }], ...(more as { in?: Id }) });

test("the notice says what was recorded, and where", () => {
  const cutoff = (more = {}) => line("set.cutoff", 17, 24, more);
  assert.equal(says(cutoff()), "Recorded Filter: Cutoff, bars 17–24.");
  assert.equal(says(line("set.cutoff", 3, 3)), "Recorded Filter: Cutoff, bar 3.");
  assert.equal(says(line("set.cutoff", 1, 4, { in: "c1" })), "Recorded Filter: Cutoff in “Answer”, bars 1–4.");
  assert.equal(says(cutoff(), cutoff({ in: "c1" })), "Recorded Filter: Cutoff in “Answer” and in the song.");
  assert.equal(says(cutoff({ in: "c1" }), cutoff({ in: "c2" })), "Recorded Filter: Cutoff in “Answer” and “Rise”.");
  assert.equal(says(cutoff({ in: "c1" }), cutoff({ in: "c2" }), cutoff()), "Recorded Filter: Cutoff in 3 places.");
  assert.equal(says(line("set.cutoff", 17, 18), line("set.reso", 20, 24)), "Recorded 2 settings, bars 17–24.");
  assert.equal(says(cutoff(), line("set.reso", 1, 4, { in: "c1" })), "Recorded 2 settings.");
  assert.equal(says(), undefined);
});

test("a setting's first line is said", () => {
  const first = (field: string, more = {}) => line(field, 17, 24, { first: true, ...more });
  assert.equal(says(first("set.cutoff")), "Recorded Filter: Cutoff, bars 17–24. It now follows a line for the whole song.");
  assert.equal(says(first("set.cutoff", { in: "c1" })), "Recorded Filter: Cutoff in “Answer”, bars 17–24. It now follows the clip’s line.");
  assert.equal(says(first("set.cutoff"), line("set.reso", 17, 24)), "Recorded 2 settings, bars 17–24. Filter: Cutoff now follows a line for the whole song.");
  assert.equal(says(first("set.cutoff"), first("set.reso")), "Recorded 2 settings, bars 17–24. Filter: Cutoff and Filter: Reso now follow lines for the whole song.");
  assert.equal(says(first("set.cutoff"), first("set.reso"), first("set.drive")), "Recorded 3 settings, bars 17–24. 3 of them now follow lines for the whole song.");
});
