// "+ Add" in the Sound tab, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { boxed, mastered } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";
import { graphOf } from "./wholesong.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("dialog", { name: "Add to the sound" });
const plus = (page: Page) => page.getByRole("button", { name: /^\+ Add(?! to Master)/ }); // Clips has one in Master's column too
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const headings = async (page: Page) => (await panel(page).locator(".day .where").allInnerTexts()).join(" | ");
const added = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).filter((s) => "do" in s && s.do === "add_node"));
const chosen = (page: Page) => page.locator("[data-box-id]:has([data-item][aria-pressed=true])").first().innerText();

test("on a track without a Notes box: where it says things go, searching, refused, and added", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await plus(page).click();
  assert.equal(await panel(page).getByRole("combobox").count(), 0, "no Goes in");
  assert.equal(await headings(page), "In a new Notes box | At the end of Bass");
  assert.match(await panel(page).innerText(), /Follows notes, so it goes in a Notes box\./);
  await clean(page);
  await panel(page).getByRole("searchbox").fill("filt");
  await answered(page);
  assert.deepEqual(await panel(page).locator(".what .name").allInnerTexts(), ["Filter"]);
  await clean(page);
  await pretend(page, (p) => { p.refusal = { wrong: "Moss is changing it right now", fix: "Try again in a moment" }; });
  await panel(page).getByRole("button", { name: "Add Filter" }).click();
  await answered(page);
  assert.match(await panel(page).getByRole("alert").innerText(), /Moss is changing it right now\. .*Nothing was added\./);
  await clean(page);
  await panel(page).getByRole("button", { name: "Add Filter" }).click();
  await answered(page);
  await page.locator(".notice", { hasText: "Added Filter to Bass." }).waitFor();
  assert.equal(await panel(page).count(), 0, "it closes");
  await page.waitForFunction(() => document.activeElement?.matches("[aria-pressed=true]"));
  // With a box chosen, an effect goes after it.
  await page.keyboard.press("a");
  assert.match(await headings(page), /After Filter/);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("on a track with several Notes boxes, and one without a sound", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${boxed().drums}&tab=sound`);
  await plus(page).click();
  const goes = panel(page).getByRole("combobox", { name: "Goes in" });
  assert.deepEqual(await goes.locator("option").allInnerTexts(), ["Kick", "Hats", "Clap", "The whole track"]);
  assert.equal(await headings(page), "Beside what’s there, so it gets louder | At the end of Kick");
  assert.match(await panel(page).innerText(), /Echo works on the whole track\. Choose “The whole track” above\./);
  assert.match(await panel(page).innerText(), /One Notes box can’t go in another\./);
  await clean(page);
  await goes.selectOption("The whole track");
  assert.equal(await headings(page), "In a new Notes box | At the end of Drums");
  await clean(page);
  // Its Notes box goes while the panel is open: nothing goes anywhere else.
  await goes.selectOption("Hats");
  await pretend(page, (p) => { const hats = [...p.song.values()].find((t) => t.kind === "node" && t.name === "Hats")!; p.by("a2", { remove: hats.id }); });
  await panel(page).getByRole("button", { name: "Add Saw" }).click();
  assert.match(await panel(page).getByRole("alert").innerText(), /Hats has been removed\. Nothing was added\./);
  assert.deepEqual(await added(page), []);
  await page.keyboard.press("Escape");
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Track 9", colour: 3, order: 9 } }));
  await page.locator(".names button").filter({ hasText: "Track 9" }).click();
  await page.locator(".no-sound").waitFor();
  await clean(page);
  await plus(page).click();
  assert.equal(await panel(page).getByRole("combobox").count(), 0);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("an Envelope is added and given the filter's cutoff, from the keyboard alone", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${boxed().bass}&tab=sound`);
  const filter = page.locator(`[data-box-id="${boxed().filter}"] [data-item][aria-pressed]`);
  await filter.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await filter.focus();
  await page.keyboard.press("a");
  await page.keyboard.type("envel");
  await answered(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".about-bar.ask", { hasText: "Map Envelope: click a knob." }).waitFor();
  assert.match(await chosen(page), /Envelope/);
  await page.locator(`[data-box-id="${boxed().filter}"]`).getByRole("slider", { name: "Cutoff" }).focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  const moves = await pretend(page, (p) => { const all = [...p.song.values()], envelope = all.find((t) => t.kind === "node" && t.is === "envelope")!; return all.flatMap((t) => (t.kind === "cable" && t.from === envelope.id ? [t.into] : [])); });
  assert.deepEqual(moves, ["cutoff"]);
  // Only now: it moves the keyboard about, which would end the picking.
  await clean(page);
  assert.deepEqual(faults, []);
});

