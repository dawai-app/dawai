// Another song from the window: the name in the top bar, the panel of songs, a new one, what's refused, and the notice after it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { FromWindow } from "../link/messages.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const open = (more = "") => gallery.open(`view=Song&pretend${more}`);
const LONG = "The very long name of a song that never seems to come to an end at all";
const name = (page: Page) => page.locator(".song-name > .button"), panel = (page: Page) => page.getByRole("dialog", { name: "Your songs" });
const row = (page: Page, name: string) => panel(page).getByRole("button", { name });
const focused = (page: Page, text: string) => page.waitForFunction((text) => { const at = document.activeElement; return ((at as HTMLInputElement).value ?? "") === text || at!.textContent === text; }, text);
const asked = (page: Page) => pretend(page, (p) => p.heard.filter((m) => m.is === "open_song" || m.is === "new_song").map((m) => [m.is, (m as FromWindow & { name: string }).name]));
/** dawai's answer to the next request. */
const refuses = (page: Page, no: { wrong: string; field?: string }) => page.evaluate((no) => { (window as unknown as { pretend: { refusal: unknown } }).pretend.refusal = no; }, no);

test("by keyboard alone: a new song, and the first one again", async () => {
  const { page, faults } = await open();
  const first = await name(page).textContent();
  await page.keyboard.press("Control+o");
  await focused(page, "Night bus");
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Control+o");
  await panel(page).waitFor({ state: "detached" });
  await page.keyboard.press("Control+o");
  await focused(page, "Night bus");
  await page.keyboard.press("ArrowDown");
  await focused(page, "Rain 2");
  await panel(page).getByRole("button", { name: "New song" }).focus();
  await page.keyboard.press("Enter");
  await focused(page, "New song");
  await page.keyboard.type("Slow river"); // it was selected
  await page.keyboard.press("Enter");
  await says(page, `You opened “Slow river”. “${first}” is saved.`);
  await panel(page).waitFor({ state: "detached" });
  await focused(page, "Slow river");
  await page.keyboard.press("Enter");
  await focused(page, "Night bus");
  for (let i = 0; i < 3 && (await page.evaluate(() => document.activeElement!.textContent)) !== first; i++) await page.keyboard.press("ArrowDown");
  await focused(page, first!);
  await page.keyboard.press("Enter");
  await says(page, `You opened “${first}”. “Slow river” is saved.`);
  assert.deepEqual(await asked(page), [["new_song", "Slow river"], ["open_song", first]]);
  assert.equal(await page.locator(".notice button", { hasText: "Open Slow river" }).count(), 0, "they chose it themselves");
  assert.deepEqual(faults, []);
});

test("a name that's taken, and a song that can't be opened: why is said where it was pressed, and nothing changes", async () => {
  const { page } = await open(), was = await name(page).textContent();
  await name(page).click();
  await panel(page).getByRole("button", { name: "New song" }).click();
  const field = panel(page).getByRole("textbox", { name: "Name of the new song" });
  await field.fill("rain 2");
  await panel(page).getByRole("button", { name: "Create" }).click();
  await panel(page).getByText("There’s already a song called “rain 2”.").waitFor();
  assert.equal(await field.getAttribute("aria-invalid"), "true");
  assert.deepEqual(await problems(page), []);
  await field.focus();
  await page.keyboard.press("Escape");
  await focused(page, "Night bus");
  await refuses(page, { wrong: "“First song” can't be saved, so it stays open: the disk is full" });
  await row(page, "Rain 2").click();
  const why = panel(page).getByText("“First song” can’t be saved, so it stays open: the disk is full.");
  await why.waitFor();
  assert.ok(await why.evaluate((e) => e.parentElement!.textContent!.startsWith("Rain 2")), "under the one that was pressed");
  assert.equal(await name(page).textContent(), was);
  assert.equal(await page.locator(".notice").count(), 0);
  await page.keyboard.press("Escape");
  await panel(page).waitFor({ state: "detached" });
});

test("while music plays the panel says it stops, and who comes along; then it has stopped", async () => {
  const { page } = await open();
  assert.equal(await page.getByText("The music stops when another song opens.").count(), 0);
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true }; p.say({ is: "playback", playback: p.playback }); });
  await name(page).click();
  await panel(page).getByText("The music stops when another song opens.").waitFor();
  await panel(page).getByText(/ come along\.| comes along\./).waitFor();
  await row(page, "Rain 2").click();
  await says(page, "You opened “Rain 2”.");
  await page.getByRole("button", { name: /^Play/ }).first().waitFor();
});

