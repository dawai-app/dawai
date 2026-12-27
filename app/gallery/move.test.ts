// Zoom, moving devices by hand, and what a pinned macro moves in one track's graph.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
// The pretend song with Notes boxes: Bass has one with a Sampler and a Filter in it, an LFO, and a Compressor after it.
const open = async () => {
  const opened = await gallery.open("graph&pretend=boxes");
  await opened.page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }).click();
  await name(opened.page, "compressor").waitFor();
  return opened;
};
const clean = async (page: Page, where: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const name = (page: Page, text: string) => page.locator(".patch [data-part] .node > [data-item]", { hasText: text }).first();
const track = (page: Page, text: string) => page.locator(".graph-rail").getByRole("button", { name: text, exact: true });
const ghost = (page: Page) => page.locator(".move-ghost");
/** The id of what's called this on the Bass track, or of the Bass track itself. */
const ids = (page: Page) => page.evaluate(() => {
  const all = [...(window as unknown as Its).pretend.song.values()] as { id: string; kind: string; name?: string; in?: string }[];
  const bass = all.find((t) => t.kind === "track" && t.name === "Bass")!.id, drums = all.find((t) => t.kind === "track" && t.name === "Drums")!.id;
  const box = all.find((t) => t.kind === "node" && t.in === bass && t.name === "notes")!.id;
  const inBox = (name: string) => all.find((t) => t.kind === "node" && t.in === box && t.name === name)!.id;
  return { bass, drums, box, filter: inBox("filter"), compressor: all.find((t) => t.kind === "node" && t.in === bass && t.name === "compressor")!.id };
});
const comesTo = (page: Page, did: unknown[], outcome?: unknown) => page.evaluate(([did, outcome]) => { (window as unknown as Its).pretend.acts = { did: did as never, ids: {}, outcome: outcome as never }; }, [did, outcome] as const);
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])));
const answered = (page: Page) => page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
/** Takes hold of a name and holds it over another thing. `side`: how far along that, 0 to 1. */
const hold = async (page: Page, what: ReturnType<typeof name>, over: ReturnType<typeof name>, side = 0.5) => {
  const from = (await what.boundingBox())!, to = (await over.boundingBox())!;
  await page.mouse.move(from.x + 12, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width * side, to.y + to.height / 2, { steps: 4 });
  await ghost(page).waitFor();
};

test("− leaves each device its name, and + or a pinch brings the knobs back", async () => {
  const { page, faults } = await open();
  const knobs = page.locator(".patch [data-part] .knob");
  assert.ok((await knobs.count()) > 0);
  const size = () => name(page, "compressor").locator("b").evaluate((e) => getComputedStyle(e).fontSize), was = await size();
  await page.getByRole("button", { name: "Zoom out" }).click();
  await page.locator(".patch[data-far]").waitFor();
  assert.equal(await knobs.count(), 0);
  assert.equal(await size(), was);
  await clean(page, "at 60 %");
  await page.getByRole("button", { name: "Zoom in" }).press("Enter");
  await knobs.first().waitFor();
  // A pinch comes as the wheel with Control held.
  const wheel = (by: number) => page.locator(".patch").evaluate((e, deltaY) => e.dispatchEvent(new WheelEvent("wheel", { deltaY, ctrlKey: true, bubbles: true, cancelable: true })), by);
  await wheel(40);
  await page.locator(".patch[data-far]").waitFor();
  await wheel(-40);
  await knobs.first().waitFor();
  assert.deepEqual(faults, []);
});

test("a device dragged by its name goes where the line shows, and Option with the arrows takes it a place along", async () => {
  const { page, faults } = await open(), at = await ids(page);
  await hold(page, name(page, "filter"), page.locator(".patch [data-part] > .node", { hasText: "compressor" }), 0.9);
  await page.locator(".move-line").waitFor();
  assert.match(await ghost(page).innerText(), /Stays on Bass/);
  assert.deepEqual(await asked(page), [], "nothing is sent while it's held");
  await clean(page, "a device held");
  await comesTo(page, []);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "move_node", id: at.filter, in: at.bass }]);
  assert.equal(await ghost(page).count(), 0);
  await clean(page, "dropped");
  // The pretend song is as it was. Left of the Compressor is the end of the Notes box.
  await comesTo(page, []);
  await name(page, "compressor").focus();
  await page.keyboard.press("Alt+ArrowLeft");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "move_node", id: at.compressor, in: at.box });
  assert.deepEqual(faults, []);
});

