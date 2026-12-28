// What an LFO or envelope moves, in its panel, on the window with a program that stands in for dawai. It removes only what it's
// told to, not the cables.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { boxed } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const focused = (page: Page) => page.evaluate(() => document.activeElement!.getAttribute("aria-label") ?? document.activeElement!.textContent);
/** Waits for the keyboard to be on what's called this. */
const on = (page: Page, name: string) => page.waitForFunction((name) => document.activeElement?.getAttribute("aria-label") === name, name);

test("a second thing is connected, typed, removed and undone from the keyboard, and each knob says what moves it", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${boxed().bass}&tab=sound`);
  const lfo = page.locator(`[data-box-id="${boxed().lfo}"] [data-item][aria-pressed]`), panel = page.locator(".box-panel"), rows = panel.locator(".move .what");
  const threshold = page.locator(`[data-box-id="${boxed().duck}"]`).getByRole("slider", { name: "Threshold" });
  // The screen check presses Escape to take a notice away, and Escape shuts the panel first.
  const reopen = async () => { const show = page.locator("[data-panel=toggle] button", { hasText: "Show" }); if (await show.count()) await show.click(); };
  await lfo.focus();
  await page.keyboard.press("Enter");
  await panel.getByRole("slider", { name: "How far LFO moves Filter cutoff" }).waitFor();
  assert.deepEqual(await rows.allInnerTexts(), ["Filter cutoff"]);
  assert.equal(await panel.getByRole("button", { name: /^Remove / }).count(), 0);
  await panel.getByRole("button", { name: "+ Map to…" }).focus();
  await page.keyboard.press("Enter");
  await page.locator(".about-bar.ask", { hasText: "Map LFO: click a knob." }).waitFor();
  await threshold.focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await on(page, "How far LFO moves Compressor threshold");
  assert.deepEqual(await rows.allInnerTexts(), ["Filter cutoff", "Compressor threshold"]);
  await page.keyboard.press("Enter");
  await page.keyboard.type("-6 dB");
  await page.keyboard.press("Enter");
  await panel.getByText("up to −6 dB").waitFor();
  await answered(page);
  await clean(page);
  await reopen();
  await panel.getByRole("button", { name: "Remove: LFO moves Filter cutoff" }).focus();
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual(await rows.allInnerTexts(), ["Compressor threshold"]);
  assert.equal(await focused(page), "Remove: LFO moves Compressor threshold");
  await page.keyboard.press("Meta+z");
  await answered(page);
  assert.deepEqual(await rows.allInnerTexts(), ["Filter cutoff", "Compressor threshold"]);
  await clean(page);
  await reopen();

  // Back in the patch, it still has "Connect…", and a cable to each of the two.
  await panel.locator(".back button").click();
  await page.waitForFunction(() => document.querySelectorAll(".patch .cable.control").length === 2);
  await lfo.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Connect…" }).waitFor();
  await page.keyboard.press("Escape");
  await clean(page);
  // A knob's own menu opens what moves it: a control's panel, or a macro's list.
  await threshold.focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Mappings" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menu", { name: "Mappings" }).getByRole("menuitem", { name: "LFO" }).waitFor();
  await page.keyboard.press("Enter");
  await on(page, "How far LFO moves Compressor threshold");
  await panel.locator(".back button").click();
  await page.locator(`[data-box-id="${boxed().filter}"]`).getByRole("slider", { name: "Cutoff" }).focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Mappings" }).focus();
  await page.keyboard.press("Enter");
  const movers = page.getByRole("menu", { name: "Mappings" });
  await movers.getByRole("menuitem", { name: "Energy" }).waitFor();
  assert.deepEqual(await movers.getByRole("menuitem").allInnerTexts().then((all) => all.map((x) => x.trim()).sort()), ["Energy", "LFO"]);
  await movers.getByRole("menuitem", { name: "Energy" }).focus();
  await page.keyboard.press("Enter");
  await on(page, "How far Energy moves Bass: Filter cutoff");
  assert.deepEqual(faults, []);
});

test("an agent removes the LFO while its panel is open", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${boxed().bass}&tab=sound`);
  await page.locator(`[data-box-id="${boxed().lfo}"] [data-item][aria-pressed]`).focus();
  await page.keyboard.press("Enter");
  await page.locator(".box-panel .move").waitFor();
  await page.locator(".box-panel").getByRole("button", { name: "+ Map to…" }).focus();
  await page.evaluate((lfo) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].filter((x) => x.kind === "cable" && x.from === lfo);
    p.by("a2", ...cables.map((c) => ({ remove: c.id as never })), { remove: lfo as never });
  }, boxed().lfo);
  await says(page, "Moss removed “LFO”.");
  assert.equal(await page.locator(".box-panel").count(), 0);
  await page.waitForFunction(() => document.activeElement?.matches(".patch [data-item]"));
  await clean(page);
  assert.deepEqual(faults, []);
});
