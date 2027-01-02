// Another song from the window: the name in the top bar and its menu, a new one and the folder it's saved in, the last ones,
// what the Mac's menu asks, what's refused, and the notice after it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = (more = "") => gallery.open(`view=Song&pretend${more}`);
const LONG = "The very long name of a song that never seems to come to an end at all";
const name = (page: Page) => page.locator(".song-name > .button"), panel = (page: Page) => page.getByRole("dialog", { name: "Song", exact: true });
const item = (page: Page, name: string) => panel(page).getByRole("button", { name, exact: true });
/** One of the last songs, which the name and its folder say. */
const row = (page: Page, name: string) => panel(page).locator(".recent .one").filter({ has: page.locator(".name", { hasText: new RegExp(`^${name}$`) }) });
const recent = async (page: Page) => { await name(page).click(); await item(page, "Open Recent").click(); await row(page, "Rain 2").waitFor(); };
const focused = (page: Page, text: string) => page.waitForFunction((text) => { const at = document.activeElement; return ((at as HTMLInputElement).value ?? "") === text || at!.textContent === text; }, text);
const asked = (page: Page) => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "open_song" || m.is === "new_song" ? [(({ ask, ...rest }) => rest)(m)] : [])));
/** dawai's answer to the next request. */
const newField = (page: Page) => panel(page).getByRole("textbox", { name: "Name of the new song" });
const refuses = (page: Page, no: { wrong: string; field?: string }) => page.evaluate((no) => { (window as unknown as { pretend: { refusal: unknown } }).pretend.refusal = no; }, no);

test("by keyboard alone: a new song under a free name, and the first one again from Open Recent", async () => {
  const { page, faults } = await open();
  const first = (await name(page).textContent())!;
  await page.keyboard.press("Control+o");
  await focused(page, "New song…");
  await panel(page).getByText("In dawai").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Control+o");
  await panel(page).waitFor({ state: "detached" });
  await page.keyboard.press("Control+n");
  await inField(page, "New song"); // proposed, and selected
  await panel(page).locator(".save-in", { hasText: "dawai" }).waitFor();
  assert.deepEqual(await problems(page), []);
  await newField(page).focus(); // the check above left the keyboard elsewhere
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Slow river");
  await page.keyboard.press("Enter");
  await says(page, `You opened “Slow river”. “${first}” is saved.`);
  await panel(page).waitFor({ state: "detached" });
  await onName(page, "Slow river");
  await page.keyboard.press("Enter");
  await focused(page, "New song…");
  await item(page, "Open Recent").focus();
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction(() => document.activeElement!.querySelector(".name")?.textContent === "Night bus");
  await row(page, first).focus();
  await page.keyboard.press("Enter");
  await says(page, `You opened “${first}”. “Slow river” is saved.`);
  const number = await page.evaluate((first) => (window as unknown as Its).pretend.songNumber(first), first);
  assert.deepEqual(await asked(page), [{ is: "new_song", name: "Slow river" }, { is: "open_song", song: number }]);
  assert.equal(await page.locator(".notice button", { hasText: "Open Slow river" }).count(), 0, "they chose it themselves");
  assert.deepEqual(faults, []);
});

test("Save in: a chosen folder, with its own free name, and a typed name is never replaced", async () => {
  const { page, faults } = await open("&mac");
  await pretend(page, (p) => { p.albums.set("New song", "Night album"); p.others.push("New song"); p.chooses.folder = { name: "Night album" }; });
  await page.keyboard.press("Control+n");
  await inField(page, "New song"); // it's in another folder
  await item(page, "Choose…").click();
  await panel(page).locator(".save-in", { hasText: "Night album" }).waitFor();
  await page.waitForFunction(() => document.querySelector<HTMLInputElement>(".song-form input")!.value === "New song 2");
  await pretend(page, (p) => { p.chooses.folder = { name: "Demos" }; });
  await newField(page).fill("Dusk");
  await item(page, "Choose…").click();
  await panel(page).locator(".save-in", { hasText: "Demos" }).waitFor();
  await answered(page);
  assert.equal(await newField(page).inputValue(), "Dusk");
  await pretend(page, (p) => { p.chooses.folder = { wrong: "That folder is a song", fix: "Choose the folder it’s in" }; });
  await item(page, "Choose…").click();
  await panel(page).getByText("That folder is a song. Choose the folder it’s in.").waitFor();
  assert.deepEqual(await problems(page), []);
  await newField(page).press("Enter");
  await says(page, "You opened “Dusk”.");
  assert.deepEqual(await asked(page), [{ is: "new_song", name: "Dusk", at: { save_in: 3 } }]);
  assert.deepEqual(faults, []);
});

