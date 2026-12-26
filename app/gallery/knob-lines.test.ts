// The lines under a knob that something moves: who has it, and that nothing below shifts for them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { Mover } from "../link/messages.ts";
import { theGallery } from "./open.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();

/** Energy and the cutoff of the filter it moves on Hats, with what has them there. */
const has = (page: Page, mover?: Mover) => page.evaluate((mover) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string }[];
  const hats = all.find((x) => x.name === "Hats")!.id, energy = all.find((x) => x.name === "Energy")!.id, filter = all.find((x) => x.is === "filter" && x.in === hats)!.id;
  p.place(40.5, 40.5, undefined, {}, { [energy]: { value: 72 }, [filter]: { cutoff: 820 } }, mover && { [energy]: { value: mover }, [filter]: { cutoff: mover } });
}, mover);
const ramp = { does: "ramp", on: true, to: 90, ends: 52 } as const, done = { does: "ramp", by: "a2", on: false } as const;
const top = async (page: Page, selector: string) => (await page.locator(selector).boundingBox())!.y;

test("the big knobs stay where they are while a line under the one above comes, changes and goes", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height: 720 });
  const second = ".bigs .macro:nth-child(2) .face", note = page.locator(".bigs .macro:first-child .note"), before = await top(page, second);
  const shows = async (words: string) => {
    await page.waitForFunction((words) => document.querySelector(".bigs .note")!.textContent === words, words);
    await frames(page);
    assert.equal(await top(page, second), before, words || "no line");
  };
  await has(page, { ...ramp, by: "a2" });
  await shows("Moss: to 90\u00a0%, 3 bars left");
  assert.equal(await note.getAttribute("title"), "Moss: to 90\u00a0%, 3 bars left");
  assert.deepEqual(await problems(page), []);
  await has(page, done);
  await shows("Held");
  await has(page);
  await shows("");
  // All three are seen whole, so the column has nothing to scroll.
  assert.equal(await page.locator(".bigs .macro").count(), 3);
  assert.ok(await page.locator(".bigs").evaluate((e) => e.scrollHeight <= e.clientHeight));
  assert.deepEqual(faults, []);
});

test("a smaller knob that a macro moves names who has it now, in the same room", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  await page.locator(".patch").getByRole("button", { name: "Filter", exact: true }).click();
  await page.locator(".patch").getByRole("button", { name: "Filter", exact: true }).click();
  const cutoff = page.locator(".box-panel .knob", { has: page.getByRole("slider", { name: "Cutoff" }) }), height = async () => (await cutoff.boundingBox())!.height;
  await cutoff.waitFor();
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
  await has(page, { does: "curve", on: true });
  await shows("automation");
  await has(page, done);
  await shows("Energy");
  assert.deepEqual(faults, []);
});
