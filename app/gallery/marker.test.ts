// The play marker: where Play begins. What moves it, how it's seen and read, and Shift Space, which goes on instead.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
/** What was asked about the place since the last time, without the numbers of the asking. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.splice(0).flatMap((m) => (["play", "pause", "jump", "play_marker", "loop"].includes(m.is) ? [Object.fromEntries(Object.entries(m).filter(([k]) => k !== "ask"))] : [])));
const marker = (page: Page) => pretend(page, (p) => p.playMarker.at);
const at = (page: Page) => pretend(page, (p) => p.playback.place.at);
const read = (page: Page) => page.locator(".ruler-strip").getAttribute("aria-valuetext");

test("the bar numbers move the playhead and the marker, a click in a track only the marker, and Play begins there while Shift Space goes on", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), play = page.locator(".topbar .button.main"), lane = page.locator(".song-track .timeline").first(), ruler = page.locator(".ruler-strip");
  await asked(page);
  // In a new song the marker is at the start, and the playhead isn't.
  assert.equal(await play.getAttribute("data-hint"), "Shift Space goes on from where it stopped.");
  assert.match((await read(page))!, /, Play starts at bar 1$/);

  await ruler.click({ position: { x: 200, y: 30 } });
  await answered(page);
  const there = await marker(page);
  assert.ok(there > 0);
  assert.deepEqual(await asked(page), [{ is: "play_marker", at: there }, { is: "jump", at: there }]);
  assert.equal(await play.getAttribute("data-hint"), null, "the playhead is at the marker");
  assert.doesNotMatch((await read(page))!, /Play starts/);

  const stood = await at(page);
  await lane.click({ position: { x: 600, y: 30 } });
  await answered(page);
  const clicked = await marker(page);
  assert.ok(clicked > there);
  assert.deepEqual(await asked(page), [{ is: "play_marker", at: clicked }], "nothing that's heard moves");
  assert.equal(await at(page), stood);
  assert.match((await read(page))!, /, Play starts at bar \d+$/);

  // The flag says what it is, and the rest of the bar numbers says nothing.
  const box = (await ruler.boundingBox())!;
  // Along the foot, until the pointer is on it: the flag stands at the grid line the click went to.
  let x = 620;
  while (x > 500 && !(await ruler.getAttribute("data-hint"))) await page.mouse.move(box.x + (x -= 4), box.y + box.height - 4);
  assert.equal(await ruler.getAttribute("data-hint"), "Play starts here.");
  await page.mouse.move(box.x + x, box.y + 28);
  await page.locator(".ruler-strip:not([data-hint])").waitFor();

  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "play" }]);
  assert.equal(await at(page), clicked, "Play begins at the marker");
  await page.keyboard.press("Shift+Space");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "pause" }], "while it plays, Shift Space stops it");
  await page.keyboard.press("Shift+Space");
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "play", going_on: true }]);
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("“Previous section” and a loop dragged over the bar numbers move the marker", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), box = (await page.locator(".ruler-strip").boundingBox())!;
  await asked(page);
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await answered(page);
  const back = await marker(page);
  assert.deepEqual(await asked(page), [{ is: "play_marker", at: back }, { is: "jump", at: back }]);
  await page.mouse.move(box.x + 300, box.y + 30);
  await page.mouse.down();
  await page.mouse.move(box.x + 500, box.y + 30, { steps: 4 });
  await page.mouse.up();
  await answered(page);
  const [loop, ...rest] = await asked(page);
  assert.deepEqual([loop!.is, rest], ["loop", []], "dawai moves the marker itself");
  assert.equal(await marker(page), loop!.from);
  assert.deepEqual(faults, []);
});

/** Where the flag's pole is drawn, in pixels from the ruler's left: in the lowest row of its layer there's nothing else. */
const pole = (page: Page) => page.locator(".ruler-flag canvas").evaluate((c: HTMLCanvasElement) => new Promise<number>((done) => requestAnimationFrame(() => requestAnimationFrame(() => {
  const row = c.getContext("2d")!.getImageData(0, c.height - 1, c.width, 1).data, at = [...Array(c.width).keys()].find((i) => row[i * 4 + 3]! > 0);
  done(at === undefined ? -1 : (at * c.clientWidth) / c.width);
}))));

test("the flag stands on its bar line, zoomed out and in: a click just right of it keeps the marker, one just left takes the bar before", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), box = (await page.locator(".ruler-strip").boundingBox())!;
  const press = async (x: number) => {
    await page.mouse.click(box.x + x, box.y + 30);
    await answered(page);
    return marker(page);
  };
  const stands = async () => {
    const there = await press(box.width * 0.6), x = await pole(page);
    assert.ok(x > 2, "the flag is in view");
    assert.equal(await press(x + 2), there);
    assert.ok(Math.abs((await pole(page)) - x) < 0.5);
    assert.ok((await press(x - 2)) < there);
    return x - (await pole(page)); // how wide the bar before is
  };
  const bar = await stands();
  await page.keyboard.press("=");
  await page.keyboard.press("=");
  await page.waitForFunction(() => document.querySelector(".corner-tools")!.textContent!.includes("Show all"));
  assert.ok((await stands()) > bar * 1.5, "zoomed in, the bars are wider");
  assert.deepEqual(faults, []);
});

test("with the marker after the end the words say that Play starts at bar 1, and bars that go round there bring the usual ones back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend="), ruler = page.locator(".ruler-strip"), box = (await ruler.boundingBox())!;
  const onFlag = async () => {
    const x = await pole(page);
    await page.mouse.move(box.x + x + 5, box.y + box.height - 4);
    return ruler.getAttribute("data-hint");
  };
  await ruler.click({ position: { x: box.width - 12, y: 30 } });
  await answered(page);
  assert.match((await read(page))!, /, Play starts at bar 1$/);
  await page.mouse.move(0, 0);
  assert.equal(await onFlag(), "After the end marker, so Play starts at bar 1.");
  const at = await marker(page);
  await pretend(page, `(p) => p.looping({ now: { from: ${at - 8}, to: ${at + 8}, on: true, by: "p1", switched_by: "p1" } })` as never);
  await answered(page);
  assert.doesNotMatch((await read(page))!, /Play starts/);
  await page.mouse.move(0, 0);
  assert.equal(await onFlag(), "Play starts here.");
  assert.deepEqual(faults, []);
});
