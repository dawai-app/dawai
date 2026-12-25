// While something else moves a setting, its number is what's heard, and pointing at it says where it was left.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, knob, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

/** Energy, Bass's level and the cutoff of Bass's filter, moved to these. */
const moves = (page: Page, to?: { energy: number; level: number; cutoff: number }) => page.evaluate((to) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
  const of = (is: string, inside?: string) => all.find((x) => x.is === is && (!inside || x.in === inside))!.id;
  p.place(0, 0, undefined, {}, to && { [all.find((x) => x.name === "Energy")!.id]: { value: to.energy }, [of("level", bass)]: { level: to.level }, ...(all.some((x) => x.name === "Hats") && { [all.find((x) => x.is === "filter" && x.in === all.find((n) => n.name === "Hats")!.id)!.id]: { cutoff: to.cutoff } }) });
}, to);

test("the number follows what's heard, keeps its width, and says where it was left without reading each step", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  const big = page.locator(".knob", { has: knob(page) }), number = big.locator(".reads"), wide = () => big.evaluate((e) => [e.getBoundingClientRect().width, e.querySelector(".reads")!.scrollWidth <= e.clientWidth]);
  const said = () => knob(page).getAttribute("aria-valuetext");
  const shows = (text: string) => page.waitForFunction((text) => document.querySelector(".knob.large .reads")!.textContent === text, text);
  const before = await wide();
  assert.equal(await number.textContent(), "35 %");
  assert.equal(await big.locator(".wave").isVisible(), false);
  await moves(page, { energy: 60, level: -20, cutoff: 820 });
  await shows("60 %");
  assert.equal(await big.locator(".wave").isVisible(), true);
  assert.equal(await said(), "Left at 35 %. Something else is moving it.");
  assert.equal(await knob(page).getAttribute("title"), await said());
  await moves(page, { energy: 72, level: -12.4, cutoff: 820 });
  await shows("72 %");
  assert.equal(await said(), "Left at 35 %. Something else is moving it.", "a step isn't read out");
  assert.deepEqual(await wide(), before);
  const level = page.getByRole("slider", { name: "Bass level" }).first();
  await level.hover();
  await page.waitForFunction(() => [...document.querySelectorAll(".level .bubble")].some((e) => /^-12\.4 dB, left at /.test(e.textContent!)));
  await frames(page);
  assert.deepEqual(await problems(page), []);
  await moves(page);
  await shows("35 %");
  assert.equal(await big.locator(".wave").isVisible(), false);
  assert.equal(await knob(page).getAttribute("title"), null);
  assert.equal(await said(), "35 %");
  assert.deepEqual(faults, []);
});

test("a knob in Sound runs too, settles without end zeros, and a hand that takes it goes on from there", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  const cutoff = page.locator(".patch .knob", { has: page.getByRole("slider", { name: "Cutoff" }) }).nth(1), number = cutoff.locator(".reads");
  await cutoff.waitFor();
  const width = () => cutoff.evaluate((e) => e.getBoundingClientRect().width), before = await width(), stored = await number.textContent();
  const shows = (text: string) => cutoff.evaluate((e, text) => new Promise<void>((done) => { const look = () => (e.querySelector(".reads")!.textContent === text ? done() : requestAnimationFrame(look)); look(); }), text);
  for (const [hz, words, still] of [[82, "82.0 Hz", "82 Hz"], [1200, "1.20 kHz", "1.2 kHz"]] as const) {
    await moves(page, { energy: 35, level: -20, cutoff: hz });
    await shows(words);
    await shows(still);
    assert.equal(await width(), before);
  }
  assert.equal(await cutoff.locator(".wave").isVisible(), true);
  const b = (await cutoff.getByRole("slider").boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 1);
  await pretend(page, () => {});
  await settled(page);
  assert.equal(await cutoff.locator(".wave").isVisible(), false, "a hand has it");
  assert.match((await number.textContent())!, /^1\.[23]\d* kHz$/);
  assert.notEqual(await number.textContent(), stored);
  await page.mouse.up();
  assert.deepEqual(faults, []);
});
