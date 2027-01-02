// The browser's "Folders", a tree of them, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, half, pretend, says, type Its } from "./pretending.ts";
import type { PickedFolder } from "../link/messages.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const field = (page: Page) => panel(page).getByRole("searchbox", { name: "Search everything" });
const names = (page: Page) => panel(page).locator(".what .name").allInnerTexts();
/** The rows of the folders' tree, from the top. */
const tree = (page: Page) => panel(page).locator("li.tree .name, li[data-depth] .name").allInnerTexts();
const opens = (page: Page, number: number) => folder(page, number).locator("[aria-expanded]");
const inner = (page: Page, name: string) => panel(page).locator("li.tree:not(.picked)").filter({ has: page.locator(".name").getByText(name, { exact: true }) }).locator("[aria-expanded]");
const focused = (page: Page, text: string) => page.waitForFunction((t) => document.activeElement?.querySelector(".name")?.textContent === t, text);
const row = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const folder = (page: Page, number: number) => panel(page).locator(`#folder-${number}`);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const ofFolders = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heardOfFolders);

/** The window, with the browser open on "Files". `mac`: it's the Mac app's. */
async function open(more = "&mac", show: "Devices" | "Files" = "Files") {
  const opened = await gallery.open(`view=Song&pretend=folders${more}`), { page } = opened;
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, show).click();
  if (show === "Files") await folder(page, 1).or(panel(page).locator(".none:not(.under)")).first().waitFor();
  return opened;
}

test("the folders have a row each, with what's wrong under the name, and only the Mac app can add one", async () => {
  const { page, faults } = await open();
  assert.deepEqual(await tree(page), ["Drum loops", "Field recordings", "Old disk"]);
  assert.equal(await folder(page, 1).locator(".at-end").innerText(), "4 sounds");
  assert.equal(await folder(page, 2).locator(".at-end").count(), 0, "not read: not even a number");
  assert.equal(await folder(page, 3).locator(".state").innerText(), "This folder isn’t there now.");
  await folder(page, 3).getByRole("button", { name: "Look again in Old disk" }).waitFor();
  await clean(page);
  // In a narrow window the button goes under the words.
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  const words = (await folder(page, 3).locator(".state").boundingBox())!, again = (await folder(page, 3).getByRole("button", { name: "Look again in Old disk" }).boundingBox())!;
  assert.ok(again.y >= words.y + words.height, "Look again is under the words");
  await clean(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await panel(page).getByRole("button", { name: "Add a folder" }).click();
  await folder(page, 4).waitFor();
  assert.equal(await page.locator(".notice", { hasText: "dawai only reads" }).count(), 0, "not the first");
  // Removed by its menu, and said.
  await opens(page, 4).click({ button: "right" });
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
  assert.equal(await panel(page).locator(".none:not(.under)").innerText(), "Folders can be added in the Mac app.");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a folder opens in its place, the folders in it first, and Right, Left and Enter open and fold", async () => {
  const { page, faults } = await open();
  await opens(page, 1).press("Enter");
  await row(page, "Rain on tin.wav").waitFor();
  await answered(page);
  assert.deepEqual(await tree(page), ["Drum loops", "Kicks", "Rain on tin.wav", "Cloud only.wav", "Field recordings", "Old disk"]);
  assert.equal(await opens(page, 1).getAttribute("aria-expanded"), "true");
  assert.equal(await inner(page, "Kicks").locator(".at-end").innerText(), "2 sounds");
  assert.equal(await row(page, "Rain on tin.wav").locator(".what .dim").innerText(), "0:04");
  assert.equal(await row(page, "Cloud only.wav").locator(".what .dim").innerText(), "Only online");
  assert.ok((await ofFolders(page)).some((m) => m.is === "open_folder" && m.folder === 1));
  await page.waitForFunction(() => (window as unknown as Its).pretend.heardOfFolders.some((m) => m.is === "on_screen" && m.sounds.includes(11)));
  await clean(page);
  // The one in it opens in turn, and the keyboard goes through it all.
  await opens(page, 1).focus();
  await page.keyboard.press("ArrowDown");
  await focused(page, "Kicks");
  await page.keyboard.press("ArrowRight");
  await row(page, "Kick dry.wav").waitFor();
  await answered(page);
  assert.equal(await inner(page, "Kicks").locator(".at-end").count(), 0, "open, it says nothing");
  await page.keyboard.press("ArrowDown");
  await focused(page, "Kick dry.wav");
  // Left on a sound goes to its folder, there it folds, and then goes to the folder round it.
  await page.keyboard.press("ArrowLeft");
  await focused(page, "Kicks");
  await page.keyboard.press("ArrowLeft");
  await row(page, "Kick dry.wav").waitFor({ state: "detached" });
  await page.keyboard.press("ArrowLeft");
  await focused(page, "Drum loops");
  await page.keyboard.press("ArrowLeft");
  await row(page, "Rain on tin.wav").waitFor({ state: "detached" });
  assert.deepEqual(await tree(page), ["Drum loops", "Field recordings", "Old disk"]);
  assert.equal(await opens(page, 1).locator(".at-end").innerText(), "4 sounds");
  // Pressing one plays it, by its number. One that's only online can't be played or added.
  await page.keyboard.press("ArrowRight");
  await row(page, "Rain on tin.wav").click();
  await row(page, "Rain on tin.wav").getByText("Playing").waitFor();
  assert.ok(await page.evaluate(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "try_sound" && m.in_folder === 11)));
  await row(page, "Cloud only.wav").click();
  assert.equal(await row(page, "Cloud only.wav").getByRole("button", { name: "Add Cloud only.wav" }).getAttribute("aria-disabled"), "true");
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "try_sound").length), 1);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("what stood open is open again next time, also a folder that wasn't read since dawai started", async () => {
  const { page, faults } = await open();
  await opens(page, 2).click();
  await row(page, "Gulls.wav").waitFor();
  await page.reload();
  await page.locator("main").waitFor();
  if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click();
  // The reloaded stand-in says "not read" again, and the browser has it read.
  await row(page, "Gulls.wav").waitFor();
  assert.equal(await opens(page, 2).getAttribute("aria-expanded"), "true");
  assert.equal(await opens(page, 1).getAttribute("aria-expanded"), "false");
  assert.deepEqual(faults, []);
});

