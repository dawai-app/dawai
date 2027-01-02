// "Keyboard shortcuts": the page with all the keys, by keyboard alone.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "hello" ? [] : [m.is])) as string[]);

test("\"?\" opens it and shuts it again, so do Escape and Close, and only Space does anything meanwhile", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), sheet = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await page.setViewportSize({ width: 1080, height: 720 });
  const songs = page.getByRole("tab", { name: /Song/ }), close = sheet.getByRole("button", { name: "Close" });
  // Out of the page, not only hidden: the window hears that it's shut a moment later, and a "?" before then does nothing.
  const gone = () => page.locator("dialog.shortcuts").waitFor({ state: "detached" });
  await songs.focus();
  await page.keyboard.press("?");
  await sheet.waitFor();
  await settled(page);
  assert.deepEqual((await sheet.locator("h3").allInnerTexts()).slice(0, 2), ["Anywhere", "Clips, notes, points, stutters and sections"]);
  assert.equal(await sheet.getByText("Command Z", { exact: true }).count(), 1);
  assert.equal(await sheet.getByText("⌘Z", { exact: true }).count(), 1);

  for (const key of ["3", "m", "l", "Meta+z", "Meta+t", "Meta+o"]) await page.keyboard.press(key);
  assert.equal(await songs.getAttribute("aria-selected"), "true");
  assert.equal(await page.getByRole("dialog", { name: "Song", exact: true }).count(), 0);
  await page.keyboard.press("Space");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "play"));
  assert.deepEqual(await asked(page), ["play"]);
  assert.equal(await sheet.count(), 1, "Space didn't press Close");

  await page.keyboard.press("End"); // it scrolls, by keyboard
  await page.waitForFunction(() => document.querySelector("dialog.shortcuts")!.scrollTop > 0);
  await page.keyboard.press("?");
  await gone();
  assert.equal(await songs.evaluate((e) => e === document.activeElement), true, "the keyboard is back where it was");

  for (const shuts of ["Escape", "Enter"]) {
    await page.keyboard.press("?");
    await close.waitFor();
    await page.keyboard.press(shuts);
    await gone();
    assert.equal(await songs.evaluate((e) => e === document.activeElement), true, shuts);
  }
  assert.deepEqual(faults, []);
});

test("it reads well, not while typing, and the Mac's menu opens it, with patches first in the Sound tab", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend&tab=sound"), sheet = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await page.locator(".song-name > .button").click();
  await page.getByRole("button", { name: "About this song…" }).click();
  await page.locator(".about-panel textarea").click();
  await page.keyboard.press("?");
  await settled(page);
  assert.equal(await sheet.count(), 0, "a question mark in a text is only that");
  // As app/shell/main.ts asks: true says that the page heard.
  assert.equal(await page.evaluate(() => !window.dispatchEvent(new Event("dawai-shortcuts", { cancelable: true }))), true);
  await sheet.waitFor();
  await settled(page);
  assert.equal((await sheet.locator("h3").allInnerTexts())[1], "Devices, in the Sound tab");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
