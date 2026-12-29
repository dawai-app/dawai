// Where things stand: what the last look at all screens side by side found uneven (#2045).
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const SIZES = [{ width: 1440, height: 900 }, { width: 1080, height: 600 }];
const box = async (at: Locator) => (await at.boundingBox())!;
/** Where its words begin, however it places them. */
const words = (at: Locator) => at.evaluate((e) => {
  const range = document.createRange();
  range.selectNodeContents(e);
  return range.getBoundingClientRect().left;
});

test("in Pinned every macro's name begins where its number does", async () => {
  const { page, faults } = await gallery.open("view=Song");
  const macros = page.locator(".pinned .macro");
  await macros.first().waitFor();
  for (let i = 0; i < await macros.count(); i++) {
    const [name, reads] = await Promise.all([words(macros.nth(i).locator(".name .button")), words(macros.nth(i).locator(".reads"))]);
    assert.ok(Math.abs(name - reads) < 0.6, `${await macros.nth(i).locator(".name").innerText()}: ${name - reads} px`);
  }
  assert.deepEqual(faults, []);
});

test("\"+ Add\" for Master with no devices is as dim in Song, Clips and the mixer, and bright when pointed at", async () => {
  const seen: string[] = [];
  for (const view of ["Song", "Clips", "Mixer"]) {
    const { page, faults } = await gallery.open(`view=${view === "Mixer" ? "Sound" : view}&pretend`);
    if (view === "Mixer") await page.keyboard.press("x");
    const add = page.getByRole("button", { name: "+ Add to Master" });
    await add.waitFor();
    assert.equal(await page.getByRole("group", { name: "Master’s devices" }).getByRole("button").count(), 0, "Master has no devices");
    await page.mouse.move(0, 0);
    await settled(page);
    const colour = () => add.evaluate((e) => getComputedStyle(e).color);
    seen.push(await colour());
    await add.hover();
    await settled(page);
    assert.notEqual(await colour(), seen.at(-1), view);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
  assert.equal(new Set(seen).size, 1, seen.join(" "));
});

test("below Song, \"+ Lane\" and \"Stutter\" begin at the panel's left edge", async () => {
  for (const tab of ["automation", "fills"]) {
    const { page, faults } = await gallery.open(`view=Song&open=bass&tab=${tab}`);
    const what = tab === "fills" ? page.locator(".editor .row-head h3") : page.locator(".editor").getByRole("button", { name: "Add a lane" });
    await what.waitFor();
    await settled(page);
    // The panel's bar is as wide as the panel's inside.
    assert.equal((await box(what)).x, (await box(page.locator(".editor .bar"))).x, tab);
    assert.deepEqual(await problems(page), [], tab);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("the panel's first word stands in the same place in all views", async () => {
  for (const size of SIZES) {
    const at: number[] = [];
    for (const view of ["Song", "Clips", "Sound"]) {
      const { page, faults } = await gallery.open(`view=${view}`);
      await page.setViewportSize(size);
      const first = page.locator(".panel-shut > button, .editor .bar > button").first();
      await first.waitFor();
      await settled(page);
      at.push(await words(first));
      assert.deepEqual(faults, []);
      await gallery.done(page);
    }
    assert.ok(Math.max(...at) - Math.min(...at) < 0.6, `${size.width}: ${at}`);
  }
});

test("the browser's search and categories don't move when its list scrolls", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=folders&mac&layout=first");
  if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.setViewportSize(SIZES[1]!);
  const search = page.getByRole("searchbox", { name: "Search sounds" }), list = page.locator(".browser > .scrolls");
  await search.waitFor();
  await settled(page);
  const was = await box(search);
  await list.evaluate((e) => { e.scrollTop = 40; });
  await settled(page);
  assert.ok(await list.evaluate((e) => e.scrollTop) > 0, "it scrolls");
  assert.deepEqual(await box(search), was);
  assert.equal((await box(page.locator(".sounds-top"))).y, (await box(list)).y, "nothing of the list shows above it");

  // In an open folder, the keyboard's ring round "‹ Folders" is clear of the search.
  await list.evaluate((e) => { e.scrollTop = 0; });
  await page.locator(".sounds").getByRole("radio", { name: "Folders", exact: true }).click();
  await page.locator("#folder-1").press("Enter");
  const back = page.getByRole("button", { name: "‹ Folders" });
  await back.waitFor();
  await settled(page);
  const top = await box(page.locator(".sounds-top"));
  assert.ok((await box(back)).y - 4 >= top.y + top.height, "the ring is 4 px out");
  assert.deepEqual(faults, []);
});

test("a saved rack leaves out what's inside when only a letter or two of it would fit", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=savedracks");
  if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.locator(".sounds").getByRole("radio", { name: "Racks", exact: true }).click();
  await page.locator("#sound-rack-3").waitFor();
  for (const size of SIZES) {
    await page.setViewportSize(size);
    await settled(page);
    const seen = await page.locator(".sounds .rest > .holds").evaluateAll((all) => all.map((e) => [e.clientWidth / parseFloat(getComputedStyle(e).fontSize), getComputedStyle(e.firstElementChild!).visibility]));
    assert.ok(seen.length, "there are rows");
    // "0" is a little over half as wide as the letters are high.
    for (const [ems, shows] of seen as [number, string][]) assert.ok(shows === "visible" ? ems > 2.4 : ems < 3.6, `${size.width}: ${ems} em, ${shows}`);
  }
  assert.deepEqual(faults, []);
});

test("while mapping from a rack's knob, started by the pointer, no knob has the thick ring until it's pointed at", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const dirt = page.locator("section[data-rack] .knob [role=slider][aria-label=Dirt]").first();
  await dirt.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to…" }).click();
  await page.locator(".about-bar.ask").waitFor();
  const rings = () => page.locator(".frame [data-can].knob .face").evaluateAll((all) => all.map((e) => parseFloat(getComputedStyle(e).outlineWidth)));
  // The keyboard has gone to a knob that can be picked.
  await page.waitForFunction(() => !!document.activeElement?.closest("[data-can].knob"));
  await settled(page);
  assert.ok((await rings()).every((wide) => wide < 2), `${await rings()}`);
  await page.locator(".knob[data-can] .face").last().hover();
  await settled(page);
  assert.equal((await rings()).filter((wide) => wide > 3).length, 1, `${await rings()}`);
  assert.deepEqual(faults, []);
});