test("Add brings a sound from a folder into the song, and Use puts it on the chosen track", async () => {
  const { page, faults } = await open();
  await opens(page, 1).click();
  await inner(page, "Kicks").click();
  await row(page, "Kick dry.wav").click();
  await row(page, "Kick dry.wav").getByRole("button", { name: "Add Kick dry.wav" }).click();
  await says(page, "Added the track");
  await answered(page);
  // One edit: the new track with its name, the sound on it, and then its sample's name.
  const sent = await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])).at(-1));
  assert.deepEqual(sent!.map((s) => ("do" in s ? s.do : "set")), ["add_track", "add_sample", "add_sound", "set"]);
  assert.deepEqual([sent![0], sent![3]], [{ do: "add_track", as: "?new", name: "Kick dry" }, { set: "?sample", field: "name", now: "Kick dry sample" }]);
  await says(page, "Added the track Kick dry.");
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
  const { page, faults } = await open("&mac", "Devices");
  await field(page).fill("kick");
  await panel(page).getByText("1 folder isn’t read yet.").waitFor();
  await answered(page);
  const found = panel(page).getByRole("list", { name: "Results" }).locator("li[id^='sound-file-']");
  assert.deepEqual(await found.locator(".what .name").allInnerTexts(), ["Kick dry.wav", "Kick with a very long name, played in the kitchen on a biscuit tin.aif"]);
  assert.equal(await found.locator(".what .dim").first().innerText(), "Kicks");
  await clean(page);
  // Nothing found anywhere, and the line still stands.
  await field(page).fill("gulls");
  await panel(page).getByRole("button", { name: "Read it" }).click();
  await row(page, "Gulls.wav").waitFor();
  // The folder's row can come before dawai's answer to "gulls", with the last answer's rows still above it.
  await answered(page);
  assert.equal(await panel(page).getByText(/read yet/).count(), 0);
  assert.deepEqual(await names(page), ["Gulls.wav"]);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("of thousands of sounds only the rows in sight are drawn and asked for, and a search says how many there are", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.inFolders = Array.from({ length: 5000 }, (_, i) => ({ sound: i + 1, folder: 1, name: `Take ${i + 1}.wav` })); });
  await opens(page, 1).click();
  await row(page, "Take 1.wav").waitFor();
  await answered(page);
  const drawn = () => panel(page).locator("li[id^='sound-']").count();
  assert.ok((await drawn()) < 150, `${await drawn()} drawn`);
  // To the end: the room of those between is there, so the last rows are where they'd be, and only their page is asked for.
  await page.locator(".browser > .scrolls").evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await row(page, "Take 5000.wav").waitFor();
  await answered(page);
  assert.ok((await drawn()) < 150, `${await drawn()} drawn`);
  const asked = (await ofFolders(page)).flatMap((m) => (m.is === "rows" ? [m.from ?? 0] : []));
  assert.ok(asked.includes(4800) && asked.every((from) => from === 0 || from >= 4600), `${asked}`);
  // A search from here starts at the top of its results, and loads no more than is scrolled to.
  await field(page).fill("take");
  await panel(page).getByText("5,000 found").waitFor();
  await answered(page);
  assert.equal(await drawn(), 200);
  assert.deepEqual((await ofFolders(page)).flatMap((m) => (m.is === "sounds" ? [m.from] : [])), [undefined], "only its first page");
  assert.equal(await page.locator(".browser > .scrolls").evaluate((e) => e.scrollTop), 0);
  await clean(page);
  assert.deepEqual(faults, []);
});
