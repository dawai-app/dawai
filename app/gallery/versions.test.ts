// A song's versions in the panel under its name: the list, Cmd S, opening one and renaming it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "versions") => gallery.open(`view=Song&pretend=${scene}`);
const panel = (page: Page) => page.getByRole("dialog", { name: "Song", exact: true });
const row = (page: Page, name: string) => panel(page).locator(".version").filter({ has: page.locator(".name", { hasText: new RegExp(`^${name}$`) }) });
const state = (page: Page, name: string, is: string) => row(page, name).locator(".does", { hasText: new RegExp(`^${is}$`) }).waitFor();
const asked = (page: Page) => pretend(page, (p) => p.heard.filter((m) => m.is === "new_version" || m.is === "open_version" || m.is === "name_version").map(({ ask, ...m }) => m));
const show = async (page: Page) => {
  await page.locator(".song-name > .button").click();
  await panel(page).getByRole("heading", { name: "Versions" }).waitFor();
  await panel(page).getByRole("button", { name: "Open Recent" }).waitFor();
};

test("the list: newest first, the open one and whether it has changed, when each was made and who made it", async () => {
  const { page, faults } = await open();
  await show(page);
  assert.deepEqual(await panel(page).locator(".version .name").allTextContents(), ["Chorus with strings", "Version 3", "Warmer bass", "First idea"]);
  await state(page, "Chorus with strings", "Open now, changed");
  assert.equal(await row(page, "Chorus with strings").locator(".when").textContent(), "Today 00:05");
  assert.equal(await row(page, "Warmer bass").locator(".when").textContent(), "Yesterday 21:16");
  assert.equal(await row(page, "Warmer bass").getAttribute("data-hint"), "by Moss");
  assert.equal(await row(page, "Version 3").getAttribute("data-hint"), null);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Cmd S and New version make one, and with nothing changed say which has it", async () => {
  const { page, faults } = await open();
  await show(page); // the song is there, and so is dawai
  await page.keyboard.press("Escape");
  await panel(page).waitFor({ state: "detached" });
  await page.keyboard.press("Meta+s");
  await says(page, "Made Version 5.");
  await page.keyboard.press("Meta+s");
  await says(page, "Nothing has changed since Version 5.");
  await show(page);
  await state(page, "Version 5", "Open now");
  await pretend(page, (p) => p.versioned(p.versions, { version: 4, changed: false }));
  await state(page, "Chorus with strings", "Open now");
  await panel(page).getByRole("button", { name: "New version" }).press("Enter");
  await says(page, "Nothing has changed since “Chorus with strings”.");
  assert.deepEqual(await asked(page), [{ is: "new_version" }, { is: "new_version" }, { is: "new_version" }]);
  assert.equal(await page.locator(".notice", { hasText: "Saved." }).count(), 0);
  assert.deepEqual(faults, []);
});

test("by keyboard: back from the menu to the versions, and Enter opens one, with what became of the latest work", async () => {
  const { page, faults } = await open();
  await page.keyboard.press("Control+o");
  await page.waitForFunction(() => document.activeElement!.textContent === "New song…");
  // The versions have one place for Tab, the newest row with its buttons.
  await page.keyboard.press("Shift+Tab");
  await page.waitForFunction(() => !!document.activeElement!.closest(".version"));
  await row(page, "Chorus with strings").focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await says(page, "Opened “Warmer bass”. Your latest work is “Version 5”.");
  await state(page, "Warmer bass", "Open now");
  await answered(page);
  // It's open and unchanged: there's nothing to put in.
  await page.keyboard.press("Enter");
  await row(page, "First idea").getByRole("button", { name: "Open First idea" }).press("Enter");
  await state(page, "First idea", "Open now");
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "open_version", version: 2 }, { is: "open_version", version: 1 }]);
  assert.deepEqual(faults, []);
});

test("one that can't be opened says why in the panel, and nothing changes", async () => {
  const { page } = await open();
  await show(page);
  await page.evaluate(() => { (window as unknown as { pretend: { refusal: unknown } }).pretend.refusal = { wrong: "The version can't be written: the disk is full" }; });
  await row(page, "Warmer bass").dblclick();
  await panel(page).getByText("The version can’t be written: the disk is full.").waitFor();
  await state(page, "Chorus with strings", "Open now, changed");
  assert.deepEqual(await problems(page), []);
});

