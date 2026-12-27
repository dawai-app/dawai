// The whole song in the large graph: a card for each track, and the cables between them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend } from "./pretending.ts";

const gallery = theGallery();
const card = (page: Page, name: string) => page.locator(`.song-card[aria-label="${name}"]`);
const title = (page: Page, name: string) => card(page, name).locator(".song-head > .track-name");
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const open = async (more = "", ask = "") => {
  const opened = await gallery.open(`graph&pretend=${more}${ask}`);
  await opened.page.getByRole("tab", { name: "Whole song", exact: true }).click();
  await opened.page.locator(".song-card").first().waitFor();
  return opened;
};
/** How strongly each cable shows, by its kind and the tracks it joins. */
const cables = (page: Page) => page.evaluate(() => {
  const name = (id: string) => document.querySelector(`.song-card[data-track="${id}"]`)!.getAttribute("aria-label");
  return [...document.querySelectorAll<SVGPathElement>(".song-cables path")].map((p) => `${p.classList[0]} ${name(p.dataset.a!)}>${name(p.dataset.b!)} ${Number(getComputedStyle(p).opacity) > 0.5 ? "bright" : "faint"}`).sort();
});
const left = async (page: Page, name: string) => (await card(page, name).boundingBox())!.x;

test("tracks that others go into stand to their right, Master last, with thick outputs and thin sends", async () => {
  const { page, faults } = await open("sends");
  await page.locator(".song-cables path.send").first().waitFor({ state: "attached" });
  assert.ok(await left(page, "Bass") < await left(page, "Room"));
  assert.equal(await left(page, "Room"), await left(page, "Echo"));
  assert.ok(await left(page, "Echo") < await left(page, "Master"));
  await card(page, "Hats").getByText("No output").waitFor();
  // Bass, the chosen track, has its send bright. Perc's are faint.
  const chosen = await cables(page);
  for (const one of ["out Bass>Master", "out Room>Master", "out Echo>Master"]) assert.ok(chosen.some((c) => c.startsWith(one)), `${one} in ${chosen.join()}`);
  // Bass is silent, so its send is as dim as its output, and thicker than the others. Bright means heard.
  assert.deepEqual(chosen.filter((c) => c.startsWith("send ")), ["send Bass>Room faint", "send Perc>Echo faint", "send Perc>Room faint"]);
  assert.deepEqual(await page.locator(".song-cables path.send").evaluateAll((all) => all.map((p) => parseFloat(getComputedStyle(p).strokeWidth)).sort()), [1.25, 1.25, 2]);
  await clean(page, "sends");

  await title(page, "Perc").hover();
  const pointed = await cables(page);
  assert.deepEqual(pointed.filter((c) => c.endsWith("bright")), ["send Perc>Echo bright", "send Perc>Room bright"]);
  await page.mouse.move(0, 0);
  assert.deepEqual(await cables(page), chosen);
  // The keyboard does the same.
  await title(page, "Room").focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  assert.deepEqual((await cables(page)).filter((c) => c.endsWith("bright")), ["out Room>Master bright", "send Bass>Room bright", "send Perc>Room bright"]);
  // Arrows go along a track's devices.
  await title(page, "Perc").focus();
  await page.keyboard.press("Tab");
  await page.waitForFunction(() => document.activeElement?.textContent === "Feed");
  assert.deepEqual(faults, []);
});

test("who listens to whom, what a macro moves, and a track that's heard or silent", async () => {
  const { page, faults } = await open("boxes", "&macros");
  await page.locator(".song-cables path.side").first().waitFor({ state: "attached" });
  const sides = (await cables(page)).filter((c) => c.startsWith("side "));
  assert.ok(sides.some((c) => c.startsWith("side Drums>Bass")), sides.join());
  await clean(page, "sidechain");
  // Arrows go along a track's devices.
  await page.locator('.song-card[aria-label="Drums"] .node > [data-item]').first().focus();
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction(() => document.activeElement?.textContent === "Hats");

  const moved = () => page.locator(".song-devices > [data-moved] .node b").allInnerTexts();
  assert.deepEqual(await moved(), []);
  await page.getByRole("button", { name: "Energy", exact: true }).hover();
  await page.locator(".song-devices > [data-moved]").first().waitFor();
  assert.ok((await moved()).length > 0);
  await page.mouse.move(0, 0);
  await page.locator(".song-devices > [data-moved]").first().waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Energy", exact: true }).focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await page.locator(".song-devices > [data-moved]").first().waitFor();
  assert.deepEqual(faults, []);
});

test("silent is dim, muted can be unmuted, failed is red, and what waits is dashed", async () => {
  const { page, faults } = await open("loops");
  await title(page, "Drums").and(page.locator(".playing")).waitFor();
  // Muted in the track's graph, it stays so on its card.
  await page.getByRole("tab", { name: "Track", exact: true }).click();
  await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Drums", exact: true }).click();
  await page.locator(".graph-end").getByRole("button", { name: /Mute/ }).click();
  await page.locator(".graph-end").getByRole("button", { name: /Mute/, pressed: true }).waitFor();
  await page.getByRole("tab", { name: "Whole song", exact: true }).click();
  const unmute = card(page, "Drums").getByRole("button", { name: /Mute/, pressed: true });
  await unmute.waitFor();
  assert.equal(await title(page, "Drums").and(page.locator(".playing")).count(), 0);
  await clean(page, "muted");
  await unmute.click();
  await unmute.waitFor({ state: "detached" });
  await title(page, "Drums").and(page.locator(".playing")).waitFor();
  assert.deepEqual(faults, []);
  await gallery.done(page);

  const failing = await open("failed");
  await card(failing.page, "Bass").locator(".node.failed").waitFor();
  await clean(failing.page, "failed");
  await gallery.done(failing.page);

  const waiting = await open("coming");
  await card(waiting.page, "Rain").and(waiting.page.locator(".coming")).waitFor();
  await card(waiting.page, "Bass").and(waiting.page.locator(".leaving")).waitFor();
  await waiting.page.locator(".song-cables path.waits").first().waitFor({ state: "attached" });
  await card(waiting.page, "Bass").locator(".goes-words").waitFor();
  await clean(waiting.page, "waiting");
  assert.deepEqual(waiting.faults, []);
});

test("in a low window, with a long name, and with 200 tracks", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 600 });
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Rain on a tin roof, all night long", colour: 3, order: 9 } }));
  await card(page, "Rain on a tin roof, all night long").waitFor();
  await clean(page, "1080 x 600");
  await gallery.done(page);

  const many = await open("", "&many=200");
  await many.page.locator(".song-card").nth(200).waitFor();
  assert.equal(await many.page.locator(".song-card").count(), 201);
  await many.page.locator(".song-cables path.out").nth(199).waitFor({ state: "attached" });
  await title(many.page, "Bass 50").scrollIntoViewIfNeeded();
  await title(many.page, "Bass 50").hover();
  assert.equal(await many.page.locator(".song-cables path.near").count(), 1);
  assert.deepEqual([...faults, ...many.faults], []);
});
