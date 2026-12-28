// A device says what it is, under its name in a graph and in the bar at the bottom where only names are drawn.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, type Its } from "./pretending.ts";
import { graphOf, wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const LONG = "Squash the whole bass before the bus";
/** An agent renames the bass's compressor. */
const rename = (page: Page) => page.evaluate((now) => {
  const { pretend: p, dawai: d } = window as unknown as Its, bass = d.known().music!.tracks.find((t) => t.name === "Bass")!;
  p.by("a2", { set: bass.nodes.find((n) => n.is === "compressor")!.id as never, field: "name", now });
}, LONG);
/** The lines of what devices are that are on screen, and whether any of them is cut off. */
const lines = (page: Page) => page.locator(".is-a:visible").evaluateAll((all) => all.map((e) => (e.scrollWidth > e.clientWidth + 1 || e.getBoundingClientRect().right > e.parentElement!.getBoundingClientRect().right + 1 ? `cut: ${e.textContent}` : e.textContent)));
const SIZES = [{ width: 1440, height: 900 }, { width: 1080, height: 600 }];

test("in a track's graph each says what it is, and where only names are drawn the bar does", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes"), patch = await graphOf(page, "Bass");
  await rename(page);
  await answered(page);
  const device = patch.getByRole("button", { name: `${LONG}, Compressor` });
  await device.waitFor();
  for (const size of SIZES) {
    await page.setViewportSize(size);
    await settled(page);
    const said = await lines(page);
    assert.ok(["Notes box", "Sampler", "Filter", "LFO", "Compressor"].every((x) => said.includes(x)), String(said));
    assert.deepEqual(await problems(page), [], `${size.width}`);
  }
  await page.getByRole("button", { name: "Zoom out" }).click();
  await settled(page);
  assert.deepEqual(await lines(page), []);
  assert.equal(await device.getAttribute("data-hint"), `${LONG}, Compressor`);
  await page.getByRole("button", { name: "Zoom in" }).click();
  await wholeSong(page);
  const card = page.locator(".song-card").getByRole("button", { name: `${LONG}, Compressor` });
  await card.waitFor();
  assert.deepEqual(await lines(page), []);
  assert.equal(await card.getAttribute("data-hint"), `${LONG}, Compressor`);
  assert.deepEqual(faults, []);
});

test("a rack says it's a rack, folded and open", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks"), patch = await graphOf(page, "Bass"), rack = patch.locator("section.rack");
  for (const open of ["false", "true"]) {
    await rack.locator(`.rack-fold[aria-expanded="${open}"]`).waitFor();
    assert.equal(await rack.locator(".rack-name .is-a").innerText(), "Rack");
    await settled(page);
    assert.deepEqual(await problems(page), []);
    await rack.locator(".rack-fold").click();
  }
  assert.deepEqual(faults, []);
});
