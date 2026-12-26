// "Turn into a sample" beside the note tools and in a box's menu, against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery(), NAME = "Turn into a sample";
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "make_sample" ? [{ ...m.bars, tail: m.tail }] : [])));
const ENDS = ["Cut at the last bar", "Let it ring out", "Loop, keeping the ring"];
const button = (page: Page) => page.locator(".editor").getByRole("button", { name: NAME });

test("beside the note tools it records the clip's bars, and the sample is in Sounds until it's undone", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), sample = page.getByRole("complementary", { name: "Sounds" }).getByText("Sample of bars 9-24");
  // “Answer” is in bars 9 to 24.
  await button(page).waitFor();
  assert.equal(await button(page).locator("..").getAttribute("title"), "Records bars 9–24 of Bass, with its effects");
  await button(page).click();
  const menu = page.getByRole("menu", { name: NAME });
  await menu.waitFor();
  assert.deepEqual(await menu.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.children[1]!.textContent)), ENDS);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  if (!(await menu.isVisible())) await button(page).click();
  await menu.getByRole("menuitem", { name: ENDS[2] }).click();
  await says(page, "Made “Sample of bars 9-24”. It’s in Sounds.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ first: 9, last: 24, tail: "wrap" }]);
  await page.getByText("Sounds", { exact: true }).click();
  await sample.waitFor();
  await page.locator(".notice", { hasText: "Made “Sample" }).getByRole("button", { name: "Undo" }).click();
  await sample.waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a clip that's only in the grid can't be, and says why", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend&tab=notes");
  await button(page).waitFor();
  assert.deepEqual([await button(page).isDisabled(), await button(page).getAttribute("title")], [true, "This clip isn’t in the song yet. Put it in the song first."]);
  assert.deepEqual(faults, []);
});

test("a box's menu takes the loop, and says what to do without one", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend"), box = page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter(,|$)/ }), menu = page.getByRole("menu"), item = menu.getByRole("menuitem", { name: `${NAME}…` });
  const opens = async () => { await box.focus(); await page.keyboard.press("ControlOrMeta+Enter"); await item.waitFor(); };
  await opens();
  assert.equal(await item.getAttribute("title"), "Select some bars in Song, or turn on the loop.");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  await page.evaluate(() => (window as unknown as Its).pretend.looping({ now: { from: 32, to: 48, on: true, by: "p1" } }));
  await settled(page);
  await opens();
  assert.equal(await item.getAttribute("data-cannot"), null);
  await item.click();
  // The same question, at the box.
  const ends = page.getByRole("menu", { name: NAME });
  await ends.waitFor();
  const [at, under] = [(await ends.boundingBox())!, (await box.boundingBox())!];
  assert.ok(Math.abs(at.x - under.x) < 60, `it's at the box: ${at.x} and ${under.x}`);
  await ends.getByRole("menuitem", { name: ENDS[1] }).click();
  await says(page, "Made “Sample of bars 9-12”. It’s in Sounds.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ first: 9, last: 12, tail: "keep" }]);
  assert.deepEqual(await problems(page), []); // it closes the notice, so it's last
  assert.deepEqual(faults, []);
});
