// Selecting several clips in Clips, and moving, copying and removing them as one change.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
type Step = { do?: string; remove?: string; name?: string; to?: unknown; moves?: unknown[]; copies?: unknown[] };
/** The steps of every edit that was asked for. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps as object[]] : []))) as Promise<Step[][]>;
const selected = (page: Page) => page.locator(".grid [data-selected] .name").allTextContents().then((all) => all.sort());
const bar = (page: Page) => page.locator(".about-bar .several");
const shift = (at: Locator) => at.click({ modifiers: ["Shift"] });
/** dawai answers the next action with a change that moves nothing: the pretend knows no music. */
const acts = (page: Page) => pretend(page, (p) => { p.acts = { did: [], ids: {} }; });

/** The small song in Clips. Scene 1 has Drums' "Four floor" and Bass' "Answer", scene 2 Bass' "Reply" and "Four chords". */
async function open() {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  const slot = (track: number, row: number) => page.locator(`.grid [data-slot="${track}:${row}"]`);
  await slot(0, 0).waitFor();
  await answered(page);
  const ids = await page.evaluate(() => {
    const { tracks } = (window as unknown as Its).dawai.known().music!;
    return { tracks: tracks.map((t) => t.id), answer: tracks[1]!.clips[0]!.id!, drums: tracks[0]!.clips[0]!.id!, reply: tracks[1]!.clips[1]!.id! };
  });
  const rows = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.rows!.map((r) => r.id));
  const item = (track: number, row: number) => slot(track, row).locator("[data-item]");
  const drag = async (from: Locator, to: Locator) => {
    const [a, b] = [(await from.boundingBox())!, (await to.boundingBox())!];
    await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
    await page.mouse.down();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 8 });
  };
  return { page, faults, ids, rows, slot, item, drag };
}

test("Shift-click selects clips across tracks and scenes and launches none. Escape and a click elsewhere let go", async () => {
  const { page, faults, item } = await open();
  await shift(item(1, 0));
  assert.deepEqual(await selected(page), ["Answer"]);
  await shift(item(1, 1));
  await shift(item(2, 1));
  await page.mouse.move(700, 100);
  await bar(page).getByText("3 clips selected").waitFor();
  assert.deepEqual(await selected(page), ["Answer", "Four chords", "Reply"]);
  assert.deepEqual(await page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is).filter((is) => is !== "hello")), [], "nothing was launched or changed");
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  assert.deepEqual(await selected(page), []);
  await shift(item(1, 0));
  await shift(item(1, 1));
  await item(0, 0).click();
  assert.deepEqual(await selected(page), [], "a press on one that isn't selected");
  // A click on one of the selected is about that one.
  await shift(item(1, 0));
  await shift(item(1, 1));
  await item(1, 0).click();
  assert.deepEqual(await selected(page), []);
  assert.deepEqual(faults, []);
});

test("one of the selected dragged moves them all, and with Option copies them, as one change, and says what's replaced", async () => {
  const { page, faults, ids, rows, slot, item, drag } = await open();
  await shift(item(0, 0));
  await shift(item(1, 0));
  // One scene down, where Bass has "Reply".
  await drag(item(0, 0), item(0, 1));
  await slot(1, 1).getByText("Replaces Reply").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  assert.deepEqual(await selected(page), ["Answer", "Four floor"], "Escape stops the drag and keeps the selection");
  assert.deepEqual(await asked(page), []);
  await acts(page);
  await drag(item(0, 0), item(0, 1));
  await page.mouse.up();
  await answered(page);
  const to = (track: number, row: number) => ({ in: ids.tracks[track]!, row: rows[row]! });
  assert.deepEqual(await asked(page), [[{ do: "move_clips", moves: [{ id: ids.drums, to: to(0, 1) }, { id: ids.answer, to: to(1, 1) }] }]]);
  await says(page, "Replaced “Reply”.");
  // With Option, and past the grid's left edge they stop where the first would leave it.
  await acts(page);
  await page.keyboard.down("Alt");
  await drag(item(1, 0), item(0, 2));
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await answered(page);
  const [copy] = (await asked(page))[1]!;
  assert.deepEqual([copy!.do, copy!.copies], ["copy_clips", [{ id: ids.drums, to: to(0, 2) }, { id: ids.answer, to: to(1, 2) }]]);
  assert.deepEqual(faults, []);
});

test("Cmd C and Cmd V keep the clips' places to each other, with a scene made where there's none", async () => {
  const { page, faults, ids, rows, item } = await open();
  await shift(item(0, 0));
  await shift(item(1, 1));
  await item(1, 1).press("Meta+c");
  await acts(page);
  await item(1, 2).press("Meta+v");
  await answered(page);
  const [steps] = await asked(page);
  assert.deepEqual(steps!.map((s) => (s.do ? [s.do, s.name, s.to] : Object.keys(s))), [
    ["make"],
    ["put_clip", "Four floor", { in: ids.tracks[1], row: rows[2] }],
    ["put_clip", "Reply", { in: ids.tracks[2], row: "?row0" }],
  ]);
  assert.deepEqual(faults, []);
});

test("\"Remove\" in the bar and ⌫ take all that are selected as one change. Shift with the arrows selects", async () => {
  const { page, faults, ids, item } = await open();
  await item(1, 0).focus();
  await page.keyboard.press("Shift+ArrowDown");
  await page.keyboard.press("Shift+ArrowRight");
  assert.deepEqual(await selected(page), ["Answer", "Four chords", "Reply"]);
  await bar(page).getByText("3 clips selected").waitFor();
  await page.keyboard.press("Escape");
  await shift(item(0, 0));
  await shift(item(1, 0));
  await bar(page).getByRole("button", { name: "Remove" }).press("Enter");
  await says(page, "Removed 2 clips.");
  await answered(page);
  assert.deepEqual(await asked(page), [[{ remove: ids.drums }, { remove: ids.answer }]]);
  // From the menu of one of them.
  await shift(item(1, 1));
  await shift(item(2, 1));
  await item(2, 1).press("Meta+Enter");
  await page.getByRole("menuitem", { name: /^Remove 2/ }).waitFor();
  assert.equal(await page.getByRole("menuitem", { name: /^Duplicate/ }).count(), 0);
  // Escape shuts the menu and nothing else.
  await page.keyboard.press("Escape");
  await item(2, 1).press("Backspace");
  await answered(page);
  assert.deepEqual((await asked(page))[1]!.map((s) => Object.keys(s).join()), ["remove", "remove"]);
  // Last, since the check presses keys of its own.
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
