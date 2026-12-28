// The bar at the bottom: what's pointed at or reached by keyboard, with no hint box.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, knob, pretend } from "./pretending.ts";

const gallery = theGallery();
const bar = (page: Page) => page.locator(".about-bar p");
/** The bar says `words`, once it has been drawn. */
const says = (page: Page, words: string) => page.waitForFunction((words) => document.querySelector(".about-bar p")!.textContent === words, words);

test("it says what's pointed at or reached, and why it can't be pressed", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), back = page.getByRole("button", { name: "Back to “Intro”, bar 1" }).or(page.locator(".goto-back button"));
  await back.waitFor();
  await says(page, "");
  await back.hover();
  await says(page, `Back${await back.getAttribute("data-hint")}`);
  assert.deepEqual([await back.getAttribute("title"), await back.getAttribute("aria-description")], [null, await back.getAttribute("data-hint")], "no box of the Mac's, and it's still read");
  await page.mouse.move(-1, -1);
  await says(page, "");

  await pretend(page, (p) => { p.takes = p.takes.filter((t) => t !== "keep"); p.cut(); });
  await page.locator('[data-cannot][aria-label="Capture"]').focus();
  await says(page, "Capturedawai can’t do this yet.");
  assert.equal(await page.locator(".key-hint:popover-open").count(), 0);
  await page.locator('[data-cannot][aria-label="Capture"]').blur();
  await says(page, "");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a knob's number moves in it while the knob does", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), face = knob(page), box = (await face.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  const shown = () => face.locator("xpath=..").locator(".reads").textContent();
  await page.mouse.move(x, y);
  await says(page, `Energy${await shown()}`);
  const before = await shown();
  await page.mouse.down();
  await page.mouse.move(x, y - 60, { steps: 5 });
  await page.waitForFunction((before) => { const p = document.querySelector(".about-bar p")!.textContent!; return p.startsWith("Energy") && p !== `Energy${before}`; }, before);
  await says(page, `Energy${await shown()}`);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(faults, []);
});

test("in a small window a long line ends in …, in the left half, and notices stand above it", async () => {
  const { page, faults } = await gallery.open("view=Song&state=away");
  await page.setViewportSize({ width: 1080, height: 600 });
  const back = page.getByRole("button", { name: "Back to Song" });
  await back.evaluate((e) => e.setAttribute("data-hint", "A very long hint. ".repeat(30)));
  await back.hover();
  await page.waitForFunction(() => document.querySelector(".about-bar p")!.textContent!.includes("very long"));
  const [at, line, cut] = await page.evaluate(() => {
    const foot = document.querySelector(".about-bar")!.getBoundingClientRect(), p = document.querySelector(".about-bar p")!;
    return [{ top: foot.top, height: foot.height }, p.getBoundingClientRect().right, p.scrollWidth > p.clientWidth] as const;
  });
  assert.deepEqual([at.height, at.top], [28, 572]);
  assert.ok(line <= 540 && cut, `${line}`);
  assert.deepEqual(await bar(page).evaluate((p) => getComputedStyle(p).textOverflow), "ellipsis");
  assert.deepEqual(faults, []);
});
