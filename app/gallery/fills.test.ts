// The stutter fills along the song: painting, moving, resizing, cutting and removing them.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();

test("a painted fill asks once when it's let go, and so do a move, a resize, a cut and Delete", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=filled&open=bass&tab=fills");
  const lane = page.getByRole("application", { name: "Stutter", exact: true });
  await lane.scrollIntoViewIfNeeded();
  await settled(page);
  assert.equal(await lane.getByRole("img").getAttribute("aria-label"), "Stutter: 2");
  const box = (await lane.boundingBox())!, strip = (await page.locator(".ruler-strip").boundingBox())!;
  // The whole song is in sight: 40 bars, with its grid a bar. The rows are 1/4 to 1/32 from the top.
  const x = (beat: number) => strip.x + (beat / 160) * strip.width, y = (row: number) => box.y + ((row + 0.5) * box.height) / 4;
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps as unknown as Record<string, unknown>[]] : [])));
  /** The next action changes nothing, as the program knows no curves. */
  const ready = () => page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [] }; });
  const answered = async () => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
  const last = async () => { await answered(); const all = await asked(); return [all.length, ...all.at(-1)!] as const; };
  const drag = async (from: [number, number], to: [number, number]) => {
    await ready();
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...to, { steps: 4 });
    await frames(page);
  };
  const of = { node: "n900", switch: "hold", with: ["slice"] };

  await drag([x(49), y(0)], [x(56), y(0)]);
  assert.deepEqual(await asked(), []);
  await page.mouse.up();
  const [count, painted] = await last();
  assert.equal(count, 1);
  assert.deepEqual([painted!.do, painted!.node, painted!.with, painted!.from, painted!.until], ["hold_switch", "n900", { slice: 1 }, 48, 56]);

  await drag([x(34), y(2)], [x(42), y(2)]);
  await page.mouse.up();
  assert.deepEqual(await last(), [2, { do: "move_held", ...of, from: 32, until: 36, to: 40 }]);

  await drag([x(39.5), y(3)], [x(48), y(3)]);
  await page.mouse.up();
  assert.deepEqual(await last(), [3, { do: "resize_held", ...of, from: 36, until: 40, to: { from: 36, until: 48 } }]);

  await ready();
  await page.mouse.click(x(38), y(3));
  await page.keyboard.press("Meta+e");
  assert.deepEqual(await last(), [4, { do: "cut_held", node: "n900", switch: "hold", at: 38 }]);

  await ready();
  await page.keyboard.press("Delete");
  assert.deepEqual(await last(), [5, { do: "let_go", ...of, from: 36, until: 40 }]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("by keyboard alone a fill is added, moved, made longer and removed, one request each", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=filled&open=bass&tab=fills");
  const lane = page.getByRole("application", { name: "Stutter", exact: true });
  await page.setViewportSize({ width: 1316, height: 900 }); // the view as wide as this test was written for
  await settled(page);
  await lane.scrollIntoViewIfNeeded();
  await settled(page);
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps as unknown as Record<string, unknown>[]] : [])));
  /** The next action changes nothing, as the program knows no curves. */
  const ask = async (key: string) => {
    await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [] }; });
    await page.keyboard.press(key);
    await frames(page);
    await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered);
    await settled(page);
    return (await asked()).at(-1)!;
  };
  const press = async (...keys: string[]) => { for (const key of keys) await page.keyboard.press(key); await frames(page); };
  const of = { node: "n900", switch: "hold", with: ["slice"] };
  await lane.focus();

  // The playhead is at beat 40, so that's where the place shows first. Two bars back and a row down is the 1/32 fill.
  await press("ArrowLeft", "ArrowLeft", "ArrowDown");
  assert.equal(await lane.getByRole("status").textContent(), "1/32 stutter at beat 37, 4 beats");
  assert.deepEqual(await asked(), []);
  assert.deepEqual(await ask("Alt+ArrowRight"), [{ do: "move_held", ...of, from: 36, until: 40, to: 40 }]);
  await press("ArrowLeft");
  assert.deepEqual(await ask("Alt+Shift+ArrowRight"), [{ do: "resize_held", ...of, from: 36, until: 40, to: { from: 36, until: 44 } }]);
  assert.deepEqual(await ask("Delete"), [{ do: "let_go", ...of, from: 36, until: 40 }]);
  await press("ArrowRight", "ArrowRight", "ArrowRight");
  const [added] = await ask("Enter");
  assert.deepEqual([added!.do, added!.with, added!.from, added!.until], ["hold_switch", { slice: 0.125 }, 48, 52]);
  assert.equal((await asked()).length, 4);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
