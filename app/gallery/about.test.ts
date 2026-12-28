// "About this song…", against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery();
/** From the song's own menu. */
const about = async (page: Page) => {
  await page.locator(".song-name > .button").click();
  await page.getByRole("dialog", { name: "Songs" }).getByRole("button", { name: "About this song…" }).click();
};
const agents = (page: Page) => page.locator(".sides").getByRole("button", { name: "Agents" });
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await about(shown.page);
  return { ...shown, box: shown.page.getByRole("textbox", { name: "About this song" }) };
};
/** What the window has asked for: the text of each edit of it, with its group. */
const sent = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps.flatMap((s) => ("set" in s && s.field === "about" ? [{ text: s.now, group: m.group }] : [])) : [])));
const moss = (page: Page, text: string) => page.evaluate((text) => (window as unknown as Its).pretend.by("a2", { set: "song", field: "about", now: text }), text);

test("it saves itself, one visit is one thing to undo, and no key does anything else", async () => {
  const { page, faults, box } = await open();
  assert.deepEqual(await problems(page), []);
  await box.click();
  await page.keyboard.type("Slow 1 m");
  // Three seconds without a key.
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "edit"), undefined, { timeout: 8000 });
  await answered(page);
  await page.keyboard.type("s\nLate");
  await page.keyboard.press("Escape");
  await answered(page);
  const all = await sent(page);
  assert.deepEqual(all.map((a) => a.text), ["Slow 1 m", "Slow 1 ms\nLate"]);
  assert.equal(all[0]!.group, all[1]!.group);
  assert.equal(await page.getByRole("tab", { name: "Song" }).getAttribute("aria-selected"), "true"); // the 1 was typed, not obeyed
  assert.deepEqual(await page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is).filter((is) => !["hello", "edit", "chosen", "songs"].includes(is))), []);

  // Escape shut it. Emptied, the field is taken away. Another visit is another thing to undo.
  await about(page);
  await box.fill("  ");
  await agents(page).click();
  await answered(page);
  const last = (await sent(page)).at(-1)!;
  assert.equal(last.text, undefined);
  assert.notEqual(last.group, all[0]!.group);
  assert.deepEqual(faults, []);
});

test("changed by an agent: shown at once, or beside what's typed and not saved, to choose between", async () => {
  const { page, faults, box } = await open();
  await moss(page, "A slow build.");
  await settled(page);
  assert.equal(await box.inputValue(), "A slow build.");

  await box.fill("Mine.");
  await moss(page, "Theirs.");
  await page.getByText("changed this while you were typing.").waitFor();
  assert.equal(await box.inputValue(), "Mine.");
  assert.deepEqual(await problems(page), []);
  // Nothing is sent until one is chosen, and it isn't lost on another tab.
  await agents(page).click();
  await says(page, "What you typed in About isn’t saved.");
  assert.deepEqual(await sent(page), []);
  await page.getByRole("button", { name: "Show it", exact: true }).click();
  assert.equal(await box.inputValue(), "Mine.");
  await page.getByRole("button", { name: "Keep mine" }).click();
  await answered(page);
  assert.deepEqual((await sent(page)).map((a) => a.text), ["Mine."]);
  assert.equal(await box.inputValue(), "Mine.");

  await box.fill("Mine again.");
  await moss(page, "Theirs again.");
  await page.getByRole("button", { name: "Drop mine" }).click();
  await settled(page);
  assert.equal(await box.inputValue(), "Theirs again.");
  assert.equal((await sent(page)).length, 1);
  assert.deepEqual(faults, []);
});

test("too long is kept and not sent, and another song says what wasn't saved", async () => {
  const { page, faults, box } = await open();
  await box.fill("x".repeat(1800));
  await page.getByText("200 characters left").waitFor();
  await box.blur();
  await answered(page);
  await box.fill("y".repeat(2120));
  await page.getByText("120 characters too long. Not saved until it’s shorter.").waitFor();
  const aloud = page.locator(".textbox [role=status]");
  await page.getByText("Too long. Not saved until it’s shorter.", { exact: true }).waitFor({ state: "attached" });
  await box.press("y");
  assert.equal(await aloud.textContent(), "Too long. Not saved until it’s shorter.", "not told again at every key");
  assert.deepEqual(await problems(page), []);
  assert.equal(await box.inputValue(), "y".repeat(2121));
  await box.fill("y".repeat(10));
  await page.getByText("It fits now.").waitFor({ state: "attached" });
  await box.fill("y".repeat(2120));
  const was = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.name);
  await page.evaluate(() => (window as unknown as Its).pretend.opens("Slow river", "Moss"));
  // It names the song that was closed, not the one that's open now.
  await says(page, `“${was}” was closed, so what you typed in About wasn’t saved.`);
  await page.getByRole("button", { name: "Copy it" }).waitFor();
  assert.equal((await sent(page)).length, 1);
  assert.deepEqual(faults, []);
});

