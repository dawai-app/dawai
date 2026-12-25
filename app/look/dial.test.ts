// The words for a setting that something else has.
import assert from "node:assert/strict";
import { test } from "node:test";
import { heardBeside, heardReads, type Named } from "./dial.ts";

test("a ramp that has turned automation off is said once, also when there's a way back", () => {
  const level = { name: "Bass level", value: 0.8, text: "-8 dB", onTurn: () => {}, back: { since: "Moss’s ramp", onBack: () => {} } };
  const ended: Named = { does: "ramp", on: false, curved: true, who: { name: "Moss", shape: 1 } as Named["who"] };
  assert.equal(heardReads(level, ended), "Left at -8 dB. Automation off since Moss’s ramp.");
  assert.equal(heardBeside(level, ended), ", left at -8 dB, automation off");
  // Nothing else says it here, so it stays.
  assert.equal(heardReads(level), "Left at -8 dB, automation off since Moss’s ramp. Something else is moving it.");
});
