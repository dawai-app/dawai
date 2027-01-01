// The browser, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { fold, frames, half, heading, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const inTheField = (page: Page) => page.waitForFunction(() => document.activeElement?.matches(".sounds input"));
const open = (view = "Song", more = "") => gallery.open(`view=${view}&pretend=${more}`);
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
/** A row's buttons stand on it once it has the keyboard. */
const onto = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) }).focus();
const goes = (page: Page) => panel(page).locator(".goes").innerText();
const tracks = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((t) => (t.kind === "track" ? [t.name] : [])));
const added = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).filter((s) => "do" in s && s.do === "add_sound"));
const field = (page: Page) => panel(page).getByRole("searchbox", { name: "Search everything" });
const names = (page: Page) => panel(page).locator(".what .name").allInnerTexts();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "find" ? [m.for] : [])));
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
/** A track with nothing on it, which an agent makes, and it's chosen. */
const empty = async (page: Page) => {
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Track 3", colour: 3, order: 9 } }));
  await page.locator(".track-name, .names button").filter({ hasText: "Track 3" }).click();
};

test("Add says where a sound goes: on the chosen track that has none, else on a new one", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const list = panel(page).getByRole("list", { name: "Devices" });
  assert.equal(await goes(page), "Use puts it on Bass. Add makes a new track.");
  assert.equal(await list.getByRole("button", { name: /^Add /, includeHidden: true }).count(), 20);
  // In Song the bass is chosen from the start, so effects say where they would go.
  assert.equal(await list.locator(".day .where").innerText(), "At the end of Bass");
  await clean(page);
  await empty(page);
  assert.equal(await goes(page), "Adds to Track 3");
  await clean(page);
  await onto(page, "Saw");
  await list.getByRole("button", { name: "Add Saw" }).click();
  await answered(page);
  await page.locator(".notice", { hasText: "Track 3 now plays Saw." }).waitFor();
  assert.equal((await added(page)).length, 1);
  assert.ok("to" in (await added(page))[0]!);
  assert.equal(await goes(page), "Use puts it on Track 3. Add makes a new track.", "it has one now");
  // The person's last word is dawai's: its reason stands under the row.
  await pretend(page, (p) => { p.refusal = { wrong: "Track 3 has a sound already", fix: "Add a new track instead", why: "in_the_way" }; });
  await onto(page, "Kick");
  await list.getByRole("button", { name: "Add Kick" }).click();
  await answered(page);
  assert.match(await panel(page).getByRole("alert").innerText(), /Track 3 has a sound already\. Add a new track instead\. Nothing was added\./);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("the open song shows ten of its sounds, then all, in the order they came in", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...Array.from({ length: 200 }, (_, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name: `Rain on a tin roof, take ${i + 1}, recorded from the kitchen window`, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 2 } }))));
  await page.keyboard.press("/");
  await half(page, "Files").click();
  const names = panel(page).locator(".what .name");
  assert.equal(await names.count(), 10);
  assert.match(await heading(page, "Sounds").innerText(), /^Sounds\s+Now$/);
  await panel(page).getByRole("button", { name: "Show 190 more" }).focus();
  await page.keyboard.press("Enter");
  assert.equal(await names.count(), 200);
  assert.match(await names.nth(0).innerText(), /take 1,/);
  assert.match(await names.nth(199).innerText(), /take 200,/);
  assert.match(await page.evaluate(() => (document.activeElement as HTMLElement).innerText), /take 11,/, "the keyboard goes to the first of the new ones");
  await clean(page);
  const sideways = await panel(page).locator(".scrolls").evaluate((e) => e.scrollWidth - e.clientWidth);
  assert.equal(sideways, 0, "a long name is cut, not the panel widened");
  await panel(page).locator("[data-item]").last().scrollIntoViewIfNeeded();
  assert.ok(await panel(page).locator(".goes").isVisible());
  assert.deepEqual(faults, []);
});

