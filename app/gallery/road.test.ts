// The next 8 bars take room only while there's something to show on them, and they never come or go under the pointer.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

const strip = (page: Page) => page.locator(".road.next"); // its group of labels has no size of its own
const comes = (page: Page) => strip(page).waitFor();
const goes = (page: Page) => strip(page).waitFor({ state: "detached" });
/** A change that waits for bar 15, or nothing that waits. */
const waits = (page: Page, yes = true) => page.evaluate((yes) => { const { pretend: p } = window as unknown as Its; p.say({ is: "waiting", waiting: yes ? [{ number: 450, who: "a2", title: "open the filter", tracks: [], cue: false, asked: "4 bars", lands: { at: 56, running: 56 }, held: false, needs: [], loading: [] }] : [] }); }, yes);
const view = (page: Page, name: string) => page.locator(".topbar").getByRole("tab", { name, exact: true }).press("Enter"); // the panel below has a "Sound" too

test("it's there while a change to the song waits, a fade runs or a loop goes round, and in Sound it isn't", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const height = () => page.locator("main").evaluate((e) => e.getBoundingClientRect().height);
  await settled(page);
  assert.equal(await strip(page).count(), 0, "nothing waits");
  const without = await height();

  await waits(page);
  await comes(page);
  await settled(page);
  assert.equal(without - await height(), 80, "the view gives it its room");
  assert.deepEqual(await problems(page), []);
  await view(page, "Clips");
  await comes(page);
  await view(page, "Sound");
  await goes(page);
  await view(page, "Song");
  await comes(page);
  await waits(page, false);
  await goes(page);
  await settled(page);
  assert.equal(await height(), without);
  assert.deepEqual(await problems(page), []);

  await pretend(page, (p) => p.looping({ now: { from: 40, to: 56, on: true, by: "p1", switched_by: "p1" } }));
  await comes(page);
  await pretend(page, (p) => p.looping({ now: { from: 40, to: 56, on: false, by: "p1", switched_by: "p1" } }));
  await goes(page);

  // A fade is asked for as a launch is, and isn't a change to the song, but it brings the strip.
  await pretend(page, (p) => p.say({ is: "waiting", waiting: [{ number: 451, who: "a2", title: "Fade over 4 bars", tracks: [], cue: true, asked: "bar", lands: { at: 56, running: 56 }, ramp_ends: 72, held: false, needs: [], loading: [] }] }));
  await comes(page);
  await waits(page, false);
  await goes(page);

  // What's wrong stands in its place, in every view.
  await view(page, "Sound");
  await pretend(page, (p) => p.cut(true));
  await page.locator(".road").getByRole("alert").getByText("Reconnecting to the sound…").waitFor();
  assert.deepEqual(faults, []);
});

test("it doesn't come or go while the mouse is down, nor within a second of a click", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  // When the mouse was let go, and when the strip came or went after that, by the page's own clock.
  await page.evaluate(() => {
    const w = window as unknown as { let: number; came: number; went: number };
    addEventListener("pointerup", () => { w.let = performance.now(); }, true);
    let there = !!document.querySelector(".road");
    new MutationObserver(() => {
      if (there === !!document.querySelector(".road")) return;
      there = !there;
      w[there ? "came" : "went"] = performance.now();
    }).observe(document.body, { childList: true, subtree: true });
  });
  const after = (what: "came" | "went") => page.evaluate((what) => { const w = window as unknown as Record<string, number>; return w[what]! - w.let!; }, what);
  /** Holds the button down, on nothing, for longer than a click would hold the strip back. */
  const held = async () => {
    await page.mouse.move(5, 5); // on the top bar, which the strip doesn't move
    await page.mouse.down();
    const from = await page.evaluate(() => performance.now());
    return () => page.waitForFunction((from) => performance.now() > from + 1500, from);
  };

  // A button has the keyboard, as after any click, and loses it at the next press. That isn't letting go.
  await page.locator(".topbar").getByRole("tab", { name: "Song", exact: true }).click();
  let longer = await held();
  await waits(page);
  await longer();
  assert.equal(await strip(page).count(), 0, "not while the mouse is down");
  await page.mouse.up();
  await comes(page);
  assert.ok(await after("came") >= 990, `came ${await after("came")} ms after the click`);

  longer = await held();
  await waits(page, false);
  await longer();
  assert.equal(await strip(page).count(), 1, "nor does it go");
  await page.mouse.up();
  await goes(page);
  assert.ok(await after("went") >= 990, `went ${await after("went")} ms after the click`);
  assert.deepEqual(faults, []);
});

test("launches alone don't bring it, so the grid stays where it is for the next click", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.evaluate(() => addEventListener("pointerup", () => { (window as unknown as { let: number }).let = performance.now(); }, true));
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  const tiles = page.locator(".tile"), place = async () => (await tiles.first().boundingBox())!.y, was = await place();
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.waiting.length);
  for (const [i, tile] of [tiles.nth(0), tiles.nth(1)].entries()) {
    await tile.click();
    await page.waitForFunction((n) => (window as unknown as Its).pretend.waiting.length === n, i + 1);
    // For longer than a click would hold the strip back.
    await page.waitForFunction(() => performance.now() > (window as unknown as { let: number }).let + 1500);
    await settled(page);
    assert.equal(await strip(page).count(), 0);
    assert.equal(await place(), was);
  }
  assert.equal(await asked(), 2);

  // Once it's there for a change, they're on it too.
  await page.mouse.move(5, 5);
  await pretend(page, (p) => p.say({ is: "waiting", waiting: [...p.waiting, { number: 452, who: "a2", title: "open the filter", tracks: [], cue: false, asked: "4 bars", lands: { at: 56, running: 56 }, held: false, needs: [], loading: [] }] }));
  await comes(page);
  await page.waitForFunction(() => document.querySelectorAll(".road .waiting-label").length === 3);
  assert.deepEqual(faults, []);
});

test("nor while the pointer is over what it would move", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=mixing");
  const mute = page.getByRole("button", { name: /^Mute / }).first(), where = async () => (await mute.boundingBox())!.y;
  await mute.waitFor();
  const was = await where(), listed = page.locator(".side").getByText("open the filter");
  await mute.hover();
  // It starts to wait and lands, with nothing clicked.
  await waits(page);
  await listed.waitFor();
  await settled(page);
  assert.deepEqual([await strip(page).count(), await where()], [0, was]);
  await waits(page, false);
  await listed.waitFor({ state: "detached" });
  await settled(page);
  assert.deepEqual([await strip(page).count(), await where()], [0, was]);
  // With another waiting, they come once the pointer is on the top bar, also while the keyboard is in the view.
  await waits(page);
  await mute.focus();
  await page.mouse.move(5, 5);
  await comes(page);
  // With nothing left in them they stay under a resting pointer, and go when it leaves.
  const low = await where();
  await mute.hover();
  await waits(page, false);
  await listed.waitFor({ state: "detached" });
  await settled(page);
  assert.deepEqual([await strip(page).count(), await where()], [1, low]);
  await page.mouse.move(5, 5);
  await goes(page);
  assert.equal(await where(), was);
  assert.deepEqual(faults, []);
});
