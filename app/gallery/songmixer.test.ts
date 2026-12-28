// Song's sends, as knobs in each track's row, and Master as its last row, in the window on a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { mixing } from "../link/songs.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery(), ids = mixing();
const open = async (more = "lowmixing") => {
  const it = await gallery.open(`view=Song&pretend=${more}`);
  await it.page.locator(".master-row").waitFor();
  await answered(it.page);
  return it;
};
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const row = (page: Page, track: string) => page.locator(`.song-track[data-drop-track="${track}"]`);
const cell = (page: Page, track: string, to: string) => row(page, track).locator(`.song-sends > [data-to="${to}"]`);
const knob = (page: Page, name: string) => page.getByRole("slider", { name, exact: true });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const left = async (at: Locator) => Math.round((await at.boundingBox())!.x);
const opacity = (at: Locator) => at.evaluate((e) => getComputedStyle(e).opacity);
/** What has been asked to change. */
const changes = (page: Page) => pretend(page, (p) => p.changes.length) as Promise<number>;
const devices = (page: Page) => page.getByRole("group", { name: "Master’s devices" });

test("each track's sends are knobs under their letters, and a track that sends on says who plays through it", async () => {
  const { page, faults } = await open();
  const letters = page.locator(".send-names > button");
  assert.deepEqual(await letters.allInnerTexts(), ["A", "B", "C", "D"]);
  // Each knob stands under its letter, on every track.
  const lefts = await Promise.all([0, 1, 2, 3].map((i) => left(letters.nth(i))));
  for (const track of [ids.kick, ids.keys, ids.bass]) assert.deepEqual(await Promise.all([ids.hall, ids.dub, ids.room, ids.crush].map((to) => left(cell(page, track, to)))), lefts);
  await page.getByRole("img", { name: "Big hall to Big hall: A track can’t send to itself." }).waitFor();
  // #1882: Big hall has no device, and sends on to Dub echo.
  await row(page, ids.hall).getByText("Snare and Keys play through this track.").waitFor();
  await clean(page);

  // One with nothing in it is out of sight until its row is pointed at or has the keyboard.
  await page.mouse.move(-1, -1);
  assert.equal(await opacity(cell(page, ids.snare, ids.hall)), "1", "one in use");
  assert.equal(await opacity(cell(page, ids.snare, ids.crush)), "0");
  await row(page, ids.snare).hover();
  assert.equal(await opacity(cell(page, ids.snare, ids.crush)), "1", "its row is pointed at");
  await page.mouse.move(-1, -1);
  await knob(page, "Kick to Crushed").focus();
  assert.equal(await opacity(cell(page, ids.kick, ids.crush)), "1", "it has the keyboard");
  await clean(page, "the keyboard on an unused one");

  // A first turn makes the send.
  assert.equal(await changes(page), 0);
  await pretend(page, (p) => { p.acts = { did: [] }; }); // what it comes to is dawai's to say
  await knob(page, "Kick to Crushed").press("ArrowUp");
  await page.waitForFunction(() => (window as unknown as { pretend: { changes: unknown[] } }).pretend.changes.length > 0);
  await answered(page);

  // A letter opens its track below, and pressed again leaves it there. The lanes there start where the song's do.
  const panel = page.locator(".editor");
  await button(page, "C: open Small room").click();
  await panel.waitFor();
  await row(page, ids.room).locator(`.track-name[aria-expanded="true"]`).waitFor();
  await button(page, "C: open Small room").click();
  await settled(page);
  assert.equal(await panel.count(), 1);
  await clean(page, "open below");
  await row(page, ids.kick).locator(".track-name").click();
  await panel.getByRole("tab", { name: "Stutter" }).click();
  const along = panel.locator(".along-song .pair-row > :nth-child(2)").first();
  await along.waitFor();
  await settled(page);
  assert.equal(await left(along), await left(row(page, ids.kick).locator(".lane-of")));
  assert.deepEqual(faults, []);
});

test("with more than four sends a row has three and then the rest behind a button", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => {
    const all = [...p.song.values()] as unknown as { id: never; kind: string; name?: string }[], one = (name: string) => all.find((x) => x.kind === "track" && x.name === name)!.id;
    for (const [from, to] of [["Kick", "Bass"], ["Kick", "Keys"]]) p.by("a2", { make: { id: "?n", kind: "node", in: one(from!), is: "feed", name: "Feed", on: true, x: 0, y: 0, set: { level: -12 } } },
      { make: { id: "?a", kind: "cable", from: one(from!), to: "?n", into: "sound", tap: "after" } }, { make: { id: "?b", kind: "cable", from: "?n", to: one(to!) } } as never);
  });
  await page.locator(".send-names > button").nth(2).waitFor();
  await answered(page);
  assert.deepEqual(await page.locator(".send-names > button").allInnerTexts(), ["A", "B", "C"]);
  assert.equal(await row(page, ids.kick).locator(".song-sends > .send").count(), 3);
  const more = page.getByRole("button", { name: /^\+3 more sends of Keys: / });
  assert.equal(await more.innerText(), "+3");
  // Dim on a track that uses none of those behind it, bright on one that does.
  const colour = (track: string) => page.getByRole("button", { name: new RegExp(`^\\+3 more sends of ${track}: `) }).evaluate((e) => getComputedStyle(e).color);
  assert.notEqual(await colour("Kick"), await colour("Keys"));
  await more.click();
  const all = page.getByRole("group", { name: "All sends of Keys" });
  await all.waitFor();
  assert.equal(await all.locator(".send").count(), 6);
  await clean(page, "all of them");
  await page.keyboard.press("Escape");
  await all.waitFor({ state: "detached" });
  // A letter in there opens its track below, and the panel over Song goes.
  await more.click();
  await all.getByRole("button", { name: /: open Crushed$/ }).click();
  await all.waitFor({ state: "detached" });
  await row(page, ids.crush).locator(`.track-name[aria-expanded="true"]`).waitFor();
  assert.deepEqual(faults, []);
});

