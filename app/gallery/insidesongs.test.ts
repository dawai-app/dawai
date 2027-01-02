// A song that's opened up in the browser's Files, to its sounds and versions, with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, half, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const song = (page: Page, name: string) => panel(page).locator("li[id^='song-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const arrow = (page: Page, name: string) => panel(page).getByRole("button", { name: `Sounds and versions of ${name}`, exact: true });
const group = (page: Page, name: "Sounds" | "Versions") => panel(page).locator("li.group").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const sounds = (page: Page) => panel(page).locator("li[id^='sound-file-'] .name").allInnerTexts();
const sound = (page: Page, name: string) => panel(page).locator("li[id^='sound-file-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const versions = (page: Page) => panel(page).locator("li[id^='in-'][data-depth] .name").allInnerTexts();
const version = (page: Page, name: string) => panel(page).locator("li[id^='in-'][data-depth]").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const focused = (page: Page, name: string) => page.waitForFunction((name) => document.activeElement?.closest("li")?.querySelector(".name")?.textContent === name, name);
const opened = (page: Page) => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "open_song" ? [(({ ask, ...rest }) => rest)(m)] : [])));
const number = (page: Page, name: string) => page.evaluate((name) => (window as unknown as Its).pretend.songNumber(name), name);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };

/** The window with the browser on "Files", and the album open. */
async function open() {
  const it = await gallery.open("view=Song&pretend=inside&mac"), { page } = it;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  await panel(page).locator("#folder-1 [aria-expanded]").click();
  await song(page, "Night bus").waitFor();
  return it;
}

test("a song opens up to two folded groups that say how many, and its sounds are heard and added", async () => {
  const { page, faults } = await open();
  await arrow(page, "Harbour lights").click();
  await group(page, "Versions").waitFor();
  assert.equal(await group(page, "Sounds").locator(".at-end").innerText(), "4");
  assert.equal(await group(page, "Versions").locator(".at-end").innerText(), "4");
  await group(page, "Sounds").locator("[aria-expanded]").click();
  await sound(page, "Gulls").waitFor();
  assert.equal(await group(page, "Sounds").locator(".at-end").innerText(), "Now");
  assert.deepEqual(await sounds(page), ["Gulls", "Rope on metal", "Piano, one take", "Foghorn"]);
  assert.equal(await sound(page, "Foghorn").locator(".dim").innerText(), "Missing");
  await sound(page, "Gulls").click();
  await sound(page, "Gulls").getByText("Playing").waitFor();
  await clean(page);
  await sound(page, "Rope on metal").click();
  await sound(page, "Rope on metal").getByRole("button", { name: "Add Rope on metal" }).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.broughtSounds.length === 1);
  await answered(page);
  const [brought, its] = await page.evaluate(() => { const p = (window as unknown as Its).pretend; return [p.broughtSounds[0]!, p.insideNumber("Harbour lights", "Rope on metal")] as const; });
  assert.equal(brought.sound, its);
  assert.deepEqual(await opened(page), []); // the song it's in was never opened
  assert.deepEqual(faults, []);
});

test("by keyboard: Right opens a song and its groups, Left folds them and goes up", async () => {
  const { page, faults } = await open();
  await song(page, "Harbour lights").focus();
  await page.keyboard.press("ArrowRight");
  await group(page, "Versions").waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await sound(page, "Gulls").waitFor();
  await page.keyboard.press("ArrowDown");
  await focused(page, "Gulls");
  await page.keyboard.press("ArrowLeft");
  await focused(page, "Sounds");
  await page.keyboard.press("ArrowLeft");
  await sound(page, "Gulls").waitFor({ state: "detached" });
  await page.keyboard.press("ArrowLeft");
  await focused(page, "Harbour lights");
  await page.keyboard.press("ArrowLeft");
  await group(page, "Sounds").waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("a version of another song opens that song at it, and what came of it is said once", async () => {
  const { page, faults } = await open();
  await arrow(page, "Harbour lights").click();
  await group(page, "Versions").locator("[aria-expanded]").click();
  await version(page, "Slower").waitFor();
  assert.deepEqual(await versions(page), ["Version 4", "Slower", "Version 2", "Version 1"]);
  assert.equal(await version(page, "Version 2").locator(".dim").innerText(), "Newer dawai");
  assert.equal(await version(page, "Version 4").locator("[aria-expanded]").count(), 0); // another song's doesn't open up
  const its = await number(page, "Harbour lights");
  await version(page, "Slower").focus();
  await page.keyboard.press("Enter");
  await says(page, "Opened “Slower”. The latest work is “Version 5”.");
  assert.deepEqual(await opened(page), [{ is: "open_song", song: its, version: 3 }]);
  assert.equal(await page.locator(".notice", { hasText: "You opened" }).count(), 0);
  assert.deepEqual(faults, []);
});

test("in a narrow window the rows inside a song stay inside the browser, whole at their ends", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 700 });
  await arrow(page, "Harbour lights").click();
  for (const name of ["Sounds", "Versions"] as const) await group(page, name).locator("[aria-expanded]").click();
  await version(page, "Slower").waitFor();
  const cut = await panel(page).locator("li[data-depth] .dim, li[data-depth] .at-end").evaluateAll((all) => all.filter((e) => e.getBoundingClientRect().right > e.closest("li")!.getBoundingClientRect().right + 1).map((e) => e.textContent));
  assert.deepEqual(cut, []);
  await page.locator(".sounds").evaluate((e) => e.closest(".scrolls")!.scrollTo(0, 0));
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a version that can't be opened: the song opens with its latest work, and the reason is said", async () => {
  const { page } = await open();
  await arrow(page, "Harbour lights").click();
  await group(page, "Versions").locator("[aria-expanded]").click();
  await version(page, "Version 1").dblclick();
  await says(page, "Version 1 can’t be opened. This is the latest work. It’s damaged.");
});