test("every heading folds and says how many it holds, Right opens it, Left folds it, and that's remembered", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const head = (name: string) => heading(page, name);
  assert.equal(await head("Instruments").getAttribute("aria-expanded"), "true");
  await head("Instruments").focus();
  await page.keyboard.press("ArrowLeft");
  assert.match(await head("Instruments").innerText(), /^Instruments\s+8$/);
  await page.keyboard.press("ArrowLeft");
  assert.equal(await head("Instruments").getAttribute("aria-expanded"), "false", "Left again leaves it");
  await page.keyboard.press("ArrowDown");
  assert.match(await page.evaluate(() => (document.activeElement as HTMLElement).innerText), /^Effects/);
  await page.keyboard.press("Enter");
  assert.match(await head("Effects").innerText(), /^Effects\s+12$/);
  await page.keyboard.press("ArrowRight");
  assert.equal(await head("Effects").getAttribute("aria-expanded"), "true");
  await clean(page);
  await half(page, "Files").click();
  assert.equal(await head("Sounds").count(), 1);
  assert.equal(await panel(page).getByText("No samples in this song yet.").count(), 1);
  await fold(page, "Sounds");
  assert.match(await head("Sounds").innerText(), /^Sounds\s+0$/);
  await clean(page);
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  assert.equal(await half(page, "Files").getAttribute("aria-checked"), "true");
  assert.equal(await head("Sounds").getAttribute("aria-expanded"), "false");
  await page.reload();
  await page.locator("main").waitFor();
  if (!(await page.locator(".sounds").count())) await page.getByRole("button", { name: "Browser", exact: true }).click();
  assert.equal(await half(page, "Files").getAttribute("aria-checked"), "true", "also in a window opened later");
  await half(page, "Devices").click();
  assert.equal(await head("Instruments").getAttribute("aria-expanded"), "false");
  // A search looks in what's folded too, and the halves give way until it's cleared.
  await field(page).fill("saw");
  await answered(page);
  assert.deepEqual(await names(page), ["Saw"]);
  assert.equal(await panel(page).getByRole("radiogroup", { name: "Show" }).count(), 0);
  await field(page).fill("");
  await half(page, "Devices").waitFor();
  assert.deepEqual(faults, []);
});

test("with no tracks, Search sounds opens the list, and it can all be done and undone from the keyboard", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ remove: t.id }] : []))));
  const find = page.getByRole("button", { name: "Search sounds" });
  await find.focus();
  await page.keyboard.press("Enter");
  const focused = () => page.evaluate(() => (document.activeElement as HTMLElement).innerText.replace(/\s+/g, " "));
  await inTheField(page);
  await page.keyboard.press("ArrowDown");
  assert.match(await focused(), /^Instruments/);
  await page.keyboard.press("ArrowDown");
  assert.match(await focused(), /^Saw/);
  assert.equal(await goes(page), "Add makes a new track.");
  await clean(page);
  await page.keyboard.press("Escape");
  assert.match(await focused(), /Search sounds/, "back where it was");
  await page.keyboard.press("/");
  await inTheField(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: "Added the track Tone." }).waitFor();
  assert.deepEqual(await tracks(page), ["Master", "Tone"]);
  assert.equal(await page.evaluate(() => document.activeElement!.getAttribute("aria-label")), "Add Tone", "the keyboard stays on the row");
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await tracks(page), ["Master"]);
  assert.deepEqual(faults, []);
});

test("an effect goes last on the chosen track, its box is chosen, and with no track it's off", async () => {
  const { page, faults } = await open("Sound");
  await page.keyboard.press("/");
  const list = panel(page).getByRole("list", { name: "Devices" }), where = list.locator(".day .where"), add = list.getByRole("button", { name: "Add Echo", includeHidden: true });
  assert.equal(await where.innerText(), "At the end of Bass");
  await onto(page, "Echo");
  await add.focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: "Added Echo to Bass." }).waitFor();
  const [step] = await added(page);
  assert.ok(step && "to" in step && "sound" in step && step.sound === "echo");
  assert.equal(await page.locator(".graph-main .patch .node [aria-pressed=true]").filter({ hasText: "Echo" }).count(), 1, "the new box is chosen");
  assert.equal(await page.evaluate(() => (document.activeElement as HTMLElement).getAttribute("aria-label")), "Add Echo", "the keyboard stays");
  await clean(page);
  // The chosen track goes, and the one after it is shown. With no track left, there's nowhere for it.
  const remove = (only = "") => page.evaluate((only) => { const p = (window as unknown as Its).pretend; p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && (!only || t.name === only) ? [{ remove: t.id }] : []))); }, only);
  await remove("Bass");
  await where.filter({ hasText: "At the end of Chords" }).waitFor();
  await remove();
  await where.filter({ hasText: "Select a track first." }).waitFor();
  assert.equal(await add.getAttribute("aria-disabled"), "true");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a track with no sound has a Search sounds button in its Sound tab", async () => {
  const { page, faults } = await open("Clips");
  await empty(page);
  await page.getByText("Sound", { exact: true }).last().click(); // the editor's tab, below the view of that name
  await clean(page);
  await page.locator(".no-sound").getByRole("button", { name: "Search sounds" }).click();
  await inTheField(page);
  assert.equal(await goes(page), "Adds to Track 3");
  assert.deepEqual(faults, []);
});

