// Export in the Master tab, against a program that stands in for dawai: what's asked for is what the form says, and each
// file's end is said.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await shown.page.getByRole("tab", { name: "Master" }).click();
  return shown;
};
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "export" || m.is === "cancel_export"));
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

test("the form sends what it says, and Cancel stops the file", async () => {
  const { page, faults } = await open();
  await button(page, "Export WAV…").click();
  await page.getByLabel("Bars", { exact: true }).selectOption("Some bars");
  await page.getByLabel("From bar").fill("5");
  await page.getByLabel("To the end of bar").fill("3");
  await page.getByText("That’s before the first bar.").waitFor();
  await button(page, "Export").click();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  await page.getByLabel("To the end of bar").fill("8");
  await page.getByLabel("Bits").selectOption("16-bit");
  await page.getByLabel("Sample rate").selectOption("44.1 kHz");
  await page.getByLabel("File name").fill("Night take");
  assert.deepEqual(await problems(page), []);
  await button(page, "Export").click();
  await page.getByRole("progressbar", { name: "Night take.wav" }).waitFor();
  await button(page, "Cancel: Night take.wav").click();
  await page.getByRole("progressbar").waitFor({ state: "detached" });
  const [sent, cancel] = await asked(page);
  const { ask: _, ...what } = sent as { ask: number };
  assert.deepEqual(what, { is: "export", depth: "16-bit", rate: 44100, name: "Night take", bars: { first: 5, last: 8 } });
  assert.equal((cancel as { export: number }).export, 1);
  assert.deepEqual(faults, []);
});

test("an export that fails says so, and Try again asks for the same", async () => {
  const { page, faults } = await open();
  await button(page, "Export stems…").click();
  await page.locator(".export-form .buttons .main").click();
  await page.getByRole("progressbar").waitFor();
  await page.evaluate(() => (window as unknown as Its).pretend.exporting([{ export: 1, name: "Song stems", by: "p1", how: "failed", why: "the disk is full" }]));
  await page.getByRole("alert").getByText("Export failed.").waitFor();
  assert.deepEqual(await problems(page), []);
  await button(page, "Try again").click();
  await page.getByRole("progressbar").waitFor();
  const [a, b] = await asked(page) as { ask: number }[];
  assert.deepEqual({ ...b, ask: 0 }, { ...a, ask: 0 });
  assert.deepEqual(faults, []);
});

test("a finished file says what happened to it, also somebody else's", async () => {
  const { page, faults } = await open();
  await page.evaluate(() => (window as unknown as Its).pretend.exporting([
    { export: 1, name: "Song 2.wav", by: "a2", by_name: "Moss", bars: { first: 17, last: 32 }, how: "done", seconds: 126.4, over: 412, silent: [{ first: 17, last: 18 }] },
  ]));
  await page.getByText("Moss: Song 2.wav", { exact: true }).waitFor();
  await page.getByText("2:06. Bars 17–18 are silent. Bars 17–32 loop, with no tail. 412 samples went over 0 dB and were clipped. In Exports, with your songs.").waitFor();
  await button(page, "Close: Moss: Song 2.wav").click();
  await page.getByText("Moss: Song 2.wav", { exact: true }).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});
