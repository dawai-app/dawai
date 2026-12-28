// The Clips grid by hand: a clip renamed, duplicated, deleted, moved and dragged, and a row added and named.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
/** The steps of every edit that was asked for. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const edits = (page: Page, n: number) => page.waitForFunction((n) => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === n, n);
const slot = (page: Page, track: number, row: number) => page.locator(`.clips [data-slot="${track}:${row}"] [data-item]`);
const tile = (page: Page, name: string) => page.locator(".clips .tile", { hasText: name });
/** The keyboard is on what's in that slot, not on a name field in it. */
const focusOn = (page: Page, at: string) => page.waitForFunction((at) => !!document.activeElement?.matches(`[data-slot="${at}"] [data-item]`), at);

/** The first track that has a clip in its first row, and that clip. */
async function open() {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.locator(".clips .tile.empty").first().waitFor();
  const first = await page.evaluate(() => {
    const { tracks } = (window as unknown as Its).dawai.known().music!, i = tracks.findIndex((t) => t.clips[0]);
    return { i, track: tracks[i]!.id, id: tracks[i]!.clips[0]!.id!, name: tracks[i]!.clips[0]!.name };
  });
  return { page, faults, ...first };
}

test("by keyboard: a clip is renamed, duplicated and deleted, and Undo brings it back", async () => {
  const { page, faults, i, track, id, name } = await open();
  await slot(page, i, 0).focus();
  await page.keyboard.press("Meta+Enter");
  assert.deepEqual(await page.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.querySelectorAll("span")[1]!.textContent)), ["Launch", "Open without launching", "Rename", "Select", "Duplicate", "Cut", "Copy", "Bounce to sample…", "Remove", "Vary the notes", "Repeat some notes"]);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await slot(page, i, 0).focus();
  await page.keyboard.press("Meta+r");
  await page.getByRole("textbox", { name: "Clip name" }).fill("Verse");
  await page.keyboard.press("Enter");
  await tile(page, "Verse").waitFor();
  await focusOn(page, `${i}:0`);
  // What dawai makes of the copy is up to it: here, a clip in a new row.
  await page.evaluate(({ id }) => {
    const { pretend } = window as unknown as Its, clip = pretend.song.get(id as never) as object;
    pretend.acts = { did: [{ made: { id: "r900", kind: "row", name: "Row 9", order: 900 } as never }, { made: { ...clip, id: "c900", name: "Copy of it", row: "r900" } as never }], ids: { "?copy0": "c900" as never } };
  }, { id });
  await page.keyboard.press("Meta+d");
  await tile(page, "Copy of it").waitFor();
  // The keyboard goes to the copy, a moment after that's drawn. Before that, Backspace could delete the copy.
  await page.waitForFunction(() => document.activeElement?.closest(".clips [data-slot]")?.textContent?.includes("Copy of it"));
  const [, [duplicated]] = await asked(page) as [unknown, [{ do: string; copies: { id: string; to: { in: string } }[] }]];
  assert.deepEqual([duplicated.do, duplicated.copies[0]!.id, duplicated.copies[0]!.to.in], ["copy_clips", id, track]);
  await slot(page, i, 0).focus();
  await page.keyboard.press("Backspace");
  await says(page, "Removed “Verse”.");
  await focusOn(page, `${i}:0`);
  assert.match((await slot(page, i, 0).getAttribute("class"))!, /empty/);
  assert.deepEqual((await asked(page)).at(-1), [{ remove: id }]);
  await page.locator(".notice", { hasText: "Removed" }).getByRole("button", { name: "Undo" }).click();
  await tile(page, "Verse").waitFor();
  assert.notEqual(name, "Verse");
  assert.deepEqual(faults, []);
});

