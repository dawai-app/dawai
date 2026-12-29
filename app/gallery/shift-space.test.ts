// Shift Space does nothing, until #2107 gives it a meaning of its own.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";
import { frames, knob, type Its } from "./pretending.ts";

const gallery = theGallery();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is).filter((is) => ["play", "pause"].includes(is)));

test("Shift Space neither plays nor pauses, whatever has the keyboard, and Space is as it was. While typing it types", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), press = async (where: string) => {
    const before = (await asked(page)).length;
    await page.keyboard.press("Shift+Space");
    await frames(page);
    assert.deepEqual((await asked(page)).slice(before), [], where);
  };
  await press("nothing, paused");
  await knob(page).focus();
  await press("a knob");
  const play = page.getByRole("button", { name: "Play", exact: true });
  await play.focus();
  await press("the Play button");
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  assert.deepEqual(await asked(page), ["play"]);
  await press("playing");
  await page.getByRole("button", { name: /: tempo, signature and key$/ }).click();
  // The panel takes the keyboard to its first field a moment after it's open.
  await page.locator(":popover-open input:focus").waitFor();
  const field = page.locator(":popover-open input").first();
  await field.fill("9");
  await field.press("Shift+Space");
  await frames(page);
  assert.equal(await field.inputValue(), "9 ");
  assert.deepEqual(await asked(page), ["play"]);
  assert.deepEqual(faults, []);
});
