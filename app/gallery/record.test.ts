// "Record moves": the button, its line and the notice.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { answered, knob, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();

test("record on, turn a knob while it plays, off: the button follows dawai, and the notice takes it back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), record = page.getByRole("button", { name: "Record moves" }), recording = page.getByRole("button", { name: "Recording" }), paused = page.getByText("Press Play to record.");
  await record.click();
  await recording.waitFor();
  assert.equal(await recording.getAttribute("aria-pressed"), "true");
  await paused.waitFor();
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true, turn: 2 }; p.say({ is: "playback", playback: p.playback }); });
  await paused.waitFor({ state: "detached" });
  const was = await knob(page).getAttribute("aria-valuetext");
  await knob(page).press("PageUp");
  await answered(page);
  // What dawai would have written it into: the change of the turn.
  const number = await pretend(page, (p) => {
    const change = p.changes.at(-1)!, step = (change.did as unknown as { set: string }[])[0]!;
    p.wrote = { number: change.edit, recorded: [{ set: step.set as never, field: "set.value", parts: [{ from: 64, until: 96 }] }] };
    return change.edit;
  });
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
