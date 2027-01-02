// Adding a macro and connecting it by hand, on a song that a program sends the window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says, type Its } from "./pretending.ts";
import { graphOf } from "./wholesong.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const steps = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const focused = (page: Page) => page.evaluate(() => document.activeElement!.getAttribute("aria-label") ?? document.activeElement!.textContent);
const press = async (page: Page, name: string, keys = "Enter") => { await page.getByRole("button", { name, exact: true }).focus(); await page.keyboard.press(keys); };
const bar = (page: Page) => page.locator(".about-bar.ask");

test("from the keyboard alone: a macro is added, named, connected to a knob, and undone", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  await press(page, "Add a macro");
  const name = page.getByRole("textbox", { name: "Name of Macro 1" });
  await name.waitFor();
  await page.keyboard.type("Dirt");
  await page.keyboard.press("Enter");
  await press(page, "Not mapped: Dirt");
  await press(page, "+ Map to…");
  await bar(page).getByText("Map Dirt: click a knob.").waitFor();
  // A box in Sound asks which of its settings.
  await graphOf(page, "Bass");
  await page.locator(".graph-main .patch").getByRole("button", { name: /^Filter/ }).first().focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Cutoff" }).focus();
  await page.keyboard.press("Enter");
  const list = page.getByRole("dialog", { name: "Mappings of Dirt" });
  await list.getByRole("slider", { name: /^How far Dirt moves .*cutoff$/i }).waitFor();
  await answered(page);
  assert.match((await focused(page))!, /^How far Dirt moves .*cutoff$/i, "the keyboard is on the new amount");
  assert.equal(await bar(page).count(), 0, "one pick ends it");
  await page.getByText(/^Dirt moves .*: Filter cutoff\.$/).waitFor();
  assert.deepEqual(await problems(page), []);
  const [make, named, cable] = await steps(page);
  assert.deepEqual(make, [{ make: { id: "?macro", kind: "node", in: "song", is: "macro", name: "Macro 1", on: true } }]);
  assert.ok(named && cable && "make" in cable[0]! && cable[0].make.kind === "cable" && cable[0].make.into === "cutoff");
  await page.keyboard.press("Escape");
  const macro = page.locator(".macro", { hasText: "Dirt" });
  await page.keyboard.press("Meta+z");
  await answered(page);
  await page.getByRole("button", { name: "Not mapped: Dirt" }).waitFor();
  await page.keyboard.press("Meta+z"); // the macro and its name, as one
  await answered(page);
  assert.equal(await macro.count(), 0);
  assert.equal(await page.locator(".macro", { hasText: "Macro 1" }).count(), 0);
  assert.deepEqual(faults, []);
});

test("picking: in the Sound view, the Sound tab and a full panel, refused, and with no tracks", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  await graphOf(page, "Bass");
  const start = async () => {
    await page.getByRole("button", { name: /^\d+ mappings?: Energy$/ }).click();
    await page.getByRole("button", { name: "+ Map to…" }).click();
    await bar(page).waitFor();
  };
  await start();
  const before = (await steps(page)).length;
  // Nothing turns or opens: a level is dragged and a box double-clicked.
  const level = (await page.locator(".graph-end .level .slot").first().boundingBox())!;
  await page.mouse.move(level.x + 5, level.y + level.height / 2);
  await page.mouse.down();
  await page.mouse.move(level.x + level.width - 5, level.y + level.height / 2, { steps: 3 });
  await page.mouse.up();
  await page.locator(".graph-main .patch").getByRole("button", { name: /^Filter/ }).first().dblclick();
  await page.keyboard.press("Escape");
  await answered(page);
  assert.equal((await steps(page)).length, before);
  assert.equal(await page.locator(".box-panel").count(), 0);
  assert.equal(await bar(page).count(), 1, "Escape closed the menu only");
  await page.mouse.move(0, 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // It stays through a change of track, and the knobs there are outlined.
  await page.locator(".graph-rail .track-name").nth(1).click();
  // A field still takes Backspace.
  await page.keyboard.press("/");
  const search = page.getByLabel("Search everything", { exact: true });
  await search.fill("a");
  await page.keyboard.press("Backspace");
  assert.equal(await search.inputValue(), "");
  await page.keyboard.press("4");
  await page.locator(".patch .knob[data-pick=can]").first().waitFor();
  assert.deepEqual(await problems(page), []);
  // Refused: it says which way it goes, and picking goes on.
  await pretend(page, (p) => { p.refusal = { wrong: "This would feed back into itself: Energy > Dirt > Energy" }; });
  await page.locator(".patch .knob[data-pick=can] .face").first().click();
  await bar(page).getByText("This would feed back into itself: Energy > Dirt > Energy.").waitFor();
  await answered(page);
  assert.deepEqual(await problems(page), []);
  // Space plays or pauses and picks nothing.
  const unpicked = (await steps(page)).length;
  await page.locator(".patch .knob[data-pick=can] .face").nth(2).focus();
  await page.keyboard.press("Space");
  await answered(page);
  assert.equal((await steps(page)).length, unpicked);
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "play").length), 1);
  assert.equal(await bar(page).count(), 1);
  // With Shift it goes on.
  const asked = (await steps(page)).length;
  await page.locator(".patch .knob[data-pick=can] .face").nth(2).click({ modifiers: ["Shift"] });
  await answered(page);
  assert.equal((await steps(page)).length, asked + 1);
  assert.equal(await bar(page).count(), 1);
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  // A knob's own menu, and a level's.
  await page.locator(".patch .knob .face").first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to macro…" }).click();
  await bar(page).getByText(/: click a macro\.$/).waitFor();
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await page.locator(".graph-end .level .slot").first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to macro…" }).click();
  await page.getByRole("button", { name: "Add a macro", exact: true }).click();
  await page.getByRole("textbox", { name: "Name of Macro 1" }).waitFor();
  await answered(page);
  const made = (await steps(page)).at(-1)!.map((s) => ("make" in s ? [s.make.kind, "amount" in s.make && s.make.amount] : []));
  assert.deepEqual(made, [["node", false], ["cable", 6]], "one edit, and a level by 6 dB");
  await page.keyboard.press("Enter");
  await answered(page);
  // A box's full panel, opened before picking.
  await page.locator(".graph-main .patch").getByRole("button", { name: /^Filter/ }).first().dblclick();
  await page.locator(".box-panel").waitFor();
  await start();
  await page.locator(".box-panel .knob[data-pick=can]").first().waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // The macro goes, and picking ends with it. The check of the screen pressed Escape.
  await start();
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, energy = [...p.song.values()].find((x) => x.kind === "node" && x.name === "Energy")!;
    p.by("a2", { remove: energy.id as never });
  });
  await bar(page).waitFor({ state: "detached" });
  await says(page, "Moss removed “Energy”.");
  // With no tracks, a macro can still be picked.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend;
    p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "track" && x.id !== ("main" as never) ? [{ remove: x.id as never }] : [])));
  });
  await press(page, "Add a macro");
  await page.getByRole("textbox", { name: /^Name of/ }).waitFor();
  await page.keyboard.press("Enter");
  await answered(page);
  await page.getByRole("button", { name: "1 mapping: Macro 1" }).click();
  await page.getByRole("button", { name: "+ Map to…" }).click();
  await page.locator(".macro .knob[data-pick=can]").first().waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