test("Enter is enough, also before the free name has come", async () => {
  const { page } = await open();
  await name(page).click();
  await pretend(page, (p) => { p.holding = true; });
  await item(page, "New song…").click();
  await newField(page).press("Enter");
  await frames(page);
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await says(page, "You opened “New song”.");
  assert.deepEqual(await asked(page), [{ is: "new_song", name: "New song" }]);
});

test("the Mac’s dialog opens a song, and one that can’t be found can be found again", async () => {
  const { page, faults } = await open("&mac");
  await pretend(page, (p) => { p.missing.add("Rain 2"); p.albums.set("Rain 2", "Night album"); });
  await recent(page);
  await row(page, "Rain 2").click();
  await panel(page).getByText("Can’t be found").waitFor();
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => { p.chooses.song = { wrong: "That folder isn’t a song", fix: "Choose one that ends in .dawai" }; });
  await item(page, "Find it…").click();
  await panel(page).getByText("That folder isn’t a song. Choose one that ends in .dawai.").waitFor();
  await pretend(page, (p) => { p.chooses.song = { name: "Rain 2", in: "Old disk" }; });
  await item(page, "Find it…").click();
  await says(page, "You opened “Rain 2”.");
  const number = await pretend(page, (p) => p.songNumber("Rain 2"));
  assert.deepEqual((await asked(page)).at(-1), { is: "open_song", song: number, instead: number });
  await pretend(page, (p) => { p.chooses.song = { name: "Night bus" }; });
  await page.keyboard.press("Control+o");
  await says(page, "You opened “Night bus”.");
  await name(page).click();
  await item(page, "Open…").waitFor();
  assert.deepEqual(faults, []);
});

test("the Mac’s menu: Open Recent has the others with their folders, and Export… shows Export", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.albums.set("Rain 2", "Night album"); });
  const list = await page.waitForFunction(() => window.dawaiRecent?.()).then((got) => got.jsonValue()) as { name: string; song: number; in: string }[];
  assert.deepEqual(list.map((s) => [s.name, s.in]), [["Night bus", "dawai"], ["Rain 2", "Night album"]]);
  const ask = (what: string, detail?: unknown) => page.evaluate(([what, detail]) => !window.dispatchEvent(new CustomEvent(what as string, { cancelable: true, detail })), [what, detail]);
  await pretend(page, (p) => { p.missing.add("Night bus"); });
  assert.equal(await ask("dawai-recent", list[0]), true);
  await panel(page).getByText("Can’t be found").waitFor();
  await pretend(page, (p) => { p.missing.delete("Night bus"); });
  assert.equal(await ask("dawai-recent", list[1]), true);
  await says(page, "You opened “Rain 2”.");
  // A list from before dawai was started anew: the number is another song's now.
  assert.equal(await ask("dawai-recent", { ...list[0]!, song: 99 }), true);
  await says(page, "You opened “Night bus”.");
  await page.waitForFunction(() => window.dawaiRecent);
  assert.equal(await ask("dawai-export"), true);
  await page.getByRole("dialog", { name: "Loudness" }).waitFor(); // Export is in it
  assert.deepEqual(faults, []);
});

