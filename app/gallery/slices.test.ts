// A recording cut into slices by hand, in a Sampler's panel, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.locator(".box-panel");
const slices = (page: Page) => panel(page).getByRole("list", { name: "Slices" }).getByRole("listitem");
const press = async (page: Page, name: string) => {
  await panel(page).getByRole("button", { name, exact: true }).click();
  await answered(page);
};
const asked = (page: Page, is: string) => page.evaluate((is) => (window as unknown as Its).pretend.heard.filter((m) => m.is === is) as unknown as Record<string, unknown>[], is);
const starts = async (page: Page) => Promise.all((await slices(page).getByRole("slider").all()).map((s) => s.getAttribute("aria-valuetext")));

/** The panel of the bass's Sampler, with one recording of 4 beats in its list. */
async function open() {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await page.locator(".editor .patch").getByRole("button", { name: /^Saw(,|$)/ }).dblclick();
  await panel(page).getByText("No recording", { exact: true }).waitFor();
  await page.evaluate(() => (window as unknown as Its).pretend.by("a2", { make: { id: "?s", kind: "sample", name: "rain on tin", file: "0.wav", rate: 48000, frames: 96000, channels: 1, beats: 4 } }));
  await panel(page).getByRole("button", { name: "+ Add a recording" }).click();
  await page.getByRole("menuitem", { name: "rain on tin", exact: true }).click();
  await answered(page);
  await panel(page).getByText("Not cut yet.").waitFor();
  return { page, faults };
}

test("a person cuts a recording, hears a slice, puts them on keys and takes a cut away", async () => {
  const { page, faults } = await open();
  assert.deepEqual(await problems(page), []);

  await panel(page).getByRole("button", { name: "Cut into equal parts" }).click();
  await page.getByRole("menuitem", { name: "4 parts", exact: true }).click();
  await says(page, "Cut rain on tin into 4 slices.");
  await slices(page).nth(3).waitFor();
  assert.deepEqual(await starts(page), ["0 beats", "1 beat", "2 beats", "3 beats"]);

  // Held, it's heard, and let go it ends.
  const play = panel(page).getByRole("button", { name: "Play slice 2" }), box = (await play.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "try_sound"));
  assert.equal((await asked(page, "let_go_note")).length, 0);
  await page.mouse.up();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "let_go_note"));
  assert.equal((await asked(page, "try_sound"))[0]!.note, (await asked(page, "let_go_note"))[0]!.note);

  // A cut moves with the arrows, and no further than the next one.
  const second = slices(page).nth(1).getByRole("slider");
  await second.focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  const moved = (await starts(page))[1]!;
  assert.notEqual(moved, "1 beat");
  await page.keyboard.press("End");
  await answered(page);
  assert.equal((await starts(page))[1], "2 beats");

  // A digit opens it for typing, and so does a click. Up drags it later, and Escape in the middle of that puts it back.
  await page.keyboard.press("1");
  await page.keyboard.type(".5");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.equal((await starts(page))[1], "1.5 beats");
  await second.click();
  await panel(page).getByRole("textbox", { name: "Slice 2, type a value" }).waitFor();
  await page.keyboard.press("Escape");
  const at = (await second.boundingBox())!, x = at.x + at.width / 2, y = at.y + at.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 20, { steps: 4 });
  await page.mouse.up();
  await answered(page);
  assert.equal((await starts(page))[1], "1.7 beats");
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 20, { steps: 4 });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered(page);
  assert.equal((await starts(page))[1], "1.7 beats");

  await press(page, "Put on keys");
  await says(page, "4 slices of rain on tin play from C2 to E♭2.");
  const picks = panel(page).getByRole("list", { name: "Recordings" }).locator("button.pick");
  assert.deepEqual(await picks.allTextContents(), ["C2", "D♭2", "D2", "E♭2"]);

  await press(page, "Remove cut, slice 2");
  await says(page, "Removed a cut. D♭2 plays nothing now.");
  await answered(page);
  assert.deepEqual(await picks.allTextContents(), ["C2", "D2", "E♭2"]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("cutting at each hit says which keys went silent, and a cut can be added", async () => {
  const { page, faults } = await open();
  await press(page, "+ Add a cut");
  await slices(page).nth(1).waitFor();
  assert.deepEqual(await starts(page), ["0 beats", "2 beats"]);
  await press(page, "Put on keys");
  await slices(page).nth(1).waitFor();
  await press(page, "Cut at each hit");
  await says(page, "Cut rain on tin into 3 slices. D♭2 plays nothing now.");
  await press(page, "+ Add a cut");
  await slices(page).nth(3).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
