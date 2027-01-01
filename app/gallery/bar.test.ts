// The bar at the bottom: what's pointed at or reached by keyboard, with no hint box.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, knob, pretend } from "./pretending.ts";

const gallery = theGallery();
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

test("a track's name reached by the keyboard is in the bar, and no box comes however long it rests", async () => {
  const { page, faults } = await gallery.own("view=Sound", (page) => page.clock.install()), name = page.locator(".graph-rail .track-name").first();
  await name.focus();
  await page.clock.runFor(2000);
  await says(page, (await name.getAttribute("aria-label"))!);
  assert.equal(await page.locator(":popover-open, [title]").count(), 0);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a button that's switched off says why too", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&tab=notes"), quantize = page.getByRole("button", { name: "Quantize", exact: true });
  await page.getByRole("button", { name: /^Grid: / }).first().waitFor();
  await quantize.evaluate((e: HTMLButtonElement) => { e.disabled = true; e.setAttribute("data-hint", "The grid is off"); });
  await quantize.hover({ force: true });
  await says(page, "QuantizeThe grid is off");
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

test("in a small window a line too long runs to the edge: the name gives way first, the value stays", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.setViewportSize({ width: 1080, height: 600 });
  const face = knob(page);
  await face.hover();
  await page.waitForFunction(() => document.querySelector(".about-bar b")!.textContent === "Energy");
  const widths = () => page.evaluate(() => {
    const foot = document.querySelector(".about-bar")!.getBoundingClientRect(), [b, value, hint] = [...document.querySelector(".about-bar p")!.children] as HTMLElement[];
    return { top: foot.top, height: foot.height, name: b!.clientWidth, value: [value!.clientWidth, value!.scrollWidth], right: hint!.getBoundingClientRect().right, cut: hint!.scrollWidth > hint!.clientWidth, ends: getComputedStyle(hint!).textOverflow };
  });
  const short = await widths();
  assert.deepEqual([short.height, short.top], [28, 572]);
  // On what's round the knob: what's on the knob itself is written by the knob.
  await face.evaluate((e) => e.parentElement!.setAttribute("data-hint", "A very long reason. ".repeat(30)));
  await page.waitForFunction(() => document.querySelector(".about-bar i")!.textContent!.includes("very long"));
  const long = await widths();
  assert.ok(long.name < 2 && long.cut && long.right > 1040 && long.right <= 1068, JSON.stringify(long));
  assert.deepEqual([long.value[0], long.ends], [long.value[1], "ellipsis"]);
  assert.deepEqual(faults, []);
});

test("with the pointer or the keyboard left on something the page rests, and the bar still follows", async () => {
  const { page, faults } = await gallery.own("view=Song", (page) => page.clock.install()), stop = page.getByRole("button", { name: "Stop", exact: true });
  /** How many frames the page asks for in a second, once nothing has happened for a while. */
  const asked = async () => {
    await page.clock.runFor(5000);
    await page.evaluate(() => {
      const w = window as unknown as { asked: number; real?: typeof requestAnimationFrame };
      const real = (w.real ??= requestAnimationFrame);
      w.asked = 0;
      window.requestAnimationFrame = (f) => { w.asked++; return real(f); };
    });
    await page.clock.runFor(1000);
    return page.evaluate(() => (window as unknown as { asked: number }).asked);
  };
  for (const [how, reach] of [["pointer", () => stop.hover()], ["keyboard", async () => { await page.mouse.move(-1, -1); await stop.focus(); }]] as const) {
    await reach();
    await says(page, "Stop");
    const frames = await asked();
    assert.ok(frames < 30, `${how}: ${frames} frames asked for in a second, of 60`); // ten steps, and room for a busy computer
    // Changed with nothing to stir the clock: it's still read, at the next of its steps.
    await stop.evaluate((e, how) => e.setAttribute("data-hint", how), how);
    await page.clock.runFor(200);
    await says(page, `Stop${how}`);
    await stop.evaluate((e) => e.removeAttribute("data-hint"));
  }
  assert.deepEqual(faults, []);
});
