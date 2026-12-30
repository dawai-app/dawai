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
// The panel as high as it goes: an LFO under a device with its picture is below the edge of the usual one.
const graph = async () => {
  const opened = await gallery.open(`view=Clips&pretend=boxes&selected=${ids.bass}&tab=sound`);
  await opened.page.getByRole("slider", { name: "Height of the editor" }).press("End");
  return opened;
};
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
  const which = page.getByRole("menu", { name: "LFO → Filter" });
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
  const cable = page.locator(".cable-cuts path[data-kind=control]").first();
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
  await page.locator(".pick-cable .nogo[visibility=visible]").waitFor();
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

const racksGraph = async () => {
  const at = await gallery.open("view=Sound&pretend=racks");
  await at.page.locator(`[data-pull="${inRack.saw}"]`).waitFor({ state: "attached" });
  return at;
};
const soundRing = (page: Page) => page.locator(`[data-pull="${inRack.saw}"]`);
const device = (page: Page, id: string) => box(page, id).locator(".node > [data-item]");
/** A point of a cable with nothing over it that takes the press. */
const onCable = (cable: Locator) => cable.evaluate((p: SVGPathElement) => {
  for (let i = 1; i < 40; i++) {
    const m = p.getPointAtLength((p.getTotalLength() * i) / 40).matrixTransform(p.getScreenCTM()!);
    if (!document.elementFromPoint(m.x, m.y)?.closest(".node, button, .pull-ring, .graph-end")) return { x: m.x, y: m.y };
  }
  return undefined;
});

test("a device's sound pulled to a device becomes its output, and pulled to a knob it's added", async () => {
  const { page, faults } = await racksGraph();
  const before = (await asked(page)).length;
  await pull(page, soundRing(page), device(page, inRack.filter));
  await barSays(page, "Already connected.");
  await page.mouse.up();
  await says(page, "Already connected.");
  await answered(page);
  assert.equal((await asked(page)).length, before, "nothing changed");
  await pull(page, soundRing(page), knob(page, inRack.filter, "Cutoff"));
  await barSays(page, "Send: Saw → Cutoff on Filter");
  await page.mouse.up();
  await answered(page);
  const added = (await asked(page)).slice(before);
  assert.ok(added.some((s) => "make" in s) && !added.some((s) => "remove" in s), "the output stays");
  await pull(page, soundRing(page), device(page, inRack.duck));
  await barSays(page, "Saw → Duck");
  assert.equal(await bar(page).locator("p > span").count(), 0);
  await page.mouse.up();
  await answered(page);
  const changed = (await asked(page)).slice(before + added.length);
  assert.ok(changed.some((s) => "remove" in s) && changed.some((s) => "make" in s), "the output moved");
  assert.equal(await marked(page), 0);
  assert.deepEqual(faults, []);
});

test("in a Notes box no Level is offered, a cable to the left goes over, and held at the edge it scrolls the graph", async () => {
  const { page, faults } = await gallery.open(`view=Sound&pretend=boxes&selected=${ids.bass}`);
  await page.setViewportSize({ width: 1080, height: 600 });
  const graph = page.locator(".lane.patch"), along = () => graph.evaluate((e) => e.scrollLeft);
  const from = page.locator(`[data-pull="${ids.filter}"]`);
  await from.waitFor({ state: "attached" });
  await pull(page, from, device(page, ids.saw));
  // A sampler takes no sound, so nothing is over it: the bar says what to do.
  await barSays(page, "Output of filter: drop on a device or a knob.");
  // Round corners, as a finished cable that goes over has; a plain curve has none.
  await page.waitForFunction(() => document.querySelector("svg.pick-cable path")!.getAttribute("d")!.includes("Q"));
  const box = (await graph.boundingBox())!;
  assert.equal(await along(), 0);
  await page.mouse.move(box.x + box.width - 5, box.y + box.height / 2, { steps: 4 });
  await page.waitForFunction(() => document.querySelector(".lane.patch")!.scrollLeft > 100);
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await page.mouse.up();
  assert.equal(await marked(page), 0);
  assert.deepEqual(faults, []);
});

test("with two outputs a menu asks which it's instead of", async () => {
  const { page, faults } = await racksGraph();
  await page.evaluate(({ saw, duck }) => (window as unknown as Its).pretend.by("a2", { make: { id: "n950", kind: "cable", from: saw, to: duck, into: "sound" } } as never), inRack);
  await answered(page);
  const before = (await asked(page)).length;
  // The stand-in gives the new cable an id of its own.
  const toDuck = await page.evaluate(({ saw, duck }) => [...(window as unknown as Its).pretend.song.values()].find((t) => t.kind === "cable" && t.from === saw && t.to === duck)!.id, inRack);
  await pull(page, soundRing(page), page.locator("[data-mixer]"));
  await page.mouse.up();
  const menu = page.getByRole("menu").filter({ hasText: "Add send" });
  await menu.waitFor();
  assert.deepEqual((await menu.getByRole("menuitem").allInnerTexts()).map((x) => x.trim()), ["Instead of Filter", "Instead of Duck", "Add send"]);
  await page.mouse.move(0, 0);
  assert.deepEqual(await problems(page), []);
  await menu.getByRole("menuitem", { name: "Instead of Duck" }).press("Enter");
  await answered(page);
  const steps = (await asked(page)).slice(before);
  assert.ok(steps.some((s) => (s as { remove?: string }).remove === toDuck));
  assert.deepEqual(faults, []);
});

test("a sound cable that's pressed can be taken off, but not Master's last", async () => {
  const { page, faults } = await racksGraph();
  const before = (await asked(page)).length;
  const first = (await onCable(page.locator(".cable-cuts path").first()))!;
  await page.mouse.click(first.x, first.y);
  await page.getByRole("menuitem", { name: "Disconnect" }).press("Enter");
  await answered(page);
  assert.equal((await asked(page)).length, before + 1);
  const master = await gallery.open("view=Sound&pretend=master");
  await master.page.getByRole("button", { name: "Master", exact: true }).first().click();
  const cables = master.page.locator(".cable-cuts path");
  await cables.first().waitFor({ state: "attached" });
  const at = (await onCable(cables.first()))!;
  await master.page.mouse.click(at.x, at.y);
  const off = master.page.getByRole("menuitem", { name: "Disconnect" });
  await off.waitFor();
  assert.equal(await off.getAttribute("aria-disabled"), "true");
  assert.equal(await off.getAttribute("data-hint"), "It would silence everything.");
  // Nor from the panel of what's before Master's level.
  await master.page.keyboard.press("Escape");
  await master.page.locator('[data-part="chain"]').first().locator(".node > [data-item]").dblclick();
  const remove = master.page.getByRole("button", { name: /^Remove: / });
  await remove.waitFor();
  assert.equal(await remove.getAttribute("data-hint"), "It would silence everything.");
  assert.equal(await remove.getAttribute("aria-disabled"), "true");
  assert.deepEqual(faults, []);
  assert.deepEqual(master.faults, []);
});
