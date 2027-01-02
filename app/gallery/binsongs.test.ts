// "Show in Finder" and "Move to Bin" on the songs in the browser's Files, with a program that stands in for dawai. Nothing is
// moved or shown: only what dawai is asked, and what the window does with its answer.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { half, heading, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const song = (page: Page, name: string) => panel(page).locator("li[id^='song-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const items = (page: Page) => page.getByRole("menuitem").allInnerTexts();
const item = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
const number = (page: Page, name: string) => page.evaluate((name) => (window as unknown as Its).pretend.songNumber(name), name);
const asked = (page: Page) => pretend(page, (p) => p.heardOfFolders.flatMap((m) => (m.is === "show_song" || m.is === "bin_song" ? [(({ ask, ...rest }) => rest)(m)] : [])));
const focused = (page: Page, name: string) => page.waitForFunction((name) => document.activeElement?.querySelector(":scope .name")?.textContent === name, name);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };

/** The window with the browser on "Files", and the album open. */
async function open() {
  const it = await gallery.open("view=Song&pretend=songs&mac"), { page } = it;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  await panel(page).locator("#folder-1 [aria-expanded]").click();
  await song(page, "Night bus").waitFor();
  return it;
}

test("any song in Files is shown in Finder from its menu, and only one that's closed can go into the Bin", async () => {
  const { page, faults } = await open();
  const first = await page.locator(".song-name > .button > .name").innerText();
  await song(page, "Night bus").click({ button: "right" });
  await item(page, "Move to Bin").waitFor();
  assert.deepEqual(await items(page), ["Open", "Rename…", "Show in Finder", "Move to Bin"]);
  await clean(page);
  await item(page, "Show in Finder").click();
  await song(page, first).click({ button: "right" });
  await item(page, "Show in Finder").waitFor();
  assert.deepEqual(await items(page), ["Rename…", "Show in Finder"]);
  await item(page, "Show in Finder").click();
  // The open song's own row, first in Files, by keyboard.
  await heading(page, first).focus();
  await page.keyboard.press("Control+Enter");
  await item(page, "Show in Finder").waitFor();
  assert.deepEqual(await items(page), ["Show in Finder"]);
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heardOfFolders.filter((m) => m.is === "show_song").length === 3);
  const open_ = await number(page, first);
  assert.deepEqual(await asked(page), [{ is: "show_song", song: await number(page, "Night bus") }, { is: "show_song", song: open_ }, { is: "show_song", song: open_ }]);
  // The menu's key didn't fold the song.
  assert.equal(await heading(page, first).getAttribute("aria-expanded"), "true");
  assert.deepEqual(faults, []);
});

test("by keyboard: Move to Bin takes the row away, says so, and the keyboard goes on to the next song", async () => {
  const { page, faults } = await open();
  const bus = await number(page, "Night bus");
  await song(page, "Night bus").focus();
  await page.keyboard.press("Control+Enter");
  await item(page, "Move to Bin").press("Enter");
  await says(page, "“Night bus” is in the Bin.");
  await song(page, "Night bus").waitFor({ state: "detached" });
  await focused(page, "Paper boats with a very long name that goes on past the end of the row");
  assert.deepEqual(await asked(page), [{ is: "bin_song", song: bus }]);
  await clean(page);
  await page.setViewportSize({ width: 1080, height: 700 });
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a song's menu shuts when the connection breaks, as its number may be another song's after", async () => {
  const { page, faults } = await open();
  await song(page, "Night bus").click({ button: "right" });
  await item(page, "Move to Bin").waitFor();
  await pretend(page, (p) => { p.cutFolders(); });
  await item(page, "Move to Bin").waitFor({ state: "hidden" });
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(faults, []);
});

test("a song that can't go into the Bin or be shown stays, and its row says why", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.binCant = { "Night bus": { wrong: "Another dawai has this song open", fix: "Close it there", why: "in_use" } }; });
  await song(page, "Night bus").click({ button: "right" });
  await item(page, "Move to Bin").click();
  await song(page, "Night bus").getByText("Another dawai has this song open").waitFor();
  assert.equal(await page.locator(".notice", { hasText: "is in the Bin" }).count(), 0);
  await clean(page);
  // Gone from the disk since the folder was read.
  await pretend(page, (p) => { p.songsInFolders = p.songsInFolders.filter((s) => s.name !== "Harbour lights"); });
  await song(page, "Harbour lights").click({ button: "right" });
  await item(page, "Show in Finder").click();
  await song(page, "Harbour lights").getByText("That song can’t be found.").waitFor();
  assert.deepEqual(faults, []);
});
