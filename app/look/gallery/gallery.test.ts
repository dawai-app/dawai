import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../check-screen.ts";
import { openGallery } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>, page: Page;
const faults: string[] = [];
before(async () => {
  gallery = await openGallery();
  page = await gallery.browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on("pageerror", (e) => faults.push(e.message));
  page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
  await page.goto(gallery.url + "?still");
});
after(() => gallery.close());

test("every control is readable, and can be reached by keyboard", async () => {
  assert.deepEqual(await problems(page), []);
});

test("a knob: arrows, fine steps, ends, back to its start, and typing", async () => {
  const knob = page.getByRole("slider", { name: "Energy" }).first();
  const reads = () => knob.getAttribute("aria-valuetext");
  await knob.focus();
  await page.keyboard.press("ArrowUp");
  assert.equal(await reads(), "36 %");
  await page.keyboard.press("PageUp");
  assert.equal(await reads(), "46 %");
  await page.keyboard.press("End");
  assert.equal(await reads(), "100 %");
  await page.keyboard.press("Delete");
  assert.equal(await reads(), "35 %");
  await page.keyboard.press("Enter");
  await page.keyboard.type("900");
  await page.keyboard.press("Enter");
  assert.equal(await page.getByRole("alert").filter({ hasText: "0 to 100" }).count(), 1);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("80");
  await page.keyboard.press("Enter");
  assert.equal(await reads(), "80 %");
  assert.ok(await knob.evaluate((e) => e === document.activeElement), "focus comes back to the knob");
});

test("a knob: dragging, and Escape puts it back", async () => {
  const knob = page.getByRole("slider", { name: "Dirt" });
  await knob.scrollIntoViewIfNeeded();
  const box = (await knob.boundingBox())!, before = await knob.getAttribute("aria-valuenow");
  await page.mouse.move(box.x + 30, box.y + 30);
  await page.mouse.down();
  await page.mouse.move(box.x + 30, box.y - 50);
  assert.notEqual(await knob.getAttribute("aria-valuenow"), before);
  await page.keyboard.press("Escape");
  assert.equal(await knob.getAttribute("aria-valuenow"), before);
  await page.mouse.up();
});

test("a grid and a list: one Tab stop, and arrows inside", async () => {
  const focused = () => page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent ?? "");
  await page.getByRole("button", { name: /^Four floor/ }).focus();
  await page.keyboard.press("ArrowRight");
  assert.match(await focused(), /^Sixteens/);
  await page.keyboard.press("ArrowDown");
  assert.match(await focused(), /^Rain on tin/);
  const list = page.getByRole("list", { name: "What’s happened" });
  await list.getByRole("listitem").first().focus();
  await page.keyboard.press("ArrowDown");
  assert.match(await focused(), /^Moss/);
  await page.keyboard.press("Enter");
  assert.ok(await page.getByText("12 notes removed").isVisible());
  await page.keyboard.press("ArrowRight");
  assert.match(await focused(), /^Undo: made the bass/);
});

test("a menu: opens, moves with arrows, and gives focus back", async () => {
  const button = page.getByRole("button", { name: "Answer", exact: true });
  await button.focus();
  await page.keyboard.press("Enter");
  const menu = page.getByRole("menu", { name: "Clip Answer" });
  await page.waitForFunction(() => document.activeElement?.role === "menuitem");
  await page.keyboard.press("ArrowDown");
  assert.ok(await menu.getByRole("menuitem", { name: "Duplicate" }).evaluate((e) => e === document.activeElement));
  assert.deepEqual(await problems(page).then((all) => all.filter((p) => !p.startsWith("Tab never"))), [], "with the menu open");
  await button.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  assert.ok(await button.evaluate((e) => e === document.activeElement), "focus comes back to the button");
});

test("nothing failed in the page along the way", () => assert.deepEqual(faults, []));