test("Master is the last row, stays in sight, and opens below from its name or a device", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 600 });
  await answered(page);
  const row_ = page.locator(".master-row"), name = button(page, "Master: show its sound"), panel = page.locator(".editor");
  const inSight = () => row_.evaluate((e) => { const a = e.getBoundingClientRect(), b = e.closest(".song")!.getBoundingClientRect(); return Math.round(b.bottom - a.bottom); });
  assert.equal(await inSight(), 0);
  assert.equal(await row_.evaluate((e) => e.getBoundingClientRect().height), 57, "a line high, under its edge");
  await page.locator(".song").evaluate((e) => (e.scrollTop = e.scrollHeight));
  await settled(page);
  assert.equal(await inSight(), 0);
  await clean(page);

  await knob(page, "Master level").focus();
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction(() => (window as unknown as { pretend: { changes: unknown[] } }).pretend.changes.length > 0);
  await answered(page);

  await name.click();
  await panel.waitFor();
  await panel.getByRole("tab", { name: "Sound", selected: true }).waitFor();
  await answered(page);
  assert.equal(await inSight(), 0, "with the panel open");
  await clean(page, "Master below");
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "detached" });
  assert.equal(await name.evaluate((e) => e === document.activeElement), true);

  await devices(page).getByRole("button", { name: "Limiter" }).click();
  await panel.getByRole("slider", { name: "Push" }).waitFor();
  await devices(page).locator(`button[aria-pressed="true"]`, { hasText: "Limiter" }).waitFor();

  // While the mixer is there, it has Master.
  await panel.getByRole("button", { name: "Mixer", exact: true }).click();
  await page.locator(".mx-panel").waitFor();
  await row_.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("what of Master's devices doesn't fit is behind “+N more”, red if one of those has failed, and “+ Add” stays", async () => {
  const { page, faults } = await open("master");
  await page.setViewportSize({ width: 1080, height: 600 });
  await answered(page);
  const all = devices(page).locator(":scope > button"), more = page.locator(".master-more"), add = button(page, "+ Add to Master");
  assert.equal(await more.isVisible(), false);
  await pretend(page, (p) => {
    for (let i = 1; i <= 8; i++) p.by("a2", { make: { id: "?n", kind: "node", in: "main", is: "filter", name: `Long filter ${i}`, on: true, x: 0, y: 0 } } as never);
  });
  await more.waitFor();
  await answered(page);
  const seen = await devices(page).locator(":scope > button:visible").count(), hidden = await all.count() - seen;
  assert.ok(seen > 0 && hidden > 0);
  assert.equal(await more.innerText(), `+${hidden} more`);
  assert.match((await more.getAttribute("data-hint"))!, /Long filter 8/);
  // Whole ones only, and both buttons inside the row.
  const line = (await page.locator(".master-line").boundingBox())!;
  for (const e of [...await devices(page).locator(":scope > button:visible").all(), more, add]) {
    const box = (await e.boundingBox())!;
    assert.ok(box.x >= line.x && box.x + box.width <= line.x + line.width + 0.5);
  }
  await clean(page, "more than fit");

  assert.equal(await more.evaluate((e) => e.classList.contains("bad")), false);
  const last = await all.last().getAttribute("data-device");
  await page.evaluate((id) => (window as unknown as { pretend: { fails: (id: string) => void } }).pretend.fails(id), last!); // as dawai says it
  await page.locator(".master-more.bad").waitFor();
  await page.keyboard.press("Escape"); // the notice about it
  await more.click();
  await page.locator(".editor").getByRole("tab", { name: "Sound", selected: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("a track has its tab again after a visit to Master's row", async () => {
  const { page, faults } = await open();
  const panel = page.locator(".editor"), tab = (name: string) => panel.getByRole("tab", { name, selected: true }).waitFor();
  const bass = row(page, ids.bass).locator(".track-name");
  await bass.click();
  await tab("Notes");
  await button(page, "Master: show its sound").click();
  await tab("Sound");
  await bass.click();
  await tab("Notes");
  assert.deepEqual(faults, []);
});

test("“+ Add” on Master's row puts an effect there", async () => {
  const { page, faults } = await open("master");
  const add = button(page, "+ Add to Master"), before = await devices(page).locator(":scope > button").count();
  await add.click();
  const panel = page.getByRole("dialog", { name: "Add to the sound" });
  await panel.waitFor();
  await panel.getByRole("button", { name: "Add Filter" }).click();
  await page.waitForFunction((n) => document.querySelectorAll(".master-devices > button").length > n, before);
  await answered(page);
  assert.ok(await page.evaluate(() => !!document.activeElement?.closest(".master-line")), "the keyboard is on what was added");
  assert.deepEqual(faults, []);
});
