// A Sampler's recordings in its panel, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.locator(".box-panel");
const rows = (page: Page) => panel(page).getByRole("list", { name: "Recordings" }).getByRole("listitem");
const picks = (page: Page) => rows(page).locator("button.pick").allTextContents();
const add = async (page: Page, name: string) => {
  await panel(page).getByRole("button", { name: "+ Add a recording" }).click();
  await page.getByRole("menuitem", { name, exact: true }).click();
  await answered(page);
};

/** The panel of the bass's Sampler. */
async function open() {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await page.locator(".editor .patch").getByRole("button", { name: "Saw", exact: true }).dblclick();
  await panel(page).getByText("No recording", { exact: true }).waitFor();
  return { page, faults };
}
const bring = (page: Page, names: string[]) => page.evaluate((names) => (window as unknown as Its).pretend.by("a2", ...names.map((name, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 1 } }))), names);

test("a person adds recordings, changes one and removes it", async () => {
  const { page, faults } = await open();
  await panel(page).getByText("There are no recordings in this song yet.").waitFor();
  assert.deepEqual(await problems(page), []);
  await bring(page, ["rain on tin", "Snare"]);
  await add(page, "rain on tin");
  await rows(page).nth(0).waitFor();
  assert.deepEqual(await picks(page), ["All keys"]);
  await add(page, "Snare");
  await says(page, "Snare plays on C2 now, in place of rain on tin.");
  await rows(page).nth(1).waitFor();
  assert.deepEqual(await picks(page), ["C2", "All keys"]);

  // The new one is chosen. The arrows go along the rows, and the settings are the chosen row's.
  const low = panel(page).getByRole("slider", { name: "Lowest key" });
  assert.equal(await low.getAttribute("aria-valuetext"), "C2");
  await rows(page).nth(0).locator("button.pick").focus();
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => document.querySelectorAll(".box-panel .control-row")[1]!.getAttribute("aria-current") === "true");
  assert.equal(await low.getAttribute("aria-valuetext"), "C-1");
  const level = panel(page).getByRole("slider", { name: "Level", exact: true });
  const was = await level.getAttribute("aria-valuetext");
  await level.focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  assert.notEqual(await level.getAttribute("aria-valuetext"), was);
  assert.equal(await panel(page).getByRole("slider", { name: "Loop from" }).getAttribute("aria-disabled"), "true");

  await panel(page).getByRole("combobox", { name: "Plays, row 2" }).selectOption("Snare");
  await answered(page);
  await panel(page).getByRole("button", { name: "Remove Snare" }).last().click();
  await says(page, "Removed Snare from the Saw.");
  await answered(page);
  assert.deepEqual(await picks(page), ["C2"]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("fifty recordings and a very long name fit", async () => {
  const { page, faults } = await open(), long = "A very long recording of rain on a tin roof, the second take, with the window left open";
  await bring(page, [long, ...Array.from({ length: 50 }, (_, i) => `Take ${i + 1}`)]);
  await add(page, long);
  await rows(page).nth(0).waitFor();
  assert.deepEqual(await problems(page), []);
  await panel(page).getByRole("button", { name: "+ Add a recording" }).click();
  await page.getByRole("menuitem", { name: "Take 50", exact: true }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
