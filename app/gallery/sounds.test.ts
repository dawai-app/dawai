// The Sounds tab, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = (view = "Song", more = "") => gallery.open(`view=${view}&pretend=${more}`);
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const panel = (page: Page) => page.getByRole("complementary", { name: "Sounds" });
const goes = (page: Page) => panel(page).locator(".goes").innerText();
const tracks = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((t) => (t.kind === "track" ? [t.name] : [])));
const added = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).filter((s) => "do" in s && s.do === "add_sound"));
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
/** A track with nothing on it, which an agent makes, and it's chosen. */
const empty = async (page: Page) => {
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Track 3", colour: 3, order: 9 } }));
  await page.locator(".track-name, .names button").filter({ hasText: "Track 3" }).click();
};

test("Add says where a sound goes: on the chosen track that has none, else on a new one", async () => {
  const { page, faults } = await open();
  await page.getByText("Sounds", { exact: true }).click();
  const list = panel(page).getByRole("list", { name: "Sounds" });
  assert.equal(await goes(page), "Adds a new track", "the bass has a sound");
  assert.equal(await list.getByRole("button", { name: /^Add / }).count(), 19);
  // In Song the bass is chosen from the start, so effects say where they would go.
  assert.equal(await list.locator(".day .where").innerText(), "At the end of Bass");
  assert.equal(await list.getByText("In this song").count(), 0, "no recordings");
  await clean(page);
  await empty(page);
  assert.equal(await goes(page), "Adds to Track 3");
  await clean(page);
  await list.getByRole("button", { name: "Add Saw" }).click();
  await answered(page);
  await page.locator(".notice", { hasText: "Track 3 now plays Saw." }).waitFor();
  assert.equal((await added(page)).length, 1);
  assert.ok("to" in (await added(page))[0]!);
  assert.equal(await goes(page), "Adds a new track", "it has one now");
  // The person's last word is dawai's: its reason stands under the row.
  await pretend(page, (p) => { p.refusal = { wrong: "Track 3 has a sound already", fix: "Add a new track instead", why: "in_the_way" }; });
  await list.getByRole("button", { name: "Add Kick" }).click();
  await answered(page);
  assert.match(await panel(page).getByRole("alert").innerText(), /Track 3 has a sound already\. Add a new track instead\. Nothing was added\./);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("many recordings with long names come after dawai's own, in the order they came in", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...Array.from({ length: 200 }, (_, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name: `Rain on a tin roof, take ${i + 1}, recorded from the kitchen window`, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 2 } }))));
  await page.keyboard.press("/");
  const names = panel(page).locator(".what .name");
  assert.equal(await names.count(), 219);
  assert.match(await names.nth(19).innerText(), /take 1,/);
  assert.match(await names.nth(218).innerText(), /take 200,/);
  await clean(page);
  const sideways = await panel(page).locator(".scrolls").evaluate((e) => e.scrollWidth - e.clientWidth);
  assert.equal(sideways, 0, "a long name is cut, not the panel widened");
  await panel(page).locator("[data-item]").last().scrollIntoViewIfNeeded();
  assert.ok(await panel(page).locator(".goes").isVisible());
  assert.deepEqual(faults, []);
});

test("with no tracks, Find a sound opens the list, and it can all be done and undone from the keyboard", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ remove: t.id }] : []))));
  const find = page.getByRole("button", { name: "Find a sound" });
  await find.focus();
  await page.keyboard.press("Enter");
  const focused = () => page.evaluate(() => (document.activeElement as HTMLElement).innerText.replace(/\s+/g, " "));
  await page.waitForFunction(() => document.activeElement?.matches(".sounds [data-item]"));
  assert.match(await focused(), /^Saw/);
  assert.equal(await goes(page), "Adds a new track");
  await clean(page);
  await page.keyboard.press("Escape");
  assert.match(await focused(), /Find a sound/, "back where it was");
  await page.keyboard.press("/");
  await page.waitForFunction(() => document.activeElement?.matches(".sounds [data-item]"));
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: "Added the track Tone." }).waitFor();
  assert.deepEqual(await tracks(page), ["Master", "Tone"]);
  assert.match(await focused(), /^Tone/, "the keyboard stays on the row");
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await tracks(page), ["Master"]);
  assert.deepEqual(faults, []);
});

test("an effect goes last on the chosen track, its box is chosen, and with no track it's off", async () => {
  const { page, faults } = await open("Sound");
  await page.keyboard.press("/");
  const list = panel(page).getByRole("list", { name: "Sounds" }), where = list.locator(".day .where"), add = list.getByRole("button", { name: "Add Echo" });
  assert.equal(await where.innerText(), "At the end of Bass");
  await add.focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: "Added Echo to Bass." }).waitFor();
  const [step] = await added(page);
  assert.ok(step && "to" in step && "sound" in step && step.sound === "echo");
  assert.equal(await page.locator(".sound-row.selected .row-nodes button[aria-pressed=true]").filter({ hasText: "Echo" }).count(), 1, "the new box is chosen");
  assert.equal(await page.evaluate(() => (document.activeElement as HTMLElement).getAttribute("aria-label")), "Add Echo", "the keyboard stays");
  await clean(page);
  // The chosen track goes, and nothing else is chosen.
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.name === "Bass" ? [{ remove: t.id }] : []))));
  await where.filter({ hasText: "Select a track first." }).waitFor();
  assert.equal(await add.getAttribute("aria-disabled"), "true");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a track with no sound has a Find a sound button in its Sound tab", async () => {
  const { page, faults } = await open("Clips");
  await empty(page);
  await page.getByText("Sound", { exact: true }).last().click(); // the editor's tab, below the view of that name
  await clean(page);
  await page.locator(".no-sound").getByRole("button", { name: "Find a sound" }).click();
  await page.waitForFunction(() => document.activeElement?.matches(".sounds [data-item]"));
  assert.equal(await goes(page), "Adds to Track 3");
  assert.deepEqual(faults, []);
});
