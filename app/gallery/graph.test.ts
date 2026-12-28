// The large graph with its list of tracks, on the window's own parts and a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const open = (more = "") => gallery.open(`graph&pretend=${more}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const rail = (page: Page) => page.getByRole("navigation", { name: "Tracks" });
const tile = (page: Page, name: string) => rail(page).getByRole("button", { name, exact: true });
const end = (page: Page) => page.locator(".graph-end");
const box = (page: Page, name: string) => page.locator('[data-part="chain"] .node > [data-item]', { hasText: name });
const show = (page: Page, which: "Track" | "Whole song") => page.getByRole("tab", { name: which, exact: true }).click();
const focused = (page: Page, text: string) => page.waitForFunction((text) => document.activeElement?.textContent === text, text);

test("the tracks stand at the left with Master at their foot, and the chosen one's graph ends in its level", async () => {
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  assert.deepEqual(await rail(page).getByRole("button").allInnerTexts(), ["Drums", "Bass", "Chords", "+ Track", "Master"]);
  assert.equal(await tile(page, "Bass").getAttribute("aria-pressed"), "true");
  await clean(page, "a track");

  await tile(page, "Chords").click();
  await box(page, "Pad").waitFor();
  assert.equal(await box(page, "Filter").count(), 0);
  // The last cable runs into the level, which stands where the mixer did.
  const into = await page.evaluate(() => {
    const level = document.querySelector(".graph-end")!.getBoundingClientRect(), ends = [...document.querySelectorAll<SVGPathElement>(".cables path.sound")].map((p) => { const at = p.getPointAtLength(p.getTotalLength()).matrixTransform(p.getScreenCTM()!); return Math.abs(at.x - level.left) < 2 && at.y > level.top && at.y < level.top + 36; });
    return ends.filter(Boolean).length;
  });
  assert.ok(into > 0, "a cable ends at it");

  await end(page).getByRole("button", { name: /Mute/ }).click();
  await end(page).getByRole("button", { name: /Mute/, pressed: true }).waitFor();
  // What's turned here is asked of dawai, and comes back.
  for (const [name, key] of [["Chords level", "ArrowLeft"], ["Chords pan", "ArrowRight"]] as const) {
    const dial = end(page).getByRole("slider", { name }), was = await dial.getAttribute("aria-valuetext");
    await dial.press(key);
    await answered(page);
    assert.notEqual(await dial.getAttribute("aria-valuetext"), was, name);
  }
  await end(page).getByRole("button", { name: /^Output of Chords/ }).click();
  await page.getByRole("button", { name: "Add send…" }).waitFor();
  await clean(page, "its output open");
  await page.keyboard.press("Escape");

  await tile(page, "Master").click();
  await page.getByRole("slider", { name: "Master level" }).waitFor();
  assert.equal(await end(page).getByRole("button", { name: /Mute|Solo/ }).count(), 0);
  await clean(page, "Master");
  assert.deepEqual(faults, []);
});

test("by keyboard: arrows go down the list, + Track adds one and shows it, and Add is above the graph", async () => {
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  await tile(page, "Bass").focus();
  await page.keyboard.press("ArrowDown");
  await focused(page, "Chords");
  await page.keyboard.press("Enter");
  await box(page, "Pad").waitFor();
  await page.keyboard.press("ArrowDown");
  await focused(page, "+ Track");
  await pretend(page, (p) => { p.acts = { did: [{ made: { id: "t900" as never, kind: "track", name: "Track 4", colour: 7, order: 20 } }], ids: { "?track": "t900" as never } }; });
  await page.keyboard.press("Enter");
  await tile(page, "Track 4").and(page.locator('[aria-pressed="true"]')).waitFor();
  await page.getByText("This track has no sound yet.").waitFor();
  await clean(page, "a track with no sound");
  await tile(page, "Bass").click();
  await page.locator(".graph-bar").getByRole("button", { name: "+ Add" }).waitFor();
  assert.deepEqual(faults, []);
});

test("a device's panel opens in the graph's place, and sound can be sent to the level", async () => {
  const { page, faults } = await open();
  await box(page, "Saw").press("Enter");
  await page.locator(".box-panel").waitFor();
  await clean(page, "a panel");
  await page.getByRole("button", { name: "+ Add send…" }).press("Enter");
  await end(page).getByRole("button", { name: "Level" }).press("Enter");
  await page.locator(".notice", { hasText: "Saw goes to the mixer as well" }).waitFor();
  assert.deepEqual(faults, []);
});

test("Whole song has a card for each track, and from there a device or a name goes into its track", async () => {
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  // By keyboard, and the keyboard stays on the tabs.
  await page.getByRole("tab", { name: "Track", exact: true }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.locator(".song-card").nth(3).waitFor();
  await focused(page, "Whole song");
  assert.equal(await page.locator(".song-card").count(), 4);
  await page.locator(".song-cables path.out").nth(2).waitFor({ state: "attached" });
  assert.equal(await rail(page).count(), 0);
  assert.equal(await page.locator(".editor").count(), 0);
  await clean(page, "the whole song");

  await page.locator(".song-card .node > [data-item]", { hasText: "Filter" }).click();
  await box(page, "Filter").and(page.locator('[aria-pressed="true"]')).waitFor();
  assert.equal(await tile(page, "Bass").getAttribute("aria-pressed"), "true");

  await show(page, "Whole song");
  // By keyboard, a name goes to its graph and the keyboard goes along.
  await page.locator('.song-card[aria-label="Chords"] .song-head > .track-name').press("Enter");
  await box(page, "Pad").waitFor();
  await focused(page, "Chords");
  assert.deepEqual(faults, []);
});

test("very full, failed, and while an agent changes it, the graph can be read", async () => {
  for (const scene of ["large", "failed", "boxes", "sends"]) {
    const { page, faults } = await open(scene);
    await rail(page).waitFor();
    await page.locator(".graph-end").waitFor();
    await clean(page, scene);
    assert.deepEqual(faults, [], scene);
    await gallery.done(page);
  }
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Rain on a tin roof, all night long", colour: 3, order: 9 } }));
  await tile(page, "Rain on a tin roof, all night long").waitFor();
  await clean(page, "an agent added a track with a long name");
  assert.deepEqual(faults, []);
});

test("in a low window, and with no tracks", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 600 });
  await box(page, "Filter").waitFor();
  await clean(page, "1080 x 600");
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ remove: t.id }] : []))));
  await page.getByText("No tracks yet").waitFor();
  await clean(page, "no tracks");
  assert.deepEqual(faults, []);
});

test("a device's On switch at its top turns it off and on, and its menu is in order", async () => {
  const { page, faults } = await open();
  const device = page.locator('[data-part="chain"] .node', { has: page.locator("[data-item]", { hasText: "Filter" }) });
  await device.getByRole("button", { name: "Filter on", pressed: true }).click();
  await device.getByRole("button", { name: "Filter on", pressed: false }).waitFor();
  await clean(page, "a device off");
  await box(page, "Filter").click({ button: "right" });
  const all = (await page.getByRole("menuitem").allInnerTexts()).map((x) => x.split("\n")[0]!);
  const order = ["Open", "Rename", "Replace…", "Switch on", "Duplicate", "Group into rack", "Add send…", "Move to…", "Bounce to sample…", "Select", "Remove"];
  assert.deepEqual(all.filter((x) => order.includes(x)), order.filter((x) => all.includes(x)), all.join());
  assert.deepEqual(faults, []);
});
