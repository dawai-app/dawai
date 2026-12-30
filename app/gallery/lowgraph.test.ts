// The low graph in a panel of the height it gets below Song and Clips, on a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const open = (more = "") => gallery.open(`lowgraph&pretend=${more}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const chip = (page: Page, name: string) => page.locator(".low-bar").getByRole("button", { name, exact: true });
const box = (page: Page, name: string) => page.locator('[data-part="chain"] .node > [data-item]', { hasText: name });
const end = (page: Page) => page.locator(".graph-end");
/** How far the graph goes on below what's seen, and the boxes with more than two rows of knobs. */
const fit = (page: Page) => page.evaluate(() => {
  const lane = document.querySelector(".graph-low .lane")!;
  const stacked = [...lane.querySelectorAll(".node .knobs")].filter((k) => new Set([...k.querySelectorAll(".knob")].map((c) => Math.round(c.getBoundingClientRect().top))).size > 2);
  return { below: lane.scrollHeight - lane.clientHeight, stacked: stacked.map((k) => k.closest(".node")!.textContent) };
});

// What stands under a device, such as an LFO, is scrolled to. The devices themselves are whole.
test("an ordinary track's devices fit the panel, none with more than two rows of knobs", async () => {
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  const cut = () => page.evaluate(() => {
    const bottom = document.querySelector(".graph-low .lane")!.getBoundingClientRect().bottom;
    return [...document.querySelectorAll('.graph-low [data-part="chain"] .node')].filter((n) => n.getBoundingClientRect().bottom > bottom + 0.5).map((n) => n.textContent);
  });
  for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
    await page.setViewportSize({ width, height });
    for (const name of ["Drums", "Bass", "Chords", "Master"]) {
      await chip(page, name).click();
      await end(page).getByRole("slider", { name: `${name} level` }).waitFor();
      await settled(page);
      assert.deepEqual((await fit(page)).stacked, [], `${name} at ${width} x ${height}`);
      if (width === 1440) assert.deepEqual(await cut(), [], name);
    }
    await chip(page, "Bass").click();
    await clean(page, `Bass at ${width}`);
  }
  assert.deepEqual(faults, []);
});

test("what works in the large graph works here: the level box, Add, a device's panel and sending", async () => {
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  await end(page).getByRole("button", { name: /Mute/ }).click();
  await end(page).getByRole("button", { name: /Mute/, pressed: true }).waitFor();
  const dial = end(page).getByRole("slider", { name: "Bass level" }), was = await dial.getAttribute("aria-valuetext");
  await dial.press("ArrowLeft");
  await answered(page);
  assert.notEqual(await dial.getAttribute("aria-valuetext"), was);
  await end(page).getByRole("button", { name: /^Output of Bass/ }).click();
  await page.getByRole("button", { name: "Add send…" }).waitFor();
  await clean(page, "its output open");
  await page.keyboard.press("Escape");

  await page.locator(".low-bar").getByRole("button", { name: "+ Add" }).press("Enter");
  await page.locator(".modules").waitFor();
  await clean(page, "Add open");
  await page.keyboard.press("Escape");

  await box(page, "Saw").press("Enter");
  await page.locator(".box-panel").waitFor();
  await clean(page, "a panel");
  await page.getByRole("button", { name: "+ Add send…" }).press("Enter");
  await end(page).getByRole("button", { name: "Level" }).press("Enter");
  await page.locator(".notice", { hasText: "Saw goes to the mixer as well" }).waitFor();
  assert.deepEqual(faults, []);
});

test("very full, failed, a track with no sound and no tracks can be read", async () => {
  for (const scene of ["large", "failed", "boxes", "sends"]) {
    const { page, faults } = await open(scene);
    await end(page).waitFor();
    // Notes boxes side by side have their cables over the top, where they must be seen too.
    await settled(page);
    assert.equal(await page.evaluate(() => { const top = document.querySelector(".graph-low .lane")!.getBoundingClientRect().top; return [...document.querySelectorAll(".graph-low .cables path")].filter((p) => p.getBoundingClientRect().top < top - 1).length; }), 0, `${scene}: cables cut off`);
    await clean(page, scene);
    assert.deepEqual(faults, [], scene);
    await gallery.done(page);
  }
  const { page, faults } = await open();
  await box(page, "Filter").waitFor();
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Rain", colour: 3, order: 9 } }));
  await chip(page, "Rain").click();
  await page.getByText("This track has no sound yet.").waitFor();
  await page.setViewportSize({ width: 1080, height: 600 });
  await clean(page, "a track with no sound");
  assert.deepEqual(await fit(page), { below: 0, stacked: [] }, "a track with no sound");
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ remove: t.id }] : []))));
  await page.getByText("No tracks yet").waitFor();
  assert.deepEqual(faults, []);
});
