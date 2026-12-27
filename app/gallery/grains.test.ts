// Adding what plays a recording and choosing it, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.locator(".box-panel");
const menu = (page: Page) => panel(page).getByRole("combobox", { name: "Plays" });
const clean = async (page: Page) => assert.deepEqual(await problems(page), []);
const add = async (page: Page, name: string) => {
  await page.getByRole("button", { name: /^\+ Add/ }).click();
  await page.getByRole("dialog", { name: "Add to the sound" }).getByRole("button", { name: `Add ${name}` }).click();
  await answered(page);
  await panel(page).waitFor();
};
const bring = (page: Page, names: string[]) => page.evaluate((names) => (window as unknown as Its).pretend.by("a2", ...names.map((name, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 1 } }))), names);
const focused = (page: Page) => page.evaluate(() => `${document.activeElement?.tagName} ${document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent}`);

test("Grains is added, and its recording chosen from the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await add(page, "Grains");
  await panel(page).getByText("There are no recordings in this song yet.").waitFor();
  await panel(page).getByText("No recording", { exact: true }).waitFor();
  await page.waitForFunction(() => document.activeElement?.textContent === "Search sounds");

  const long = "A very long recording of rain on a tin roof, the second take, with the window left open";
  await bring(page, [long, ...Array.from({ length: 50 }, (_, i) => `Take ${i + 1}`)]);
  await menu(page).waitFor();
  assert.equal(await menu(page).inputValue(), "Choose a recording");
  await menu(page).focus();
  await page.keyboard.press("ArrowDown");
  await answered(page);
  await page.waitForFunction((long) => document.querySelector<HTMLSelectElement>(".box-panel .plays select")?.value === long, long);
  assert.equal(await panel(page).getByText("No recording", { exact: true }).count(), 0);
  // `problems` presses Escape on what says it goes with it, which closes the panel: nothing comes after it.
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a Grains panel in a song with no recordings", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await add(page, "Grains");
  await panel(page).getByText("There are no recordings in this song yet.").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("after Add, the keyboard is where the recording is chosen", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await bring(page, ["rain on tin"]);
  await add(page, "Grains");
  await page.waitForFunction(() => document.activeElement?.matches(".box-panel .plays select"));
  await page.keyboard.press("Escape");
  await add(page, "Sampler");
  await page.waitForFunction(() => document.activeElement?.matches(".box-panel .recordings button"));
  assert.match(await focused(page), /Add a recording/);
  await clean(page);
  assert.deepEqual(faults, []);
});
