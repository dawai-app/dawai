// The loudness button that stands with Master, and what its panel adds to what the Master tab had, against a program that
// stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, loudness, type Its } from "./pretending.ts";
import type { Measuring } from "../link/messages.ts";

const gallery = theGallery();
const buttons = (page: Page) => page.locator(".button.lufs:visible");
const reads = (page: Page, text: string) => page.waitForFunction((text) => [...document.querySelectorAll<HTMLElement>(".button.lufs")].filter((e) => e.checkVisibility()).every((e) => e.textContent === text), text);
const playing = (page: Page, on: boolean) => page.evaluate((on) => { const p = (window as unknown as Its).pretend; p.playback = { ...p.playback, playing: on }; p.say({ is: "playback", playback: p.playback }); }, on);
/** dawai says where the song is, and how loud the last 3 seconds were. */
const loud = (page: Page, is?: number) => page.evaluate((is) => { const p = (window as unknown as Its).pretend; p.loud = is; p.place(0, 0, undefined, {}); }, is);

test("the button stands with Master everywhere, and its number moves only while the song plays", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const where = async (place: string, at: string) => {
    await buttons(page).first().waitFor();
    assert.equal(await buttons(page).count(), 1, place);
    assert.equal(await page.locator(`${at} .button.lufs`).count(), 1, place);
    await playing(page, true);
    await loud(page, -9.4);
    await reads(page, "−9.4 LUFS");
    await loud(page, -12);
    await reads(page, "−12.0 LUFS");
    // At first and in silence dawai leaves it out.
    await loud(page);
    await reads(page, "– LUFS");
    await loud(page, -9.4);
    await reads(page, "−9.4 LUFS");
    await playing(page, false);
    await reads(page, "– LUFS");
    await settled(page);
    assert.deepEqual(await problems(page), [], place);
  };
  await where("Master's row in Song", ".master-row");
  await page.keyboard.press("x");
  await page.locator(".mx-panel .mx-master").waitFor();
  await where("Song's mixer", ".mx-panel .mx-master");
  await page.keyboard.press("x");
  await page.getByRole("tablist", { name: "View" }).getByRole("tab", { name: "Clips" }).click();
  await where("Clips", ".clips-master");
  await page.getByRole("tablist", { name: "View" }).getByRole("tab", { name: "Sound" }).click();
  await page.locator(".graph-rail [data-track-name=main]").click();
  await where("the end of Master's graph", ".graph-end");
  await page.getByRole("tab", { name: "Whole song" }).click();
  await where("Master's card in the whole song", ".song-card.master");
  // It's never read out as it changes.
  assert.equal(await page.evaluate(() => !!document.querySelector(".button.lufs")!.closest("[aria-live], [role=status], [role=timer]")), false);
  assert.deepEqual(faults, []);
});

test("the panel says which bars were measured and when, and offers to measure again once the song has changed", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const panel = await loudness(page), part = panel.locator(".mastering"), again = part.getByRole("button", { name: "Measure again" });
  const ends = (value: number) => page.evaluate((value) => { const p = (window as unknown as Its).pretend; p.measuring({ ...(p.measured as Measuring), how: "done", found: { loudness: value, peak: -1, over: 0, balance: [null, null, null, null, null, null], tracks: [] } } as Measuring); }, value);
  await panel.getByRole("button", { name: "Measure", exact: true }).click();
  await panel.getByRole("progressbar", { name: "Measuring" }).waitFor();
  await ends(-9.4);
  await part.getByText("−9.4 LUFS").waitFor();
  await part.getByText(/^Bars 1–8, at \d\d:\d\d$/).waitFor();
  assert.equal(await again.count(), 0);
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "hidden" });
  // The panel can be gone a moment before the keyboard is back.
  await page.waitForFunction(() => !!document.activeElement?.matches(".button.lufs"), undefined, { timeout: 5000 });
  await page.getByRole("button", { name: "Mute Bass" }).click();
  await answered(page);
  await buttons(page).press("Enter");
  await part.getByText("before a change").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await again.press("Enter");
  await panel.getByRole("progressbar", { name: "Measuring" }).waitFor();
  await ends(-10.1);
  await part.getByText("−10.1 LUFS").waitFor();
  await again.waitFor({ state: "detached" });
  await answered(page);
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest(".loudness-panel")), true, "the keyboard stays in the panel");
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "measure").length), 2);
  // It's all there at the smallest size, scrolled if need be.
  await page.setViewportSize({ width: 1080, height: 600 });
  await page.keyboard.press("Escape");
  await buttons(page).press("Enter");
  await panel.getByRole("button", { name: "Export stems…" }).waitFor();
  await settled(page);
  const box = (await panel.boundingBox())!;
  assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= 1080 && box.y + box.height <= 600, JSON.stringify(box));
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("one that was there when the window opened says its bars and no time", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend", async (page) => { await page.addInitScript(() => {
    // Before the window has connected: dawai already has a measurement.
    let it: unknown;
    Object.defineProperty(window, "pretend", { get: () => it, set: (p) => { it = p; p.measured = { measuring: 1, what: "song", bars: { first: 1, last: 8 }, after: 1e9, how: "done", found: { loudness: -9.4, peak: -1, over: 0, balance: [null, null, null, null, null, null], tracks: [] } }; } });
  }); });
  const part = (await loudness(page)).locator(".mastering");
  await part.getByText("Bars 1–8", { exact: true }).waitFor();
  assert.deepEqual(faults, []);
});
