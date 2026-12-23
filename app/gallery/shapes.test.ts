// Points on a shape and cuts in a sample: by keyboard, by mouse, and one step to undo for each change.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Locator, Page } from "playwright";
import { openGallery, settled } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>;
before(async () => { gallery = await openGallery(); });
after(() => gallery.close());

async function open(says: string) {
  const { page, faults } = await gallery.open(""), item = page.locator(".item", { hasText: says }).first();
  await item.scrollIntoViewIfNeeded();
  return { page, faults, item, steps: async () => (await item.getByText(/^Steps to undo/).textContent())!.slice(15) };
}
const middle = async (at: Locator) => { const r = (await at.boundingBox())!; return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
const held = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));

test("a shape by keyboard: arrows go between points, Option moves one, Enter types", async () => {
  const { page, faults, item, steps } = await open("An envelope."), point = (name: string) => item.getByRole("button", { name: new RegExp(`^${name}`) });
  await point("Attack").focus();
  await page.keyboard.press("ArrowRight");
  assert.equal(await held(page), "Decay, 96 ms to 55 %");
  await page.keyboard.down("Alt");
  await page.keyboard.press("ArrowUp", { delay: 0 });
  await page.keyboard.up("Alt");
  assert.equal(await held(page), "Decay, 96 ms to 56 %");
  assert.equal(await steps(), "1");
  await page.keyboard.press("Enter");
  await page.keyboard.type("quick");
  await page.keyboard.press("Enter");
  assert.ok(await item.getByRole("alert").isVisible(), "says what it wants");
  await item.getByRole("textbox").fill("30 %");
  await page.keyboard.press("Enter");
  assert.equal(await held(page), "Decay, 96 ms to 30 %");
  await page.keyboard.press("End");
  assert.match((await held(page))!, /^Release/);
  assert.deepEqual(faults, []);
  await page.context().close();
});

test("a shape by mouse: a drag is one step, Escape puts it back, and of two together the nearest is taken", async () => {
  const { page, item, steps } = await open("An envelope."), decay = item.getByRole("button", { name: /^Decay/ }), at = await middle(decay);
  await page.mouse.move(at.x + 5, at.y + 3);
  await page.mouse.down();
  await page.mouse.move(at.x + 15, at.y - 20);
  await page.mouse.move(at.x + 25, at.y - 30);
  const now = await decay.getAttribute("aria-label");
  await page.mouse.up();
  assert.notEqual(now, "Decay, 96 ms to 55 %");
  assert.equal(await steps(), "1");
  const next = await middle(decay);
  assert.ok(Math.abs(next.x - at.x - 20) < 2 && Math.abs(next.y - at.y + 33) < 2, "it stays under the hand");
  await page.mouse.move(next.x, next.y);
  await page.mouse.down();
  await page.mouse.move(next.x + 30, next.y + 30);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  assert.equal(await decay.getAttribute("aria-label"), now);
  assert.equal(await steps(), "1");
  await page.context().close();
});

test("cuts: added, moved and removed by keyboard and by mouse, and the keyboard stays among them", async () => {
  const { page, faults, item, steps } = await open("Cuts. Double-click"), cuts = item.locator(".cut"), wave = (await item.locator(".waveform").boundingBox())!;
  await cuts.first().focus();
  await page.keyboard.press("Enter");
  assert.equal(await cuts.count(), 8);
  await settled(page);
  assert.equal(await held(page), "Cut 2, 0.73 s", "the new one, halfway to the next");
  await page.keyboard.press("Alt+ArrowRight");
  assert.equal(await held(page), "Cut 2, 0.77 s");
  await page.keyboard.press("Delete");
  assert.equal(await cuts.count(), 7);
  await settled(page);
  assert.match((await held(page))!, /^Cut 2, 0.9/, "the next one");
  assert.equal(await steps(), "3");
  await page.mouse.dblclick(wave.x + wave.width * 0.31, wave.y + 90);
  assert.equal(await cuts.count(), 8);
  await page.mouse.move(wave.x + wave.width * 0.31 + 4, wave.y + 90);
  await page.mouse.down();
  await page.mouse.move(wave.x + wave.width * 0.34 + 4, wave.y + 90);
  await page.mouse.up();
  assert.ok(await item.getByRole("button", { name: /, 1.3\d s$/ }).count(), "dragged");
  assert.equal(await steps(), "5");
  assert.deepEqual(faults, []);
  await page.context().close();
});

test("the editor's top edge: by keyboard, by mouse, back to usual, and the same in Clips and Sound", async () => {
  const { page } = await gallery.open("view=Sound&tab=Sound"), edge = page.getByRole("slider", { name: "Height of the editor" }), high = async () => (await page.locator(".editor").boundingBox())!.height;
  assert.equal(await high(), 344);
  await edge.press("Home");
  assert.equal(await high(), 180);
  const at = await middle(edge);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x, at.y - 100);
  await page.mouse.up();
  assert.equal(await high(), 280);
  await page.keyboard.press("2");
  assert.equal(await high(), 280);
  await page.setViewportSize({ width: 1080, height: 560 });
  await settled(page);
  assert.ok(await page.locator(".clips").evaluate((e) => e.clientHeight >= 200), "a small window still shows what's above it");
  await page.setViewportSize({ width: 1440, height: 900 });
  await settled(page);
  assert.equal(await high(), 280, "and it comes back");
  await edge.press("Delete");
  assert.equal(await high(), 344);
  await page.context().close();
});

test("cuts close together: the nearest is taken, also beside and under a handle", async () => {
  const { page } = await gallery.open(""), item = page.locator(".item", { hasText: "64 slices" }).first();
  await item.scrollIntoViewIfNeeded();
  const wave = (await item.locator(".waveform").boundingBox())!, gap = wave.width / 64, taken = async (x: number, y = 90) => {
    await page.mouse.move(wave.x + x, wave.y + y);
    await page.mouse.down();
    await page.mouse.up();
    return held(page);
  };
  assert.match((await taken(gap * 10 + 2))!, /^Cut 10,/);
  assert.match((await taken(gap * 10 + 5))!, /^Cut 11,/);
  assert.match((await taken(gap - 2))!, /^Cut 1,/, "beside Start, and nearer than it");
  assert.match((await taken(1))!, /Start$/);
  await page.context().close();
});

test("someone else changes the cuts: the keyboard stays among them, and never leaves for a new one", async () => {
  const { page, item } = await open("Cuts. Double-click"), change = (f: string) => page.evaluate((f) => (window as unknown as { cuts: (f: unknown) => void }).cuts(new Function("all", `return ${f}`)), f);
  await item.locator(".cut").nth(2).focus();
  await change("all.filter((c) => c.id !== 's2')");
  await settled(page);
  assert.equal(await held(page), "Cut 3, 1.95 s");
  await page.evaluate(() => (window as unknown as { refuse: (yes: boolean) => void }).refuse(true));
  await page.keyboard.press("Enter"); // refused
  await change("[...all, { id: 'theirs', at: 0.9 }]");
  await settled(page);
  assert.equal(await held(page), "Cut 3, 1.95 s");
  await page.context().close();
});

test("the editor back to its usual height in a small window: it's usual again when the window grows", async () => {
  const { page } = await gallery.open("view=Sound&tab=Sound"), edge = page.getByRole("slider", { name: "Height of the editor" });
  await edge.press("Home");
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  await edge.press("Delete");
  await page.setViewportSize({ width: 1440, height: 900 });
  await settled(page);
  assert.equal((await page.locator(".editor").boundingBox())!.height, 344);
  await page.context().close();
});