test("by keyboard: Rename… gives a version another name or none, and one that's refused says why under the field", async () => {
  const { page, faults } = await open();
  await show(page);
  await row(page, "Version 3").focus();
  await page.keyboard.press("Control+Enter");
  await page.getByRole("menuitem", { name: "Rename…" }).press("Enter");
  const field = panel(page).getByRole("textbox", { name: "Name of this version" });
  await field.waitFor();
  assert.deepEqual(await problems(page), []);
  await page.evaluate(() => { (window as unknown as { pretend: { refusal: unknown } }).pretend.refusal = { wrong: "The disk is full" }; });
  await field.fill("Verse");
  await field.press("Enter");
  await panel(page).getByText("The disk is full.").waitFor();
  await field.fill("Verse idea");
  await field.press("Enter");
  await row(page, "Verse idea").waitFor();
  await page.waitForFunction(() => document.activeElement!.getAttribute("data-version") === "3");
  // Escape leaves the field, not the panel.
  await row(page, "Verse idea").getByRole("button", { name: "Verse idea menu" }).press("Enter");
  await page.getByRole("menuitem", { name: "Rename…" }).press("Enter");
  await field.press("Escape");
  await row(page, "Verse idea").waitFor();
  // With the field emptied, it's called by its number again.
  await row(page, "Verse idea").getByRole("button", { name: "Verse idea menu" }).press("Enter");
  await page.getByRole("menuitem", { name: "Rename…" }).press("Enter");
  await field.fill("");
  await field.press("Enter");
  await row(page, "Version 3").waitFor();
  assert.deepEqual(await asked(page), [{ is: "name_version", version: 3, name: "Verse" }, { is: "name_version", version: 3, name: "Verse idea" }, { is: "name_version", version: 3, name: "" }]);
  assert.deepEqual(faults, []);
});

test("at both widths: none yet, and a long list that scrolls inside the panel", async () => {
  for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
    for (const scene of ["versions", "versions-none", "versions-many"]) {
      const { page, faults } = await open(scene);
      await page.setViewportSize({ width, height });
      await show(page);
      if (scene === "versions-none") await panel(page).getByText("No versions yet").waitFor();
      if (scene === "versions-many") assert.ok(await panel(page).locator(".versions-list").evaluate((e) => e.scrollHeight > e.clientHeight && e.scrollWidth <= e.clientWidth));
      const box = (await panel(page).boundingBox())!;
      assert.ok(box.y + box.height <= height && box.x + box.width <= width, `${scene} is on the screen at ${width}`);
      assert.deepEqual(await problems(page), []);
      assert.deepEqual(faults, []);
      await gallery.done(page);
    }
  }
});

const notices = (page: Page) => page.locator(".notice", { hasText: "opened" });
/** An agent opens a version, which moves the first clip of the timeline. With `waits` that's heard from bar 15. */
const agentOpens = (page: Page, opened: { version: number; name?: string; made_version?: number }, waits = false) => page.evaluate(([opened, waits]) => {
  const p = (window as unknown as Its).pretend, clip = [...p.song.values()].find((x) => x.kind === "clip" && "at" in x)!;
  p.about = [(clip as unknown as { in: (typeof p.about)[number] }).in];
  p.opensVersion("a2", opened, [{ set: clip.id, field: "at", now: (clip as unknown as { at: number }).at + 4 }], waits ? { at: 56, running: p.playback.place.running + 15.5 } : undefined);
}, [opened, waits] as const);

test("an agent opens a version: said once with Undo, and the next one takes its place", async () => {
  const { page, faults } = await open();
  await agentOpens(page, { version: 2, name: "Warmer bass", made_version: 5 });
  await says(page, "Moss opened “Warmer bass”. The latest work is “Version 5”.");
  assert.deepEqual(await problems(page), []);
  await agentOpens(page, { version: 3 });
  await says(page, "Moss opened Version 3.");
  assert.equal(await notices(page).count(), 1);
  const number = await pretend(page, (p) => p.number);
  await notices(page).getByRole("button", { name: "Undo", exact: true }).click();
  await notices(page).waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "undo" ? [m.number] : []))), [number]);
  assert.deepEqual(faults, []);
});

test("while an agent’s opening waits it’s one line that says what’s to come, and cancelling it takes the notice away", async () => {
  const { page, faults } = await open();
  await agentOpens(page, { version: 2, name: "Warmer bass" }, true);
  await says(page, "Moss opened “Warmer bass”.");
  const rows = page.getByRole("list", { name: "Upcoming changes" }).getByRole("listitem");
  await rows.getByRole("button", { name: "Cancel: Open “Warmer bass”" }).click();
  await notices(page).waitFor({ state: "detached" });
  await rows.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});