test("a clip goes to another slot by ⌥ and an arrow or by a drag, which says what it would replace and is called off by Escape", async () => {
  const { page, faults, i, id, name } = await open();
  await slot(page, i, 0).focus();
  await page.keyboard.press("Meta+c");
  const other = await page.evaluate((i) => (window as unknown as Its).dawai.known().music!.tracks.findIndex((t, at) => at !== i && t.clips[0]), i);
  await tile(page, name).first().hover();
  await page.mouse.down();
  await slot(page, other, 0).hover();
  await page.locator(".clips .replaces").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await page.locator(".clips .replaces").waitFor({ state: "detached" });
  assert.deepEqual(await asked(page), []);
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await tile(page, name).first().hover();
  await page.mouse.down();
  await slot(page, other, 0).hover();
  await page.mouse.up();
  await edits(page, 1);
  await says(page, `“${name}” replaced`);
  const [moved] = (await asked(page))[0] as [{ do: string; moves: { id: string }[] }];
  assert.deepEqual([moved.do, moved.moves[0]!.id], ["move_clips", id]);
  // Down, to the next empty slot: the row added for it.
  await page.getByRole("button", { name: "Add a scene" }).click();
  await page.getByRole("textbox", { name: "Scene name" }).fill("Chorus");
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: /^Chorus: launch scene \d+$/ }).waitFor();
  const [made] = (await asked(page))[1] as unknown as [{ make: { kind: string } }], [named] = (await asked(page))[2] as unknown as [{ field: string; now: string }];
  assert.deepEqual([made.make.kind, named.field, named.now], ["row", "name", "Chorus"]);
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await slot(page, i, 0).focus();
  await page.keyboard.press("Alt+ArrowDown");
  await edits(page, 4);
  const [down] = (await asked(page))[3] as [{ do: string; moves: { to: { row: string } }[] }];
  assert.equal(down.do, "move_clips");
  assert.notEqual(down.moves[0]!.to.row, "new");
  assert.deepEqual(faults, []);
});

test("the first click after a clip was dragged counts, on an empty slot too", async () => {
  const { page, faults, i } = await open();
  const from = (await slot(page, i, 0).boundingBox())!, to = (await slot(page, i, 1).boundingBox())!;
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [] }; }); // what dawai makes of the drag doesn't matter
  await page.mouse.move(from.x + 10, from.y + 10);
  await page.mouse.down();
  await page.mouse.move(to.x + 10, to.y + 10, { steps: 6 });
  await page.mouse.up();
  await edits(page, 1);
  const empty = page.locator(".clips .tile.empty").last();
  await empty.evaluate((e) => e.addEventListener("click", () => e.setAttribute("data-clicked", "")));
  await empty.click();
  assert.equal(await empty.getAttribute("data-clicked"), "");
  assert.deepEqual(faults, []);
});

test("the open clip goes with its row when the row moves, and a row is deleted with its clips and brought back by Undo", async () => {
  const { page, faults, i, name } = await open();
  const before = await page.evaluate(() => {
    const { pretend, dawai } = window as unknown as Its, rows = dawai.known().music!.rows!;
    return { row: rows[0]!.id, under: rows[1]!.id, orders: rows.slice(0, 2).map((r) => (pretend.song.get(r.id as never) as { order: number }).order) };
  });
  const heads = page.locator(".clips .rows .row-launch"), open2 = page.locator(".clips .tile.open");
  await slot(page, i, 0).focus();
  await page.keyboard.press("Alt+Enter");
  await open2.filter({ hasText: name }).waitFor();
  await page.evaluate(({ row, orders }) => { (window as unknown as Its).pretend.acts = { did: [{ set: row as never, field: "order", was: orders[0] as never, now: (orders[1]! + 0.5) as never }] }; }, before);
  await heads.first().locator("button").focus();
  await page.keyboard.press("Alt+ArrowDown");
  await page.locator(`.clips [data-slot="${i}:1"] .tile.open`).filter({ hasText: name }).waitFor();
  assert.equal(await open2.count(), 1);
  await page.waitForFunction((row) => !!document.activeElement?.closest(`[data-row="${row}"]`), before.row);
  assert.deepEqual(await problems(page), []);

  const count = await heads.count();
  await page.evaluate(({ row }) => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()] as { id: string; kind: string; row?: string }[];
    pretend.acts = { did: all.filter((t) => t.id === row || t.row === row).reverse().map((gone) => ({ gone: gone as never })) };
  }, before);
  await heads.nth(1).locator("button").focus();
  await page.keyboard.press("Backspace");
  await says(page, "Removed “");
  await page.waitForFunction((row) => !document.querySelector(`[data-row="${row}"]`), before.row);
  assert.deepEqual((await asked(page)).at(-1), [{ remove: before.row }]);
  await page.locator(".notice", { hasText: "Removed “" }).getByRole("button", { name: "Undo" }).click();
  await page.locator(`[data-row="${before.row}"]`).waitFor();
  assert.equal(await heads.count(), count);
  await tile(page, name).waitFor();
  assert.deepEqual(faults, []);
});
