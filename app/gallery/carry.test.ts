// A row of the browser dragged into the song: where it can be let go, what's said meanwhile, and what's asked of dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { type Its, answered, fold, half, says } from "./pretending.ts";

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
/** Takes hold of a row and holds it over another thing. `side`: how far along that, 0 to 1. `steps`: with 1 the pointer
 *  is nowhere in between, so nothing near an edge on the way goes on. */
async function hold(page: Page, what: Locator, over: Locator, side = 0.5, steps = 4) {
  // In the middle of its list: at the top, what stays there stands over it.
  await what.evaluate((e) => e.scrollIntoView({ block: "center" }));
  const from = (await what.boundingBox())!;
  await page.mouse.move(from.x + 30, from.y + from.height / 2);
  await page.mouse.down();
  const to = (await over.boundingBox())!;
  await page.mouse.move(to.x + to.width * side, to.y + to.height / 2, { steps });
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
  const master = page.getByRole("button", { name: "Master: open its panel" });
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

type Given = { id: string; kind: string; name?: string; at?: number; bpm?: number; order?: number };
const things = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()] as Given[]);
/** A track with no sound, and two recordings: one of 2.5 seconds, and one that's a sample longer than one bar of 4/4. */
async function voice(page: Page) {
  const bpm = (await things(page)).find((t) => t.kind === "tempo")!.bpm!, bar = Math.round((48000 * 4 * 60) / bpm) + 1;
  await page.evaluate((bar) => (window as unknown as Its).pretend.by("a2",
    { make: { id: "?t", kind: "track", name: "Vox", colour: 3, order: 9 } },
    { make: { id: "?a", kind: "sample", name: "Chant", file: "a.wav", rate: 48000, frames: 120000, channels: 2, root: 57 } },
    { make: { id: "?b", kind: "sample", name: "Break", file: "b.wav", rate: 48000, frames: bar, channels: 2 } } as never), bar);
  await settled(page);
  const all = await things(page), named = (name: string) => all.find((t) => t.name === name)!.id;
  return { bpm, vox: named("Vox"), chant: named("Chant"), brk: named("Break"), rows: all.filter((t) => t.kind === "row").sort((a, b) => a.order! - b.order!).map((t) => t.id) };
}
const slot = (page: Page, track: string, row: number) => page.locator(`.clips [data-slot][data-drop-track="${track}"]`).nth(row);
type Edit = { group?: string; steps?: { do?: string; loop?: number; to?: unknown; notes?: unknown }[] };
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes as unknown as Edit[]);

test("a sample on an empty slot of a track with no sound gives the track the sample and a clip that plays it once", async () => {
  const { page, faults } = await open("Clips");
  const { bpm, vox, chant, brk, rows } = await voice(page);
  await half(page, "Files").click();
  const empty = slot(page, vox, 0);
  await hold(page, panel(page).locator(`#sound-${chant}`), empty);
  assert.match(await ghost(page).innerText(), /New clip on Vox/);
  await page.locator(`.clips [data-slot][data-moving-over="can"]`).waitFor();
  assert.equal(await page.locator(".move-around").count(), 0, "the slot is outlined, not the column");
  await clean(page, "a sample over an empty slot");
  await page.mouse.up();
  await answered(page);
  const [add, clip, ...more] = await edits(page), beats = Math.round((2.5 * bpm * 960) / 60) / 960;
  assert.deepEqual(more, []);
  assert.deepEqual(add!.steps, [{ do: "add_sound", as: "?new", sample: chant, to: vox }]);
  assert.equal(clip!.group, add!.group, "one undo takes both back");
  assert.ok(add!.group);
  assert.deepEqual(clip!.steps, [{ do: "put_clip", as: "?clip", name: "Chant", loop: 4 * Math.ceil(beats / 4), from: 0, notes: [{ at: 0, pitch: 57, len: beats, vel: 96 }], to: { in: vox, row: rows[0] ?? "new" } }]);
  await empty.getByText("Chant").waitFor();
  // A length that's a hair over one bar is one bar.
  await hold(page, panel(page).locator(`#sound-${brk}`), empty);
  // It has a sound now.
  assert.match(await ghost(page).innerText(), /Replaces the sound on Vox/);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  // Undone, the notice names what was done, and not only the clip.
  await page.keyboard.press("Meta+z");
  await says(page, "Undone: added Chant to Vox, with its clip.");
  assert.deepEqual(faults, []);
});

test("a sample that's a hair over a bar gets one bar, and it takes no clip where there's a sound or for an instrument", async () => {
  const { page, faults } = await open("Clips");
  const { vox, brk, rows } = await voice(page);
  const bass = await track(page, "Bass"), instrument = await sound(page, "instrument");
  await hold(page, await rowOf(page, "instrument"), slot(page, vox, 0));
  assert.match(await ghost(page).innerText(), /To Vox/);
  await page.locator(".move-around").waitFor();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await half(page, "Files").click();
  await hold(page, panel(page).locator(`#sound-${brk}`), slot(page, bass, rows.length ? rows.length - 1 : 0));
  assert.match(await ghost(page).innerText(), /Replaces the sound on Bass/);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  await hold(page, panel(page).locator(`#sound-${brk}`), slot(page, vox, 0));
  await page.mouse.up();
  await answered(page);
  const [, clip] = await edits(page);
  assert.equal(clip!.steps![0]!.loop, 4);
  await page.evaluate(() => { (window as unknown as Its).pretend.heard.length = 0; });
  await half(page, "Devices").click();
  await hold(page, await rowOf(page, "instrument"), slot(page, bass, 0));
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "add_sound", as: "?new", sound: instrument.id, to: bass, instead: true }]);
  assert.deepEqual(faults, []);
});

