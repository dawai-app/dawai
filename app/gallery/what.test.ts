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
const rename = (page: Page, was: string, now: string) => page.evaluate(([was, now]) => {
  const { pretend: p, dawai: d } = window as unknown as Its, all = d.known().music!.tracks.flatMap((t) => [...t.nodes, ...t.controls]);
  p.by("a2", { set: all.find((n) => n.name === was)!.id as never, field: "name", now });
}, [was, now] as const);
/** The lines of what devices are that are on screen, and whether any of them is cut off. */
const lines = (page: Page) => page.locator(".what:visible").evaluateAll((all) => all.map((e) => (e.scrollWidth > e.clientWidth + 1 || e.getBoundingClientRect().right > e.parentElement!.getBoundingClientRect().right + 1 ? `cut: ${e.textContent}` : e.textContent)));
const SIZES = [{ width: 1440, height: 900 }, { width: 1080, height: 600 }];

test("in a track's graph each says what it is, zoomed out the bar does", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks"), patch = await graphOf(page, "Bass");
  await rename(page, "compressor", LONG);
  await answered(page);
  const device = patch.getByRole("button", { name: `${LONG}, Compressor` });
  await device.waitFor();
  for (const size of SIZES) {
    await page.setViewportSize(size);
    await settled(page);
    const said = await lines(page);
    assert.ok(said.includes("Compressor") && said.includes("Notes box") && said.every((x) => !x!.startsWith("cut")), String(said));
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
