import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { openGallery, settled } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>, page: Page;
let faults: string[];
before(async () => {
  gallery = await openGallery();
  ({ page, faults } = await gallery.open(""));
});
after(() => gallery.close());

test("every control is readable, and can be reached by keyboard", async () => {
  assert.deepEqual(await problems(page), []);
});

test("a quiet button that's off doesn't light up when pointed at", async () => {
  const button = page.getByRole("button", { name: "Freeze", exact: true }), look = () => button.evaluate((e) => { const { color, backgroundColor } = getComputedStyle(e); return [color, backgroundColor]; }), was = await look();
  await button.hover();
  assert.deepEqual(await look(), was);
});

test("a word that can be pressed is bright", async () => {
  const [ink, ...seen] = await page.locator(".button.quiet:not(:disabled, [data-cannot], [aria-pressed=true])").evaluateAll((all) => [getComputedStyle(document.body).color, ...all.filter((e) => !e.closest("[data-off]")).map((e) => getComputedStyle(e).color)]);
  assert.ok(seen.length > 10);
  assert.deepEqual([...new Set(seen)], [ink]);
});

test("a level is the same size with a meter and without one", async () => {
  const size = (name: string) => page.locator(".level", { has: page.getByRole("slider", { name, exact: true }) }).evaluate((e) => { const slot = e.querySelector(".slot")!.getBoundingClientRect(), all = e.getBoundingClientRect(); return [all.height, slot.height, slot.top - all.top, getComputedStyle(e).borderBottomWidth]; });
  assert.deepEqual(await size("Pad level"), await size("Track 1 level"));
  assert.deepEqual(await size("Strings level"), await size("Bass level"), "on its side");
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
  assert.deepEqual(await problems(page), [], "while a value is being typed");
  await knob.focus(); // the check went through the page with Tab, which leaves the box
  await page.keyboard.press("Enter");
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
  await settled(page);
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
  await list.locator("[data-item]").first().focus(); // the first is a day, which the arrows pass by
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
  assert.deepEqual(await problems(page), [], "with the menu open");
  await button.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  assert.ok(await button.evaluate((e) => e === document.activeElement), "focus comes back to the button");
});