test("+ Add on Master offers no source or Notes box, and puts an effect after the chosen limiter", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), { limiter } = mastered();
  await graphOf(page, "Master");
  // With nothing chosen it goes at the end, before Master's level.
  await plus(page).click();
  await panel(page).getByRole("searchbox").waitFor();
  assert.deepEqual(await panel(page).locator(".where").allTextContents(), ["At the end of Master, before the limiter"]);
  const groups = await panel(page).locator(".day").allTextContents();
  assert.deepEqual(groups.map((g) => g.replace(/At the end.*/, "")), ["Effects", "Modulation"]);
  assert.equal(await panel(page).getByRole("button", { name: "Add Notes box", exact: true }).count(), 0);
  await panel(page).getByText("Goes last, after Master’s level").waitFor();
  assert.equal(await panel(page).locator(".goes-in").count(), 0);
  await clean(page);
  const last = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).at(-1));
  await panel(page).getByRole("button", { name: "Add Filter", exact: true }).click();
  await panel(page).waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await last(), { do: "add_node", as: "?node", is: "filter", in: "main" });
  // With the limiter chosen it goes after it, and one undo takes it out again.
  const box = (name: string) => page.locator(".graph-main .patch").getByRole("button", { name: `${name}, ${name}`, exact: true });
  await box("Limiter").click();
  await box("Limiter").focus();
  await page.keyboard.press("a");
  await panel(page).getByText("After Limiter", { exact: true }).waitFor();
  const boxes = () => page.locator(".graph-main .patch [data-box-id]").count(), before = await boxes();
  await panel(page).getByRole("button", { name: "Add Filter", exact: true }).click();
  await panel(page).waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await last(), { do: "add_node", as: "?node", is: "filter", after: limiter });
  assert.equal(await boxes(), before + 1);
  await page.keyboard.press("Meta+z");
  await page.waitForFunction((n) => document.querySelectorAll(".graph-main .patch [data-box-id]").length === n, before);
  await answered(page);
  // A limiter gives no place after the chosen box: dawai puts it last.
  await box("Limiter").click();
  await plus(page).click();
  await panel(page).getByRole("button", { name: "Add Limiter", exact: true }).click();
  await panel(page).waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await last(), { do: "add_node", as: "?node", is: "limiter", in: "main" });
  assert.deepEqual(faults, []);
});

test("A is left alone while it's typed, and Escape closes", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await plus(page).focus();
  await page.keyboard.press("a");
  await panel(page).getByRole("searchbox").waitFor();
  await page.keyboard.type("aaa");
  assert.equal(await panel(page).getByRole("searchbox").inputValue(), "aaa");
  await page.keyboard.press("Escape");
  await panel(page).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("one or two letters find the devices whose names begin with them, without asking dawai", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  await plus(page).click();
  const field = panel(page).getByRole("searchbox"), names = () => panel(page).locator(".what .name").allInnerTexts();
  const asked = () => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "find" ? [m.for] : [])));
  await field.fill("sa");
  await answered(page);
  const found = await names();
  assert.ok(found.includes("Saw") && found.every((name) => /(^| )sa/i.test(name)), found.join());
  await field.fill("zz");
  await answered(page);
  await panel(page).getByText("Nothing here fits “zz”.").waitFor();
  await clean(page);
  assert.deepEqual(await asked(), []);
  await field.fill("filt");
  await answered(page);
  assert.deepEqual(await names(), ["Filter"]);
  assert.deepEqual(await asked(), ["filt"]);
  assert.deepEqual(faults, []);
});
