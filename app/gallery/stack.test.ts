// Several notices at once: where they stand, what folds, and that what's beside them can still be read.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const SIZES = [{ width: 1440, height: 900 }, { width: 1080, height: 600 }];
const says = (page: Page) => page.locator(".notices .says").allInnerTexts();
/** The edges of everything that's in `.notices`. */
const edges = (page: Page) => page.locator(".notices > *").evaluateAll((all) => ({ right: Math.max(...all.map((e) => e.getBoundingClientRect().right)), bottom: Math.max(...all.map((e) => e.getBoundingClientRect().bottom)) }));

test("in Clips they stand above the Stop buttons and left of Master, and the older ones are one line, which opens them", async () => {
  const { page, faults } = await gallery.open("layout=first&view=Clips&said=several");
  for (const size of SIZES) {
    await page.setViewportSize(size);
    await settled(page);
    const at = await edges(page), stops = (await page.locator(".clips .stops").boundingBox())!, master = (await page.locator(".clips-master").boundingBox())!;
    assert.ok(at.bottom <= stops.y && at.right <= master.x, `${size.width}: ${JSON.stringify({ at, stops: stops.y, master: master.x })}`);
  }
  assert.deepEqual(await says(page), ["“Rain song” couldn’t be exported. The disk is full.", "Vox now plays Chant."], "what failed is never folded");
  await page.getByRole("button", { name: "2 more: show" }).focus();
  await page.keyboard.press("Enter");
  await page.getByText("Too late to cancel").waitFor();
  await page.waitForFunction(() => document.activeElement?.closest(".notice")?.textContent?.includes("Too late to cancel"));
  assert.deepEqual(await says(page), ["Too late to cancel “Swap to Rolling”. It landed at bar 23.", "Moss stopped the music.", "“Rain song” couldn’t be exported. The disk is full.", "Vox now plays Chant."]);
  assert.deepEqual(await problems(page), []); // last: it presses Escape, which takes the newest away
  const { page: folded } = await gallery.open("layout=first&view=Clips&said=several");
  await folded.locator(".notices .folded").waitFor();
  assert.deepEqual(await problems(folded), [], "with the older ones folded");
  assert.deepEqual(faults, []);
});

test("they stand over the clips only while Clips shows some, and otherwise at the bottom right as in Song", async () => {
  const { page, faults } = await gallery.open("layout=first&view=Clips&said=kept");
  /** How far the notices' right edge is from the window's, once they're there. */
  const inset = async () => {
    await settled(page);
    return page.locator(".notices").evaluate((e) => innerWidth - e.getBoundingClientRect().right);
  };
  const beside = await inset();
  assert.ok(beside > 100, `in Clips, ${beside} px: left of Master`);
  await page.getByRole("tab", { name: "Song" }).click();
  await page.locator(".clips-area").waitFor({ state: "detached" });
  assert.equal(await inset(), 14, "in Song");
  await page.getByRole("tab", { name: "Clips" }).click();
  await page.locator(".clips-area").waitFor();
  assert.equal(await inset(), beside, "back in Clips");
  const { page: empty, faults: more } = await gallery.open("layout=first&view=Clips&state=empty&said=kept");
  await settled(empty);
  assert.equal(await empty.locator(".notices").evaluate((e) => innerWidth - e.getBoundingClientRect().right), 14, "in Clips with no tracks");
  assert.deepEqual([...faults, ...more], []);
});

test("with Agents open at 1080 × 600 the panel can still be scrolled to its last line, which no notice covers", async () => {
  const { page, faults } = await gallery.open("layout=first&view=Song&said=several");
  await page.setViewportSize(SIZES[1]!);
  await page.getByRole("button", { name: "Agents", exact: true }).click();
  await page.getByRole("button", { name: "2 more: show" }).click();
  await settled(page);
  const last = page.locator(".side .line").last();
  await last.scrollIntoViewIfNeeded();
  const line = (await last.boundingBox())!, panel = (await page.locator(".side").boundingBox())!, notices = (await page.locator(".notices").boundingBox())!;
  assert.ok(panel.height > 200, `the panel has ${panel.height} px`);
  assert.ok(line.y >= panel.y && line.y + line.height <= notices.y, JSON.stringify({ line, notices }));
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in Song at 1080 they stand above Master’s row, and let through what’s dragged over them", async () => {
  const { page, faults } = await gallery.open("layout=first&view=Song&said=several");
  await page.setViewportSize(SIZES[1]!);
  await settled(page);
  const at = await edges(page), master = (await page.locator(".master-row").boundingBox())!;
  assert.equal(Math.round(master.y - at.bottom), 8, JSON.stringify({ at, master }));
  const words = (await page.locator(".notices .says").last().boundingBox())!;
  const point = { x: words.x + 10, y: words.y + words.height / 2 };
  const look = () => page.evaluate(({ x, y }) => ({ faint: getComputedStyle(document.querySelector(".notices")!).filter, onNotice: !!document.elementFromPoint(x, y)!.closest(".notices") }), point);
  assert.deepEqual(await look(), { faint: "none", onNotice: true });
  // A track dragged by its name, over a notice.
  const name = (await page.locator(".song [data-track-name]").first().boundingBox())!;
  await page.mouse.move(name.x + 5, name.y + name.height / 2);
  await page.mouse.down();
  await page.mouse.move(point.x, point.y, { steps: 5 });
  await settled(page);
  assert.deepEqual(await look(), { faint: "opacity(0.4)", onNotice: false });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await look(), { faint: "none", onNotice: true });
  // A file held over the window, and taken out of it again.
  const file = (type: string) => page.evaluate((type) => {
    const data = new DataTransfer();
    data.items.add(new File([""], "Clap.wav"));
    document.querySelector(".song")!.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: data }));
  }, type);
  await file("dragover");
  assert.deepEqual(await look(), { faint: "opacity(0.4)", onNotice: false });
  await file("dragleave");
  assert.deepEqual(await look(), { faint: "none", onNotice: true });
  assert.deepEqual(faults, []);
});