const box = async (of: Locator) => (await of.boundingBox())!;

test("the outline round a track in Clips stays round what's seen of its column", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=large");
  await page.setViewportSize({ width: 1080, height: 600 });
  const name = (n: number) => page.locator(".clips .names [data-track-name]", { hasText: new RegExp(`^Track ${n}$`) });
  // The panel is open, so the mixer under the clips has given way.
  await name(2).press("Enter");
  await page.locator(".clips.gave").waitFor();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  // Instruments folded away, so that the row is in sight without scrolling: in a window this low, rows that have scrolled under the
  // words at the top can't be read, whatever is held.
  await fold(page, "Instruments");
  const row = await rowOf(page, "effect");
  await row.waitFor();
  await settled(page);
  await hold(page, row, name(1));
  let around = await box(page.locator(".move-around")), head = await box(name(1));
  assert.ok(Math.abs(around.x - head.x) < 1 && Math.abs(around.width - head.width) < 1 && Math.abs(around.y - head.y) < 1, JSON.stringify({ around, head }));
  await clean(page, "over a track in a low window");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  // The last one that's seen at all, scrolled so that only part of it is.
  const clips = page.locator(".clips"), seen = await box(clips);
  // The check of the screen scrolls what scrolls, and leaves it there.
  await clips.evaluate((e) => { e.scrollLeft = 0; });
  await settled(page);
  const cut = await page.evaluate((edge) => [...document.querySelectorAll(".clips .names [data-track-name]")].findIndex((e) => e.getBoundingClientRect().right > edge) + 1, seen.x + seen.width);
  await clips.evaluate((e, by) => { e.scrollLeft += by; }, (await box(name(cut))).x - (seen.x + seen.width - 80));
  await settled(page);
  head = await box(name(cut));
  assert.ok(head.x + head.width > seen.x + seen.width, "it's cut off at the right");
  await hold(page, row, name(cut), 20 / head.width, 1);
  around = await box(page.locator(".move-around"));
  assert.ok(Math.abs(around.x + around.width - (seen.x + seen.width)) < 1, JSON.stringify({ around, seen }));
  assert.ok(around.x + around.width <= (await box(page.locator(".clips-master"))).x, "it stays off Master");
  await clean(page, "over a track that's cut off");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  // And at the left, where the scenes stand over it.
  await clips.evaluate((e, by) => { e.scrollLeft += by; }, (await box(name(cut))).x - seen.x);
  await settled(page);
  const scenes = await box(page.locator(".clips .corner.top"));
  head = await box(name(cut));
  assert.ok(head.x < scenes.x + scenes.width, "it's partly under the scenes");
  await hold(page, row, name(cut), (scenes.x + scenes.width + 40 - head.x) / head.width, 1);
  around = await box(page.locator(".move-around"));
  assert.ok(Math.abs(around.x - (scenes.x + scenes.width)) < 1, JSON.stringify({ around, scenes }));
  await page.keyboard.press("Escape");
  await page.mouse.up();
  assert.deepEqual(faults, []);
});

test("in the mixer a send's column is outlined by itself, and its name at the left by itself", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=mixing");
  await page.getByRole("button", { name: "Mixer", exact: true }).click();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const row = await rowOf(page, "effect"), send = page.locator(".mx-to").first();
  await row.waitFor();
  await send.waitFor();
  await settled(page);
  const strip = page.locator(`.mx-strip[data-drop-track="${await send.getAttribute("data-drop-track")}"]`);
  await strip.evaluate((e) => e.scrollIntoView({ inline: "nearest", block: "nearest" }));
  await hold(page, row, strip.locator(".mx-pan"));
  const around = await box(page.locator(".move-around")), column = await box(strip);
  assert.ok(around.width <= column.width + 1 && around.x >= column.x - 1, JSON.stringify({ around, column }));
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await hold(page, row, send);
  await page.locator(`.mx-to[data-moving-over="can"]`).waitFor();
  assert.equal(await page.locator(".move-around").count(), 0);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  assert.deepEqual(faults, []);
});

test("Master's whole row in Song takes an effect, not only its name", async () => {
  const { page, faults } = await open("Song");
  await hold(page, await rowOf(page, "effect"), page.locator(".master-row .master-line"), 0.9);
  assert.match(await ghost(page).innerText(), /To Master/);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(await asked(page), [{ do: "add_sound", as: "?new", sound: (await sound(page, "effect")).id, to: "main" }]);
  assert.deepEqual(faults, []);
});
