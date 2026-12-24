// The end of a track in Sound: its level never shrinks, and the boxes that don't fit beside it become “3 more”.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const open = async (ask: string) => {
  const shown = await gallery.open(ask);
  await shown.page.setViewportSize({ width: 1080, height: 900 });
  await settled(shown.page);
  return shown;
};

const rows = (page: Page) => page.locator(".sound-row").evaluateAll((all) => all.map((row) => {
  const view = row.closest(".sound")!, out = row.querySelector(".out")!.getBoundingClientRect(), more = row.querySelector("[data-nodes] button");
  const shown = [...row.querySelectorAll("[data-node]")].map((e) => e.getBoundingClientRect());
  return {
    track: row.getAttribute("data-track")!, wide: out.width, left: out.left, boxesFrom: row.querySelector(".row-nodes")!.getBoundingClientRect().left,
    fits: view.scrollWidth <= view.clientWidth && row.scrollWidth <= row.clientWidth && [...shown, ...(more ? [more.getBoundingClientRect()] : [])].every((r) => r.right <= out.left),
    all: row.querySelectorAll("[data-box]").length, shown: shown.length, hidden: more ? Number(/^\d+/.exec(more.getAttribute("aria-label")!)![0]) : 0,
    more: more && { says: more.textContent!, aloud: more.getAttribute("aria-label")!, names: more.getAttribute("title")! },
  };
}));
/** Every level is as wide and as far along as the others, every box starts in line, and none is lost. */
async function inLine(page: Page) {
  const all = await rows(page);
  assert.deepEqual([...new Set(all.map((r) => `${r.wide} ${r.left} ${r.boxesFrom}`))].length, 1, JSON.stringify(all));
  assert.equal(all[0]!.wide, 128);
  for (const r of all) assert.ok(r.fits && r.shown + r.hidden === r.all, JSON.stringify(r));
  return Object.fromEntries(all.map((r) => [r.track, r]));
}

test("at 1080 px every level is whole and in line, and five boxes fit", async () => {
  const { page, faults } = await open("view=Sound&state=full");
  await inLine(page);
  assert.deepEqual(await problems(page), []);
  const usual = await open("view=Sound");
  assert.equal((await inLine(usual.page)).bass!.shown, 5);
  assert.deepEqual([...faults, ...usual.faults], []);
});

test("boxes that don't fit are “3 more”, which says what failed or is missing, and cables end there", async () => {
  const { page, faults } = await open("view=Sound&state=rows");
  const at = await inLine(page);
  assert.deepEqual(await problems(page), []);
  assert.match(at.lead!.more!.says, /^\d more1 failed$/);
  assert.match(at.lead!.more!.aloud, /on Lead: .*Stutter, failed, switched off, Tremolo$/);
  assert.match(at.lead!.more!.names, /Stutter, Tremolo$/);
  assert.match(at.chords!.more!.says, /^\d more2 not working$/);
  assert.match(at.chords!.more!.aloud, /on Chords: .*Ring mod, failed, switched off, Stereo width, sample missing/);
  assert.match(at.perc!.more!.says, /^\d more1 missing$/);
  assert.equal(at.hats!.more!.says, `${at.hats!.hidden} more`);
  // Every cable that goes down to a box ends on one that's in sight, or on “3 more”.
  const loose = await page.evaluate(() => {
    const boxes = [...document.querySelectorAll(".sound-rows :is([data-node], [data-nodes])")].map((e) => e.getBoundingClientRect());
    return [...document.querySelectorAll<SVGPathElement>(".sound-rows .cable")].filter((c) => {
      const p = c.getPointAtLength(c.getTotalLength());
      return !boxes.some((r) => Math.abs(r.top - p.y) < 6 && p.x >= r.left && p.x <= r.right);
    }).length;
  });
  assert.equal(loose, 0);
  assert.deepEqual(faults, []);
});

test("every hidden box is reached through “3 more”, by mouse and by keyboard, and the number follows the boxes", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.getByRole("group", { name: "Lead: sound" }), more = row.getByRole("button", { name: /more on Lead/ });
  const patch = page.locator(".patch"), held = () => page.evaluate(() => `${document.activeElement?.closest(".patch") ? "patch " : ""}${document.activeElement?.querySelector("b")?.textContent}`);
  const before = (await inLine(page)).lead!, first = before.more!.names.split(", ")[0]!;
  await more.click();
  assert.equal(await patch.getByRole("button", { name: new RegExp(`^${first}`) }).getAttribute("aria-pressed"), "true");
  assert.equal(await held(), `patch ${first}`);
  assert.equal(await more.getAttribute("aria-pressed"), "true", "it has the mark of the box that's chosen");
  // By keyboard: along the row to the end, then Enter.
  await row.locator("[data-item]").first().focus();
  await page.keyboard.press("End");
  assert.equal(await held(), `${before.hidden} more`);
  await page.keyboard.press("ArrowLeft");
  assert.equal(await row.locator("[data-node]").last().evaluate((e) => e.contains(document.activeElement)), true, "no hidden box on the way");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.equal(await held(), `patch ${first}`);
  // One more box: the number follows, and the keyboard keeps its place.
  const kept = row.locator("[data-node] button").first(), name = await kept.locator("b").textContent();
  await kept.focus();
  await page.keyboard.press("ControlOrMeta+d");
  await settled(page);
  const after = (await inLine(page)).lead!;
  assert.equal(after.all, before.all + 1);
  assert.equal(await held(), name);
  // The box it's on goes into “more”: the keyboard goes there.
  await row.locator("[data-node] button").last().focus();
  await page.addStyleTag({ content: '[aria-label="Lead: sound"] { margin-right: 120px; }' }); // as when boxes before it need the room
  await settled(page);
  assert.equal(await held(), `${(await inLine(page)).lead!.hidden} more`);
  // And with room for all of them it isn't there.
  await page.setViewportSize({ width: 2400, height: 900 });
  await settled(page);
  assert.equal(await page.locator("[data-nodes]").count(), 0);
  assert.deepEqual(faults, []);
});

test("renaming the last box of a full row keeps it in sight, with its field open", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.getByRole("group", { name: "Bass: sound" }), last = row.locator("[data-node] button").last();
  await last.focus();
  await page.keyboard.press("ControlOrMeta+r");
  await settled(page);
  const field = page.getByRole("textbox", { name: "Name of Compressor" });
  assert.equal(await field.count() && await field.evaluate((e) => e === document.activeElement), true);
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await last.evaluate((e) => e === document.activeElement && e.textContent), "Compressor");
  assert.deepEqual(faults, []);
});

test("a muted track says so beside its level, which can still be changed", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.locator(".sound-row", { has: page.getByRole("group", { name: "Hats: sound" }) });
  const mute = row.getByRole("button", { name: "Mute Hats" }), level = row.getByRole("slider", { name: "Hats level" });
  assert.equal(await mute.textContent(), "Muted");
  const short = (await level.boundingBox())!.width, was = await level.getAttribute("aria-valuetext");
  await level.press("ArrowUp");
  assert.notEqual(await level.getAttribute("aria-valuetext"), was);
  await mute.click();
  await settled(page);
  assert.equal(await mute.count(), 0);
  assert.ok((await level.boundingBox())!.width > short);
  assert.equal(await level.evaluate((e) => e === document.activeElement), true);
  await inLine(page);
  assert.deepEqual(faults, []);
});