test("what's searched for is what dawai found that can be added here, under its headings", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...Array.from({ length: 50 }, (_, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name: `Rain on a tin roof, take ${i + 1}, recorded from the kitchen window`, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 2 } }))));
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  assert.deepEqual(await asked(page), [], "nothing is asked while nothing is typed");
  // The stand-in finds by name only, and everything that has it, so Level and Sampler come back too. They can't be added here.
  for (const gone of ["evel", "ampler"]) {
    await field(page).fill(gone);
    await answered(page);
    await panel(page).getByText(`Nothing here fits “${gone}”.`).waitFor();
  }
  await field(page).fill("ilt");
  await answered(page);
  assert.deepEqual(await names(page), ["Filter"]);
  const results = panel(page).getByRole("list", { name: "Results" });
  assert.deepEqual(await results.locator(".day").allInnerTexts(), ["Effects"]);
  assert.match(await results.locator("li", { hasText: "Filter" }).innerText(), /Effect · Darker or thinner/);
  assert.equal(await panel(page).locator(".effects-go").innerText(), "Effects go at the end of Bass");
  await clean(page);
  await field(page).fill("rain");
  await answered(page);
  assert.equal((await names(page)).length, 50);
  assert.equal(await panel(page).locator(".scrolls, .sounds").first().evaluate((e) => e.scrollWidth - e.clientWidth), 0);
  await clean(page);
  await field(page).fill("zither");
  await answered(page);
  await panel(page).getByText("Nothing here fits “zither”.").waitFor();
  // dawai's refusal stands under the field.
  await pretend(page, (p) => { p.refusal = { wrong: "A search can't be longer than 200 characters", fix: "Use a few words" }; });
  await field(page).fill("x".repeat(201));
  await answered(page);
  await panel(page).getByText("A search can’t be longer than 200 characters. Use a few words.").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("one or two letters find the sounds whose names begin with them, without asking dawai", async () => {
  const { page, faults } = await open();
  await page.keyboard.press("/");
  await inTheField(page);
  const finds = async (text: string, found: string[]) => {
    await field(page).fill(text);
    await answered(page);
    assert.deepEqual(await names(page), found, text);
  };
  await finds("s", ["Saw", "Stutter"]);
  await finds("sa", ["Saw"]);
  await finds("N", ["Metal noise", "Noise"]); // any word of a name, and capitals are all one
  await finds("ec", ["Echo"]);
  await finds("zz", []);
  await panel(page).getByText("Nothing here fits “zz”.").waitFor();
  await clean(page);
  assert.deepEqual(await asked(page), []);
  await finds("saw", ["Saw"]);
  assert.deepEqual(await asked(page), ["saw"]);
  await finds("ph", ["Phaser"]);
  assert.deepEqual(faults, []);
});

test("a sound made of several nodes stands after the plain ones, and is found and added like them", async () => {
  const { page, faults } = await open();
  await page.keyboard.press("/");
  await inTheField(page);
  assert.deepEqual((await names(page)).slice(6, 9), ["Noise", "Clap", "Filter"]);
  await page.keyboard.type("clap");
  await answered(page);
  assert.deepEqual(await names(page), ["Clap"]);
  assert.match(await panel(page).locator("li", { hasText: "Clap" }).innerText(), /Drum · Three hands, one room/);
  await clean(page);
  await onto(page, "Clap");
  await panel(page).getByRole("button", { name: "Add Clap" }).click();
  await answered(page);
  await page.locator(".notice", { hasText: "Added the track Clap." }).waitFor();
  const [step] = await added(page);
  assert.ok(step && "sound" in step && step.sound === "clap");
  assert.deepEqual(faults, []);
});

