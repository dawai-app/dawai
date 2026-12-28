// The lines under a knob that something moves: who has it, and that nothing below shifts for them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { Mover } from "../link/messages.ts";
import { theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();

/** Energy and the Hats' decay, which it moves, with what has them there. */
const has = (page: Page, mover?: Mover) => page.evaluate((mover) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; name?: string }[];
  const hats = all.find((x) => x.name === "Hats")?.id, energy = all.find((x) => x.name === "Energy")!.id;
  p.place(40.5, 40.5, undefined, {}, { [energy]: { value: 72 }, ...(hats && { [hats]: { decay: 120 } }) }, mover && { [energy]: { value: mover }, ...(hats && { [hats]: { decay: mover } }) });
}, mover);
const ramp = { does: "ramp", on: true, to: 90, ends: 52 } as const, done = { does: "ramp", by: "a2", on: false } as const;
const top = async (page: Page, selector: string) => (await page.locator(selector).boundingBox())!.y;

const add = (page: Page, names: string[]) => page.evaluate((names) => names.forEach((name, i) => (window as unknown as Its).pretend.by("a2", { make: { id: `?${name}`, kind: "node", in: "song", is: "macro", name, on: true, order: 10 + i } } as never)), names);

test("a pinned knob's line comes, changes and goes, and the row and the view stay where they are", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await add(page, ["Dirt", "Space"]);
  await page.locator(".pinned .macro").nth(2).waitFor();
  const note = page.locator(".pinned .macro:first-child .note"), view = await top(page, "main.view"), next = await top(page, ".pinned .macro:nth-child(2) .face");
  const shows = async (words: string) => {
    await page.waitForFunction((words) => (document.querySelector(".pinned .note")?.textContent ?? "") === words, words);
    await frames(page);
    assert.deepEqual([await top(page, "main.view"), await top(page, ".pinned .macro:nth-child(2) .face")], [view, next], words || "no line");
  };
  await has(page, { ...ramp, by: "a2" });
  await shows("to 90\u00a0%, 3 bars");
  assert.equal(await note.getAttribute("data-hint"), "Moss: to 90\u00a0%, 3 bars left");
  assert.deepEqual(await problems(page), []);
  await has(page, done);
  await shows("Overridden");
  await has(page);
  await shows("");
  assert.deepEqual(faults, []);
});

test("more knobs than fit take a second row and then the row scrolls, and \"+ Macro\" stays", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height: 600 });
  const pins = page.locator(".pins"), more = page.getByRole("button", { name: "Add a macro" });
  await page.locator(".pinned .macro").first().waitFor();
  const where = await more.boundingBox(), one = (await pins.boundingBox())!.height;
  await add(page, Array.from({ length: 16 }, (_, i) => `Knob ${i + 1}`));
  await page.locator(".pinned .macro").nth(16).waitFor();
  assert.deepEqual([one, (await pins.boundingBox())!.height], [54, 108]);
  assert.ok(await pins.evaluate((e) => e.scrollHeight > e.clientHeight));
  assert.deepEqual(await more.boundingBox(), where);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("a smaller knob that a macro moves names who has it now, in the same room", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await wholeSong(page);
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  await page.getByRole("button", { name: "10 more settings of Hats", exact: true }).click();
  const decay = page.locator(".box-panel .knob", { has: page.getByRole("slider", { name: "Decay" }) }), height = async () => (await decay.boundingBox())!.height;
  await decay.waitFor();
  const tall = await height();
  const shows = async (who: string) => {
    await page.waitForFunction((words) => [...document.querySelectorAll(".box-panel .note")].some((e) => e.textContent === words), who === "Energy" ? "Mapped: Energy" : `moved by ${who}`);
    assert.equal(await height(), tall, who);
  };
  await shows("Energy");
  await has(page, { ...ramp, by: "a2" });
  await shows("Moss");
  await frames(page);
  assert.deepEqual(await problems(page), []);
  await has(page, ramp);
  await shows("a fade");
  await has(page, { does: "curve" });
  await shows("automation");
  await has(page, done);
  await shows("Energy");
  assert.deepEqual(faults, []);
});
