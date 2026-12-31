// How far a compressor, limiter or gate turns the sound down, and how far a Drive bends it: in its panel, on its picture and
// in the bar at the bottom.
// On the window with a program that stands in for dawai, on the song with every device (devices.ts).
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
type Readings = Record<string, Record<string, [number, number]>>;
/** dawai says where the song is, and with `readings` what the watched devices show. */
const says = async (page: Page, readings?: Readings) => {
  await page.evaluate((readings) => (window as unknown as Its).pretend.place(41, 41, undefined, {}, {}, {}, undefined, undefined, readings), readings);
  await frames(page);
};
const tile = (page: Page, name: string) => page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name, exact: true });
const device = (page: Page, name: string) => page.locator('[data-part="chain"] > .node', { has: page.getByRole("button", { name }) }).first();
const id = async (page: Page, name: string) => (await device(page, name).locator("xpath=..").getAttribute("data-box-id"))!;
/** The device is asked for. */
const watched = (page: Page, device: string) => page.waitForFunction((id) => (window as unknown as Its).pretend.watched.includes(id), device);
const name = (page: Page, of: string) => device(page, of).getByRole("button", { name: of }).first();
const bar = (page: Page, words: string) => page.waitForFunction((words) => document.querySelector(".about-bar p")!.textContent === words, words);
/** How much of the picture's width the bar covers, once it's `like`. It falls slowly. It's cut from the left, never made narrower. */
const cut = async (page: Page, of: string, like: [number, number]) => page.waitForFunction(([picture, low, high]) => {
  const i = (picture as Element).querySelector(".measured-bar")!, gone = /^inset\(\S+ \S+ \S+ (?:calc\()?([\d.]+)%/.exec(getComputedStyle(i).clipPath), share = gone ? 1 - Number(gone[1]) / 100 : -1;
  return share >= (low as number) && share <= (high as number);
}, [await device(page, of).locator(".device-picture").elementHandle(), ...like] as const);
const meter = (page: Page, words: string) => page.waitForFunction((words) => document.querySelector(".box-panel .measured-meter .words b")?.textContent === words, words);

test("a compressor says how far it turns down: on its picture, in the bar at the bottom and in its panel", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=pictures");
  await tile(page, "Bass").click();
  await device(page, "Compressor").waitFor();
  const comp = await id(page, "Compressor");
  await watched(page, comp);
  await name(page, "Compressor").hover();
  await bar(page, "Compressor, CompressorGain reduction 0 dB"); // nothing has played

  await says(page, { [comp]: { turned_down: [0.4, 12] } });
  await bar(page, "Compressor, CompressorGain reduction −12.0 dB");
  await cut(page, "Compressor", [0.48, 0.52]); // 12 of 24 dB, from the right
  const at = await device(page, "Compressor").locator(".device-picture").evaluate((p) => { const a = p.getBoundingClientRect(), b = p.querySelector(".measured-bar")!.getBoundingClientRect(); return [a.right - b.right, b.top - a.top]; });
  assert.ok(Math.abs(at[0]!) < 1 && Math.abs(at[1]!) < 1, `at the top right: ${at}`);
  await says(page); // without the field it all stays
  await bar(page, "Compressor, CompressorGain reduction −12.0 dB");

  // The keyboard hears it once, when it arrives.
  await name(page, "Compressor").focus();
  const heard = await name(page, "Compressor").getAttribute("aria-description");
  await says(page, { [comp]: { turned_down: [1, 3] } });
  await bar(page, "Compressor, CompressorGain reduction −3.0 dB");
  assert.equal(await name(page, "Compressor").getAttribute("aria-description"), heard);

  await says(page, {}); // at rest
  await bar(page, "Compressor, CompressorGain reduction 0 dB");
  await cut(page, "Compressor", [0, 0.001]);

  await name(page, "Compressor").dblclick();
  await watched(page, comp);
  await meter(page, "0 dB");
  await says(page, { [comp]: { turned_down: [0, 2.1] } });
  await meter(page, "−2.1 dB");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a gate is open or closed, a limiter shows the most, and one that's off says so and has no bar", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=pictures");
  await tile(page, "Drums").click();
  await device(page, "Gate").waitFor();
  const gate = await id(page, "Gate"), limiter = await id(page, "Limiter");
  await watched(page, gate);
  await watched(page, limiter);
  await name(page, "Gate").hover();
  await bar(page, "Gate, GateClosed");
  await cut(page, "Gate", [0.98, 1]);
  await says(page, { [gate]: { shut: [10, 100] }, [limiter]: { turned_down: [0, 6] } }); // open for part of the time
  await bar(page, "Gate, GateOpen");
  await cut(page, "Gate", [0.08, 0.12]);
  await cut(page, "Limiter", [0.23, 0.27]);

  await name(page, "Gate").dblclick();
  await meter(page, "Open");
  await says(page, {});
  await meter(page, "Closed");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.locator(".box-panel .back button").click(); // the check took the keyboard, so Escape would go nowhere

  await pretend(page, `(p) => p.by("a2", { set: "${limiter}", field: "on", now: false })` as never);
  await device(page, "Limiter").locator(".device-picture[data-off]").waitFor();
  assert.equal(await device(page, "Limiter").locator(".measured-bar").count(), 0);
  await name(page, "Limiter").dblclick();
  await answered(page);
  const off = page.locator(".box-panel .measured-meter");
  assert.equal(await off.locator(".words").textContent(), "Gain reductionOff");
  assert.equal(await off.locator(".well").count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("the panel below has the same bar, and the name says it too", async () => {
  const { page, faults } = await gallery.open("lowgraph&pretend=pictures");
  await page.locator('[data-part="chain"] .node').first().waitFor();
  const comp = (await page.locator('[data-part="chain"]', { has: page.getByRole("button", { name: "Compressor" }) }).getAttribute("data-box-id"))!;
  await watched(page, comp);
  await says(page, { [comp]: { turned_down: [0, 5] } });
  await page.waitForFunction((id) => document.querySelector(`[data-box-id="${id}"] [data-item]`)!.getAttribute("data-reading") === "Gain reduction −5.0 dB", comp);
  assert.equal(await page.locator(`[data-box-id="${comp}"] .measured-bar`).count(), 1);
  assert.deepEqual(faults, []);
});

test("the number falls with its bar, in the bar at the bottom and in the panel", async () => {
  const { page, faults } = await gallery.own("view=Sound&pretend=pictures");
  await tile(page, "Bass").click();
  await device(page, "Compressor").waitFor();
  const comp = await id(page, "Compressor");
  await watched(page, comp);
  await name(page, "Compressor").hover();
  // Time stands still but for the steps made here, so what's shown at each can be told.
  await page.evaluate(() => {
    let now = performance.now();
    performance.now = () => now;
    Object.assign(window, { pass: (ms: number) => { now += ms; } });
  });
  const pass = async (ms: number) => { await page.evaluate((ms) => (window as unknown as { pass: (ms: number) => void }).pass(ms), ms); await frames(page); };

  await says(page, { [comp]: { turned_down: [0, 12] } });
  await bar(page, "Compressor, CompressorGain reduction −12.0 dB");
  await says(page, {}); // at rest
  await bar(page, "Compressor, CompressorGain reduction −12.0 dB");
  await pass(100); // the whole 24 dB in 800 ms
  await bar(page, "Compressor, CompressorGain reduction −9.0 dB");
  await cut(page, "Compressor", [0.365, 0.385]);

  await name(page, "Compressor").dblclick();
  await watched(page, comp);
  await meter(page, "−9.0 dB");
  const filled = () => page.locator(".measured-meter .well").evaluate((w) => w.querySelector(".fill")!.getBoundingClientRect().width / w.getBoundingClientRect().width);
  assert.ok(Math.abs((await filled()) - 0.375) < 0.01);
  await pass(200);
  await meter(page, "−3.0 dB");
  assert.ok(Math.abs((await filled()) - 0.125) < 0.01);
  await pass(200);
  await meter(page, "0 dB");
  assert.equal(await filled(), 0);
  assert.deepEqual(faults, []);
});

test("a Drive says how far it bends the sound, with a bar from the left that's the square root long", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=pictures");
  await tile(page, "Bass").click();
  await device(page, "Drive").waitFor();
  const drive = await id(page, "Drive");
  await watched(page, drive);
  await name(page, "Drive").hover();
  await bar(page, "Drive, DriveDistortion 0 %");

  await says(page, { [drive]: { distortion: [2, 16] } });
  await bar(page, "Drive, DriveDistortion 16 %");
  // 16 % fills two fifths, from the left.
  await page.waitForFunction((picture) => {
    const box = picture as Element, i = box.querySelector(".measured-bar")!, gone = /^inset\(\S+ (?:calc\()?([\d.]+)%/.exec(getComputedStyle(i).clipPath);
    return !!gone && Math.abs(1 - Number(gone[1]) / 100 - 0.4) < 0.01 && Math.abs(i.getBoundingClientRect().left - box.getBoundingClientRect().left) < 1;
  }, await device(page, "Drive").locator(".device-picture").elementHandle());

  await name(page, "Drive").dblclick();
  await page.waitForFunction(() => {
    const m = document.querySelector(".box-panel .measured-meter"), well = m?.querySelector(".well.left"), fill = well?.querySelector(".fill");
    if (!well || !fill) return false;
    const a = well.getBoundingClientRect(), b = fill.getBoundingClientRect();
    return m!.querySelector(".words")!.textContent === "Distortion16 %" && Math.abs(b.width / a.width - 0.4) < 0.01 && Math.abs(b.left - a.left) < 1;
  });
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.locator(".box-panel .back button").click(); // the check took the keyboard, so Escape would go nowhere

  await pretend(page, `(p) => p.by("a2", { set: "${drive}", field: "on", now: false })` as never);
  await device(page, "Drive").locator(".device-picture[data-off]").waitFor();
  assert.equal(await device(page, "Drive").locator(".measured-bar").count(), 0);
  await name(page, "Drive").dblclick();
  await answered(page);
  const off = page.locator(".box-panel .measured-meter");
  assert.equal(await off.locator(".words").textContent(), "DistortionOff");
  assert.equal(await off.locator(".well").count(), 0);
  assert.deepEqual(faults, []);
});