test("Escape lets go of a held device, and nothing is asked", async () => {
  const { page, faults } = await open();
  await hold(page, name(page, "compressor"), track(page, "Drums"));
  await page.keyboard.press("Escape");
  await ghost(page).waitFor({ state: "detached" });
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.equal(await track(page, "Bass").getAttribute("aria-pressed"), "true");
  assert.deepEqual(faults, []);
});

test("to another track: its name takes it, one that can't says why, and the notice says what nobody could expect", async () => {
  const { page, faults } = await open(), at = await ids(page);
  await hold(page, name(page, "sampler"), track(page, "Master"));
  assert.match(await ghost(page).innerText(), /Only effects can go on Master/);
  await clean(page, "held over Master");
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await asked(page), []);

  await hold(page, name(page, "compressor"), track(page, "Drums"));
  assert.match(await ghost(page).innerText(), /To Drums/);
  await clean(page, "held over Drums");
  await comesTo(page, [{ set: at.compressor, field: "in", was: at.bass, now: at.drums }, { set: at.compressor, field: "name", was: "compressor", now: "compressor 2" }], { turned_down: [{ id: at.compressor, by: 6.2 }] });
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "move_node", id: at.compressor, in: at.drums }]);
  const notice = page.locator(".notice", { hasText: "compressor is on Drums now, as compressor 2, 6 dB quieter so it isn’t suddenly loud." });
  await notice.waitFor();
  await notice.getByRole("button", { name: "Undo" }).waitFor();
  // It's chosen where it landed.
  await track(page, "Drums").and(page.locator('[aria-pressed="true"]')).waitFor();
  await page.locator('[data-part="chain"] .node.selected', { hasText: "compressor 2" }).waitFor();
  await clean(page, "moved");
  assert.deepEqual(faults, []);
});

test("an LFO is put where it's dragged, and Tidy lines it up again", async () => {
  const { page, faults } = await open();
  const lfo = page.locator('[data-part="control"] .node > [data-item]').first(), tidy = page.getByRole("button", { name: "Tidy" });
  const where = async () => (await lfo.boundingBox())!, was = await where();
  assert.equal(await tidy.count(), 0);
  await page.mouse.move(was.x + 12, was.y + 8);
  await page.mouse.down();
  await page.mouse.move(was.x + 92, was.y + 68, { steps: 4 });
  await page.mouse.up();
  await tidy.waitFor();
  const is = await where();
  assert.ok(Math.abs(is.x - was.x - 80) < 2 && Math.abs(is.y - was.y - 60) < 2, `moved to ${is.x - was.x}, ${is.y - was.y}`);
  assert.deepEqual(await asked(page), []);
  await clean(page, "put by hand");
  await tidy.press("Enter");
  await tidy.waitFor({ state: "detached" });
  await settled(page);
  assert.equal((await where()).x, was.x);
  assert.deepEqual(faults, []);
});

test("a pinned macro that's pointed at marks the knobs it moves here, and the tracks where it moves something", async () => {
  // The whole window, which has Pinned.
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }).click();
  await name(page, "compressor").waitFor();
  if (!(await page.locator(".pins").count())) await page.keyboard.press("k");
  const macro = page.locator(".pins [data-macro]").first();
  await macro.waitFor();
  await macro.hover();
  await page.locator(".patch[data-pointed] .knob[data-moved-here]").waitFor();
  assert.deepEqual(await page.locator(".graph-rail [data-unmoved]").allInnerTexts(), ["Master"]);
  await page.mouse.move(2, 2);
  await page.locator(".patch[data-pointed]").waitFor({ state: "detached" });
  assert.equal(await page.locator(".graph-rail [data-unmoved]").count(), 0);
  assert.deepEqual(faults, []);
});