test("somebody else opens one: a way back, and what was wrong with it stays, once", async () => {
  const { page } = await open(), was = await name(page).textContent();
  await pretend(page, (p) => p.opens("Rain 2", "Moss", ["The last change in it was damaged, so it's left out"]));
  await says(page, `Moss opened “Rain 2”. The last change in it was damaged, so it’s left out. “${was}” is saved.`);
  await pretend(page, (p) => p.cut());
  await frames(page, 10);
  assert.equal(await page.locator(".notice").count(), 1);
  await page.locator(".notice").getByRole("button", { name: `Open ${was}` }).click();
  await says(page, `You opened “${was}”. “Rain 2” is saved.`);
});

test("a slow one says so, and closed meanwhile, a notice says why it didn't open", async () => {
  const { page } = await open();
  await name(page).click();
  await pretend(page, (p) => { p.deaf = true; });
  await row(page, "Rain 2").click();
  await panel(page).getByText("Opening…").waitFor();
  assert.equal(await row(page, "Night bus").getAttribute("aria-disabled"), "true");
  await page.keyboard.press("Escape");
  await panel(page).waitFor({ state: "detached" });
  await pretend(page, (p) => { p.deaf = false; p.cut(); });
  await says(page, "“Rain 2” wasn’t opened. The connection to dawai broke, so that may not have happened.");
});

test("the bar fits with the longest name, and with a solo the panel still opens", async () => {
  const { page } = await open();
  await pretend(page, (p) => p.opens("x"));
  await page.evaluate((LONG) => (window as unknown as { pretend: { opens(n: string): void } }).pretend.opens(LONG), LONG);
  await page.waitForFunction((LONG) => document.title === LONG, LONG);
  for (const width of [1440, 1319, 1080]) {
    await page.setViewportSize({ width, height: 700 });
    await settled(page);
    assert.ok(await page.locator(".topbar").evaluate((e) => e.scrollWidth <= e.clientWidth), `at ${width}`);
    assert.ok((await name(page).boundingBox())!.width <= 160, `at ${width}`);
    assert.deepEqual(await problems(page), [], `at ${width}`);
  }
});

test("a copy: asked for on the open song’s row, under a free name, and the notice says what it’s a copy of", async () => {
  const { page, faults } = await open(), was = (await name(page).textContent())!;
  const copy = panel(page).getByRole("button", { name: `Make a copy of ${was}` });
  const field = panel(page).getByRole("textbox", { name: "Name of the copy" });
  await name(page).click();
  await copy.click();
  await focused(page, `${was} copy`); // it's selected
  await panel(page).getByText(`This opens the copy. “${was}” stays as it is.`).waitFor();
  assert.deepEqual(await problems(page), []);
  await field.focus(); // the check above left the keyboard elsewhere
  await page.keyboard.press("Escape");
  await focused(page, "Make a copy"); // back on the row's button
  await page.keyboard.press("Enter");
  await field.fill("Rain 2");
  await page.keyboard.press("Enter");
  await panel(page).getByText("There’s already a song called “Rain 2”.").waitFor();
  assert.equal(await field.getAttribute("aria-invalid"), "true");
  assert.equal(await name(page).textContent(), was);
  await field.fill("Try");
  await panel(page).getByRole("button", { name: "Make a copy" }).click();
  await says(page, `You’re in “Try”, a copy of “${was}”, which is saved.`);
  await focused(page, "Try");
  assert.deepEqual((await asked(page)).length, 0, "nothing was opened or made");
  assert.deepEqual(await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "copy_song" ? [m.name] : []))), ["Rain 2", "Try"]);
  assert.deepEqual(faults, []);
});

test("a long name ends in … beside “Make a copy”, which is off while the song can’t be saved", async () => {
  const { page } = await open();
  await page.setViewportSize({ width: 1080, height: 720 });
  await pretend(page, (p) => p.opens("x"));
  await page.evaluate((LONG) => (window as unknown as { pretend: { opens(n: string): void } }).pretend.opens(LONG), LONG);
  await page.waitForFunction((LONG) => document.title === LONG, LONG);
  await name(page).click();
  const copy = panel(page).getByRole("button", { name: `Make a copy of ${LONG}` });
  await copy.waitFor();
  assert.ok((await copy.boundingBox())!.height >= 24);
  assert.ok(await copy.evaluate((e) => e.getBoundingClientRect().right <= e.closest(".songs-panel")!.getBoundingClientRect().right + 8 && e.scrollWidth <= e.clientWidth));
  assert.deepEqual(await problems(page), []);
});

test("while the song can’t be saved, “Make a copy” is off", async () => {
  const { page } = await open();
  await pretend(page, (p) => { p.saving = { saving: "failing", why: "The disk is full." }; p.say({ is: "saving", saving: p.saving }); });
  await name(page).click();
  const copy = panel(page).getByRole("button", { name: /^Make a copy of/ });
  await copy.waitFor();
  assert.equal(await copy.getAttribute("aria-disabled"), "true");
  assert.equal(await copy.getAttribute("title"), "This song can’t be saved now, so it stays open. The disk is full.");
});
