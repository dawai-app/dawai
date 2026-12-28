// The EQ's panel (app/panels/eq.tsx): its curve and points, on a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const panel = (page: Page) => page.locator(".eq-panel");
const point = (page: Page, name: string) => panel(page).getByRole("button", { name: new RegExp(`^${name}, `) });
const knob = (page: Page, name: string) => page.locator(".box-panel .all").getByRole("slider", { name, exact: true });
const reads = (page: Page, name: string) => knob(page, name).getAttribute("aria-valuetext");
/** The changes a hand or a key has made since `from`: each with the settings it set. */
const changes = (page: Page, from: number) => pretend(page, (p) => p.changes).then((all) => (all as { all?: unknown[]; steps?: unknown[] }[]).slice(from).map((c) => (c.all ?? c.steps)!.length));
const made = (page: Page) => pretend(page, (p) => p.changes.length);
const open = async (where: "graph" | "lowgraph" = "graph") => {
  const got = await gallery.open(`${where}&pretend=pictures`);
  const { page } = got;
  if (where === "graph") await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Chords", exact: true }).click();
  else await page.locator(".low-bar").getByRole("button", { name: "Chords", exact: true }).click();
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "EQ" }).press("Enter");
  await panel(page).waitFor();
  await answered(page);
  return got;
};

test("a point is dragged, moved by key, typed, and put back, and the knobs follow", async () => {
  const { page, faults } = await open();
  await clean(page, "the panel");

  const was = [await reads(page, "Low mid"), await reads(page, "Low mid at")], at = (await point(page, "Low mid").boundingBox())!;
  let from = await made(page);
  await page.mouse.move(at.x + 12, at.y + 12);
  await page.mouse.down();
  await page.mouse.move(at.x + 52, at.y - 8, { steps: 5 });
  await page.mouse.up();
  await answered(page);
  assert.notEqual(await reads(page, "Low mid"), was[0]);
  assert.notEqual(await reads(page, "Low mid at"), was[1]);
  assert.deepEqual(await changes(page, from), [2], "one change of both settings");

  from = await made(page);
  const pitch = await reads(page, "Low mid at"), gain = await reads(page, "Low mid");
  await point(page, "Low mid").press("Alt+ArrowUp");
  await answered(page);
  assert.notEqual(await reads(page, "Low mid"), gain);
  assert.equal(await reads(page, "Low mid at"), pitch, "the pitch isn't touched");
  assert.deepEqual(await changes(page, from), [1]);

  await point(page, "Low mid").press("Enter");
  await panel(page).getByRole("textbox").fill("500 Hz, −3 dB");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual([await reads(page, "Low mid"), await reads(page, "Low mid at")], ["−3 dB", "500 Hz"]);

  // Back to where it started: 0 dB at 400 Hz.
  from = await made(page);
  await point(page, "Low mid").press("Delete");
  await answered(page);
  assert.deepEqual([await reads(page, "Low mid"), await reads(page, "Low mid at")], ["0 dB", "400 Hz"]);
  assert.deepEqual(await changes(page, from), [2]);

  // The drawing lies over its points and takes the nearest, so it's pressed where the point is.
  const high = (await point(page, "High").boundingBox())!;
  await page.mouse.dblclick(high.x + 12, high.y + 12);
  await answered(page);
  assert.equal(await reads(page, "High"), "0 dB");
  assert.deepEqual(faults, []);
});

test("a drag that ends where it began leaves nothing for the next one to turn back", async () => {
  const { page, faults } = await open();
  const drag = async (name: string, dy: number, back: boolean) => {
    const at = (await point(page, name).boundingBox())!;
    await page.mouse.move(at.x + 12, at.y + 12);
    await page.mouse.down();
    await page.mouse.move(at.x + 12, at.y + 12 + dy, { steps: 5 });
    if (back) await page.mouse.move(at.x + 12, at.y + 12, { steps: 5 });
    await page.mouse.up();
    await answered(page);
  };
  await drag("Low mid", -20, true);
  await knob(page, "Low mid").press("PageDown");
  await answered(page);
  const low = await reads(page, "Low mid");
  await drag("High", -20, false);
  assert.equal(await reads(page, "Low mid"), low);
  assert.deepEqual(faults, []);
});

test("putting a point back never gets suddenly loud", async () => {
  const { page, faults } = await open();
  await point(page, "Low mid").press("Enter");
  await panel(page).getByRole("textbox").fill("-12 dB");
  await page.keyboard.press("Enter");
  await answered(page);
  await point(page, "Low mid").press("Delete");
  await page.locator(".notice", { hasText: "Not reset" }).waitFor();
  await answered(page);
  assert.equal(await reads(page, "Low mid"), "−12 dB");
  assert.deepEqual(faults, []);
});

test("both the curve and the knobs are in sight in the panel below, and an EQ that's off can be moved", async () => {
  for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
    const { page, faults } = await open("lowgraph");
    await page.setViewportSize({ width, height });
    await settled(page);
    const seen = await page.evaluate(() => {
      const lane = document.querySelector(".box-panel")!.getBoundingClientRect(), eq = document.querySelector(".eq-panel .picture")!.getBoundingClientRect(), first = document.querySelector(".box-panel .all .knob")!.getBoundingClientRect();
      return { curve: eq.bottom <= lane.bottom + 1, beside: first.left >= eq.right, knobs: first.bottom <= lane.bottom + 1 };
    });
    assert.deepEqual(seen, { curve: true, beside: true, knobs: true }, `${width} x ${height}`);
    await clean(page, `${width}`);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((n) => (n.kind === "node" && n.is === "eq" ? [{ set: n.id, field: "on", now: false }] : []))));
  await page.locator(".eq-panel[data-off]").waitFor();
  const was = await reads(page, "High mid");
  await point(page, "High mid").press("Alt+ArrowDown");
  await answered(page);
  assert.notEqual(await reads(page, "High mid"), was);
  await clean(page, "off");
  assert.deepEqual(faults, []);
});