/** Whether the browser would ask before it closes the window. */
const asks = (page: Page) => page.evaluate(() => !window.dispatchEvent(new Event("beforeunload", { cancelable: true })));
/** What the Mac app asks before it closes its window or quits. */
const leaving = (page: Page) => page.evaluate(() => (window as unknown as { dawaiLeaving: () => Promise<boolean> }).dawaiLeaving());

test("closing the window saves what was just typed, and asks about what can't be saved", async () => {
  const { page, faults, box } = await open();
  await box.fill("Just typed.");
  assert.equal(await asks(page), false);
  await answered(page);
  assert.deepEqual((await sent(page)).map((a) => a.text), ["Just typed."]);

  await box.fill("And the Mac app waits for it.");
  assert.equal(await leaving(page), true);
  assert.equal((await sent(page)).at(-1)!.text, "And the Mac app waits for it.");

  await box.fill("y".repeat(2001));
  assert.equal(await asks(page), true);
  assert.equal(await leaving(page), false);
  assert.equal((await sent(page)).length, 2);

  // Said to be lost when another song opened, and still to be copied.
  await page.evaluate(() => (window as unknown as Its).pretend.opens("Slow river", "Moss"));
  await page.getByRole("button", { name: "Copy it" }).waitFor();
  assert.equal(await asks(page), true);
  assert.equal(await leaving(page), false);
  assert.deepEqual(faults, []);
});

/** Where the keyboard is: what's written on it. */
const keyboard = (page: Page, on: string) => page.waitForFunction((on) => document.activeElement!.textContent === on, on);

test("it takes the panel at the right: the keyboard goes to \"Hide\", and Hide or Escape puts back what was there", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const side = page.locator("aside.side"), name = page.locator(".song-name > .button"), box = page.getByRole("textbox", { name: "About this song" });
  const was = (await name.textContent())!;
  await agents(page).click(); // the gallery starts with it open
  await side.waitFor({ state: "detached" });
  await about(page);
  await keyboard(page, "Hide");
  assert.equal(await page.getByRole("tab", { name: "Agents" }).count(), 0, "no tabs over it");
  assert.equal(await agents(page).getAttribute("aria-pressed"), "false");
  assert.deepEqual(await problems(page), []);
  // The panel was shut, so it's shut again.
  await page.getByRole("button", { name: "Hide", exact: true }).press("Enter");
  await side.waitFor({ state: "detached" });
  await keyboard(page, was);
  await agents(page).click();
  await page.getByRole("tab", { name: "Master" }).click();
  await about(page);
  await box.click();
  await page.keyboard.press("Escape");
  await keyboard(page, was);
  assert.equal(await page.getByRole("tab", { name: "Master" }).getAttribute("aria-selected"), "true");
  // Agents, pressed while it shows, is Agents.
  await about(page);
  await agents(page).click();
  await page.getByRole("tab", { name: "Agents", selected: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("in a small window it shuts the browser, and Hide brings that back", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend");
  await page.setViewportSize({ width: 1080, height: 600 });
  const browser = page.locator("aside.browser");
  await page.locator(".sides").getByRole("button", { name: "Browser" }).click();
  await browser.waitFor();
  await about(page);
  await page.locator(".about-head").waitFor();
  await browser.waitFor({ state: "detached" });
  assert.deepEqual(await problems(page), []);
  await page.locator(".about-head button").click();
  await browser.waitFor();
  assert.equal(await page.locator("aside.side").count(), 0);
  assert.deepEqual(faults, []);
});

test("\"Export…\" in the song's menu shows Export, with the keyboard on it", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.locator(".song-name > .button").click();
  await page.getByRole("dialog", { name: "Songs" }).getByRole("button", { name: "Export…" }).click();
  await page.getByRole("tab", { name: "Master", selected: true }).waitFor();
  await keyboard(page, "Export WAV…");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
