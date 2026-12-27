// The small picture on each device in the large graph, on a song with all of them (devices.ts).
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { pictured } from "./devices.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "pictures") => gallery.open(`graph&pretend=${scene}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const tile = (page: Page, name: string) => page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name, exact: true });
const device = (page: Page, name: string) => page.locator('.graph-main [data-box-id] > .node', { has: page.getByRole("button", { name }) }).first();
const picture = (page: Page, name: string) => device(page, name).locator(".device-picture path");
const line = (page: Page, name: string) => picture(page, name).getAttribute("d");
/** Waits until the picture is another than it was. */
const other = async (page: Page, name: string, was: string | null) => page.waitForFunction(([path, was]) => (path as Element).getAttribute("d") !== was, [await picture(page, name).elementHandle(), was] as const);

const TRACKS: [string, string[]][] = [
  ["Bass", ["Saw", "Filter", "Drive", "Compressor", "LFO", "Envelope"]],
  ["Chords", ["Tone", "EQ", "Chorus", "Phaser", "Width"]],
  ["Lead", ["FM pair", "Echo", "Room", "Delay"]],
  ["Drums", ["Kick", "Metal noise", "Noise", "Gate", "Limiter"]],
  ["Strings", ["Pluck", "Grains", "Stutter"]],
];

test("each device has a picture of what its knobs do, at both sizes", async () => {
  const { page, faults } = await open();
  for (const [track, names] of TRACKS) {
    await tile(page, track).click();
    for (const name of names) {
      await device(page, name).waitFor();
      assert.match((await line(page, name)) ?? "", /^M[-\d. MLHVz]+$/, `${name} has a line, with no broken number in it`);
    }
    assert.equal(await page.locator(".graph-main .device-picture").count(), names.length, track);
    for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
      await page.setViewportSize({ width, height });
      await clean(page, `${track} at ${width} x ${height}`);
      // It's inside its device, and above the knobs.
      for (const name of names) {
        const box = (await device(page, name).boundingBox())!, at = (await device(page, name).locator(".device-picture").boundingBox())!, knob = (await device(page, name).locator(".knob").first().boundingBox())!;
        assert.ok(at.x >= box.x && at.x + at.width <= box.x + box.width + 0.5 && at.height === 36 && at.y + at.height <= knob.y + 0.5, `${name}: ${JSON.stringify({ box, at, knob })}`);
      }
    }
  }
  assert.deepEqual(faults, []);
});

test("a picture follows its knob, turned by hand or moved while it plays, and dims when the device is off", async () => {
  const { page, faults } = await open();
  await tile(page, "Bass").click();
  await device(page, "Filter").waitFor();
  const was = await line(page, "Filter"), drive = await line(page, "Drive");

  await device(page, "Filter").getByRole("slider", { name: "Cutoff" }).press("PageUp");
  await answered(page);
  await other(page, "Filter", was);
  assert.equal(await line(page, "Drive"), drive, "only its own");

  // Something else has it elsewhere than it was left: the picture is of what's heard, and goes back.
  const left = await line(page, "Filter"), id = pictured().filter;
  await pretend(page, `(p) => p.place(1, 1, undefined, {}, { "${id}": { cutoff: 6000 } })` as never);
  await other(page, "Filter", left);
  await pretend(page, (p) => p.place(2, 2));
  await page.waitForFunction(([path, left]) => (path as Element).getAttribute("d") === left, [await picture(page, "Filter").elementHandle(), left] as const);

  assert.equal(await device(page, "Drive").locator(".device-picture").getAttribute("data-off"), null);
  await pretend(page, `(p) => p.by("a2", { set: "${pictured().drive}", field: "on", now: false })` as never);
  await device(page, "Drive").locator(".device-picture[data-off]").waitFor();
  await clean(page, "one off");
  assert.deepEqual(faults, []);
});

test("a device with nothing to show has no frame, and the low graph has no pictures", async () => {
  const { page, faults } = await open("");
  await device(page, "Filter").waitFor();
  await tile(page, "Chords").click();
  await device(page, "Pad").waitFor();
  assert.equal(await device(page, "Pad").locator(".device-picture").count(), 0);
  await gallery.done(page);

  const low = await gallery.open("lowgraph&pretend=pictures");
  await low.page.locator('[data-part="chain"] .node').first().waitFor();
  assert.equal(await low.page.locator(".device-picture").count(), 0);
  assert.deepEqual([...faults, ...low.faults], []);
});
