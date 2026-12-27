// A Notes box's drums in its panel, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { boxed } from "../link/songs.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = boxed();
const panel = (page: Page) => page.locator(".box-panel .drums");
const rows = (page: Page) => panel(page).locator("li[data-drum]");
const add = async (page: Page) => { await panel(page).getByRole("button", { name: "+ Add drum" }).click(); await answered(page); };
/** The steps of the last edit that was asked for. */
const last = (page: Page) => page.evaluate(() => { const m = (window as unknown as Its).pretend.changes.at(-1)!; return m.is === "edit" ? m.steps : undefined; });

test("a person adds a drum, names it, moves it, puts it in a group and removes it", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${ids.drums}&tab=sound`);
  await page.locator(".editor .patch").getByRole("button", { name: /^Kick(,|$)/ }).first().dblclick();
  await panel(page).getByText("Add a row for each drum to get a step grid.").waitFor();
  assert.deepEqual(await problems(page), []);

  await add(page);
  const name = panel(page).getByRole("textbox", { name: "Name of Drum 1" });
  await name.waitFor();
  await page.waitForFunction(() => (document.activeElement as HTMLInputElement | null)?.value === "Drum 1");
  await page.keyboard.type("Kick");
  await page.keyboard.press("Enter");
  await answered(page);
  await panel(page).getByRole("textbox", { name: "Name of Kick" }).waitFor();
  await add(page);
  await rows(page).nth(1).waitFor();
  assert.equal(await panel(page).getByRole("textbox", { name: "Note of Drum 1" }).inputValue(), "D♭2");
  // With rows, the track is edited as steps.
  await page.getByRole("tab", { name: "Steps" }).waitFor();

  const note = panel(page).getByRole("textbox", { name: "Note of Drum 1" });
  await note.fill("C2");
  await note.press("Enter");
  await panel(page).getByText("Kick already plays on C2.").waitFor();
  await pretend(page, (p) => { p.acts = { did: [], ids: {} }; });
  await note.fill("F#2");
  await note.press("Enter");
  await answered(page);
  const moved = (await last(page))![0] as { do: string; settings: { field: string }[]; to: number };
  assert.deepEqual([moved.do, moved.settings.map((s) => s.field), moved.to], ["move_row", ["set.note"], 42]);

  await panel(page).getByRole("combobox", { name: "Drum 1 chokes" }).selectOption("Choke group 2");
  await answered(page);
  assert.equal(await panel(page).getByRole("combobox", { name: "Drum 1 chokes" }).inputValue(), "Choke group 2");

  await panel(page).getByRole("button", { name: "Remove Kick" }).click();
  await says(page, "Removed Kick. Its 4 hits are kept, and still play.");
  await answered(page);
  assert.equal(await rows(page).count(), 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
