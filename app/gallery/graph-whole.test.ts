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
  // Bass, the chosen track, has its send bright.
  const chosen = await cables(page);
  for (const one of ["out Bass>Master", "out Room>Master", "out Echo>Master"]) assert.ok(chosen.some((c) => c.startsWith(one)), `${one} in ${chosen.join()}`);
  // Perc has no output, so its sends are drawn as one.
  for (const one of ["out Perc>Room", "out Perc>Echo"]) assert.ok(chosen.some((c) => c.startsWith(one)), `${one} in ${chosen.join()}`);
  // Bass is silent, so its send is as dim as its output, and thicker than the others. Bright means heard.
  assert.deepEqual(chosen.filter((c) => c.startsWith("send ")), ["send Bass>Room faint"]);
  assert.deepEqual(await page.locator(".song-cables path.send").evaluateAll((all) => all.map((p) => parseFloat(getComputedStyle(p).strokeWidth)).sort()), [2]);
  await clean(page, "sends");

  await title(page, "Perc").hover();
  const pointed = await cables(page);
  assert.deepEqual(pointed.filter((c) => c.endsWith("bright")), ["out Perc>Echo bright", "out Perc>Room bright"]);
  await page.mouse.move(0, 0);
  assert.deepEqual(await cables(page), chosen);
  // The keyboard does the same.
  await title(page, "Room").focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  assert.deepEqual((await cables(page)).filter((c) => c.endsWith("bright")), ["out Perc>Room bright", "out Room>Master bright", "send Bass>Room bright"]);
  // Arrows go along a track's devices.
  await title(page, "Perc").focus();
  await page.keyboard.press("Tab");
  await page.waitForFunction(() => document.activeElement?.textContent?.startsWith("Send to "));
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
  await page.waitForFunction(() => document.activeElement?.querySelector("b")?.textContent === "Hats");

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

test("the line above stands where a track's does, and a shade says there's more at the right", async () => {
  const { page, faults } = await gallery.open("graph&pretend=mixing");
  await page.setViewportSize({ width: 1080, height: 600 });
  const tab = page.getByRole("tab", { name: "Track", exact: true }), whole = page.getByRole("tab", { name: "Whole song", exact: true });
  await whole.waitFor();
  const before = (await tab.boundingBox())!;
  await whole.click();
  await page.locator(".song-card").first().waitFor();
  await pretend(page, (p) => {
    const all = [...p.song.values()] as { id: `n${number}`; kind: string; name?: string; from?: string; to?: string }[], id = (name: string) => all.find((x) => x.kind === "track" && x.name === name)!.id as unknown as `t${number}`;
    const wire = all.find((x) => x.kind === "cable" && x.from === id("Drum bus") && x.to === "main")!;
    p.by("a2", { remove: wire.id }, { make: { id: "?c", kind: "cable", from: id("Drum bus"), to: id("Big hall"), tap: "after" } });
  });
  assert.deepEqual(await tab.boundingBox(), before);
  const frame = page.locator(".song-frame"), side = (to: "left" | "right") => page.locator(`.song-frame[data-more-${to}]`);
  await side("right").waitFor();
  assert.equal(await side("left").count(), 0);
  await clean(page, "more at the right");
  await frame.locator(".song-graph").evaluate((e) => { e.scrollLeft = e.scrollWidth; });
  await side("left").waitFor();
  await side("right").waitFor({ state: "detached" });
  await clean(page, "more at the left");
  // With room for all of it there's none.
  await page.setViewportSize({ width: 1900, height: 900 });
  await side("left").waitFor({ state: "detached" });
  await side("right").waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("a rack with one device waiting keeps its edge whole, with a small mark after its name", async () => {
  const { page, faults } = await gallery.open("graph&pretend=racks");
  await page.getByRole("tab", { name: "Whole song", exact: true }).click();
  const rack = card(page, "Bass").locator("[data-rack]");
  await rack.waitFor();
  assert.equal(await rack.and(page.locator("[data-some-new]")).count(), 0);
  await pretend(page, (p) => { // Moss put a Delay into Growl, for bar 20
    const all = [...p.song.values()] as { id: `n${number}`; kind: string; name?: string; from?: string; to?: string }[], one = (name: string) => all.find((x) => x.name === name)!;
    const eq = one("EQ"), wire = all.find((x) => x.kind === "cable" && x.from === eq.id && x.to === one("Echo").id)!, had = new Set(p.song.keys());
    const growl = one("Growl").id as unknown as `k${number}`, bass = one("Bass").id as unknown as `t${number}`;
    p.by("a2", { make: { id: "?n", kind: "node", in: bass, is: "delay", name: "Delay", on: true, x: 0, y: 0, rack: growl } }, { remove: wire.id }, { make: { id: "?v", kind: "cable", from: eq.id, to: "?n" } }, { make: { id: "?w", kind: "cable", from: "?n", to: one("Echo").id } });
    const made = [...p.song.keys()].filter((id) => !had.has(id));
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "added Delay", tracks: [bass], makes: made as typeof bass[] as never, cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
  });
  await rack.and(page.locator("[data-some-new]")).waitFor();
  assert.equal(await rack.locator(".node.coming").count(), 0);
  assert.match((await rack.getByRole("button").getAttribute("aria-label"))!, /new in it: Delay, Moss: bar 20/);
  await clean(page, "one new in a rack");
  assert.deepEqual(faults, []);
});
