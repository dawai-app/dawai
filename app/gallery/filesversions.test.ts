// The open song's versions in the browser's Files, under its sounds, with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, half, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const heading = (page: Page) => panel(page).locator("#fold-versions");
const names = (page: Page) => panel(page).locator("li[id^='version-'] .name").allInnerTexts();
const row = (page: Page, number: number) => panel(page).locator(`#version-${number}`);
const side = (page: Page, number: number, says: string) => row(page, number).locator(".dim", { hasText: new RegExp(`^${says}$`) }).waitFor();
const focused = (page: Page, id: string) => page.waitForFunction((id) => document.activeElement?.id === id, id);
const asked = (page: Page) => pretend(page, (p) => p.heard.filter((m) => m.is === "new_version" || m.is === "open_version" || m.is === "name_version").map(({ ask, ...m }) => m));

/** The window, with the browser open on "Files". */
async function open(scene = "versions") {
  const opened = await gallery.open(`view=Song&pretend=${scene}`), { page } = opened;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  await heading(page).waitFor();
  return opened;
}

test("under the song's sounds: newest first, the open one says Now, and the others when they were made", async () => {
  const { page, faults } = await open();
  await row(page, 4).waitFor();
  assert.deepEqual(await names(page), ["Chorus with strings", "Version 3", "Warmer bass", "First idea"]);
  await side(page, 4, "Now");
  await side(page, 3, "Today");
  await side(page, 2, "Yesterday");
  assert.match((await row(page, 4).getAttribute("data-hint"))!, /^Open now, changed, Today 00:05$/);
  assert.match((await row(page, 2).getAttribute("data-hint"))!, /^Yesterday 21:16, by Moss$/);
  assert.equal(await row(page, 2).locator(".name").getAttribute("data-hint"), "Warmer bass: Yesterday 21:16, by Moss"); // also on the name
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("by keyboard: New version, Enter to open one, Left back to the heading, and folding it", async () => {
  const { page, faults } = await open();
  await row(page, 4).waitFor();
  await heading(page).focus();
  await page.keyboard.press("ArrowRight"); // it's open: on to "New version"
  await page.keyboard.press("Enter");
  await says(page, "Made Version 5.");
  await side(page, 5, "Now");
  await row(page, 2).focus();
  await page.keyboard.press("Enter");
  await side(page, 2, "Now");
  await answered(page);
  // It's open and unchanged: there's nothing to put in.
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowLeft");
  await focused(page, "fold-versions");
  await page.keyboard.press("ArrowLeft");
  await row(page, 2).waitFor({ state: "detached" });
  assert.equal(await panel(page).locator("#fold-versions .at-end").innerText(), "5");
  assert.deepEqual(await asked(page), [{ is: "new_version" }, { is: "open_version", version: 2 }]);
  assert.deepEqual(faults, []);
});

test("a double-click opens one, and one that can't be opened says why under its row", async () => {
  const { page } = await open();
  await row(page, 1).dblclick();
  await side(page, 1, "Now");
  await says(page, "Opened “First idea”. Your latest work is “Version 5”.");
  await answered(page);
  await page.evaluate(() => { (window as unknown as { pretend: { refusal: unknown } }).pretend.refusal = { wrong: "The version can't be written: the disk is full" }; });
  await row(page, 2).dblclick();
  await row(page, 2).getByText("The version can’t be written: the disk is full.").waitFor();
  await side(page, 1, "Now");
  await settled(page);
  assert.deepEqual(await problems(page), []);
});

test("the menu, by keyboard and by pointer: Rename… where the name stands, and Open", async () => {
  const { page, faults } = await open();
  await row(page, 3).focus();
  await page.keyboard.press("Control+Enter");
  await page.getByRole("menuitem", { name: "Rename…" }).press("Enter");
  const field = panel(page).getByRole("textbox", { name: "Name of Version 3" });
  await field.fill("Verse idea");
  await field.press("Enter");
  await row(page, 3).locator(".name", { hasText: "Verse idea" }).waitFor();
  await focused(page, "version-3");
  await answered(page);
  await row(page, 2).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open" }).click();
  await side(page, 2, "Now");
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "name_version", version: 3, name: "Verse idea" }, { is: "open_version", version: 2 }]);
  assert.deepEqual(faults, []);
});

test("at both widths: none yet, and the five newest of a long list with the rest behind Show more", async () => {
  for (const [width, height] of [[1440, 900], [1080, 700]] as const) {
    for (const scene of ["versions-none", "versions-many"]) {
      const { page, faults } = await gallery.open(`view=Song&pretend=${scene}`);
      await page.setViewportSize({ width, height });
      await page.getByRole("button", { name: "Browser", exact: true }).click();
      await half(page, "Files").click();
      if (scene === "versions-none") await panel(page).getByText("No versions yet").waitFor();
      else {
        await row(page, 30).waitFor();
        // Chosen, a row has the button of its menu only where there's room beside the name.
        await row(page, 29).click();
        assert.equal(await row(page, 29).getByRole("button", { name: "Version 29 menu" }).isVisible(), width >= 1200);
        // With or without the button, Cmd Enter opens the menu by its row.
        await page.keyboard.press("Control+Enter");
        const [menu, at] = [(await page.getByRole("menu").boundingBox())!, (await row(page, 29).boundingBox())!];
        assert.ok(menu.y >= at.y && menu.y <= at.y + at.height + 8 && menu.x >= at.x, `the menu is by its row at ${width}`);
        await page.keyboard.press("Escape");
        assert.equal((await names(page)).length, 5);
        await panel(page).getByRole("button", { name: "Show 23 more" }).press("Enter");
        await focused(page, "version-25");
        assert.equal((await names(page)).length, 28);
        await side(page, 28, "Newer dawai");
        await side(page, 27, "Damaged");
      }
      // The heading is whole beside "New version", on one line.
      assert.ok(await heading(page).locator(".name").evaluate((e) => e.scrollWidth <= e.clientWidth), `“Versions” is cut at ${width}`);
      const [named, button] = [(await heading(page).boundingBox())!, (await panel(page).getByRole("button", { name: "New version" }).boundingBox())!];
      assert.ok(button.x >= named.x + named.width && button.y < named.y + named.height, `New version is beside it at ${width}`);
      // A long name is cut, and doesn't widen the panel.
      assert.ok(await panel(page).evaluate((e) => [...e.querySelectorAll("li")].every((li) => li.getBoundingClientRect().right <= e.getBoundingClientRect().right + 1)));
      await settled(page);
      assert.deepEqual(await problems(page), []);
      assert.deepEqual(faults, []);
      await gallery.done(page);
    }
  }
});
