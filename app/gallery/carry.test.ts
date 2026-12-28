// A row of the browser dragged into the song: where it can be let go, what's said meanwhile, and what's asked of dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const ghost = (page: Page) => page.locator(".move-ghost");
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])) as { do?: string; as?: string; id?: string; to?: string; instead?: boolean; sound?: string }[]);
const clean = async (page: Page, where: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const track = (page: Page, name: string) => page.evaluate((name) => ([...(window as unknown as Its).pretend.song.values()] as { id: string; kind: string; name?: string }[]).find((t) => t.kind === "track" && t.name === name)!.id, name);
/** An effect of dawai's, and an instrument: the first of each in the list. */
const sound = (page: Page, sort: "effect" | "instrument") => page.evaluate((sort) => (window as unknown as Its).pretend.sounds.find((s) => (s.sort ?? "instrument") === sort)!, sort);
const rowOf = async (page: Page, sort: "effect" | "instrument") => panel(page).locator(`#sound-${(await sound(page, sort)).id}`);

async function open(view: string) {
  const opened = await gallery.open(`view=${view}&pretend=boxes`), { page } = opened;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await (await rowOf(page, "effect")).waitFor();
  return opened;
}
/** Takes hold of a row and holds it over another thing. `side`: how far along that, 0 to 1. */
async function hold(page: Page, what: Locator, over: Locator, side = 0.5) {
  // In the middle of its list: at the top, what stays there stands over it.
  await what.evaluate((e) => e.scrollIntoView({ block: "center" }));
  const from = (await what.boundingBox())!;
  await page.mouse.move(from.x + 30, from.y + from.height / 2);
  await page.mouse.down();
  const to = (await over.boundingBox())!;
  await page.mouse.move(to.x + to.width * side, to.y + to.height / 2, { steps: 4 });
  await ghost(page).waitFor();
}
const lane = (page: Page, name: string) => page.locator("section.song-track", { has: page.locator(`[data-track-name]`, { hasText: name }) });

test("an effect held over a graph shows where it goes, and the drop adds it there in one edit", async () => {
  const { page, faults } = await open("Sound");
  await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }).click();
  const compressor = page.locator(".patch [data-part] > .node", { hasText: "compressor" });
  await compressor.waitFor();
  const bass = await track(page, "Bass"), effect = await sound(page, "effect");
  const box = await page.evaluate((bass) => ([...(window as unknown as Its).pretend.song.values()] as { id: string; kind: string; name?: string; in?: string }[]).find((t) => t.kind === "node" && t.in === bass && t.name === "notes")!.id, bass);
  await hold(page, await rowOf(page, "effect"), compressor, 0.1);
  await page.locator(".move-line").waitFor();
  assert.match(await ghost(page).innerText(), /To Bass/);
  assert.deepEqual(await asked(page), [], "nothing is sent while it's held");
  await clean(page, "an effect held between two devices");
  await page.mouse.up();
  await answered(page);
  const [add, move, ...more] = await asked(page);
  assert.deepEqual([add, more], [{ do: "add_sound", as: "?new", sound: effect.id, to: bass }, []]);
  assert.deepEqual(move, { do: "move_node", id: "?new", after: box }, "and it's put before the Compressor");
  assert.deepEqual(faults, []);
});

test("an instrument over a track with a sound takes its place, and a click or Escape still adds nothing", async () => {
  const { page, faults } = await open("Song");
  const bass = await track(page, "Bass"), instrument = await sound(page, "instrument"), what = await rowOf(page, "instrument");
  await hold(page, what, lane(page, "Bass"));
  assert.match(await ghost(page).innerText(), /Replaces the sound on Bass/);
  await clean(page, "an instrument over a track with a sound");
  await page.keyboard.press("Escape");
  await ghost(page).waitFor({ state: "detached" });
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  await hold(page, what, lane(page, "Bass"));
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "add_sound", as: "?new", sound: instrument.id, to: bass, instead: true }]);
  // The click after a drag is a click again.
  await what.click();
  await what.locator(".says").waitFor();
  assert.deepEqual(faults, []);
});

test("where it can't go, it says why, and nothing is asked", async () => {
  const { page, faults } = await open("Clips");
  const master = page.getByRole("button", { name: "Master: show its sound" });
  await hold(page, await rowOf(page, "instrument"), master);
  assert.match(await ghost(page).innerText(), /Only effects can go on Master/);
  await page.locator(".move-around.cannot").waitFor();
  await clean(page, "one that can't");
  await page.mouse.up();
  await ghost(page).waitFor({ state: "detached" });
  // All of Master's column takes an effect, as Add does.
  await hold(page, await rowOf(page, "effect"), page.locator(".mx-master .mx-level"));
  assert.match(await ghost(page).innerText(), /To Master/);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "add_sound", as: "?new", sound: (await sound(page, "effect")).id, to: "main" }]);
  await page.evaluate(() => { (window as unknown as Its).pretend.heard.length = 0; });
  // Over a track's name the whole column is outlined.
  const name = page.locator(".clips .names [data-track-name]", { hasText: "Bass" });
  await hold(page, await rowOf(page, "effect"), name);
  assert.match(await ghost(page).innerText(), /To Bass/);
  const around = (await page.locator(".move-around").boundingBox())!, head = (await name.boundingBox())!;
  assert.ok(around.height > head.height * 3, "the column, not only the name");
  await clean(page, "over a track in Clips");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(faults, []);
});

test("Add a track takes an instrument as a new track, and no effect", async () => {
  const { page, faults } = await open("Song");
  const button = page.getByRole("button", { name: "Add a track" }), instrument = await sound(page, "instrument");
  await button.scrollIntoViewIfNeeded();
  await hold(page, await rowOf(page, "effect"), button);
  assert.match(await ghost(page).innerText(), /Effects need a track/);
  await page.mouse.up();
  await hold(page, await rowOf(page, "instrument"), button);
  assert.match(await ghost(page).innerText(), /New track/);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "add_sound", as: "?new", sound: instrument.id }]);
  assert.deepEqual(faults, []);
});