test("a name that's taken, and a song that can't be opened: why is said where it was pressed, and nothing changes", async () => {
  const { page } = await open(), was = await name(page).textContent();
  await name(page).click();
  await item(page, "New song…").click();
  const field = newField(page);
  await field.fill("rain 2");
  await panel(page).getByRole("button", { name: "Create" }).click();
  await panel(page).getByText("There’s already a song called “rain 2”.").waitFor();
  assert.equal(await field.getAttribute("aria-invalid"), "true");
  assert.deepEqual(await problems(page), []);
  await field.focus();
  await page.keyboard.press("Escape");
  await focused(page, "New song…");
  await item(page, "Open Recent").click();
  await row(page, "Rain 2").waitFor(); // the list has been answered, so the refusal is for what comes next
  await refuses(page, { wrong: "“First song” can't be saved, so it stays open: the disk is full" });
  await row(page, "Rain 2").click();
  const why = panel(page).getByText("“First song” can’t be saved, so it stays open: the disk is full.");
  await why.waitFor();
  assert.ok(await why.evaluate((e) => e.parentElement!.textContent!.startsWith("Rain 2")), "under the one that was pressed");
  assert.equal(await name(page).textContent(), was);
  assert.equal(await page.locator(".notice").count(), 0);
  await page.keyboard.press("Escape"); // the list
  await focused(page, "Open Recent");
  await page.keyboard.press("Escape");
  await panel(page).waitFor({ state: "detached" });
});

test("while music plays the panel says it stops, and who comes along; then it has stopped", async () => {
  const { page } = await open();
  assert.equal(await page.getByText("Opening another song stops playback.").count(), 0);
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true }; p.say({ is: "playback", playback: p.playback }); });
  await recent(page);
  await panel(page).getByText("Opening another song stops playback.").waitFor();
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
  await recent(page);
  await pretend(page, (p) => { p.deaf = true; });
  await row(page, "Rain 2").click();
  await panel(page).getByText("Opening…").waitFor();
  assert.equal(await row(page, "Night bus").getAttribute("aria-disabled"), "true");
  await page.keyboard.press("Escape");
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

test("a copy: asked for in the menu, under a free name, and the notice says what it’s a copy of", async () => {
  const { page, faults } = await open(), was = (await name(page).textContent())!;
  const field = panel(page).getByRole("textbox", { name: "Name of the copy" });
  await name(page).click();
  await item(page, "Make a copy…").click();
  await inField(page, `${was} copy`);
  await panel(page).getByText(`This opens the copy. “${was}” stays as it is.`).waitFor();
  assert.deepEqual(await problems(page), []);
  await field.focus(); // the check above left the keyboard elsewhere
  await page.keyboard.press("Escape");
  await focused(page, "Make a copy…"); // back on the item
  await page.keyboard.press("Enter");
  await field.fill("Rain 2");
  await page.keyboard.press("Enter");
  await panel(page).getByText("There’s already a song called “Rain 2”.").waitFor();
  assert.equal(await field.getAttribute("aria-invalid"), "true");
  assert.equal(await name(page).textContent(), was);
  await field.fill("Try");
  await item(page, "Make a copy").click();
  await says(page, `You’re in “Try”, a copy of “${was}”, which is saved.`);
  await onName(page, "Try");
  assert.deepEqual((await asked(page)).length, 0, "nothing was opened or made");
  assert.deepEqual(await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "copy_song" ? [m.name] : []))), ["Rain 2", "Try"]);
  assert.deepEqual(faults, []);
});

test("a long name and a long folder end in … in the menu, and “Make a copy…” is off while the song can’t be saved", async () => {
  const { page } = await open();
  await page.setViewportSize({ width: 1080, height: 720 });
  await pretend(page, (p) => p.opens("x"));
  await page.evaluate((LONG) => { const p = (window as unknown as Its).pretend; p.albums.set(LONG, LONG); p.opens(LONG); }, LONG);
  await page.waitForFunction((LONG) => document.title === LONG, LONG);
  await pretend(page, (p) => { p.saving = { saving: "failing", why: "The disk is full." }; p.say({ is: "saving", saving: p.saving }); });
  await name(page).click();
  const copy = item(page, "Make a copy…");
  await copy.waitFor();
  assert.equal(await copy.getAttribute("aria-disabled"), "true");
  assert.equal(await copy.getAttribute("data-hint"), "This song can’t be saved now, so it stays open. The disk is full.");
  assert.ok(await panel(page).evaluate((e) => e.scrollWidth <= e.clientWidth), "nothing sticks out of it");
  assert.deepEqual(await problems(page), []);
});

