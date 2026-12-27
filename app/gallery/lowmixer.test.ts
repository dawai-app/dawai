// The mixer in the panel below, on the window's own parts and a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { mixing } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = mixing();
const open = (view: "Song" | "Sound", scene = "lowmixing") => gallery.open(`lowmixer&view=${view}&pretend=${scene}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const bar = (page: Page) => page.getByRole("group", { name: "Below" });
const mixer = (page: Page) => page.locator(".mx");
const strip = (page: Page, track: string) => page.locator(`.mx-strip[data-drop-track="${track}"]`);
const devices = (page: Page) => page.getByRole("group", { name: "Master’s devices" });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const knob = (page: Page, name: string) => page.getByRole("slider", { name, exact: true });
const top = (page: Page, css: string) => page.locator(css).first().evaluate((e) => Math.round(e.getBoundingClientRect().top));
/** What has been asked to change. */
const asked = (page: Page) => pretend(page, (p) => p.changes.length);
/** Six more devices on Master, joined in after its EQ, "Room" the last of them. */
const crowd = (p: Its["pretend"]) => {
  const names = ["Wide", "Glue", "Air", "Tape", "Tilt", "Room"], eq = "n900", out = [...p.song.values()].find((t) => t.kind === "cable" && t.from === eq) as { id: string; to: string };
  p.by("a2", { remove: out.id as never }, ...names.map((name, i) => ({ make: { id: `?${i}`, kind: "node", in: "main", is: "filter", name, on: true, x: 0, y: 0 } })) as never[],
    ...[eq, ...names.map((_, i) => `?${i}`)].map((from, i) => ({ make: { id: `?c${i}`, kind: "cable", from, to: i < names.length ? `?${i}` : out.to, into: "sound" } })) as never[]);
};

test("a column for each track with its sends in rows, Master at the right, and all of it in a small window", async () => {
  const { page, faults } = await open("Song");
  await knob(page, "Keys to Crushed").waitFor();
  assert.deepEqual(await bar(page).getByRole("button").allInnerTexts(), ["Kick", "Mixer"]);
  assert.equal(await mixer(page).locator(".mx-strip").count(), 10);
  assert.deepEqual(await page.locator(".mx-to").allTextContents(), ["A Big hall", "B Dub echo", "C Small room", "D Crushed"]);
  // A send stands on one line all the way across, with its name, and its amount beside it.
  const keys = await strip(page, ids.keys).locator(".mx-send").evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return Math.round(r.top + r.height / 2); }));
  assert.deepEqual(await page.locator(".mx-to").evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return Math.round(r.top + r.height / 2); })), keys);
  assert.equal(await strip(page, ids.keys).locator(`[data-to="${ids.hall}"] .send-amount`).innerText(), (await knob(page, "Keys to Big hall").getAttribute("aria-valuetext"))!.split(",")[0]);
  assert.equal(await strip(page, ids.kick).locator(".send-amount").allInnerTexts().then((all) => all.join("")), "");
  // An unused one is a faint ring here, in sight without pointing at it.
  await page.mouse.move(-1, -1);
  assert.equal(await strip(page, ids.snare).locator(`[data-to="${ids.crush}"]`).evaluate((e) => getComputedStyle(e).opacity), "1");
  assert.equal(await strip(page, ids.snare).locator(`[data-to="${ids.crush}"] .round-knob.unused`).count(), 1);
  // Master: its level on the others' line, its devices beside it, and nothing it can't do.
  assert.equal(await top(page, ".mx-master .level .slot"), await top(page, `.mx-strip[data-drop-track="${ids.kick}"] .level .slot`));
  assert.deepEqual(await devices(page).getByRole("button").allInnerTexts(), ["EQ", "Limiter"]);
  assert.equal(await page.locator(".mx-master").getByRole("button", { name: /Solo|Mute|Output/ }).count(), 0);
  const last = await page.locator(".mx-master").evaluate((e) => Math.round(e.getBoundingClientRect().right));
  assert.ok(last > 1400 && last <= 1440, String(last));
  await clean(page);
  assert.equal(await asked(page), 0);

  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  assert.equal(await page.locator(".mixer-panel").evaluate((e) => e.getBoundingClientRect().height), 292);
  assert.deepEqual(await mixer(page).evaluate((e) => [e.scrollHeight - e.clientHeight, e.getBoundingClientRect().bottom <= innerHeight]), [0, true], "nothing is out of sight below");
  await clean(page, "small");
  assert.deepEqual(faults, []);
});

test("X, Mixer and Hide shut and open it, and Escape shuts it", async () => {
  const { page, faults } = await open("Song");
  await mixer(page).waitFor();
  const shut = () => mixer(page).waitFor({ state: "detached" });
  await page.keyboard.press("x");
  await shut();
  await page.keyboard.press("x");
  await mixer(page).waitFor();
  await bar(page).getByRole("button", { name: "Mixer" }).click();
  await shut();
  await button(page, "Show").click();
  await mixer(page).waitFor();
  await button(page, "Hide").click();
  await shut();
  await button(page, "Show").click();
  // The keyboard was in the mixer: it goes to the bar's button.
  await knob(page, "Kick pan").focus();
  await page.keyboard.press("Escape");
  await shut();
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Mixer");
  // Escape shuts what's open over it first.
  await page.keyboard.press("x");
  await button(page, "Output of Bass: Master").click();
  await page.getByRole("dialog", { name: "Output of Bass" }).getByRole("button", { name: /^Sidechain: Kick/ }).waitFor();
  await clean(page, "the output panel");
  await page.keyboard.press("Escape");
  await page.getByRole("dialog", { name: "Output of Bass" }).waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await mixer(page).count(), 1);
  assert.deepEqual(faults, []);
});

test("under Song a name opens that track and “Mixer” goes back, and a send, pan and Mute ask for their change", async () => {
  const { page, faults } = await open("Song");
  await knob(page, "Snare to Small room").press("ArrowUp");
  await knob(page, "Snare pan").press("ArrowRight");
  await button(page, "Mute Snare").click();
  await answered(page);
  const sent = JSON.stringify(await pretend(page, (p) => p.changes));
  assert.match(sent, /set\.level/);
  assert.match(sent, /set\.pan/);
  assert.match(sent, /mute/);

  await mixer(page).getByRole("button", { name: "Snare", exact: true }).click();
  await mixer(page).waitFor({ state: "detached" });
  await page.getByRole("region", { name: "Snare" }).locator(".graph-low").waitFor();
  assert.deepEqual(await bar(page).getByRole("button").allInnerTexts(), ["Snare", "Mixer"]);
  await clean(page, "a track");
  await bar(page).getByRole("button", { name: "Mixer" }).click();
  await mixer(page).waitFor();
  // One of Master's devices opens Master, with it chosen.
  await devices(page).getByRole("button", { name: "Limiter" }).click();
  await page.getByRole("region", { name: "Master" }).locator(".graph-low [aria-pressed=true]", { hasText: "Limiter" }).waitFor();
  assert.deepEqual(faults, []);
});

test("under Sound a press shows the graph above and the mixer stays, and the bar has no name", async () => {
  const { page, faults } = await open("Sound");
  await mixer(page).waitFor();
  assert.deepEqual(await bar(page).getByRole("button").allInnerTexts(), ["Mixer"]);
  await mixer(page).getByRole("button", { name: "Bass", exact: true }).click();
  await page.locator(".graph-bar .track-name", { hasText: "Bass" }).waitFor();
  assert.equal(await mixer(page).getByRole("button", { name: "Bass", exact: true }).getAttribute("aria-pressed"), "true");
  await page.locator(".mx-to", { hasText: "Dub echo" }).click();
  await page.locator(".graph-bar .track-name", { hasText: "Dub echo" }).waitFor();
  await devices(page).getByRole("button", { name: "Limiter" }).click();
  await page.locator(".graph-bar .track-name", { hasText: "Master" }).waitFor();
  await page.locator(".graph-view [aria-pressed=true]", { hasText: "Limiter" }).waitFor();
  assert.equal(await mixer(page).count(), 1);
  await clean(page);
  await page.setViewportSize({ width: 1080, height: 600 });
  await clean(page, "small");
  assert.deepEqual(faults, []);
});

test("with more devices than fit, “+3 more” scrolls Master's list, red if one of those isn't working, and “+ Add” adds", async () => {
  const { page, faults } = await open("Sound");
  await devices(page).getByRole("button", { name: "Limiter" }).waitFor();
  assert.equal(await page.locator(".mx-more").count(), 0);
  await page.setViewportSize({ width: 1080, height: 600 });
  await button(page, "+ Add to Master").click();
  const panel = page.getByRole("dialog", { name: "Add to the sound" });
  await panel.getByRole("button", { name: "Add Filter" }).click();
  await panel.waitFor({ state: "detached" });
  await answered(page);
  await page.waitForFunction(() => document.activeElement?.matches("[data-device]") && document.activeElement.textContent === "Filter");
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit" && JSON.stringify(m.steps).includes("add_node")).length), 1);

  await pretend(page, crowd);
  await page.waitForFunction(() => document.querySelectorAll(".mx-list > button").length === 9);
  const more = page.locator(".mx-more");
  await more.waitFor();
  const hidden = Number((await more.innerText()).match(/\+(\d+) more/)![1]);
  assert.ok(hidden >= 3, String(hidden));
  assert.equal(await page.locator(".mx-more.bad").count(), 0);
  await clean(page, "more than fit");
  // Checking the screen goes through everything by keyboard, which scrolls the list. So it's back at its top, and then one
  // that's out of sight fails.
  await devices(page).evaluate((e) => { e.scrollTop = 0; });
  await more.waitFor();
  await pretend(page, (p) => { const last = [...p.song.values()].filter((t) => t.kind === "node" && t.in === "main" && t.name === "Room"); p.fails(last[0]!.id as never); });
  await page.locator(".mx-more.bad").waitFor();
  await more.click();
  await page.waitForFunction(() => document.querySelector(".mx-list")!.scrollTop > 0);
  await clean(page, "scrolled");
  assert.deepEqual(faults, []);
});

test("a song with nothing sent has no send rows, and one that's going says so in its column", async () => {
  const { page, faults } = await open("Song", "");
  await mixer(page).waitFor();
  assert.equal(await page.locator(".mx-send, .mx-to").count(), 0);
  assert.equal(await top(page, ".mx-master .level .slot"), await top(page, ".mx-strip .level .slot"));
  assert.equal(await devices(page).getByRole("button").count(), 0);
  await clean(page);
  await page.setViewportSize({ width: 1080, height: 600 });
  await clean(page, "small");
  const going = await open("Sound", "going");
  await going.page.locator(".mx-strip.leaving .goes-words").waitFor();
  await clean(going.page, "going");
  assert.deepEqual(faults.concat(going.faults), []);
});
