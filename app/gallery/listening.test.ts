// Listening in the browser, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const row = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
/** What's asked of dawai to listen: a sound's id, or "up". */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "try_sound" ? [m.sound ?? m.sample] : m.is === "let_go_note" ? ["up"] : [])));
const says = (page: Page) => panel(page).locator(".says").allInnerTexts();
const press = async (page: Page, name: string) => { await row(page, name).locator(".name").click(); await answered(page); };
const key = async (page: Page, k: string) => { await page.keyboard.press(k); await answered(page); };
const focused = (page: Page) => page.evaluate(() => (document.activeElement as HTMLElement).innerText.replace(/\s+/g, " "));
const buttons = (page: Page) => panel(page).getByRole("list", { name: "Sounds" }).getByRole("button").allInnerTexts();
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const open = async () => {
  const got = await gallery.open("view=Song&pretend=");
  await got.page.getByRole("button", { name: "Browser", exact: true }).click();
  return got;
};

test("pressing a row plays it, again or another stops it, and nothing moves when Add comes", async () => {
  const { page, faults } = await open();
  assert.deepEqual(await buttons(page), [], "Add stands on the chosen row only");
  const places = () => Promise.all([row(page, "Saw").boundingBox(), row(page, "Saw").locator(".name").boundingBox(), row(page, "Tone").boundingBox()]);
  const before = await places();
  await press(page, "Saw");
  assert.deepEqual(await places(), before);
  assert.deepEqual(await asked(page), ["saw"]);
  assert.deepEqual(await says(page), ["Playing"]);
  assert.deepEqual(await buttons(page), ["Add", "Use"]);
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length), 0, "it isn't in the song");
  await clean(page);
  await press(page, "Saw");
  assert.deepEqual(await asked(page), ["saw", "up"]);
  assert.deepEqual(await says(page), []);
  assert.deepEqual(await buttons(page), ["Add", "Use"], "still chosen");
  await press(page, "Saw");
  await press(page, "Tone");
  assert.deepEqual(await asked(page), ["saw", "up", "saw", "up", "tone"]);
  // An effect can't be listened to: it's only chosen, and what played stops.
  await press(page, "Echo");
  assert.deepEqual(await asked(page), ["saw", "up", "saw", "up", "tone", "up"]);
  assert.deepEqual(await says(page), []);
  assert.deepEqual(await buttons(page), ["Add"]);
  // Add puts it in the song, and it's heard no longer by itself.
  await press(page, "Kick");
  await row(page, "Kick").getByRole("button", { name: "Add Kick" }).click();
  await answered(page);
  assert.equal((await asked(page)).at(-1), "up");
  assert.deepEqual(await says(page), []);
  assert.deepEqual(faults, []);
});

test("by keyboard: arrows move, Enter plays and stops, → goes to Add, and Space is the song's Play", async () => {
  const { page, faults } = await open();
  await page.keyboard.press("/");
  await key(page, "ArrowDown");
  await key(page, "ArrowDown");
  assert.match(await focused(page), /^Tone/);
  assert.deepEqual(await asked(page), [], "the arrows only move");
  await key(page, "Enter");
  assert.deepEqual(await asked(page), ["tone"]);
  assert.deepEqual(await says(page), ["Playing"]);
  await key(page, "Enter");
  assert.deepEqual(await asked(page), ["tone", "up"]);
  await key(page, "ArrowUp");
  await key(page, "ArrowRight");
  assert.equal(await focused(page), "Add", "also on a row that isn't chosen");
  await key(page, "ArrowLeft");
  await key(page, "Enter");
  await key(page, "Space");
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "play").length), 1);
  assert.deepEqual(await says(page), ["Playing"], "it's heard over the song");
  await key(page, "Space"); // a pause ends it
  assert.deepEqual(await asked(page), ["tone", "up", "saw", "up"]);
  assert.deepEqual(await says(page), []);
  assert.deepEqual(faults, []);
});

