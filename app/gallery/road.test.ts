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

test("it's there while a change waits, a loop goes round or a launch waits, and in Sound it isn't", async () => {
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

  // A launch that waits for Play has no bar, so only its track says that it waits.
  await pretend(page, (p) => {
    const clip = [...p.song.values()].find((x) => x.kind === "clip" && x.row !== undefined)!;
    p.say({ is: "waiting", waiting: [{ number: 451, who: "a2", title: "launch", tracks: [(clip as { in: string }).in], cue: true, asked: "bar", held: true, needs: [], loading: [], does: [{ launch: clip.id }] }] } as never);
  });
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
    await page.mouse.move(5, 890);
    await page.mouse.down();
    const from = await page.evaluate(() => performance.now());
    return () => page.waitForFunction((from) => performance.now() > from + 1500, from);
  };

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
