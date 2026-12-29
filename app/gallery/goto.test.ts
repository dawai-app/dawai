// To the start, back and on: the buttons beside Play, their keys, and "Go to" in a section's menu.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();

test("the buttons and keys jump, and a field still takes a comma", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("Back").waitFor();
  // Where the last jump was to. Two presses close together may be sent as one.
  const jumped = async () => { await answered(page); return pretend(page, (p) => p.heard.filter((m) => m.is === "jump").map((m) => (m as { at: number }).at).at(-1)); };
  // It's paused in bar 11. The sections start in bars 1, 9 and 25.
  assert.equal(await button("Back").getAttribute("data-hint"), "Back to “Drop”, bar 9 (,)");
  await page.keyboard.press(",");
  await page.keyboard.press(",");
  assert.equal(await jumped(), 0, "twice goes two places back");
  assert.equal(await page.getByRole("status").filter({ hasText: "Intro, bar 1" }).count(), 1);
  await page.keyboard.press(".");
  assert.equal(await jumped(), 32);
  await button("On").click();
  assert.equal(await jumped(), 96);
  assert.equal(await button("On").getAttribute("data-hint"), "There’s no section after this one.");
  await page.keyboard.press("Shift+Comma");
  assert.equal(await jumped(), 0);
  await page.keyboard.press("2");
  await page.keyboard.press(".");
  assert.equal(await jumped(), 32, "on every screen");
  await button("Start of the song").click();
  assert.equal(await jumped(), 0);
  await page.keyboard.press("1");

  const row = page.getByRole("slider", { name: "Sections" }), box = (await row.boundingBox())!;
  // On the band, past the name and before the end marker.
  await page.mouse.click(box.x + (27 / 40) * box.width, box.y + box.height / 2, { button: "right" });
  await page.getByRole("menuitem", { name: "Go to “Break”" }).click();
  assert.equal(await jumped(), 96);

  await page.keyboard.press("/");
  const field = page.getByRole("searchbox");
  await field.pressSequentially("a,.<");
  assert.equal(await field.inputValue(), "a,.<");
  assert.equal(await jumped(), 96, "typing doesn't jump");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