test("search, add and undo from the keyboard alone, and Escape empties the field before it leaves", async () => {
  const { page, faults } = await open();
  const focused = () => page.evaluate(() => { const at = document.activeElement as HTMLElement; return at instanceof HTMLInputElement ? at.value : at.innerText; });
  await page.keyboard.press("/");
  await inTheField(page);
  await page.keyboard.type("filter");
  await answered(page);
  await page.keyboard.press("Enter");
  assert.equal((await added(page)).length, 0, "Enter in the field adds nothing");
  await page.keyboard.press("ArrowDown");
  assert.match(await focused(), /^Filter/);
  await page.keyboard.press("ArrowUp");
  assert.equal(await focused(), "filter");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: "Added Filter to Bass." }).waitFor();
  await page.keyboard.press("Control+z");
  await answered(page);
  await page.keyboard.press("Escape");
  assert.equal(await focused(), "");
  await page.keyboard.type("sta");
  // "/" again selects what's there.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("/");
  await inTheField(page);
  assert.equal(await page.evaluate(() => String(document.getSelection())), "sta");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest(".sounds")), false);
  assert.deepEqual(faults, []);
});

test("an answer to something that isn't typed any more isn't shown", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await pretend(page, (p) => { p.holding = true; });
  await field(page).fill("filter");
  await field(page).fill("stutter");
  await pretend(page, (p) => p.answer(1)); // for "filter"
  await frames(page);
  await settled(page);
  assert.equal((await names(page)).length, 20, "the rows from before stay");
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await answered(page);
  assert.deepEqual(await names(page), ["Stutter"]);
  assert.deepEqual(await asked(page), ["filter", "stutter"]);
  assert.deepEqual(faults, []);
});

test("Use puts another sound on the chosen track, one after the other, and each is undone by itself", async () => {
  const { page, faults } = await open();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const list = panel(page).getByRole("list", { name: "Devices" }), use = (name: string, on = "Bass") => list.getByRole("button", { name: `Use ${name} on ${on}`, exact: true });
  const uses = () => list.getByRole("button", { name: /^Use /, includeHidden: true }).count();
  const onIt = () => page.evaluate(() => { const all = [...(window as unknown as Its).pretend.song.values()], bass = all.find((t) => t.kind === "track" && t.name === "Bass")!.id; return all.flatMap((t) => (t.kind === "node" && t.in === bass ? [t.name] : [])).sort(); });
  const label = () => page.evaluate(() => document.activeElement!.getAttribute("aria-label"));
  const before = await onIt();
  await onto(page, "Saw");
  assert.equal(await use("Saw").innerText(), "Use");
  assert.equal(await use("Saw").getAttribute("data-hint"), "Use Saw on Bass");
  // Not on an effect, which only goes last.
  assert.equal(await uses(), 8);
  await clean(page);
  await onto(page, "Saw");
  await use("Saw").focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".notice", { hasText: /^Bass now plays Saw, through the effects? it had\./ }).waitFor();
  assert.equal(await label(), "Use Saw on Bass", "the keyboard stays, for the next one");
  const steps = await added(page);
  assert.ok(steps.length === 1 && "instead" in steps[0]! && steps[0].instead === true);
  assert.equal((await tracks(page)).filter((t) => t.startsWith("Saw")).length, 0, "no new track");
  const saw = await onIt();
  await onto(page, "Clap");
  await use("Clap").click();
  await answered(page);
  await page.locator(".notice", { hasText: /Clap only plays (E♭|D♯)2, so (some of )?Bass’s notes are silent\./ }).waitFor();
  await clean(page);
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await onIt(), saw);
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await onIt(), before);
  // Refused: dawai's reason stands under the row.
  await pretend(page, (p) => { p.refusal = { wrong: "Bass isn't there any more", fix: "Choose another track", why: "not_there" }; });
  await onto(page, "Pluck");
  await use("Pluck").click();
  await answered(page);
  assert.match(await panel(page).getByRole("alert").innerText(), /Bass isn’t there any more\. Choose another track\. Nothing was changed\./);
  await clean(page);
  // On a track without a sound Add does it, and with none chosen there's nothing to use it on.
  await empty(page);
  assert.equal(await uses(), 0);
  await clean(page);
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((t) => (t.kind === "track" && t.id !== "main" ? [{ remove: t.id }] : []))));
  await settled(page);
  assert.equal(await goes(page), "Add makes a new track.");
  assert.equal(await uses(), 0);
  assert.deepEqual(faults, []);
});