test("a menu at the pointer: Rename keeps the keyboard", async () => {
  await page.getByRole("button", { name: "Bass", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  const name = page.getByRole("textbox", { name: "Track name" });
  await page.waitForFunction(() => !document.querySelector(".at-pointer"));
  await page.keyboard.type("Sub");
  assert.equal(await name.inputValue(), "Sub");
  await page.keyboard.press("Enter");
  assert.ok(await page.getByRole("button", { name: "Sub", exact: true }).isVisible());
});

test("a name that's taken: says so under it, and stays open", async () => {
  await page.getByRole("button", { name: "Sub", exact: true }).press("Enter");
  const name = page.getByRole("textbox", { name: "Track name" });
  await name.fill("Kick");
  await name.press("Enter");
  assert.ok(await page.getByRole("alert").filter({ hasText: "There’s a Kick already." }).isVisible());
  await name.fill("Low");
  await name.press("Enter");
  await page.getByRole("button", { name: "Low", exact: true }).waitFor();
});

test("lines with controls: the name chooses the line or can be changed, and each control says whose it is", async () => {
  await page.getByRole("list", { name: "Recordings" }).getByRole("button", { name: "Hat", exact: true }).click();
  assert.equal(await page.getByRole("list", { name: "Recordings" }).locator("[aria-current]").filter({ hasText: "Hat" }).count(), 1);
  const rows = page.getByRole("list", { name: "Rows" });
  await rows.getByRole("button", { name: "Kick", exact: true }).click();
  await rows.getByRole("textbox", { name: "Row name" }).fill("Boom");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.equal(await rows.getByRole("button", { name: "Boom", exact: true }).evaluate((e) => e === document.activeElement), true, "the keyboard is on the name again");
  assert.equal(await rows.getByRole("textbox", { name: "Boom: note" }).inputValue(), "C1");
  await rows.getByRole("button", { name: "Remove Boom" }).click();
  assert.equal(await rows.getByRole("button", { name: /^Remove/ }).count(), 2);
});

test("a taken name, then a click elsewhere: it asks once more, and the next click leaves the old name", async () => {
  await page.getByRole("button", { name: "Low", exact: true }).press("Enter");
  const name = page.getByRole("textbox", { name: "Track name" }), away = page.getByRole("heading", { name: "Colour", exact: true });
  await name.fill("Kick");
  await away.click();
  await page.getByRole("alert").filter({ hasText: "There’s a Kick already." }).waitFor();
  await page.waitForFunction(() => document.activeElement?.matches("input.rename"));
  await away.click();
  await page.getByRole("button", { name: "Low", exact: true }).waitFor();
});

test("a list: keeps its place when a button changes, and remembers where it was clicked", async () => {
  const name = () => page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent ?? "");
  await page.getByRole("button", { name: "Start: Drifting grains" }).focus();
  await page.keyboard.press("Enter");
  assert.equal(await name(), "Stop: Drifting grains");
  await page.keyboard.press("ArrowUp");
  assert.match(await name(), /^Pico.*Hat variations/);
  await page.getByText("wrote “Offbeat” for Hats").click();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  assert.match(await name(), /^Pico.*Offbeat/);
});

test("handles on a sample: one step to undo a drag or a held key, Escape puts it back", async () => {
  const start = page.getByRole("slider", { name: "Rain on tin: Start" }), at = async () => Number(await start.getAttribute("aria-valuenow"));
  const steps = async () => Number((await page.locator(".item", { hasText: "Handles work with the arrow keys" }).getByText(/^Steps to undo/).textContent())!.match(/\d+/)![0]);
  await start.scrollIntoViewIfNeeded();
  const box = (await start.boundingBox())!, x = box.x + 12, y = box.y + 50;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.up();
  assert.equal(await steps(), 0, "a click without a move isn't a change");
  await page.mouse.down({ button: "right" });
  await page.mouse.move(x + 60, y);
  await page.mouse.up({ button: "right" });
  await settled(page);
  assert.equal(await at(), 12, "the right button doesn't drag");
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y);
  await settled(page);
  assert.equal(await at(), 25);
  await page.keyboard.press("Escape");
  assert.equal(await at(), 12);
  await page.mouse.up();
  assert.equal(await steps(), 0);
  for (let i = 0; i < 10; i++) await page.keyboard.down("ArrowRight");
  await page.keyboard.up("ArrowRight");
  assert.equal(await at(), 22);
  assert.equal(await steps(), 1);
  await page.mouse.move(x + 46, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y);
  await settled(page);
  const there = await at();
  await start.dispatchEvent("pointercancel");
  await page.mouse.move(x + 200, y);
  await settled(page);
  assert.equal(await at(), there, "a drag the system cancels is over");
  await page.mouse.up();
  assert.equal(await steps(), 2);
});

test("a grid: End goes to the last in its row, even when the row isn't full", async () => {
  const name = () => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));
  await page.getByRole("button", { name: /^Four floor/ }).focus();
  await page.keyboard.press("End");
  assert.match((await name())!, /^Bell line/);
  await page.getByRole("button", { name: /^Reply/ }).focus();
  await page.keyboard.press("End");
  assert.match((await name())!, /^Reply/);
  await page.keyboard.press("ArrowUp");
  assert.match((await name())!, /^Offbeat/);
});

test("Escape stops picking", async () => {
  const connect = page.getByRole("button", { name: "Connect Energy" }), picking = page.getByText("Pick what Energy should move");
  if (await picking.isVisible()) await page.keyboard.press("Escape"); // unless an Escape further up did it
  await connect.click();
  assert.ok(await picking.isVisible());
  await page.keyboard.press("Escape");
  await connect.waitFor();
  assert.ok(!(await picking.isVisible()));
});

test("nothing failed in the page along the way", () => assert.deepEqual(faults, []));
