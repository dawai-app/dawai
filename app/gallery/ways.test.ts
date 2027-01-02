// Where a box's sound goes, in its panel and picked in the patch, all by keyboard. A program stands in for dawai, which
// knows no circles: it's told to refuse.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const rows = (page: Page) => page.locator(".ways .move .what").allInnerTexts();
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps.map((s) => ("make" in s ? "make" : "remove" in s ? "remove" : "other"))] : [])));
const bar = (page: Page) => page.locator(".about-bar.ask");
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const focused = (page: Page, label: string) => page.waitForFunction((label) => document.activeElement?.getAttribute("aria-label") === label, label);
const send = async (page: Page) => { await page.getByRole("button", { name: "+ Add send…" }).press("Enter"); await bar(page).getByText("Send from Saw: click a device or Level.").waitFor(); };

test("sent to a box and to a knob, changed, removed, and a circle that's refused", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  const saw = page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Saw" });
  await saw.press("Enter");
  await page.locator(".ways").waitFor();
  assert.deepEqual(await rows(page), ["Filter"]);
  await clean(page);

  // What it goes to already only shows its row.
  await send(page);
  await page.waitForFunction(() => document.activeElement?.querySelector("b")?.textContent === "Filter").catch(async () => assert.fail(`the keyboard is on ${await page.evaluate(() => document.activeElement!.outerHTML.slice(0, 300))}`));
  await page.keyboard.press("Enter");
  await focused(page, "Change: Saw goes to Filter");
  assert.deepEqual(await edits(page), []);

  // The check of a screen takes the keyboard away, so it comes where nothing waits for that.
  await send(page);
  await clean(page);
  await page.keyboard.press("Escape");
  await saw.press("Enter");

  await send(page);
  await page.locator("[data-mixer] [data-item]").press("Enter");
  await says(page, "Saw goes to the mixer as well, so it may be louder.");
  await focused(page, "Change: Saw goes to The mixer");
  await answered(page);
  assert.deepEqual(await rows(page), ["Filter", "The mixer"]);

  await send(page);
  await page.getByRole("slider", { name: "Cutoff" }).press("Enter");
  await focused(page, "How far Saw goes to Filter cutoff");
  await answered(page);
  assert.deepEqual(await rows(page), ["Filter", "The mixer", "Filter cutoff"]);

  await button(page, "Remove: Saw goes to Filter").press("Enter");
  await focused(page, "Change: Saw goes to The mixer");
  await answered(page);
  await send(page);
  // The LFO takes no sound, so it's passed by. A knob of a box that does says why it can't be picked.
  assert.equal(await page.locator('[data-part="control"] [data-shut]').count() > 0, true);
  await page.getByRole("slider", { name: "Kind" }).press("Enter");
  await bar(page).getByText("This can be set, but not moved.").waitFor();
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle" }; });
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Filter" }).press("Enter");
  await bar(page).getByText("That goes round in a circle.").waitFor();
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await answered(page);

  // Changed, in one edit.
  await saw.press("Enter");
  await button(page, "Change: Saw goes to The mixer").press("Enter");
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Filter" }).press("Enter");
  await focused(page, "Change: Saw goes to Filter");
  await answered(page);
  assert.deepEqual((await edits(page)).at(-1), ["remove", "make"]);
  assert.deepEqual(await rows(page), ["Filter cutoff", "Filter"]);

  await button(page, "Remove: Saw goes to Filter cutoff").press("Enter");
  await focused(page, "Change: Saw goes to Filter");
  await button(page, "Remove: Saw goes to Filter").press("Enter");
  await page.getByText("Nowhere, so it can’t be heard.").waitFor();
  await answered(page);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("with a knob among its rows, the box's name and Back stay in view while its panel scrolls", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Saw" }).press("Enter");
  await page.locator(".ways").waitFor();
  await send(page);
  await page.getByRole("slider", { name: "Cutoff" }).press("Enter");
  await focused(page, "How far Saw goes to Filter cutoff");
  await answered(page);
  const panel = page.locator(".box-panel");
  // Low enough that it has to scroll, whatever it holds.
  await panel.evaluate((e) => { e.style.maxHeight = "90px"; e.scrollTop = e.scrollHeight; });
  await settled(page);
  assert.ok(await panel.evaluate((e) => e.scrollTop > 0));
  const at = (await panel.boundingBox())!;
  for (const one of [panel.locator(".back"), panel.locator(".top h2, .top h3").first()]) {
    const box = (await one.boundingBox())!;
    assert.ok(box.y >= at.y && box.y + box.height <= at.y + at.height, `${box.y} ${at.y}`);
  }
  // Last, as the check of a screen presses keys.
  await panel.evaluate((e) => { e.style.maxHeight = ""; e.scrollTop = 0; });
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a refused pick stands in the bar, readable", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Saw" }).press("Enter");
  await page.locator(".ways").waitFor();
  await send(page);
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle" }; });
  await page.locator("[data-mixer] [data-item]").press("Enter");
  await bar(page).getByText("That goes round in a circle.").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});
