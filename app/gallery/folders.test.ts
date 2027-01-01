// The browser's "Folders", on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";
import type { PickedFolder } from "../link/messages.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const category = (page: Page, name: string) => panel(page).getByRole("radiogroup", { name: "Show" }).getByRole("radio", { name, exact: true });
const field = (page: Page) => panel(page).getByRole("searchbox", { name: "Search sounds" });
const names = (page: Page) => panel(page).locator(".what .name").allInnerTexts();
const row = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const folder = (page: Page, number: number) => panel(page).locator(`#folder-${number}`);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const added = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).filter((s) => "do" in s && (s.do === "add_sound" || s.do === "add_sample")));
const ofFolders = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heardOfFolders);

/** The window, with the browser open on "Folders". `mac`: it's the Mac app's. */
async function open(more = "&mac", show = "Folders") {
  const opened = await gallery.open(`view=Song&pretend=folders${more}`), { page } = opened;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await category(page, show).click();
  if (show === "Folders") await folder(page, 1).or(panel(page).locator(".none")).first().waitFor();
  return opened;
}

test("the folders have a row each, with what's wrong under the name, and only the Mac app can add one", async () => {
  const { page, faults } = await open();
  assert.deepEqual(await names(page), ["Drum loops", "Field recordings", "Old disk"]);
  assert.equal(await folder(page, 1).locator(".count").innerText(), "4 sounds");
  assert.equal(await folder(page, 2).locator(".count").count(), 0, "not read: not even a number");
  assert.equal(await folder(page, 3).locator(".state").innerText(), "This folder isn’t there now.");
  await folder(page, 3).getByRole("button", { name: "Look again in Old disk" }).waitFor();
  assert.equal(await panel(page).locator(".goes").count(), 0, "nothing to add over the list of folders");
  await clean(page);
  // In a narrow window the button goes under the words.
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  const words = (await folder(page, 3).locator(".state").boundingBox())!, again = (await folder(page, 3).getByRole("button").boundingBox())!;
  assert.ok(again.y >= words.y + words.height, "Look again is under the words");
  await clean(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await folder(page, 1).press("Enter");
  await panel(page).locator(".goes").waitFor();
  await page.keyboard.press("Escape");
  await folder(page, 1).waitFor();
  await panel(page).getByRole("button", { name: "Add a folder" }).click();
  await folder(page, 4).waitFor();
  assert.equal(await page.locator(".notice", { hasText: "dawai only reads" }).count(), 0, "not the first");
  // Removed by its menu, and said.
  await folder(page, 4).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove from browser" }).click();
  await says(page, "Removed “Snares” from the browser. Its files are untouched.");
  assert.equal(await folder(page, 4).count(), 0);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("every way a folder can be says so in plain words", async () => {
  const { page, faults } = await open();
  const ways: [Partial<PickedFolder> & { how: string; why?: string; so_far?: number }, string][] = [
    [{ how: "reading", so_far: 3200 }, "Reading… 3,200 so far"],
    [{ how: "quiet", so_far: 0 }, "Waiting for the Mac. It may be asking you something."],
    [{ how: "waiting" }, "Waiting for the other folders…"],
    [{ how: "others_hang" }, "Waiting. Another disk isn’t answering."],
    [{ how: "not_answering" }, "This disk isn’t answering."],
    [{ how: "cant", why: "not_allowed" }, "The Mac doesn’t let dawai read this. Allow it in System Settings, under Privacy & Security, Files & Folders."],
    [{ how: "cant", why: "only_online" }, "Only online. Download it in Finder first."],
    [{ how: "cant", why: "failed" }, "This folder couldn’t be read."],
    [{ how: "cant", why: "home" }, "Something else is there now. Add the folder again."],
    [{ how: "read", sounds: 0 }, "No sounds in here."],
  ];
  for (const [way, words] of ways) {
    await page.evaluate((way) => (window as unknown as Its).pretend.picks([{ folder: 1, name: "Drum loops", ...way } as PickedFolder]), way);
    await folder(page, 1).locator(".state").getByText(words, { exact: true }).waitFor();
    await clean(page);
  }
  await pretend(page, (p) => p.sayOfFolders({ is: "folders", folders: [], wrong: "The list of your folders was damaged, so dawai began without it", fix: "Add your folders again" }));
  assert.equal(await panel(page).locator(".list-wrong").innerText(), "The list of your folders was damaged, so dawai began without it. Add your folders again.");
  await clean(page);
  // The first one that's added is said, and only that one.
  await panel(page).getByRole("button", { name: "Add a folder" }).click();
  await says(page, "dawai only reads your folders. It never changes what’s in them.");
  assert.deepEqual(faults, []);
});

test("a window that isn't the Mac app has no button to add one", async () => {
  const { page, faults } = await open("");
  assert.equal(await panel(page).getByRole("button", { name: "Add a folder" }).count(), 0);
  await pretend(page, (p) => p.picks([]));
  assert.equal(await panel(page).locator(".none").innerText(), "Folders can be added in the Mac app.");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("an open folder shows its sounds under the folders they lie in, with their lengths, and Esc goes back", async () => {
  const { page, faults } = await open();
  await folder(page, 1).press("Enter");
  await row(page, "Rain on tin.wav").waitFor();
  await answered(page);
  assert.deepEqual(await panel(page).locator(".found-in .day").allInnerTexts(), ["Kicks"]);
  assert.equal(await row(page, "Rain on tin.wav").locator(".what .dim").innerText(), "0:04");
  assert.equal(await row(page, "Cloud only.wav").locator(".what .dim").innerText(), "Only online");
  assert.ok((await ofFolders(page)).some((m) => m.is === "open_folder" && m.folder === 1));
  await page.waitForFunction(() => (window as unknown as Its).pretend.heardOfFolders.some((m) => m.is === "on_screen" && m.sounds.includes(11)));
  await clean(page);
  // Pressing one plays it, by its number.
  await row(page, "Rain on tin.wav").click();
  await row(page, "Rain on tin.wav").getByText("Playing").waitFor();
  assert.ok(await page.evaluate(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "try_sound" && m.in_folder === 11)));
  // One that's only online can't be played or added.
  await row(page, "Cloud only.wav").click();
  assert.equal(await row(page, "Cloud only.wav").getByRole("button", { name: "Add Cloud only.wav" }).getAttribute("aria-disabled"), "true");
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "try_sound").length), 1);
  await row(page, "Rain on tin.wav").focus();
  await page.keyboard.press("Escape");
  await folder(page, 1).waitFor();
  await page.waitForFunction(() => document.activeElement?.id === "folder-1");
  assert.deepEqual(faults, []);
});

test("Add brings a sound from a folder into the song, and Use puts it on the chosen track", async () => {
  const { page, faults } = await open();
  await folder(page, 1).click();
  await row(page, "Kick dry.wav").click();
  await row(page, "Kick dry.wav").getByRole("button", { name: "Add Kick dry.wav" }).click();
  await says(page, "Added the track");
  await answered(page);
  assert.deepEqual((await added(page)).map((s) => "do" in s && s.do), ["add_sample", "add_sound"]);
  // One edit: the sound, then the new track's name and its sample's.
  const sent = await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])).at(-1));
  assert.deepEqual(sent!.slice(2), [{ set: "?new", field: "name", now: "Kick dry" }, { set: "?sample", field: "name", now: "Kick dry sample" }]);
  await clean(page);
  await row(page, "Rain on tin.wav").click({ button: "right" });
  await page.getByRole("menuitem", { name: /^Use on / }).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).some((s) => "instead" in s && s.instead));
  // Why one didn't come stands under its row.
  await pretend(page, (p) => { p.aboutFile = { is: "no", version: p.version, why: "gone", wrong: "That sound isn't there now", fix: "Look again" }; });
  await row(page, "Kick dry.wav").getByRole("button", { name: "Add Kick dry.wav" }).click();
  await row(page, "Kick dry.wav").getByRole("alert").getByText("Nothing was added.").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a search finds sounds in the folders that were read, and reads the others when asked", async () => {
  const { page, faults } = await open("&mac", "All");
  await field(page).fill("kick");
  await panel(page).getByText("1 folder isn’t read yet.").waitFor();
  await answered(page);
  const found = panel(page).getByRole("list", { name: "In your folders" });
  assert.deepEqual(await found.locator(".what .name").allInnerTexts(), ["Kick dry.wav", "Kick with a very long name, played in the kitchen on a biscuit tin.aif"]);
  assert.equal(await found.locator(".what .dim").first().innerText(), "Kicks");
  await clean(page);
  // Nothing found anywhere, and the line still stands.
  await field(page).fill("gulls");
  await panel(page).getByRole("button", { name: "Read it" }).click();
  await row(page, "Gulls.wav").waitFor();
  assert.equal(await panel(page).getByText(/read yet/).count(), 0);
  await category(page, "Folders").click();
  assert.deepEqual(await names(page), ["Gulls.wav"]);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("more than 200 come as you scroll, and a search says how many there are", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.inFolders = Array.from({ length: 450 }, (_, i) => ({ sound: i + 1, folder: 1, name: `Take ${i + 1}.wav` })); });
  await folder(page, 1).click();
  await row(page, "Take 1.wav").waitFor();
  await answered(page);
  assert.equal(await panel(page).locator("li[id^='sound-']").count(), 200);
  await row(page, "Take 200.wav").scrollIntoViewIfNeeded();
  await row(page, "Take 400.wav").waitFor();
  await field(page).fill("take");
  await panel(page).getByText("450 found").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});
