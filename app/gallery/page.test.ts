// The page never scrolls, up or sideways: only the panels in it do. On every view, with the browser and each tab at the right.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { answered, frames, type Its } from "./pretending.ts";
import type { Measured, Measuring } from "../link/messages.ts";
import type { Id } from "../link/records.ts";

const gallery = theGallery();
// The second is as small as the window is tried: there the panels hold far more than they show.
const SIZES = [{ width: 1440, height: 900 }, { width: 1080, height: 600 }];
const TABS = ["Agents", "Master"];

/** The page is no bigger than the window, and wheeling over the top bar moves nothing. */
async function still(page: Page, where: string) {
  await page.mouse.move(400, 20);
  await page.mouse.wheel(2000, 2000);
  await frames(page);
  await settled(page);
  const found = await page.evaluate(() => {
    const page = document.scrollingElement!, frame = document.querySelector(".frame")!;
    // What's placed on the page itself and reaches past the window: it's what would make the page bigger.
    const culprits = [...document.body.querySelectorAll<HTMLElement>("*")].filter((e) => e.offsetParent === document.body
      && getComputedStyle(e).position === "absolute" && (e.getBoundingClientRect().bottom + scrollY > innerHeight || e.getBoundingClientRect().right + scrollX > innerWidth));
    return { wider: page.scrollWidth - page.clientWidth, taller: page.scrollHeight - page.clientHeight, scrolled: [scrollX, scrollY, frame.scrollLeft, frame.scrollTop], culprits: culprits.map((e) => e.outerHTML.slice(0, 90)) };
  });
  assert.deepEqual(found, { wider: 0, taller: 0, scrolled: [0, 0, 0, 0], culprits: [] }, where);
}

/** dawai has measured, with clashes, so the Master tab holds as much as it can. */
async function measure(page: Page) {
  await page.getByRole("button", { name: "Measure", exact: true }).click();
  await page.getByRole("progressbar", { name: "Measuring" }).waitFor();
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its, now = pretend.measured as Measuring;
    const all = [...pretend.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [t.id as Id] : []));
    const found: Measured = { loudness: -12, peak: -1, over: 0, balance: [-9, -4, -11, -10, -14, null], tracks: all.map((id) => ({ id, notes: 16, on_kick: 12 })),
      clashes: [0, 1, 2].map((i) => ({ tracks: [all[0]!, all[1]!], hz: { from: 45 + i, to: 90 }, at: [{ from: 4, to: 4.5 }] })) };
    pretend.measuring({ ...now, how: "done", found });
  });
  await page.locator(".measurements").getByRole("button", { name: "Compare with this" }).waitFor();
  await answered(page);
}

test("with everything measured, going to the last of it moves the panel and not the page", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  for (const size of SIZES) {
    await page.setViewportSize(size);
    await page.getByRole("tab", { name: "Master" }).click();
    await measure(page);
    await still(page, `measured, ${size.height} high`);
    await page.locator(".measurements").getByRole("button", { name: "Compare with this" }).scrollIntoViewIfNeeded();
    await still(page, `at the end of the measurements, ${size.height} high`);
    await page.getByRole("button", { name: "Compare with this" }).focus();
    await still(page, `keyboard at the end, ${size.height} high`);
  }
  assert.deepEqual(faults, []);
});

test("on every view, with each tab open", async () => {
  for (const ask of ["view=Song&state=full", "view=Clips&state=full", "view=Sound&state=full&open=bass", "view=Clips&state=long&open=bass&tab=Notes", "view=Song&state=empty"]) {
    const { page, faults } = await gallery.open(ask);
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await settled(page); // a narrow window shuts one of the two
      const panel = (name: string) => page.getByRole("button", { name, exact: true });
      for (const tab of TABS) {
        if ((await panel("Agents").getAttribute("aria-pressed")) !== "true") await panel("Agents").click();
        await page.getByRole("tab", { name: tab }).click();
        await settled(page);
        await still(page, `${ask}, ${tab}, ${size.height} high`);
      }
      if ((await panel("Browser").getAttribute("aria-pressed")) !== "true") await panel("Browser").click();
      await settled(page);
      await still(page, `${ask}, browser, ${size.height} high`);
    }
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});
