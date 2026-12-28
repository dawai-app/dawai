// A track picked by clicking its name: "Move to…" for a device, and a sidechain from another view or by keyboard.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const bar = (page: Page) => page.locator(".about-bar.ask [role=status] b");
const rail = (page: Page, track: string) => page.locator(".graph-rail").getByRole("button", { name: track, exact: true });
const device = (page: Page, text: string) => page.locator(".patch [data-part] .node > [data-item]", { hasText: text }).first();
/** The names that are outlined. */
const outlined = (page: Page) => page.locator("button[data-can]").evaluateAll((all) => [...new Set(all.map((b) => (b as HTMLElement).innerText.trim().split("\n").at(-1)!))]);
/** The names in the list of tracks that are dim. */
const dim = (page: Page) => page.locator(".graph-rail [data-dim]").allInnerTexts();
const moves = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])).filter((s) => "do" in s && s.do === "move_node").length);
const askMove = async (page: Page, what: string) => {
  await device(page, what).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to…" }).click();
};

test("Move to… outlines the tracks that can take the device, and one click moves it", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await askMove(page, "compressor");
  await bar(page).getByText("Move Compressor: click a track.").waitFor();
  const names = await outlined(page);
  assert.ok(names.includes("Drums") && names.includes("Master") && !names.includes("Bass"), names.join());
  const gone = await dim(page);
  assert.ok(gone.includes("Bass") && gone.includes("+ Track") && !gone.includes("Drums"), gone.join());
  assert.deepEqual(await problems(page), []);
  await rail(page, "Drums").hover();
  await bar(page).getByText("Compressor → Drums").waitFor();
  await pretend(page, (p) => { p.acts = { did: [], ids: {} }; });
  await rail(page, "Drums").click();
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  assert.equal(await moves(page), 1);
  assert.deepEqual(faults, []);
});

test("a Notes box can't go on Master, a press elsewhere moves nothing, and Return picks", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await askMove(page, "Notes box");
  await bar(page).getByText("Move Notes box: click a track.").waitFor();
  assert.ok(!(await outlined(page)).includes("Master"));
  assert.ok((await dim(page)).includes("Master"), "what can't be picked steps back");
  await rail(page, "Master").hover();
  await bar(page).getByText("Only effects can go on Master.").waitFor();
  await rail(page, "Bass").click();
  assert.equal(await moves(page), 0);
  await pretend(page, (p) => { p.acts = { did: [], ids: {} }; });
  await rail(page, "Drums").focus();
  await page.keyboard.press("Enter");
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  assert.equal(await moves(page), 1);
  assert.deepEqual(faults, []);
});

test("a sidechain's track is picked in another view too, and one that would go round says why", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  // An agent gives Bass a compressor that follows Drums, and Chords one that follows Bass.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], at = (name: string) => all.find((x) => x.kind === "track" && x.name === name)!.id as never;
    for (const [on, heard, name] of [["Bass", "Drums", "Duck"], ["Chords", "Bass", "Squash"]] as const) p.by("a2", { make: { id: "?c", kind: "node", in: at(on), is: "compressor", name, on: true, x: 0, y: 0 } }, { make: { id: "?t", kind: "cable", from: at(heard), to: "?c", into: "trigger", tap: "raw" } });
  });
  await page.getByRole("button", { name: "Sidechain: Drums, Duck" }).click();
  await page.getByRole("menuitem", { name: "Change…" }).click();
  await bar(page).getByText("Sidechain of Duck: click a track.").waitFor();
  await page.locator(".topbar").getByRole("tab", { name: "Song", exact: true }).click();
  const names = await outlined(page);
  assert.ok(names.includes("Drums") && !names.includes("Chords") && !names.includes("Master"), names.join());
  await page.locator(".song-track [data-track-name]", { hasText: "Chords" }).hover();
  await bar(page).getByText("Bass: Chords already has it as its sidechain, and sound can’t go in a circle.").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.locator(".topbar").getByRole("tab", { name: "Clips", exact: true }).click();
  assert.ok((await outlined(page)).includes("Drums"));
  assert.deepEqual(await problems(page), []);
  await page.locator(".names .track-name", { hasText: "Drums" }).click();
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await page.locator(".topbar").getByRole("tab", { name: "Sound", exact: true }).click();
  await page.getByRole("button", { name: "Sidechain: Drums, Duck" }).waitFor();
  assert.deepEqual(faults, []);
});
