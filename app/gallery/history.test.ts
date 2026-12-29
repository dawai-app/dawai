// History beyond its newest 200 lines, and one person's: older ones come as the end is neared, and nothing that's read moves.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const list = (page: Page) => page.getByRole("list", { name: "History" });
const rows = (page: Page) => list(page).locator("li.line");
const has = (page: Page, n: number) => page.waitForFunction((n) => document.querySelectorAll('[aria-label="History"] li.line').length === n, n);
const asked = (page: Page) => pretend(page, (p) => p.heard.filter((m) => m.is === "older").length);
const toEnd = (page: Page) => page.locator("aside.side > .scrolls").evaluate((e) => { e.scrollTop = e.scrollHeight; });
const menu = (page: Page) => page.getByRole("combobox", { name: "Whose changes" });
/** `DAWAI_SHOTS`: a folder to keep pictures in. */
const picture = async (page: Page, name: string) => { if (process.env.DAWAI_SHOTS) await page.screenshot({ path: `${process.env.DAWAI_SHOTS}/${name}.png` }); };

/** The milliseconds that ten changes take to show, and what of them was script, styles and layout. */
async function changes(page: Page, from: number) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Performance.enable");
  const spent = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));
  const before = await spent();
  const took = await page.evaluate(async (from) => {
    const p = (window as unknown as { pretend: import("../link/pretend.ts").Pretend }).pretend, times: number[] = [];
    for (let i = from; i < from + 10; i++) {
      const start = performance.now();
      p.by("a2", { make: { id: `?s${i}` as never, kind: "section", at: i * 4, name: `Part ${i}` } } as never);
      await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      times.push(Math.round(performance.now() - start));
    }
    return times;
  }, from);
  const after = await spent();
  const each = (name: string) => Math.round((after[name]! - before[name]!) * 100);
  await cdp.detach();
  return `${took.join(" ")} (each: script ${each("ScriptDuration")}, styles ${each("RecalcStyleDuration")}, layout ${each("LayoutDuration")})`;
}

async function open() {
  const { page, faults } = await gallery.open("view=Song&pretend=history");
  await page.setViewportSize({ width: 1080, height: 700 });
  await has(page, 200);
  await settled(page);
  return { page, faults };
}

test("older lines come at the end, by pointer and by keyboard, and one person's with a menu", async () => {
  const { page, faults } = await open();
  assert.equal(await asked(page), 0, "none are asked for until the end is near");

  // By keyboard: End goes to the last line, which gets the next page, and the keyboard stays on it.
  await rows(page).first().focus();
  await page.keyboard.press("End");
  const last = await rows(page).last().getAttribute("id"), at = (await page.locator(`#${last}`).boundingBox())!.y;
  await has(page, 400);
  await answered(page);
  assert.equal(await page.evaluate(() => document.activeElement?.id), last);
  assert.equal((await page.locator(`#${last}`).boundingBox())!.y, at, "what's being read doesn't move");
  await page.keyboard.press("ArrowDown");
  assert.notEqual(await page.evaluate(() => document.activeElement?.id), last, "and goes on to the older ones");
  await page.locator(".history-aloud", { hasText: "200 older changes loaded." }).waitFor({ state: "attached" });
  assert.equal(await asked(page), 1);
  // The check scrolls the list, which may get another page: so it comes after what counts them.
  assert.deepEqual(await problems(page), []);
  await answered(page);

  // Another's lines: from the newest, with days, and new ones of theirs behind "new".
  await menu(page).selectOption("Moss");
  await has(page, 200);
  await page.locator(".history-aloud", { hasText: "Moss: 200 changes" }).waitFor({ state: "attached" });
  await answered(page);
  assert.equal(await list(page).locator("li.line", { hasText: "You" }).count(), 0);
  await list(page).locator("li.day").first().waitFor();
  await page.locator("aside.side section").last().evaluate((e) => { e.scrollIntoView(); });
  await picture(page, "one-person");
  await menu(page).focus();
  await pretend(page, (p) => { p.by("p1", { make: { id: "?s", kind: "section", at: 0, name: "Mine" } } as never); p.by("a2", { make: { id: "?t", kind: "section", at: 16, name: "Theirs" } } as never); });
  await page.getByRole("button", { name: "1 new in History. Show" }).waitFor();
  assert.deepEqual(await problems(page), []);
  await answered(page);

  // A page that can't be had says so, and is tried again.
  await pretend(page, (p) => { p.refusal = { wrong: "No" }; });
  await toEnd(page);
  const failed = page.locator(".history-end", { hasText: "Older changes couldn’t be loaded." });
  await failed.waitFor();
  await toEnd(page);
  await answered(page);
  await picture(page, "try-again");
  const before = await asked(page);
  await failed.getByRole("button", { name: "Try again" }).click();
  await failed.waitFor({ state: "detached" });
  await page.waitForFunction(() => document.querySelectorAll('[aria-label="History"] li.line').length > 300);
  assert.ok((await asked(page)) > before);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("2,000 lines are the most, and the list says so", async () => {
  const { page, faults } = await open();
  console.log("ms for a change with 200 lines:", await changes(page, 100));
  await has(page, 200);
  for (let n = 400; n <= 2000; n += 200) {
    await toEnd(page);
    await has(page, n);
  }
  await page.getByText("Only the newest 2,000 are shown. Pick one person to go further back.").waitFor();
  await toEnd(page);
  await answered(page);
  assert.equal(await asked(page), 9);
  await picture(page, "most");
  // How long a change takes to show with all of them on screen.
  console.log("ms for a change with 2,000 lines:", await changes(page, 200));
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
