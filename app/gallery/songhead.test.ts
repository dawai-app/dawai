// Song's small things: a long name, the playhead and the words it crosses, and Master.
import assert from "node:assert/strict";
import test from "node:test";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("a name has the room of the buttons that are out of sight, and they're there once the track is pointed at", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=mixing");
  const name = page.locator(".song-track .track-name", { hasText: "Closed hats" });
  const cut = () => name.evaluate((e) => e.scrollWidth > e.clientWidth);
  await name.waitFor();
  await settled(page);
  assert.equal(await cut(), false);
  const start = (await name.boundingBox())!.x;
  const clips = page.getByRole("group", { name: "Closed hats clips" });
  await name.hover();
  await settled(page);
  // Cut again, the bar at the bottom says all of it, on pointing and by keyboard, and it starts where it did.
  const said = page.locator(".about-bar p b"), says = () => page.waitForFunction(() => document.querySelector(".about-bar p b")!.textContent === "Closed hats");
  assert.equal(await cut(), true);
  assert.equal((await name.boundingBox())!.x, start);
  await says();
  await page.mouse.move(-1, -1);
  await said.filter({ hasText: "Closed hats" }).waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Snare", exact: true }).focus();
  for (let i = 0; i < 12 && !(await name.evaluate((e) => e === document.activeElement)); i++) await page.keyboard.press("Tab");
  await says();
  await name.hover();
  await settled(page);
  const last = clips.getByRole("button").last();
  const [a, b] = [(await name.boundingBox())!, (await last.boundingBox())!];
  assert.ok(a.x + a.width <= b.x, "the name is beside the buttons again, not under them");
  await last.click({ trial: true }); // nothing is over it
  assert.deepEqual(faults, []);
});

test("the playhead passes behind the names of sections and clips", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.locator(".ruler-strip canvas").waitFor();
  // Two beats into bar 9, where a section and two clips start.
  await page.evaluate(() => {
    const p = (window as unknown as { pretend: { playback: { place: unknown }; say: (m: unknown) => void } }).pretend;
    p.playback.place = { at: 34, running: 34 };
    p.say({ is: "playback", playback: p.playback });
  });
  await page.waitForFunction(() => document.querySelector(".ruler-strip")!.getAttribute("aria-valuenow") === "9");
  await settled(page);
  const found = await page.evaluate(() => {
    const pixel = (c: HTMLCanvasElement, x: number, y: number) => [...c.getContext("2d")!.getImageData(x, y, 1, 1).data].join();
    const ruler = document.querySelector<HTMLCanvasElement>(".ruler-strip canvas")!;
    // Below the numbers only the loop's band and the playhead are drawn.
    let x = 0;
    while (x < ruler.width && !/^(\d\d\d,){3}255$/.test(pixel(ruler, x, ruler.height - 2))) x++;
    const lane = [...document.querySelectorAll<HTMLCanvasElement>(".song-track .timeline canvas")].at(-1)!;
    return { x, width: ruler.width, name: pixel(ruler, x, 10), lane: [pixel(lane, x, 5), pixel(lane, x + 4, 5)], below: [pixel(lane, x, lane.height - 9), pixel(lane, x + 4, lane.height - 9)] };
  });
  assert.ok(found.x < found.width, "the playhead was found");
  assert.equal(found.name, "0,0,0,0", "nothing of it over the section's name");
  assert.equal(found.lane[0], found.lane[1], "nor over the clip's name");
  assert.notEqual(found.below[0], found.below[1], "and it's there below the name");
  assert.deepEqual(faults, []);
});

test("Master's line is as long as the tracks', and while dawai can't be reached its level is outlined as theirs are", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=lost");
  await page.getByText("Reconnecting to the sound").waitFor();
  await settled(page);
  const ends = (of: string) => page.locator(of).first().evaluate((e) => { const r = e.getBoundingClientRect(); return [r.left, r.right, getComputedStyle(e).borderTopWidth]; });
  assert.deepEqual(await ends(".master-row > .pair-row"), await ends(".song-track"));
  assert.match((await page.locator(".master-row .level").getAttribute("class"))!, /\bmuted\b/);
  assert.match((await page.locator(".song-track .level").first().getAttribute("class"))!, /\bmuted\b/);
  assert.deepEqual(faults, []);
});
