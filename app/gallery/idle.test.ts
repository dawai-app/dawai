// An LFO or envelope with no cable out, on a song that a program sends the window: it's still shown, and can be connected or
// removed.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };

test("a control that moves nothing stands by itself, says so, and is connected to a knob on its track", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await page.getByRole("tab", { name: "Sound", exact: true }).last().click();
  const patch = page.locator(".patch"), alone = patch.locator(".stack.alone");
  await patch.locator("[data-part=control]").first().waitFor();
  assert.equal(await alone.count(), 0);
  // An agent takes the LFO's cable away, and puts an LFO with none on the track.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()];
    const lfo = all.find((x) => x.kind === "node" && x.is === "lfo")!, cable = all.find((x) => x.kind === "cable" && x.from === lfo.id)!;
    const bass = all.find((x) => x.kind === "track" && x.name === "Bass")!;
    p.by("a2", { remove: cable.id }, { make: { id: "?n", kind: "node", in: bass.id as never, is: "lfo", name: "Wobble", on: true, x: 0, y: 0 } });
  });
  await alone.nth(1).waitFor();
  await settled(page);
  assert.deepEqual(await alone.locator("button[data-item]").evaluateAll((all) => all.map((b) => b.getAttribute("aria-label"))), ["LFO, Moves nothing yet, in Notes box", "Wobble, Moves nothing yet"]);
  // The one in the Notes box stands before what comes after it, and the track's at the end. Both are below every box in the row.
  const where = await patch.locator(".chain").evaluate((row) => [...row.children].map((c) => c.querySelector("b")!.textContent));
  assert.deepEqual(where, ["Notes box", "Sampler", "Filter", "LFO", "Compressor", "Mixer", "Wobble"]);
  const lowest = Math.max(...await patch.locator("[data-part=chain] > .node").evaluateAll((all) => all.map((n) => n.getBoundingClientRect().bottom)));
  for (const box of await alone.locator(".node").all()) assert.ok((await box.boundingBox())!.y > lowest);
  assert.deepEqual(await problems(page), []);

  await alone.getByRole("button", { name: "Wobble, Moves nothing yet" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Connect to…" }).click();
  await page.getByText("Pick what Wobble should move").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  const compressor = patch.locator("[data-part=chain]", { hasText: "Compressor" });
  await compressor.getByRole("slider", { name: "Threshold" }).click();
  await answered(page);
  await page.getByText("Wobble moves Compressor threshold.").waitFor();
  // Its panel opens at what it moves now. Back in the patch it stands with the others.
  await page.locator(".box-panel").getByRole("slider", { name: "How far Wobble moves Compressor threshold" }).waitFor();
  await page.locator(".box-panel .back button").click();
  await alone.nth(1).waitFor({ state: "detached" });
  assert.equal(await patch.getByRole("button", { name: "Wobble", exact: true }).count(), 1);
  assert.equal(await page.getByText("Pick what").count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // The other one can be removed from its menu, like any control. The stand-in can't take a box out, so this is what's asked.
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [] }; });
  await patch.getByRole("button", { name: "LFO, Moves nothing yet" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: /^Remove/ }).click();
  await answered(page);
  assert.deepEqual((await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])))).at(-1)!.map((s) => ("do" in s ? s.do : "")), ["take_out"]);
  assert.deepEqual(faults, []);
});
