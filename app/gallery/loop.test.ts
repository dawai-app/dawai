// Bars that go round: the band over the bar numbers, the button in the top bar, L, the ruler's keys and menu, and what's heard next.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const button = (page: Page) => page.locator(".loops button");
const reads = async (page: Page, what: string | undefined) => {
  await page.waitForFunction((what) => document.querySelector(".loops button")?.textContent?.replace("\u00a0", " ") === what, what);
  await settled(page);
};
/** The whole song shows: 72 bars. */
async function open(more = "") {
  const { page, faults } = await gallery.open(`view=Song&still${more}`), ruler = page.getByRole("slider", { name: "Place in the song" }), box = (await ruler.boundingBox())!;
  const at = (bar: number) => box.x + ((bar - 1) / 72) * box.width, y = box.y + 30;
  const drag = async (from: number, to: number, end: () => Promise<void> = () => page.mouse.up()) => { await page.mouse.move(at(from), y); await page.mouse.down(); await page.mouse.move(at(to), y, { steps: 4 }); await end(); };
  return { page, faults, ruler, box, at, y, drag, position: page.locator(".position") };
}

test("drag along the bar numbers, drag an end, and one press stops it and starts it again", async () => {
  const { page, faults, drag, position } = await open(), was = await position.textContent();
  assert.equal(await button(page).count(), 0, "no band, no button");
  await drag(17.5, 20.5);
  await reads(page, "Looping 17–20");
  assert.equal(await position.textContent(), was, "the end of a drag isn't a click");
  assert.deepEqual([await button(page).getAttribute("aria-label"), await button(page).getAttribute("aria-pressed"), await button(page).getAttribute("data-hint")], ["Loop bars 17 to 20", "true", "Looping bars 17–20. Stop looping (L)"]);
  await drag(21.1, 25.1); // its end, taken from outside
  await reads(page, "Looping 17–24");
  await drag(16.9, 19); // its beginning
  await reads(page, "Looping 19–24");
  await drag(21.5, 22.5); // another band, inside the old one
  await reads(page, "Looping 21–22");
  await button(page).click();
  await reads(page, "Loop 21–22");
  assert.deepEqual([await button(page).getAttribute("aria-label"), await button(page).getAttribute("aria-pressed")], ["Loop bars 21 to 22", "false"]);
  await page.keyboard.press("l");
  await reads(page, "Looping 21–22");
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("a drag from right to left, one that's dropped with Escape, a click, and the sections' row", async () => {
  const { page, drag, at, y, position } = await open();
  await drag(20.5, 17.5);
  await reads(page, "Looping 17–20");
  await drag(40.5, 45.5, async () => { await page.keyboard.press("Escape"); await page.mouse.up(); });
  await settled(page);
  await reads(page, "Looping 17–20");
  assert.equal(await position.textContent(), "21.2");
  await page.mouse.move(at(30.5), y); await page.mouse.down(); await page.mouse.move(at(30.5) + 4, y); await page.mouse.up();
  await page.waitForFunction(() => document.querySelector(".position")!.textContent === "30.1");
  await page.mouse.move(at(40.5), y - 22); await page.mouse.down(); await page.mouse.move(at(50.5), y - 22, { steps: 3 }); await page.mouse.up();
  await reads(page, "Looping 17–20");
  await gallery.done(page);
});

test("L with no band takes the section you're in, and four bars where there's none", async () => {
  const { page, ruler } = await open();
  await page.keyboard.press("l");
  await reads(page, "Looping 17–32"); // Drop
  await ruler.focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Remove the loop" }).click();
  await button(page).waitFor({ state: "detached" });
  await page.evaluate(() => (window as unknown as { seek: (beat: number) => void }).seek(264)); // bar 67, after the last clip
  await settled(page);
  await page.keyboard.press("L"); // caps lock is on
  await reads(page, "Looping 67–70");
  await gallery.done(page);
});

test("the ruler's keys and its menu", async () => {
  const { page, ruler, at, y } = await open("&loop=on");
  await ruler.focus();
  assert.equal(await ruler.getAttribute("aria-valuetext"), "Bar 18, Drop, in the loop");
  await page.keyboard.press("Alt+ArrowRight");
  await reads(page, "Looping 18–21");
  await page.keyboard.press("Shift+Alt+ArrowRight"); await page.keyboard.press("Shift+Alt+ArrowRight");
  await reads(page, "Looping 18–23");
  await page.keyboard.press("Alt+ArrowLeft"); await page.keyboard.press("Shift+Alt+ArrowLeft");
  await reads(page, "Looping 17–21");
  for (let i = 0; i < 6; i++) await page.keyboard.press("Shift+Alt+ArrowLeft");
  await reads(page, "Looping 17"); // never less than one
  await page.mouse.click(at(35.5), y, { button: "right" });
  assert.deepEqual(await page.locator("[role=menu]:popover-open button").evaluateAll((all) => all.map((e) => [e.children[1]!.textContent, e.getAttribute("aria-checked")])), [["Loop “Break”, bars 33–40", null], ["Loop", "true"], ["Remove the loop", null], ["Set end marker here", null]]);
  await page.getByRole("menuitem", { name: "Loop “Break”, bars 33–40" }).click();
  await reads(page, "Looping 33–40");
  await page.mouse.click(at(35.5), y, { button: "right" });
  await page.getByRole("menuitemcheckbox", { name: "Loop" }).click();
  await reads(page, "Loop 33–40");
  await gallery.done(page);
});

test("one that waits to start is cancelled with a press, and the old one goes on", async () => {
  const { page } = await open("&loop=waiting");
  await reads(page, "Loop 33–40");
  assert.deepEqual([await button(page).getAttribute("aria-label"), await button(page).getAttribute("data-hint")], ["Loop bars 33 to 40, waiting. Cancel", "Moss is about to loop bars 33–40. Cancel (L)"]);
  const rows = page.locator(".side section").first().getByRole("listitem");
  assert.match((await rows.last().textContent())!, /bar 57, not while looping/);
  assert.equal(await page.locator(".landing").count(), 1, "what the song doesn't get to has no place on the strip");
  await page.keyboard.press("l");
  await reads(page, "Looping 17–20");
  await gallery.done(page);
});

test("a band past the end of the song is always in sight", async () => {
  const { page, ruler } = await open("&loop=far");
  await reads(page, "Loop 75–78");
  assert.equal(await ruler.getAttribute("aria-valuemax"), "80");
  await gallery.done(page);
});

test("an agent loops some bars: the window says so, the playhead stays in them, and one press stops it", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=loops");
  await says(page, "Moss is looping bars 3–4.");
  await reads(page, "Looping 3–4");
  assert.equal(await button(page).getAttribute("data-hint"), "Moss is looping bars 3–4. Stop looping (L)");
  // From beat 9 to its end takes under 4 seconds, and nothing more is said about the place meanwhile.
  const seen = await page.evaluate(() => new Promise<number[]>((done) => { const all: number[] = [], { dawai } = window as unknown as Its, look = () => { all.push(dawai.beat()); if (dawai.running() > 50) done(all); else requestAnimationFrame(look); }; look(); }));
  assert.ok(seen.every((b) => b >= 8 && b < 16) && seen.some((b) => b > 15) && seen.at(-1)! < 11, `${Math.min(...seen)} to ${Math.max(...seen)}`);
  await page.locator(".notice").getByRole("button", { name: "Stop looping" }).click();
  await reads(page, "Loop 3–4");
  assert.deepEqual(await pretend(page, (p) => p.heard.filter((m) => m.is === "loop").map(({ ask: _, ...m }) => m)), [{ is: "loop", set: "off" }]);
  assert.match((await page.getByRole("list", { name: "History" }).textContent())!, /Moss looped bars 3–4/);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
