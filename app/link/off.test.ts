import assert from "node:assert/strict";
import { test } from "node:test";
import { backOnNotice } from "./off.ts";

test("the notice says what ended, and is only there when something did or a knob was left out", () => {
  const moss = { whose: "Moss’s", name: "Bass cutoff" }, yours = { whose: "Your", name: "Energy" }, pico = { whose: "Pico’s", name: "Lead cutoff", player: true };
  assert.equal(backOnNotice([]), undefined);
  assert.equal(backOnNotice([moss]), "Automation is back on. Moss’s ramp on Bass cutoff ended.");
  assert.equal(backOnNotice([yours]), "Automation is back on. Your ramp on Energy ended.");
  assert.equal(backOnNotice([pico]), "Automation is back on. Pico’s player on Lead cutoff stopped.");
  assert.equal(backOnNotice([moss, yours, moss]), "Automation is back on. 3 ramps ended.");
  assert.equal(backOnNotice([moss, yours, pico]), "Automation is back on. 2 ramps and a player ended.");
  assert.equal(backOnNotice([moss], [{ who: "Ana", name: "Dirt" }]), "Automation is back on. Moss’s ramp on Bass cutoff ended. Ana has hold of Dirt, so its automation is still off.");
  assert.equal(backOnNotice([], [{ who: "Ana", name: "Dirt" }]), "Ana has hold of Dirt, so its automation is still off.");
});