test("it says why it isn't heard, and shutting the browser stops it", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => { p.unheard = "muted"; });
  await pretend(page, (p) => { p.refusal = { wrong: "there's nothing that could play it", why: "not_there" }; });
  await press(page, "Saw");
  assert.match(await row(page, "Saw").getByRole("alert").innerText(), /You didn’t hear it: there’s nothing that could play it\./);
  assert.deepEqual(await says(page), []);
  await clean(page);
  await press(page, "Tone");
  assert.equal(await panel(page).getByRole("alert").count(), 0);
  assert.deepEqual(await says(page), ["Master is muted"]);
  await pretend(page, (p) => { p.unheard = undefined; });
  await press(page, "Tone");
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await answered(page);
  assert.equal((await asked(page)).at(-1), "up");
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  // While an agent plays with the sound off, nothing is asked.
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true, turn: 2, silent: true, by: "a2" }; p.say({ is: "playback", playback: p.playback }); });
  const before = await asked(page);
  await press(page, "Kick");
  assert.deepEqual(await says(page), ["Unmute first"]);
  assert.deepEqual(await asked(page), before);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("Playing stands for as long as it's heard: a drum plays at every press, and a sample that doesn't loop says so for its length", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => p.by("a2", ...[["Once", 2], ["Round", 1]].map(([name, seconds]) => ({ make: { id: `?${name}` as const, kind: "sample" as const, name: name as string, file: `${name}.wav`, rate: 48000, frames: 48000 * (seconds as number), channels: 2, ...(name === "Round" && { loop_from: 0, loop_to: 24000 }) } }))));
  const gone = () => panel(page).locator(".says").waitFor({ state: "detached" });
  const aloud = () => panel(page).locator(".aloud").innerText();
  await press(page, "Kick");
  await press(page, "Kick");
  assert.deepEqual(await asked(page), ["kick", "up", "kick"], "from the start again");
  assert.deepEqual(await says(page), ["Playing"]);
  await gone();
  assert.deepEqual(await asked(page), ["kick", "up", "kick"], "the word going doesn't stop it");
  assert.equal(await aloud(), "Kick: Playing", "and nothing new is said of it");
  await press(page, "Kick");
  assert.deepEqual(await asked(page), ["kick", "up", "kick", "up", "kick"]);
  const id = (name: string) => row(page, name).evaluate((e) => e.id.slice("sound-".length));
  const once = await id("Once"), round = await id("Round");
  assert.match(await row(page, "Once").innerText(), /0:02/);
  await press(page, "Once");
  await press(page, "Once"); // while it says so, a press stops it
  assert.deepEqual((await asked(page)).slice(5), ["up", once, "up"]);
  await press(page, "Once");
  await gone();
  assert.ok(await row(page, "Once").locator(".dim").evaluate((e) => e.scrollWidth <= e.clientWidth), "the length is whole on the chosen row");
  await press(page, "Once"); // and after that it plays it again
  assert.deepEqual((await asked(page)).slice(8), [once, "up", once]);
  assert.deepEqual(await says(page), ["Playing"]);
  // One that loops is held, as an instrument is.
  await press(page, "Round");
  await press(page, "Saw");
  await press(page, "Round");
  await page.waitForTimeout(1500);
  assert.deepEqual(await says(page), ["Playing"]);
  assert.equal((await asked(page)).at(-1), round);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("the categories: by keyboard, kept while the browser is shut, and This song with nothing in it", async () => {
  const { page, faults } = await open();
  const radio = (name: string) => panel(page).getByRole("radio", { name, exact: true });
  await page.keyboard.press("/");
  await page.keyboard.press("Tab");
  await key(page, "ArrowRight");
  await key(page, "Enter"); // Space stays the song's Play
  assert.equal(await radio("Instruments").getAttribute("aria-checked"), "true");
  assert.equal(await panel(page).locator(".day").count(), 0);
  const foot = () => panel(page).locator(".sounds-foot").innerText();
  assert.match(await foot(), /Click to preview\./);
  await radio("Effects").click();
  assert.equal(await panel(page).locator(".goes").count(), 0, "an effect makes no new track");
  assert.equal(await foot(), "Import…", "and can't be played");
  await radio("Instruments").click();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  assert.equal(await radio("Instruments").getAttribute("aria-checked"), "true");
  await radio("This song").click();
  await panel(page).getByText("No samples in this song yet.").waitFor();
  assert.equal(await foot(), "Import…", "nothing to listen to");
  const chooser = page.waitForEvent("filechooser");
  await panel(page).locator(".blank").getByRole("button", { name: "Import…" }).click();
  await chooser;
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a narrow browser's row has Add alone, and every row's menu has all that can be done to it", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height: 600 });
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const menu = () => page.getByRole("menu").getByRole("menuitem").allInnerTexts();
  assert.equal(await panel(page).locator(".goes").innerText(), "Add makes a new track. Right-click to use it on Bass.");
  await press(page, "Saw");
  assert.deepEqual(await buttons(page), ["Add"]);
  assert.deepEqual(await says(page), ["Playing"]);
  assert.ok(await row(page, "Saw").locator(".says").evaluate((e) => e.getBoundingClientRect().right <= e.parentElement!.getBoundingClientRect().right), "it's whole");
  await clean(page);
  await row(page, "Tone").locator(".name").click({ button: "right" });
  assert.deepEqual(await menu(), ["Add", "Use on Bass"]);
  assert.deepEqual(await asked(page), ["saw"], "a right click doesn't listen");
  await page.getByRole("menuitem", { name: "Use on Bass" }).click();
  await answered(page);
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).some((s) => "instead" in s && s.instead === true)), true);
  assert.equal((await asked(page)).at(-1), "up");
  await row(page, "Echo").focus();
  await key(page, "Meta+Enter");
  assert.deepEqual(await menu(), ["Add"]);
  await key(page, "Escape");
  await page.setViewportSize({ width: 1440, height: 900 });
  await settled(page);
  assert.equal(await panel(page).locator(".goes").innerText(), "Use puts it on Bass. Add makes a new track.");
  assert.deepEqual(faults, []);
});
