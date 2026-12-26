// Measurements in the Master tab, against a program that stands in for dawai, which says what was found.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Measured, Measuring } from "../link/messages.ts";
import type { Id } from "../link/records.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await shown.page.getByRole("tab", { name: "Master" }).click();
  return shown;
};
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "measure" || m.is === "cancel_measure"));
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const tracks = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ id: t.id as string, name: t.name }] : [])));

/** What dawai found: as loud as this, the first two tracks clashing. */
const found = (loudness: number, all: { id: string }[]): Measured => ({
  loudness, peak: -1, over: 0, balance: [-9, -4, -11, -10, -14, null],
  tracks: all.map((t) => ({ id: t.id as Id, notes: 16, on_kick: 12 })),
  clashes: [{ tracks: [all[0]!.id as Id, all[1]!.id as Id], hz: { from: 45, to: 90 }, at: [{ from: 4, to: 4.5 }, { from: 5.5, to: 6 }] }],
});
/** Presses Measure, and once dawai has it, says how it ended. */
const measure = async (page: Page, end: (now: Measuring) => object) => {
  const before = (await asked(page)).length;
  await button(page, "Measure").click();
  await page.getByRole("progressbar", { name: "Measuring" }).waitFor();
  assert.equal((await asked(page)).length, before + 1);
  const now = await page.evaluate(() => (window as unknown as Its).pretend.measured as Measuring);
  await page.evaluate((said) => (window as unknown as Its).pretend.measuring(said), { ...now, ...end(now) } as Measuring);
};

test("the numbers, then with “was” beside them, and Show goes to the clash", async () => {
  const { page, faults } = await open(), all = await tracks(page), part = page.locator(".measurements");
  await page.getByText("Loudness, balance and clashes, in numbers. Agents get the same ones.").waitFor();
  assert.deepEqual(await problems(page), []);
  await measure(page, () => ({ how: "done", found: found(-12.1, all) }));
  await part.getByText("−12.1 LUFS").waitFor();
  assert.equal(await part.getByText(/^was /).count(), 0);
  await part.getByText("45–90 Hz, on beats 1 and 2.5").waitFor();
  await measure(page, () => ({ how: "done", found: found(-10.8, all) }));
  await part.getByText("−10.8 LUFS").waitFor();
  await part.getByText("was −12.1", { exact: true }).waitFor();
  assert.deepEqual(await problems(page), []);
  await button(page, `Show ${all[0]!.name} and ${all[1]!.name}`).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "jump" && m.at === 4));
  // While another tab is shown it's all kept.
  await page.getByRole("tab", { name: "Agents" }).click();
  await page.getByRole("tab", { name: "Master" }).click();
  await part.getByText("was −12.1", { exact: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("Cancel stops it, and one that fails names the track", async () => {
  const { page, faults } = await open(), all = await tracks(page), part = page.locator(".measurements");
  await button(page, "Measure").click();
  await button(page, "Cancel: Measuring").click();
  await page.getByRole("progressbar").waitFor({ state: "detached" });
  assert.deepEqual((await asked(page)).map((m) => m.is), ["measure", "cancel_measure"]);
  const dust = all[1]!;
  await measure(page, () => ({ how: "failed", why: "a node broke", broke: { id: "n9", name: "Grains", track: dust.id } }));
  await page.getByRole("alert").getByText(`Couldn’t measure. Grains, on ${dust.name}, has failed. Start it again, then measure.`).waitFor();
  assert.deepEqual(await problems(page), []);
  await button(page, `Show ${dust.name}`).click();
  await settled(page);
  assert.equal(await page.locator(`[data-track-name="${dust.id}"]`).count() > 0, true);
  await part.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("alert").waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});