test("while it's read, and for one that can't be, its row says so", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.holdsInside = true; });
  await arrow(page, "Night bus").click();
  await song(page, "Night bus").getByText("Reading…").waitFor();
  await clean(page);
  await pretend(page, (p) => p.answerInside());
  await song(page, "Night bus").getByText("This song is damaged.").waitFor();
  assert.equal(await group(page, "Sounds").count(), 0);
  assert.equal(await group(page, "Versions").locator(".at-end").innerText(), "1");
  await panel(page).locator("#folder-4294967296 [aria-expanded]").click();
  await arrow(page, "Slow morning").click();
  await song(page, "Slow morning").getByText("This song is only in iCloud. Download it in Finder first.").waitFor();
  await arrow(page, "Rain 2").click();
  await group(page, "Sounds").locator("[aria-expanded]").last().click();
  await panel(page).getByText("No sounds", { exact: true }).waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a version of the open song opens up to its sounds, and the one that's open stays in sight", async () => {
  const { page, faults } = await open();
  await panel(page).locator("#version-2").getByRole("button", { name: "Sounds in Warmer bass" }).click();
  await sound(page, "Voice, take 1").waitFor();
  await panel(page).locator("#version-3").focus();
  await page.keyboard.press("ArrowRight");
  await panel(page).getByText("No sounds", { exact: true }).waitFor();
  await clean(page);
  await sound(page, "Voice, take 1").focus();
  await page.keyboard.press("ArrowLeft");
  await page.waitForFunction(() => document.activeElement?.id === "version-2");
  await sound(page, "Voice, take 1").click();
  await sound(page, "Voice, take 1").getByRole("button", { name: "Add Voice, take 1" }).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.broughtSounds.length === 1);
  await answered(page);
  await pretend(page, (p) => p.versioned(Array.from({ length: 12 }, (_, i) => ({ version: 12 - i, date: Date.now(), by: "You" })), { version: 3, changed: false }));
  await panel(page).locator("#version-12").waitFor();
  const own = () => panel(page).locator("li[id^='version-']").evaluateAll((all) => all.map((e) => e.id.slice("version-".length)));
  assert.deepEqual(await own(), ["12", "11", "10", "9", "8", "3"]);
  await panel(page).getByRole("button", { name: "Show 6 more" }).waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a song with hundreds of sounds draws only the rows near what's in sight, at both widths", async () => {
  const { page, faults } = await open();
  const name = "Paper boats with a very long name that goes on past the end of the row";
  await arrow(page, name).click();
  await group(page, "Sounds").locator("[aria-expanded]").click();
  await panel(page).getByRole("button", { name: "Show 440 more" }).click();
  await panel(page).locator("li.room").first().waitFor();
  assert.ok((await sounds(page)).length < 150);
  await group(page, "Versions").waitFor({ state: "attached" }).catch(() => {});
  await page.locator(".sounds").evaluate((e) => { const s = e.closest(".scrolls")!; s.scrollTop = s.scrollHeight; });
  await panel(page).locator("#folder-3").waitFor();
  await group(page, "Versions").locator("[aria-expanded]").click();
  await panel(page).getByRole("button", { name: "Show 7 more" }).waitFor();
  for (const [width, height] of [[1080, 700], [1440, 900]] as const) {
    await page.setViewportSize({ width, height });
    // Tab goes to the row used last, and the check can't follow it hundreds of rows down.
    await panel(page).locator("#fold-song").focus();
    await page.locator(".sounds").evaluate((e) => e.closest(".scrolls")!.scrollTo(0, 0));
    await clean(page);
  }
  assert.deepEqual(faults, []);
});

test("the line at the bottom keeps what stands at a heading's right apart from its name", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  const line = async (row: string) => {
    await page.locator(row).hover();
    await settled(page);
    return page.locator(".about-bar p > :is(b, span)").allInnerTexts();
  };
  const name = await page.locator("#fold-song .name").innerText();
  assert.deepEqual(await line("#fold-song"), [name, "Open now"]);
  assert.deepEqual(await line("#fold-sounds"), ["Sounds", "Now"]);
  assert.deepEqual(faults, []);
});
