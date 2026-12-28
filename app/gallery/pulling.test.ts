// Pulling a cable from the ring of an LFO or a rack's knob, taking a thin cable off, and "Disconnect" in a knob's menu.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { boxed, racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = boxed(), inRack = racked();
const bar = (page: Page) => page.locator(".about-bar.ask");
const barSays = (page: Page, text: string) => bar(page).locator("b", { hasText: text }).waitFor();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? (m.steps as object[]) : [])));
const box = (page: Page, id: string) => page.locator(`[data-box-id="${id}"][data-part]`);
const marked = (page: Page) => page.locator("[data-can], [data-dim], [data-source], [data-shut], [data-nogo], svg.pick-cable").count();
const middle = async (on: Locator) => { const r = (await on.boundingBox())!; return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
/** Presses the ring and takes it to the middle of `to`, without letting go. */
const pull = async (page: Page, ring: Locator, to: Locator) => {
  await ring.locator("..").hover();
  const from = await middle(ring);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await bar(page).waitFor();
  const at = await middle(to);
  await page.mouse.move(at.x, at.y, { steps: 6 });
};
const graph = () => gallery.open(`view=Clips&pretend=boxes&selected=${ids.bass}&tab=sound`);
const ring = (page: Page) => page.locator(`[data-pull="${ids.lfo}"]`);
const knob = (page: Page, device: string, name: string) => box(page, device).getByRole("slider", { name, exact: true });

test("a cable pulled from an LFO's ring to a knob connects it, and a second one says it's there already", async () => {
  const { page, faults } = await graph();
  await ring(page).waitFor({ state: "attached" });
  const before = (await asked(page)).length;
  await pull(page, ring(page), knob(page, ids.saw, "Tune"));
  await barSays(page, "LFO → Tune on sampler");
  assert.match((await page.locator("svg.pick-cable path").getAttribute("d"))!, /^M/);
  await page.mouse.up();
  await bar(page).waitFor({ state: "detached" });
  await answered(page);
  const after = await asked(page);
  assert.ok(after.length > before && JSON.stringify(after.at(-1)).includes(ids.saw), "it asked for a cable");
  assert.equal(await marked(page), 0, "nothing stays marked");
  await pull(page, ring(page), knob(page, ids.saw, "Tune"));
  await barSays(page, "Already connected.");
  await page.mouse.up();
  await says(page, "Already connected.");
  await answered(page);
  assert.equal((await asked(page)).length, after.length, "nothing was taken off");
  assert.deepEqual(faults, []);
});

test("let go on a device it asks which setting, on nothing the cable is gone, and Escape ends it", async () => {
  const { page, faults } = await graph();
  await ring(page).waitFor({ state: "attached" });
  const before = (await asked(page)).length;
  await pull(page, ring(page), box(page, ids.filter).locator(".node > [data-item]"));
  await page.mouse.up();
  const which = page.getByRole("menu", { name: "What LFO should move on Filter" });
  await which.waitFor();
  // The mouse goes on to the menu, and it stays.
  await (await which.getByRole("menuitem").first()).hover();
  await answered(page);
  assert.equal(await which.count(), 1, "the menu stays while the pointer moves to it");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await pull(page, ring(page), page.locator(".topbar"));
  await page.mouse.up();
  await bar(page).waitFor({ state: "detached" });
  await pull(page, ring(page), knob(page, ids.saw, "Tune"));
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await page.mouse.up();
  await answered(page);
  assert.equal((await asked(page)).length, before, "nothing was asked for");
  assert.equal(await marked(page), 0);
  assert.deepEqual(faults, []);
});

test("a thin cable that's pressed can be taken off, and so can the knob's mapping from its menu", async () => {
  const { page, faults } = await graph();
  const cable = page.locator(".cable-cuts path").first();
  await cable.waitFor({ state: "attached" });
  // A point of the line with no device over it.
  const at = await cable.evaluate((p: SVGPathElement) => {
    for (let i = 1; i < 40; i++) {
      const m = p.getPointAtLength((p.getTotalLength() * i) / 40).matrixTransform(p.getScreenCTM()!);
      if (!document.elementFromPoint(m.x, m.y)?.closest(".node, button, .pull-ring")) return { x: m.x, y: m.y };
    }
    return undefined;
  });
  assert.ok(at, "some of the cable can be pressed");
  const menu = page.getByRole("menu", { name: "LFO → Cutoff on Filter" });
  // A cable that's pulled and let go on it doesn't press it.
  await pull(page, ring(page), cable);
  await page.mouse.move(at.x, at.y);
  await page.mouse.up();
  await bar(page).waitFor({ state: "detached" });
  await answered(page);
  assert.equal(await menu.count(), 0, "letting a cable go on it asks nothing");
  await page.mouse.click(at.x, at.y);
  await menu.waitFor();
  await page.mouse.move(0, 0);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  const before = (await asked(page)).length;
  await knob(page, ids.filter, "Cutoff").focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Disconnect" }).press("Enter");
  // Two move it, Energy and the LFO, so it asks which.
  await page.getByRole("menu", { name: "Disconnect" }).getByRole("menuitem", { name: "LFO" }).press("Enter");
  await answered(page);
  assert.equal((await asked(page)).length, before + 1);
  await cable.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("under a rack's knob too: pulled to a device in its rack it connects, and outside it can't", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  await page.getByRole("button", { name: "Open Growl" }).click();
  const under = page.locator(`[data-pull="${inRack.space}"]`);
  await under.waitFor({ state: "attached" });
  await pull(page, under, knob(page, inRack.filter, "Cutoff"));
  await barSays(page, "Only knobs in this rack.");
  assert.equal(await page.locator(".knob[data-nogo]").count(), 1, "where it can't go is red");
  await page.mouse.move(0, 0);
  await page.mouse.up();
  await bar(page).waitFor({ state: "detached" });
  const before = (await asked(page)).length;
  await pull(page, under, knob(page, inRack.eq, "Bass"));
  await page.mouse.up();
  await bar(page).waitFor({ state: "detached" });
  await answered(page);
  assert.ok((await asked(page)).length > before);
  assert.equal(await marked(page), 0);
  assert.deepEqual(faults, []);
});
