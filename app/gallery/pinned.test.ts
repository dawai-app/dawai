// The row behind "Pinned": it opens and shuts, stays as it was left, and `K` goes there.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("\"Pinned\" opens the row in every view, it stays open after a restart, and pressed again it's shut", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend&pinned=0");
  const button = page.getByRole("button", { name: "Pinned", exact: true }), row = page.getByRole("region", { name: "Pinned" }), energy = page.getByRole("slider", { name: "Energy" });
  await button.waitFor();
  assert.deepEqual([await row.count(), await button.getAttribute("aria-pressed"), await button.innerText()], [0, "false", "Pinned\n1"]);
  await button.press("Enter");
  await energy.waitFor();
  for (const view of ["2", "3", "1"]) {
    await page.keyboard.press(view);
    await settled(page);
    assert.equal(await energy.isVisible(), true, `view ${view}`);
    assert.deepEqual(await problems(page), [], `view ${view}`);
  }
  await page.reload();
  await energy.waitFor();
  await button.press("Enter");
  await row.waitFor({ state: "detached" });
  await page.reload();
  await button.waitFor();
  await settled(page);
  assert.equal(await row.count(), 0);
  assert.deepEqual(faults, []);
});

test("K opens the row and goes to its first knob", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend&pinned=0");
  await page.getByRole("button", { name: "Pinned", exact: true }).waitFor();
  await page.keyboard.press("k");
  await page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Energy");
  assert.deepEqual(faults, []);
});

test("the first macro's pale edge, when it's selected, is inside the row", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const knob = page.locator(".pinned .knob").first();
  await knob.waitFor();
  await knob.click({ modifiers: ["Shift"] });
  await page.locator(".pinned .knob[data-selected]").waitFor();
  const [edge, row] = await Promise.all([knob, page.locator(".pins")].map((at) => at.boundingBox()));
  assert.ok(edge!.x >= row!.x, `${row!.x - edge!.x} px cut off`);
  assert.deepEqual(faults, []);
});

test("with no macros it says so, and has \"+ Macro\"", async () => {
  const { page, faults } = await gallery.open("view=Song&state=empty");
  await page.evaluate(() => (window as unknown as { agent: (f: () => object) => void }).agent(() => ({ macros: [] })));
  const row = page.getByRole("region", { name: "Pinned" });
  await row.getByText("Nothing pinned. Right-click a rack’s knob to pin it.", { exact: true }).waitFor();
  assert.equal(await row.getByRole("button", { name: "Add a macro" }).count(), 1);
  assert.equal((await row.boundingBox())!.height, 55, "as high as with a knob in it: 54 and the line under it");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
