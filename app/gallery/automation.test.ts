// The lanes of automation: in an open track, and below Clips.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

const lanes = (page: Page) => page.locator("canvas[aria-label*=' automation']").evaluateAll((all) => all.map((c) => c.getAttribute("aria-label")!.replace(/ automation,.*/, "")));
const menu = (page: Page, button: string) => page.getByRole("button", { name: button, exact: true }).click();
const choose = async (page: Page, name: string) => {
  await page.getByRole("menuitem", { name, exact: true }).or(page.getByRole("menuitemcheckbox", { name, exact: true })).click();
  await settled(page);
};

test("open lanes are chosen from the menu, added and closed, and are the same after a visit to Clips", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass");
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Filter: Reso", "Energy"]);
  await menu(page, "Filter: Reso");
  await choose(page, "Level");
  await page.getByRole("button", { name: "Close Energy" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level"]);
  await menu(page, "Add lane");
  await choose(page, "Master limiter: Push");
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level", "Master limiter: Push"]);
  // Bass's clip has a line of its own, so it starts on that one.
  const which = page.getByRole("radiogroup", { name: "Which Filter: Cutoff line to show" });
  assert.equal(await which.getByRole("radio", { name: "Clip" }).getAttribute("aria-checked"), "true");
  await which.getByRole("radio", { name: "Song" }).click();
  assert.equal(await page.getByRole("radiogroup", { name: "Which Level line to show" }).count(), 0);

  await page.getByRole("tab", { name: "Clips" }).click();
  await settled(page);
  await page.getByRole("tab", { name: "Automation" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Cutoff"], "one lane below Clips, the first of them");
  await menu(page, "Filter: Cutoff");
  await choose(page, "Filter: Reso");
  await page.getByRole("tab", { name: "Song" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Reso", "Level", "Master limiter: Push"], "only that one changed");
  assert.deepEqual(faults, []);
});

test("Escape just after a menu is opened closes the menu and leaves the track open", async () => {
  const { page, faults } = await gallery.open("view=Song&state=lanes&open=bass");
  const shown = await lanes(page);
  assert.equal(shown.length, 3);
  const button = page.getByRole("button", { name: "Add lane", exact: true });
  await button.click();
  const popover = page.getByRole("menu", { name: "Add a lane" });
  await popover.locator(":focus").waitFor();
  await button.focus(); // where the keyboard still is for a moment after the press, before the menu takes it
  await page.keyboard.press("Escape");
  await popover.waitFor({ state: "hidden" });
  await settled(page);
  assert.deepEqual(await lanes(page), shown);
  await page.keyboard.press("Escape"); // with no menu open it closes the track, as before
  await settled(page);
  assert.deepEqual(await lanes(page), []);
  assert.deepEqual(faults, []);
});

test("nothing wrong with no lane, three lanes, a long name and a long menu, which scrolls", async () => {
  const { page, faults } = await gallery.open("view=Song&state=lanes&open=bass");
  assert.deepEqual(await lanes(page), ["Level", "Box 1: Amount", "Filter with the long name someone gave it: Cutoff"]);
  assert.deepEqual(await problems(page), []);
  await menu(page, "Add lane");
  const popover = page.getByRole("menu", { name: "Add a lane" });
  assert.ok(await popover.evaluate((e) => e.scrollHeight > e.clientHeight + 100 && getComputedStyle(e).overflowY === "auto"));
  await page.keyboard.press("Escape");
  for (const name of ["Level", "Box 1: Amount", "Filter with the long name someone gave it: Cutoff"]) await page.getByRole("button", { name: `Close ${name}` }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), []);
  await page.getByText("No lane is open.").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