const newName = (page: Page) => panel(page).getByRole("textbox", { name: "Name of this song" });
/** The keyboard is in the field, on this. The top bar's button can say the same, so the field is asked for. */
const inField = (page: Page, text: string) => page.waitForFunction((text) => { const at = document.activeElement as HTMLInputElement; return at.tagName === "INPUT" && at.value === text && at.selectionStart === 0 && at.selectionEnd === text.length; }, text);
const onName = (page: Page, text: string) => page.waitForFunction((text) => !!document.activeElement?.matches(".song-name > .button") && document.activeElement.textContent === text, text);
/** What's been asked of the song's name. */
const renames = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "edit" ? m.steps.flatMap((s) => ("set" in s && s.set === "song" && s.field === "name" ? [s.now] : [])) : [])));

test("a new name: asked for under “Rename…”, refused where it’s typed, then in the bar, with Undo", async () => {
  const { page, faults } = await open(), was = (await name(page).textContent())!;
  await name(page).click();
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await inField(page, was);
  assert.equal(await panel(page).getByText(/stops playback/).count(), 0);
  assert.deepEqual(await problems(page), []);
  await newName(page).focus(); // the check above left the keyboard elsewhere
  await page.keyboard.press("Escape");
  await focused(page, "Rename…");
  await page.keyboard.press("Enter");
  await inField(page, was);
  await page.keyboard.type("rain 2");
  await page.keyboard.press("Enter");
  await panel(page).getByText("There’s already a song called “rain 2” in this folder.", { exact: true }).waitFor();
  assert.equal(await newName(page).getAttribute("aria-invalid"), "true");
  assert.deepEqual(await problems(page), []);
  await newName(page).fill("");
  await panel(page).getByRole("button", { name: "Rename", exact: true }).click();
  await panel(page).getByText("Give it a name.", { exact: true }).waitFor();
  assert.equal(await name(page).textContent(), was);
  await newName(page).fill("Dusk");
  await newName(page).press("Enter");
  await panel(page).waitFor({ state: "detached" });
  await onName(page, "Dusk");
  assert.equal(await page.locator(".notice").count(), 0);
  await page.keyboard.press("Control+z");
  await onName(page, was);
  assert.deepEqual(await renames(page), ["rain 2", "", "Dusk"]);
  assert.deepEqual(faults, []);
});

test("the same name asks for nothing, and other capitals are a new name", async () => {
  const { page } = await open(), was = (await name(page).textContent())!;
  await name(page).click();
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await inField(page, was);
  await page.keyboard.press("Enter");
  await panel(page).waitFor({ state: "detached" });
  await onName(page, was);
  await page.keyboard.press("Enter");
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await newName(page).fill(was.toUpperCase());
  await newName(page).press("Enter");
  await onName(page, was.toUpperCase());
  assert.deepEqual(await renames(page), [was.toUpperCase()]);
});

test("“Rename…” in the Mac’s menu opens the form, and “Rename” rests while the song can’t be saved", async () => {
  const { page } = await open(), was = (await name(page).textContent())!;
  const menu = () => page.evaluate(() => !window.dispatchEvent(new Event("dawai-rename", { cancelable: true })));
  assert.equal(await menu(), true);
  await inField(page, was);
  await page.keyboard.press("Escape");
  await item(page, "New song…").click(); // from another form too
  await inField(page, "New song");
  assert.equal(await menu(), true);
  await inField(page, was);
  await pretend(page, (p) => { p.saving = { saving: "failing", why: "The disk is full." }; p.say({ is: "saving", saving: p.saving }); });
  const rename = panel(page).getByRole("button", { name: "Rename", exact: true });
  await page.waitForFunction(() => document.querySelector(".songs-panel .buttons button")!.getAttribute("aria-disabled") === "true");
  assert.equal(await rename.getAttribute("data-hint"), "This song can’t be saved now. The disk is full.");
  await newName(page).fill("Dusk");
  await newName(page).press("Enter");
  assert.deepEqual(await renames(page), []);
});

