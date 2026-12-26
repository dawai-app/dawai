import assert from "node:assert/strict";
import { test } from "node:test";
import { backOnLine, backOnNotice } from "./off.ts";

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

test("its line in What's happened names each thing that ended, and whose hand it left alone", () => {
  const moss = { whose: "Moss’s", name: "Bass cutoff" }, yours = { whose: "Your", name: "Energy" }, pico = { whose: "Pico’s", name: "Lead cutoff", player: true };
  assert.equal(backOnLine([]), "turned automation back on");
  assert.equal(backOnLine([], [], "Bass"), "turned automation back on for Bass");
  assert.equal(backOnLine([yours]), "turned automation back on. Your ramp on Energy ended.");
  assert.equal(backOnLine([pico]), "turned automation back on. Pico’s player on Lead cutoff stopped.");
  assert.equal(backOnLine([yours, moss, pico], [{ who: "Ana", name: "Dirt" }]), "turned automation back on. These ended: your ramp on Energy, Moss’s ramp on Bass cutoff and Pico’s player on Lead cutoff. Ana had hold of Dirt, so its automation stayed off.");
  // Of very many, dawai names some and counts the rest.
  const more = { ramps: 3, players: 0, left: 2 };
  assert.equal(backOnLine([moss, yours], [], undefined, { ...more, left: 0 }), "turned automation back on. These ended: Moss’s ramp on Bass cutoff, your ramp on Energy and 3 more.");
  assert.equal(backOnNotice([moss, pico], [{ who: "Ana", name: "Dirt" }], more), "Automation is back on. 4 ramps and a player ended. Ana has hold of Dirt, so its automation is still off. So is that of 2 more.");
});
