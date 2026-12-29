// Shift Space goes on from where the song stopped, or stops it, whatever has the keyboard. While typing it types.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";
import { answered, frames, knob, type Its } from "./pretending.ts";

const gallery = theGallery();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.splice(0).flatMap((m) => (m.is === "play" ? [m.going_on ? "go on" : "play"] : m.is === "pause" ? ["pause"] : [])));

test("Shift Space goes on or stops, whatever has the keyboard. While typing it types", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), playing = (is: boolean) => page.getByRole("button", { name: is ? "Stop" : "Play", exact: true }).waitFor();
  const press = async (where: string, is: boolean) => {
    await page.keyboard.press("Shift+Space");
    await playing(is);
    await answered(page);
    assert.deepEqual(await asked(page), [is ? "go on" : "pause"], where);
  };
  await asked(page);
  await press("nothing, stopped", true);
  await press("nothing, playing", false);
  await knob(page).focus();
  await press("a knob", true);
  await page.getByRole("button", { name: "Stop", exact: true }).focus();
  await press("the button", false);
  await page.getByRole("button", { name: /: tempo, signature and key$/ }).click();
  // The panel takes the keyboard to its first field a moment after it's open.
  await page.locator(":popover-open input:focus").waitFor();
  const field = page.locator(":popover-open input").first();
  await field.fill("9");
  await field.press("Shift+Space");
  await frames(page);
  assert.equal(await field.inputValue(), "9 ");
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(faults, []);
});
