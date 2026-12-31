// The words for a setting that something else has.
import assert from "node:assert/strict";
import { test } from "node:test";
import { arrivesAt, comingAloud, comingLine, heardBeside, heardReads, keyed, moverLine, untilLine, type Arriving, type Named } from "./dial.ts";

test("a ramp that has turned automation off is said once, also when there's a way back", () => {
  const level = { name: "Bass level", value: 0.8, text: "-8 dB", onTurn: () => {}, back: { since: "Moss’s ramp", onBack: () => {} } };
  const ended: Named = { does: "ramp", on: false, curved: true, who: { name: "Moss", shape: 1 } as Named["who"] };
  assert.equal(heardReads(level, ended), "Left at -8 dB. Automation off since Moss’s fade.");
  assert.equal(heardBeside(level, ended), ", left at -8 dB, automation off");
  // Nothing else says it here, so it stays.
  assert.equal(heardReads(level), "Left at -8 dB, automation off since Moss’s ramp. Something else is moving it.");
});

test("a player is named while it moves a setting, and not once it has only left it there", () => {
  const level = { name: "Level", value: 0.6, text: "-8 dB", onTurn: () => {} }, moss = { name: "Moss", shape: 1 } as Named["who"];
  const on: Named = { does: "player", on: true, who: moss }, left: Named = { does: "player", on: false };
  assert.equal(moverLine(on), "Moss’s player");
  assert.equal(heardReads(level, on), "Left at -8 dB. Moss’s player is moving it.");
  assert.equal(heardBeside(level, on), ", left at -8 dB, Moss’s player");
  assert.equal(heardReads(level, left), "Left at -8 dB. Overridden by a player.");
});

test("moved while a change waits, the hint says only what's moving it and until when", () => {
  const cutoff = { name: "Cutoff", value: 0.6, text: "400 Hz", onTurn: () => {} }, who = { name: "Moss", shape: 1 } as Named["who"];
  assert.equal(untilLine(cutoff, { does: "ramp", on: true, who, to: "90 %", left: "3 bars left" }), "Moss’s fade: to 90\u00a0%, 3 bars left.");
  assert.equal(untilLine(cutoff, { does: "curve", on: true }), "Left at 400 Hz. Automation is moving it.");
});

test("what a change that waits will make it says who, to what and when", () => {
  const moss: Arriving = { change: 5, to: 0.8, text: "0 dB", who: { name: "Moss", shape: 1 } as Arriving["who"], when: "at bar 20" }, yours: Arriving = { ...moss, who: { name: "Sam", shape: 0 } as Arriving["who"], when: "once you press Play" };
  assert.deepEqual([comingLine(moss), comingAloud(moss)], ["Moss: 0\u00a0dB at bar 20", "Moss changes it to 0 dB at bar 20."]);
  assert.deepEqual([comingLine(yours), comingAloud(yours)], ["You: 0\u00a0dB once you press Play", "You change it to 0 dB once you press Play."]);
  // What a macro adds now is added there too, and never past the end.
  assert.deepEqual([arrivesAt({ value: 0.3 }, moss), arrivesAt({ value: 0.3, live: 0.4 }, moss), arrivesAt({ value: 0.3, live: 0.9 }, moss)].map((x) => x.toFixed(2)), ["0.80", "0.90", "1.00"]);
});

test("on a choice an arrow or Page key moves one choice, and stops at the ends", () => {
  const to = (key: string, at: number, how?: "round" | "fine") => keyed(key, how, at / 3, 3)! * 3;
  for (const how of [undefined, "round", "fine"] as const) assert.deepEqual(["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft", "PageUp", "PageDown"].map((k) => to(k, 1, how)), [2, 2, 0, 0, 2, 0]);
  assert.deepEqual([to("ArrowDown", 0), to("ArrowUp", 3), to("Home", 2), to("End", 1)], [0, 3, 0, 3]);
  // Copies, 1 to 7: one key, one copy.
  assert.equal(keyed("ArrowUp", undefined, 0, 6)! * 6, 1);
  // A knob with no notches moves a hundredth, as before.
  assert.equal(keyed("ArrowUp", undefined, 0.5), 0.51);
});

test("Shift and an arrow goes to the next round value, Cmd and an arrow is the fine step", () => {
  const round = (_: number, way?: 1 | -1) => (way === 1 ? 0.75 : way === -1 ? 0.25 : 0.5);
  assert.deepEqual((["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft"] as const).map((k) => keyed(k, "round", 0.6, undefined, round)), [0.75, 0.75, 0.25, 0.25]);
  assert.equal(keyed("ArrowUp", "fine", 0.6, undefined, round), 0.601);
  // Page and Home stay, and a setting that only has steps takes its plain one.
  assert.deepEqual([keyed("PageUp", "round", 0.5, undefined, round), keyed("Home", "round", 0.5, undefined, round), keyed("ArrowUp", "round", 0.5)], [0.6, 0, 0.51]);
});
