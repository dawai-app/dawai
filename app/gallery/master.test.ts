// Master's own sound: its row in Sound, its boxes in the Sound tab, and the ways to select it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, type Its } from "./pretending.ts";
import { mastered } from "../link/songs.ts";

const gallery = theGallery(), { eq, limiter } = mastered();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
/** What has been asked to change: each message's kind, and what it's about. */
const changes = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "turn" || m.is === "let_go" ? [m.set] : m.is === "edit" ? [JSON.stringify(m.steps)] : ["solo", "unsolo"].includes(m.is) ? [m.is] : [])));
const boxes = (page: Page, within: string) => page.locator(`${within} [data-box-id]`).evaluateAll((all) => all.map((e) => (e as HTMLElement).dataset.boxId));

test("Sound has Master last, its boxes open and turn, and M and S leave it alone", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), row = page.locator(".sound-row.master");
  await row.waitFor();
  assert.equal(await page.locator(".sound-row").last().getAttribute("data-track"), "main");
  assert.deepEqual(await boxes(page, ".sound-row.master"), [eq, limiter]);
  assert.equal(await row.getByRole("button", { name: /To / }).count(), 0, "it goes nowhere else");
  await row.getByRole("slider", { name: "Master level" }).waitFor();
  await row.getByRole("button", { name: "Master: show its sound" }).click();
  const patch = page.locator(".editor .patch");
  await patch.waitFor();
  // Its level comes between the two: the mixer stands there.
  const left = async (name: string) => (await patch.locator(".node").filter({ has: page.getByText(name, { exact: true }) }).boundingBox())!.x;
  assert.ok(await left("EQ") < await left("Mixer") && await left("Mixer") < await left("Limiter"));
  assert.equal(await patch.locator(".cable.sound").count(), 2);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  await patch.getByRole("slider", { name: "Push" }).focus();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => (window as unknown as Its).pretend.changes.length === 1);
  await answered(page);
  assert.deepEqual([...new Set(await changes(page))], [limiter], "the box it's on, and no other");
  const before = await changes(page);
  await patch.getByRole("button", { name: "Limiter", exact: true }).focus();
  await page.keyboard.press("m");
  await page.keyboard.press("s");
  await answered(page);
  assert.deepEqual(await changes(page), before);

  // Its other tabs say what it hasn't got.
  for (const [tab, says] of [["Notes", "Master has no notes."], ["Automation", "Master’s automation is in Song, under “Shared by the whole song”."], ["Fills", "Master has no fills."]] as const) {
    await page.locator(".editor").getByRole("tab", { name: tab }).click();
    await page.getByText(says).waitFor();
  }
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in Clips the word Master selects it, and a box on it can be switched off", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master"), name = page.getByRole("button", { name: "Master: show its sound" });
  await name.click();
  await page.locator(".editor .patch").waitFor();
  assert.equal(await name.getAttribute("aria-pressed"), "true");
  assert.deepEqual(await boxes(page, ".editor .patch"), [eq, limiter]);
  await page.locator(".editor .patch").getByRole("button", { name: "EQ", exact: true }).focus();
  await page.keyboard.press("0");
  await page.locator(".editor .patch").getByRole("button", { name: "EQ, Off" }).waitFor();
  await answered(page);
  assert.equal((await changes(page)).at(-1), JSON.stringify([{ set: eq, field: "on", now: false }]));
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("with 30 tracks Master stays at the bottom while they scroll", async () => {
  const { page, faults } = await gallery.open("view=Sound&state=full");
  const gap = () => page.evaluate(() => document.querySelector(".sound")!.getBoundingClientRect().bottom - document.querySelector(".sound-row.master")!.getBoundingClientRect().bottom);
  assert.ok(Math.abs(await gap()) <= 8);
  await page.locator(".sound").evaluate((e) => { e.scrollTop = e.scrollHeight / 2; });
  await settled(page);
  assert.ok(Math.abs(await gap()) <= 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
