// What isn't in use steps back: Mute, Solo, a track's clip buttons, a Stop with nothing to stop and Master's "+ Add" are
// quiet until their track is pointed at, chosen or reached by the keyboard, and take the same room either way.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { colours } from "../look/tokens.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const rgb = (hex: string) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(", ")})`;
/** How it looks: "quiet" is a dim word with no ground, "bright" isn't, and "unseen" isn't drawn at all. */
const looks = (it: Locator) => it.evaluate((e, dim) => {
  const s = getComputedStyle(e);
  for (let x: Element | null = e; x; x = x.parentElement) if (getComputedStyle(x).opacity === "0") return "unseen";
  return s.color === dim && s.backgroundColor === "rgba(0, 0, 0, 0)" ? "quiet" : "bright";
}, rgb(colours.dim));
/** Where the buttons stand in what they're in, however far that has scrolled. */
const rooms = (inside: Locator) => inside.evaluate((box) => { const at = box.getBoundingClientRect(); return [...box.querySelectorAll(".two button, .launches button, .stop")].map((e) => { const r = e.getBoundingClientRect(); return [r.x - at.x, r.y - at.y, r.width, r.height].map(Math.round).join(); }); });

test("in Song a row's Mute, Solo and clip buttons step back until it's pointed at, chosen or has the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Song&state=live");
  const rows = page.locator(".song-track"), chosen = page.locator(".song-track.selected"), other = page.locator(".song-track:not(.selected)").filter({ has: page.locator(".launch.playing") }).first();
  const of = (row: Locator) => Promise.all([row.locator(".mute[aria-pressed=false]"), row.locator(".solo[aria-pressed=false]"), row.locator(".launch:not(.playing, .waiting)").first(), row.locator(".launch.playing")].map((l) => looks(l.first())));
  await rows.first().waitFor();
  await page.mouse.move(0, 0);
  await settled(page);
  const before = await rooms(other);
  assert.deepEqual(await of(other), ["quiet", "quiet", "unseen", "bright"]);
  assert.equal(await looks(chosen.locator(".solo")), "bright");
  assert.deepEqual(await problems(page), []);
  // Pointed at.
  await page.mouse.move(0, 0);
  await other.locator(".lane-of").hover();
  await settled(page);
  assert.deepEqual((await of(other)).slice(0, 2), ["bright", "bright"]);
  assert.notEqual(await looks(other.locator(".launch:not(.playing, .waiting)").first()), "unseen");
  assert.deepEqual(await rooms(other), before);
  // The keyboard.
  await page.mouse.move(0, 0);
  await other.locator(".solo").focus();
  await settled(page);
  assert.notEqual(await looks(other.locator(".launch:not(.playing, .waiting)").first()), "unseen");
  assert.equal(await looks(other.locator(".mute")), "bright");
  assert.deepEqual(faults, []);
});

test("under the clips a column steps back until its name, a clip or its mixer is pointed at or has the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Clips");
  const strips = page.locator(".clips .strip"), stops = page.locator(".clips .stops > div"), names = page.locator(".clips .names button");
  const of = async (i: number) => [await looks(strips.nth(i).locator(".mute")), await looks(strips.nth(i).locator(".solo")), await looks(stops.nth(i).locator(".stop"))];
  await strips.first().waitFor();
  const chosen = await names.evaluateAll((all) => all.findIndex((e) => e.getAttribute("aria-pressed") === "true"));
  const i = chosen === 1 ? 2 : 1;
  await page.mouse.move(0, 0);
  await settled(page);
  const clips = page.locator(".clips"), before = await rooms(clips);
  assert.deepEqual(await of(i), ["quiet", "quiet", "quiet"]);
  assert.deepEqual((await of(chosen)).slice(0, 2), ["bright", "bright"]);
  const scene = page.locator(".clips .rows .row-launch .button").first();
  assert.equal(await looks(scene), "quiet");
  assert.deepEqual(await problems(page), []);
  for (const at of [names.nth(i), page.locator(`.clips .cell[data-slot="${i}:0"]`), strips.nth(i)]) {
    await page.mouse.move(0, 0);
    await at.hover();
    await settled(page);
    assert.deepEqual(await of(i), ["bright", "bright", "bright"]);
  }
  assert.deepEqual(await rooms(clips), before);
  await page.mouse.move(0, 0);
  await names.nth(i).focus();
  await settled(page);
  assert.deepEqual(await of(i), ["bright", "bright", "bright"]);
  await scene.focus();
  await settled(page);
  assert.deepEqual(await of(i), ["quiet", "quiet", "quiet"]);
  assert.deepEqual(faults, []);
});

test("Master's \"+ Add\" steps back until Master is pointed at, chosen or has the keyboard", async () => {
  for (const [view, master] of [["Song", ".master-row"], ["Clips", ".clips-master"]] as const) {
    const { page, faults } = await gallery.open(`view=${view}&pretend=master`), add = page.getByRole("button", { name: "+ Add to Master" });
    await add.waitFor();
    await page.mouse.move(0, 0);
    await settled(page);
    assert.equal(await looks(add), "quiet", view);
    assert.deepEqual(await problems(page), []);
    await page.mouse.move(0, 0);
    await page.locator(master).hover();
    await settled(page);
    assert.equal(await looks(add), "bright", view);
    await page.mouse.move(0, 0);
    await add.focus();
    await settled(page);
    assert.equal(await looks(add), "bright", view);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});