const newName = (page: Page) => panel(page).getByRole("textbox", { name: "Name of this song" });
/** The keyboard is in the field, on this. The top bar's button can say the same, so the field is asked for. */
const inField = (page: Page, text: string) => page.waitForFunction((text) => { const at = document.activeElement as HTMLInputElement; return at.tagName === "INPUT" && at.value === text && at.selectionStart === 0 && at.selectionEnd === text.length; }, text);
const onName = (page: Page, text: string) => page.waitForFunction((text) => !!document.activeElement?.matches(".song-name > .button") && document.activeElement.textContent === text, text);
/** What's been asked of the song's name. */
const renames = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "edit" ? m.steps.flatMap((s) => ("set" in s && s.set === "song" && s.field === "name" ? [s.now] : [])) : [])));

test("a new name: asked for under “Rename…”, refused where it’s typed, then in the bar, with Undo", async () => {
  const { page, faults } = await open(), was = (await name(page).textContent())!;
  await name(page).click();
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await inField(page, was);
  assert.equal(await panel(page).getByText(/stops playback/).count(), 0);
  assert.deepEqual(await problems(page), []);
  await newName(page).focus(); // the check above left the keyboard elsewhere
  await page.keyboard.press("Escape");
  await focused(page, "Rename…");
  await page.keyboard.press("Enter");
  await inField(page, was);
  await page.keyboard.type("rain 2");
  await page.keyboard.press("Enter");
  await panel(page).getByText("There’s already a song called “rain 2” in this folder.", { exact: true }).waitFor();
  assert.equal(await newName(page).getAttribute("aria-invalid"), "true");
  assert.deepEqual(await problems(page), []);
  await newName(page).fill("");
  await panel(page).getByRole("button", { name: "Rename", exact: true }).click();
  await panel(page).getByText("Give it a name.", { exact: true }).waitFor();
  assert.equal(await name(page).textContent(), was);
  await newName(page).fill("Dusk");
  await newName(page).press("Enter");
  await panel(page).waitFor({ state: "detached" });
  await onName(page, "Dusk");
  assert.equal(await page.locator(".notice").count(), 0);
  await page.keyboard.press("Control+z");
  await onName(page, was);
  assert.deepEqual(await renames(page), ["rain 2", "", "Dusk"]);
  assert.deepEqual(faults, []);
});

test("the same name asks for nothing, and other capitals are a new name", async () => {
  const { page } = await open(), was = (await name(page).textContent())!;
  await name(page).click();
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await inField(page, was);
  await page.keyboard.press("Enter");
  await panel(page).waitFor({ state: "detached" });
  await onName(page, was);
  await page.keyboard.press("Enter");
  await panel(page).getByRole("button", { name: "Rename…" }).click();
  await newName(page).fill(was.toUpperCase());
  await newName(page).press("Enter");
  await onName(page, was.toUpperCase());
  assert.deepEqual(await renames(page), [was.toUpperCase()]);
});

test("“Rename…” in the Mac’s menu opens the form, and “Rename” rests while the song can’t be saved", async () => {
  const { page } = await open(), was = (await name(page).textContent())!;
  const menu = () => page.evaluate(() => !window.dispatchEvent(new Event("dawai-rename", { cancelable: true })));
  assert.equal(await menu(), true);
  await inField(page, was);
  await page.keyboard.press("Escape");
  await panel(page).getByRole("button", { name: "New song" }).click(); // from another form too
  await focused(page, "New song");
  assert.equal(await menu(), true);
  await inField(page, was);
  await pretend(page, (p) => { p.saving = { saving: "failing", why: "The disk is full." }; p.say({ is: "saving", saving: p.saving }); });
  const rename = panel(page).getByRole("button", { name: "Rename", exact: true });
  await page.waitForFunction(() => document.querySelector(".songs-panel .buttons button")!.getAttribute("aria-disabled") === "true");
  assert.equal(await rename.getAttribute("data-hint"), "This song can’t be saved now. The disk is full.");
  await newName(page).fill("Dusk");
  await newName(page).press("Enter");
  assert.deepEqual(await renames(page), []);
});
