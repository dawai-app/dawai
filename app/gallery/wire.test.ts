// A patch: connecting by dragging from a box's edge.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { openGallery, settled } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>;
before(async () => { gallery = await openGallery(); });
after(() => gallery.close());

/** With room for all of it, unless it should scroll. */
async function opened(width = 1400) {
  const { page, faults } = await gallery.open("patch");
  page.setDefaultTimeout(8000);
  await page.addStyleTag({ content: `.patch-page { width: ${width}px !important; height: 620px !important }` });
  await settled(page);
  return { page, faults };
}
const box = (page: Page, id: string) => page.locator(`[data-place="${id}"]`), head = (page: Page, id: string) => box(page, id).locator(".node > [data-item]");
const steps = async (page: Page) => Number((await page.locator(".steps").innerText()).match(/\d+/)![0]);
const cables = (page: Page) => page.locator("[data-grip]").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")!));
const pulled = (page: Page) => page.locator(".cables.pulled path");
/** Takes hold of its edge, and goes to a knob or the top of a box. */
async function pull(page: Page, from: string, to?: string, knob?: string) {
  await head(page, from).hover();
  const e = (await box(page, from).locator("> [data-out]").boundingBox())!;
  await page.mouse.move(e.x + e.width / 2, e.y + e.height / 2);
  await page.mouse.down();
  await page.mouse.move(e.x + e.width / 2 + 9, e.y + e.height / 2 + 9);
  if (to) await over(page, to, knob);
}
async function over(page: Page, to: string, knob?: string) {
  const r = (await (knob ? box(page, to).getByRole("slider", { name: knob }) : head(page, to)).boundingBox())!;
  await page.mouse.move(r.x + r.width * (knob ? 0.5 : 0.3), r.y + r.height / 2, { steps: 3 });
  await settled(page);
}

test("from a box's edge to another box: it shows where it can go, connects them in one step, and moves nothing", async () => {
  const { page, faults } = await opened(), edge = box(page, "click").locator("> [data-out]"), seen = () => edge.evaluate((e) => getComputedStyle(e).opacity);
  assert.equal(await seen(), "0");
  await head(page, "click").hover();
  assert.equal(await seen(), "1");
  assert.deepEqual(await problems(page), []);
  const was = await box(page, "click").boundingBox(), before = await cables(page);
  await pull(page, "click", "echo");
  assert.match((await pulled(page).getAttribute("class"))!, /drawing/);
  const picks = await page.locator("[data-place]").evaluateAll((all) => Object.fromEntries(all.map((e) => [(e as HTMLElement).dataset.place, (e as HTMLElement).dataset.pick])));
  assert.deepEqual([picks.echo, picks.compressor, picks.mixer, picks.phaser, picks.saw, picks.room, picks.click], ["over", "can", "can", "cannot", "cannot", "cannot", undefined]);
  await page.mouse.up();
  await settled(page);
  assert.deepEqual((await cables(page)).filter((c) => !before.includes(c)), ["Sound from Click to Echo"]);
  assert.deepEqual([await steps(page), await box(page, "click").boundingBox(), await pulled(page).count(), await page.locator("[data-pick]").count()], [1, was, 0, 0]);
  assert.deepEqual(faults, []);
  await page.context().close();
});

test("where it can't go it's red and says why, and letting go there, beside everything, or after Escape does nothing", async () => {
  const { page } = await opened(), before = await cables(page), why = page.locator(".board .why");
  const same = async (what: string) => { await settled(page); assert.deepEqual([await steps(page), await cables(page), await pulled(page).count()], [0, before, 0], what); };
  await pull(page, "compressor", "phaser");
  assert.match((await pulled(page).getAttribute("class"))!, /refused/);
  assert.equal(await why.textContent(), "would make a loop: Phaser > Echo > Room > Compressor > Phaser");
  const w = (await why.boundingBox())!, window = (await page.locator(".board > .window").boundingBox())!;
  assert.ok(w.x >= window.x && w.x + w.width <= window.x + window.width, "its words are in sight");
  await page.mouse.up();
  await same("on what it can't go to");
  // The words stay in sight in every corner, and don't grow with the zoom.
  await page.getByRole("button", { name: "Zoom in" }).click();
  await page.getByRole("button", { name: "Zoom in" }).click();
  await settled(page);
  await pull(page, "compressor");
  for (const [across, down] of [[0.02, 0.05], [0.98, 0.05], [0.02, 0.97], [0.98, 0.97]] as const) {
    await page.mouse.move(window.x + window.width * across, window.y + window.height * down);
    await settled(page);
    const r = await why.evaluate((e) => { e.textContent = "would make a loop: Phaser > Echo > A room with a long name > Compressor > Phaser"; const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; });
    assert.ok(r.x >= window.x && r.x + r.width <= window.x + window.width && r.y >= window.y && r.y + r.height <= window.y + window.height, `in sight at ${across}, ${down}: ${JSON.stringify(r)}`);
    assert.ok(r.width <= 240 && r.height > 30, "it wraps");
  }
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await same("after Escape, zoomed in");
  await page.getByRole("button", { name: "Zoom out" }).click();
  await page.getByRole("button", { name: "Zoom out" }).click();
  await pull(page, "echo", "mixer");
  await page.mouse.move(700, 560);
  await settled(page);
  assert.equal(await why.textContent(), "");
  await page.mouse.up();
  await same("beside everything");
  await pull(page, "echo", "mixer");
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await pulled(page).count(), 0);
  await page.mouse.up();
  await same("after Escape");
  await head(page, "echo").hover();
  await box(page, "echo").locator("> [data-out]").click();
  await same("a click");
  assert.equal(await head(page, "echo").getAttribute("aria-pressed"), "true", "a click there chooses the box");
  await page.context().close();
});

