// "Record automation": the button, its line and the notice.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { answered, knob, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();

test("record on, turn a knob while it plays, off: the button follows dawai, and the notice takes it back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), record = page.getByRole("button", { name: "Record automation" }), recording = page.getByRole("button", { name: "Recording" }), ready = page.getByRole("button", { name: "Ready to record" }), paused = page.getByRole("status").filter({ hasText: "Press Play to record." });
  const ground = () => page.locator(".record button").evaluate((e) => getComputedStyle(e).backgroundColor);
  await record.click();
  await ready.waitFor();
  assert.equal(await ready.getAttribute("aria-pressed"), "true");
  await page.mouse.move(0, 0);
  assert.equal(await ground(), "rgba(0, 0, 0, 0)", "paused, it isn't red yet");
  await paused.waitFor();
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true, turn: 2 }; p.say({ is: "playback", playback: p.playback }); });
  await paused.waitFor({ state: "detached" });
  await recording.waitFor();
  assert.notEqual(await ground(), "rgba(0, 0, 0, 0)", "red once it plays");
  const was = await knob(page).getAttribute("aria-valuetext");
  await knob(page).press("PageUp");
  await answered(page);
  // What dawai would have written it into: the change of the turn.
  const last = await page.evaluate(() => { const { edit, did } = (window as unknown as Its).dawai.known().last!; return { number: edit, set: (did[0] as { set: string }).set }; }), number = last.number;
  await page.evaluate(({ number, set }) => { (window as unknown as Its).pretend.wrote = { number, recorded: [{ set: set as never, field: "set.value", parts: [{ from: 64, until: 96 }] }] }; }, last);
  await recording.click();
  await record.waitFor();
  await says(page, "Recorded Energy, bars 17–24.");
  assert.ok(await page.locator(".notice").getByRole("button", { name: "Show it" }).isVisible());
  await page.locator(".notice").getByRole("button", { name: "Undo" }).click();
  await answered(page);
  assert.deepEqual(await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "undo" ? [m.number] : []))), [number]);
  assert.equal(await knob(page).getAttribute("aria-valuetext"), was);

  // Another window turns it on, and then it goes off by itself.
  await pretend(page, (p) => p.records({ by: "a2", writing: [] }));
  await recording.waitFor();
  await pretend(page, (p) => p.records(null));
  await record.waitFor();
  await settled(page);
  assert.deepEqual(faults, []);
});
