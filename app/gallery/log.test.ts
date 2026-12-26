// Each line of the log names its track, and opens.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("at 1080 px a long track name gives way and Undo stays in sight, and by keyboard a line opens and shows where it was", async () => {
  const { page, faults } = await gallery.open("view=Song&state=log");
  await page.setViewportSize({ width: 1080, height: 900 });
  await settled(page);
  assert.deepEqual(await problems(page), []);
  const list = page.getByRole("list", { name: "What’s happened" }), rows = list.getByRole("listitem");

  const long = rows.nth(1);
  const name = await long.locator(".on > span").evaluate((e) => ({ cut: e.scrollWidth > e.clientWidth, width: e.getBoundingClientRect().width }));
  assert.ok(name.cut && name.width > 0, "the long name is cut, not left out");
  // The panel is no wider than it was: nothing is pushed out of it, also not the row's button.
  const panel = await long.evaluate((row) => {
    const scrolls = row.closest(".scrolls")!;
    return { over: scrolls.scrollWidth - scrolls.clientWidth, right: scrolls.getBoundingClientRect().right };
  });
  const redo = (await long.getByRole("button", { name: /^Redo/ }).boundingBox())!;
  assert.ok(panel.over <= 0 && redo.x + redo.width <= panel.right, "the button stays in sight");
  assert.equal(await long.getAttribute("title"), "Pico, on Rain on the kitchen window");

  const show = (row: number) => rows.nth(row).getByRole("button", { name: /^Show in the song/ });
  await rows.nth(0).focus();
  await page.keyboard.press("Enter");
  await rows.nth(0).getByText("Bass/Answer: 4 notes → 16").waitFor();
  await show(0).press("Enter");
  await page.locator('[data-track-name="bass"][aria-current="true"]').waitFor();

  // Vinyl is gone: the line still reads, and there's nowhere to go.
  await rows.nth(4).focus();
  await page.keyboard.press("Enter");
  await rows.nth(4).getByText("removed the track Vinyl").waitFor();
  assert.equal(await show(4).count(), 0);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
