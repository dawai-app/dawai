// The lines under a knob that something moves: who has it, and that nothing below shifts for them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { Mover } from "../link/messages.ts";
import { theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();

/** Energy and the Hats' decay, which it moves, with what has them there. */
const has = (page: Page, mover?: Mover) => page.evaluate((mover) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; name?: string }[];
  const hats = all.find((x) => x.name === "Hats")?.id, energy = all.find((x) => x.name === "Energy")!.id;
  p.place(40.5, 40.5, undefined, {}, { [energy]: { value: 72 }, ...(hats && { [hats]: { decay: 120 } }) }, mover && { [energy]: { value: mover }, ...(hats && { [hats]: { decay: mover } }) });
}, mover);
const ramp = { does: "ramp", on: true, to: 90, ends: 52 } as const, done = { does: "ramp", by: "a2", on: false } as const;
const top = async (page: Page, selector: string) => (await page.locator(selector).boundingBox())!.y;

// At 1080 × 720 the Ramp box leaves too little room for all three, and the knobs scroll. A taller window holds all three.
for (const [height, whole] of [[720, false], [900, true]] as const) test(`the big knobs stay where they are while a line under the one above comes, changes and goes, ${height} high`, async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height });
  await page.evaluate(() => ["Dirt", "Space"].forEach((name, i) => (window as unknown as Its).pretend.by("a2", { make: { id: `?${name}`, kind: "node", in: "song", is: "macro", name, on: true, order: 10 + i } } as never)));
  await page.locator(".bigs .macro").nth(2).waitFor();
  const bigs = page.locator(".bigs"), second = ".bigs .macro:nth-child(2) .face", note = page.locator(".bigs .macro:first-child .note"), before = await top(page, second);
  // At rest what it moves stands right under its number, not by the next knob.
  const number = (await page.locator(".bigs .macro:first-child .reads").boundingBox())!;
  assert.ok((await top(page, ".bigs .macro:first-child > button")) - number.y - number.height < 8);
  const shows = async (words: string) => {
    await page.waitForFunction((words) => (document.querySelector(".bigs .note")?.textContent ?? "") === words, words);
    await frames(page);
    assert.equal(await top(page, second), before, words || "no line");
  };
  await has(page, { ...ramp, by: "a2" });
  await shows("Moss: to 90\u00a0%, 3 bars left");
  assert.equal(await note.getAttribute("title"), "Moss: to 90\u00a0%, 3 bars left");
  assert.deepEqual(await problems(page), []);
  // Looking the screen over scrolls what can be scrolled.
  await bigs.evaluate((e) => { e.scrollTop = 0; });
  await has(page, done);
  await shows("Held");
  await has(page);
  await shows("");
  assert.equal(await page.locator(".bigs .macro").count(), 3);
  // In a tall window all three are seen, down to what each moves. Only "+ Macro", under them, may have to be scrolled to.
  if (whole) assert.ok(await bigs.evaluate((e) => [...e.querySelectorAll("[data-macro] > button")].every((b) => b.getBoundingClientRect().bottom <= e.getBoundingClientRect().bottom)));
  assert.deepEqual(faults, []);
});

test("a smaller knob that a macro moves names who has it now, in the same room", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  await page.getByRole("button", { name: "10 more settings of Hats", exact: true }).click();
  const decay = page.locator(".box-panel .knob", { has: page.getByRole("slider", { name: "Decay" }) }), height = async () => (await decay.boundingBox())!.height;
  await decay.waitFor();
  const tall = await height();
  const shows = async (who: string) => {
    await page.waitForFunction((words) => [...document.querySelectorAll(".box-panel .note")].some((e) => e.textContent === words), `moved by ${who}`);
    assert.equal(await height(), tall, who);
  };
  await shows("Energy");
  await has(page, { ...ramp, by: "a2" });
  await shows("Moss");
  await frames(page);
  assert.deepEqual(await problems(page), []);
  await has(page, ramp);
  await shows("a ramp");
  await has(page, { does: "curve" });
  await shows("automation");
  await has(page, done);
  await shows("Energy");
  assert.deepEqual(faults, []);
});
