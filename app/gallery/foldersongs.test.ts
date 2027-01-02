// The songs in the browser's folders, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, half, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const SONGS = 4294967296;
const folder = (page: Page, number: number) => panel(page).locator(`#folder-${number}`);
const opens = (page: Page, number: number) => folder(page, number).locator("[aria-expanded]");
const song = (page: Page, name: string) => panel(page).locator("li[id^='song-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const names = (page: Page) => panel(page).locator("li.tree .name, li[data-depth] .name").allInnerTexts();
const focused = (page: Page, name: string) => page.waitForFunction((name) => document.activeElement?.querySelector(":scope .name")?.textContent === name, name);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const asked = (page: Page) => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "open_song" || m.is === "new_song" ? [(({ ask, ...rest }) => rest)(m)] : [])));
const number = (page: Page, name: string) => page.evaluate((name) => (window as unknown as Its).pretend.songNumber(name), name);
const current = (page: Page) => page.locator(".song-name > .button > .name").innerText();
const item = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });

/** The window with the browser on "Files", and the songs folder and the album open. */
async function open() {
  const opened = await gallery.open("view=Song&pretend=songs&mac"), { page } = opened;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  await folder(page, 1).waitFor();
  await opens(page, 1).click();
  await song(page, "Night bus").waitFor();
  return opened;
}

test("a folder has its songs first, the open one marked, and a folded one says how many", async () => {
  const { page, faults } = await open();
  const first = await current(page);
  assert.deepEqual(await names(page), ["dawai", "Night album", "Harbour lights", "Night bus", "Paper boats with a very long name that goes on past the end of the row", first, "Early takes", "Field recordings"]);
  assert.equal(await folder(page, SONGS).locator(".at-end").innerText(), "2 songs");
  assert.equal(await folder(page, 3).locator(".at-end").innerText(), "1 sound");
  assert.equal(await panel(page).locator("li.tree:not(.picked) .at-end").innerText(), "1 song");
  assert.equal(await song(page, first).locator(".dim").innerText(), "Open");
  await clean(page);
  await page.setViewportSize({ width: 1080, height: 700 });
  await clean(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  // A click on the open one goes to the first row.
  await song(page, first).click();
  await page.waitForFunction(() => document.activeElement?.id === "fold-song");
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(faults, []);
});

test("Enter opens a song, and so does a double-click, and one that's gone says why under its row", async () => {
  const { page, faults } = await open();
  const first = await current(page);
  await song(page, "Night bus").focus();
  await page.keyboard.press("Enter");
  await says(page, `You opened “Night bus”. “${first}” is saved.`);
  assert.deepEqual(await asked(page), [{ is: "open_song", song: await number(page, "Night bus") }]);
  // The window began afresh, and the keyboard is on the first row again.
  await page.waitForFunction(() => document.activeElement?.id === "fold-song");
  // Its row says what opening it changes, once that's so.
  const row = song(page, "Harbour lights");
  assert.equal(await row.locator(".name").getAttribute("data-hint"), "Double-click or Enter opens “Harbour lights”.");
  assert.equal(await song(page, "Night bus").locator(".name").getAttribute("data-hint"), "“Night bus” is open now. A click goes to the top.");
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await page.waitForFunction(() => [...document.querySelectorAll("li[id^='song-']")].some((li) => li.querySelector(".name")!.getAttribute("data-hint") === "Double-click or Enter opens “Harbour lights”. Playback stops."));
  await pretend(page, (p) => { p.missing.add("Harbour lights"); });
  await song(page, "Harbour lights").dblclick();
  await song(page, "Harbour lights").getByText("That song can’t be found.").waitFor();
  assert.equal(await current(page), "Night bus");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("by keyboard: a song's menu renames it, and a taken name is refused in the field", async () => {
  const { page, faults } = await open();
  await song(page, "Night bus").focus();
  await page.keyboard.press("Control+Enter");
  await item(page, "Open").waitFor();
  await page.keyboard.press("Escape");
  await item(page, "Open").waitFor({ state: "hidden" });
  await focused(page, "Night bus");
  await page.keyboard.press("Control+Enter");
  await item(page, "Rename…").click();
  const field = panel(page).getByRole("textbox", { name: "Name of Night bus" });
  await field.fill("Harbour lights");
  await page.keyboard.press("Enter");
  await panel(page).getByText("There’s already a song called “Harbour lights”.").waitFor();
  await field.fill("Last bus");
  await page.keyboard.press("Enter");
  await song(page, "Last bus").waitFor();
  await focused(page, "Last bus");
  assert.deepEqual(faults, []);
});

test("a folder's menu makes a new song in it, and the songs folder can't be removed", async () => {
  const { page, faults } = await open();
  await opens(page, SONGS).click({ button: "right" });
  await item(page, "New song…").waitFor();
  assert.equal(await item(page, "Remove from browser").count(), 0);
  await page.keyboard.press("Escape");
  await panel(page).locator("li.tree:not(.picked) [aria-expanded]").click({ button: "right" });
  await item(page, "New song…").click();
  const dialog = page.getByRole("dialog", { name: "Song", exact: true }), input = dialog.getByRole("textbox", { name: "Name of the new song" });
  await input.waitFor();
  await answered(page);
  await input.fill("Dusk");
  await page.keyboard.press("Enter");
  await says(page, "You opened “Dusk”.");
  assert.deepEqual(await asked(page), [{ is: "new_song", name: "Dusk", at: { folder: 1, in: 31 } }]);
  assert.deepEqual(faults, []);
});

test("a search finds songs by name, says where each is, and opens one", async () => {
  const { page, faults } = await open();
  await panel(page).getByRole("searchbox", { name: "Search everything" }).fill("harbour");
  await song(page, "Harbour lights, slow").waitFor();
  assert.deepEqual(await panel(page).locator("li[id^='song-'] .dim").allInnerTexts(), ["Night album", "Early takes"]);
  await clean(page);
  await song(page, "Harbour lights, slow").dblclick();
  await says(page, "You opened “Harbour lights, slow”.");
  assert.deepEqual(faults, []);
});

test("a folder with thousands of songs draws only the rows near what's in sight", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => {
    p.songsInFolders = Array.from({ length: 3000 }, (_, i) => ({ song: p.songNumber(`Take ${i + 1}`), name: `Take ${i + 1}`, folder: 1 }));
    p.picks(p.picked.map((f) => (f.folder === 1 ? { ...f, songs: 3000 } : f)));
  });
  await song(page, "Take 1").waitFor();
  assert.ok(await panel(page).locator("li[id^='song-']").count() < 200);
  await panel(page).locator(".scrolls").first().evaluate((e) => e.scrollTo(0, e.scrollHeight));
  await song(page, "Take 3000").waitFor();
  assert.ok(await panel(page).locator("li[id^='song-']").count() < 200);
  assert.deepEqual(faults, []);
});