test("a control: to a knob it's done, to a box it asks which setting, also when zoomed in or out", async () => {
  const { page } = await opened();
  await pull(page, "lfo", "filter", "Reso");
  const knob = (name: string) => box(page, "phaser").locator(".knob", { hasText: name }).getAttribute("data-pick");
  assert.deepEqual([await box(page, "filter").locator(".knob", { hasText: "Reso" }).getAttribute("data-pick"), await knob("Depth"), await knob("Centre")], ["over", "can", "cannot"]);
  await page.mouse.up();
  await page.locator('[data-grip][aria-label="LFO moves Reso, +25 %"]').waitFor();
  await pull(page, "envelope", "echo", "Mix"); // out of its frame, which sound can't do
  await page.mouse.up();
  await page.locator('[data-grip][aria-label="Envelope moves Mix, +25 %"]').waitFor();
  await page.getByRole("button", { name: "Zoom in" }).click();
  await pull(page, "lfo", "filter", "Drive");
  await page.mouse.up();
  await page.locator('[data-grip][aria-label="LFO moves Drive, +25 %"]').waitFor();
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Zoom out" }).click();
  await settled(page);
  await pull(page, "lfo", "phaser");
  await page.mouse.up();
  const asks = page.getByRole("menu", { name: "Which setting" });
  await asks.waitFor();
  assert.equal(await steps(page), 3, "nothing is connected while it asks");
  assert.ok(await asks.getByRole("menuitem", { name: "Centre (already connected)" }).isDisabled());
  assert.deepEqual(await problems(page), []);
  await asks.getByRole("menuitem", { name: "Depth" }).press("Enter");
  await page.locator('[data-grip][aria-label="LFO moves Depth, +25 %"]').waitFor();
  assert.equal(await steps(page), 4);
  await page.context().close();
});

test("the ring leaves short cables free, and what's outlined is what's under the pointer, also when that moves", async () => {
  const { page } = await opened();
  await page.locator('[data-grip="filter>notes"]').click();
  assert.equal(await page.locator('[data-grip="filter>notes"]').getAttribute("aria-pressed"), "true");
  for (const zoom of ["100 %", "75 %", "50 %"]) {
    if (zoom !== "100 %") await page.getByRole("button", { name: "Zoom out" }).click();
    await page.getByText(zoom, { exact: true }).waitFor();
    await settled(page);
    const taken = await page.locator("[data-grip], [data-place] button, [data-place] [role=slider]").evaluateAll((all) => all.filter((e) => { const r = e.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest("[data-out]"); }).map((e) => e.getAttribute("aria-label")));
    assert.deepEqual(taken, [], zoom);
  }
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Zoom in" }).click();
  await settled(page);
  const pick = () => box(page, "echo").getAttribute("data-pick");
  await pull(page, "click", "echo");
  assert.equal(await pick(), "over");
  await page.evaluate(() => (window as unknown as { agent: (f: (b: { id: string }[]) => object[]) => void }).agent((all) => all.map((b) => (b.id === "echo" ? { ...b, x: 700, y: 420 } : b))));
  await settled(page);
  assert.equal(await pick(), "can", "an agent moved it away");
  await over(page, "echo");
  assert.equal(await pick(), "over");
  await page.evaluate(() => (document.querySelector<HTMLElement>(".patch-page")!.style.setProperty("height", "420px", "important")));
  await page.locator(".board > .window").evaluate((e) => { e.scrollTop = 120; });
  await settled(page);
  assert.notEqual(await pick(), "over", "it scrolled away");
  // Let go where the page couldn't see it.
  await page.evaluate(() => dispatchEvent(new PointerEvent("pointermove", { pointerId: 1, buttons: 0, clientX: 500, clientY: 300 })));
  await settled(page);
  assert.equal(await pulled(page).count(), 0);
  await page.mouse.up();
  assert.equal(await steps(page), 0);
  await page.context().close();
});

test("someone removes either end meanwhile: it stops, and letting go does nothing", async () => {
  for (const gone of ["phaser", "echo"]) {
    const { page } = await opened();
    await pull(page, "echo", "mixer");
    if (gone === "phaser") { await page.keyboard.press("Escape"); await page.mouse.up(); await pull(page, "lfo", "phaser"); }
    assert.equal(await pulled(page).count(), 1);
    await page.evaluate((gone) => (window as unknown as { agent: (f: (b: { id: string }[]) => { id: string }[]) => void }).agent((all) => all.filter((b) => b.id !== gone)), gone);
    await settled(page);
    assert.equal(await pulled(page).count(), 0, gone);
    await page.mouse.up();
    await settled(page);
    assert.equal(await steps(page), 0);
    await page.context().close();
  }
});

test("near the window's edge it scrolls that way, and connects what comes into sight", async () => {
  const { page } = await opened(640);
  const window = page.locator(".board > .window"), r = (await window.boundingBox())!, by = () => window.evaluate((e) => e.scrollLeft);
  await pull(page, "click");
  await page.mouse.move(r.x + r.width / 2, r.y + 200);
  await settled(page);
  assert.equal(await by(), 0, "not in the middle");
  await page.mouse.move(r.x + r.width - 4, r.y + 200);
  await page.waitForFunction(() => { const e = document.querySelector(".board > .window")!; return e.scrollLeft >= e.scrollWidth - e.clientWidth - 1; });
  await over(page, "mixer");
  await page.mouse.up();
  await page.locator('[data-grip][aria-label="Sound from Click to Mixer"]').waitFor();
  await page.context().close();
});
