// What stands round the clips: Master's column at the right, what a send's letter opens, and that the next 8 bars don't
// push the mixer away.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { mastered, mixing } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery(), { eq } = mastered();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const sized = async (page: Page, width: number, height: number) => { await page.setViewportSize({ width, height }); await settled(page); };
const master = (page: Page) => page.locator(".clips-master");
const name = (page: Page) => master(page).getByRole("button", { name: "Master: show its sound" });
const panelName = (page: Page) => page.locator(".editor [data-panel=name]");
const open = async (page: Page) => { await settled(page); return page.locator(".editor").count(); };

test("Master stands at the right of Clips, and stays there while the tracks scroll", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=full");
  await sized(page, 1080, 600);
  const where = () => page.evaluate(() => {
    const box = (q: string) => document.querySelector(q)!.getBoundingClientRect(), m = box(".clips-master"), clips = box(".clips");
    return { left: m.left, right: m.right, top: m.top, after: m.left >= clips.right, name: box(".clips-master .mx-name").top, names: box(".clips .names").top };
  });
  const at = await where();
  assert.ok(at.after && at.right <= 1080, JSON.stringify(at));
  assert.ok(Math.abs(at.name - at.names) < 8, "its name stands with the tracks’ names");
  await master(page).getByRole("slider", { name: "Master level" }).waitFor();
  await page.locator(".clips").evaluate((e) => { e.scrollLeft = e.scrollWidth; e.scrollTop = e.scrollHeight; });
  await settled(page);
  assert.deepEqual(await where(), at);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("Master’s name and its devices open it in the panel below", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master");
  await name(page).waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await open(page), 0);
  const eqRow = master(page).locator(`[data-device="${eq}"]`);
  await eqRow.press("Enter");
  await page.locator(".editor .patch").getByRole("button", { name: "EQ", exact: true }).waitFor();
  await answered(page);
  assert.equal(await panelName(page).textContent(), "Master");
  assert.equal(await eqRow.getAttribute("aria-pressed"), "true");
  await eqRow.press("Enter");
  assert.equal(await open(page), 1, "a device never shuts it");
  await name(page).press("Enter");
  assert.equal(await open(page), 0, "its name again does");
  await name(page).press("Enter");
  assert.equal(await open(page), 1);
  assert.equal(await name(page).getAttribute("aria-expanded"), "true");
  await master(page).getByRole("button", { name: "+ Add to Master" }).waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a send’s letter opens its track, and pressing it again leaves the panel open", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=mixing");
  const letter = page.locator(".clips .strips button.send-letter:visible").first();
  await letter.waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await open(page), 0);
  const to = (await letter.getAttribute("aria-label"))!.replace(/^A: open /, "");
  await letter.press("Enter");
  assert.equal(await open(page), 1);
  assert.equal(await panelName(page).textContent(), `A${to}`);
  await letter.press("Enter");
  assert.equal(await open(page), 1);
  assert.equal(await panelName(page).textContent(), `A${to}`);

  // Where the mixer gives way, the keyboard goes to the panel's name.
  await page.keyboard.press("Escape");
  await sized(page, 1080, 600);
  await letter.press("Enter");
  await settled(page);
  assert.equal(await page.locator(".clips .strips").isVisible(), false);
  assert.equal(await panelName(page).evaluate((e) => e === document.activeElement), true);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a change that starts waiting doesn’t bring the next 8 bars where they’d take the mixer’s room", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=mixing"), { bass } = mixing(), mixer = page.locator(".clips .strips"), next = page.locator(".road.next");
  await mixer.waitFor();
  await sized(page, 1080, 720);
  await page.locator(`.clips [data-track-name="${bass}"]`).press("Enter");
  assert.equal(await open(page), 1);
  assert.equal(await mixer.isVisible(), true);
  await page.evaluate((bass) => {
    const p = (window as unknown as Its).pretend;
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number + 1, who: "a2", title: "removed Filter", tracks: [bass], cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
  }, bass as never);
  await next.waitFor({ state: "attached" });
  await settled(page);
  assert.deepEqual([await next.isVisible(), await mixer.isVisible()], [false, true]);
  await clean(page);
  // With the panel shut, or with room for both, they're there.
  await sized(page, 1440, 900);
  assert.deepEqual([await next.isVisible(), await mixer.isVisible()], [true, true]);
  await sized(page, 1080, 720);
  await page.keyboard.press("Escape");
  assert.equal(await open(page), 0);
  assert.deepEqual([await next.isVisible(), await mixer.isVisible()], [true, true]);
  assert.deepEqual(faults, []);
});
