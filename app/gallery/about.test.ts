// The About tab, against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await shown.page.getByRole("tab", { name: "About" }).click();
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
  assert.deepEqual(await page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is).filter((is) => !["hello", "edit", "chosen"].includes(is))), []);

  // Emptied, the field is taken away. Another visit is another thing to undo.
  await box.fill("  ");
  await page.getByRole("tab", { name: "Agents" }).click();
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
  await page.getByRole("tab", { name: "Agents" }).click();
  await says(page, "What you typed in About isn’t saved.");
  assert.deepEqual(await sent(page), []);
  await page.getByRole("button", { name: "Show it" }).click();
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
  assert.deepEqual(await problems(page), []);
  assert.equal(await box.inputValue(), "y".repeat(2120));
  const was = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.name);
  await page.evaluate(() => (window as unknown as Its).pretend.opens("Slow river", "Moss"));
  // It names the song that was closed, not the one that's open now.
  await says(page, `“${was}” was closed, so what you typed in About wasn’t saved.`);
  await page.getByRole("button", { name: "Copy it" }).waitFor();
  assert.equal((await sent(page)).length, 1);
  assert.deepEqual(faults, []);
});
