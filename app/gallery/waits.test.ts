// A knob, a level or a pan whose change waits for its bar: what's heard stays, and a mark and words say what's coming.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const { SHOT } = process.env; // a folder for pictures

interface Later { is?: string; name?: string; setting: string; heard: number; to: number; curve?: true }
/** Moss sets these for bar 20, and until then something else is heard. */
const waits = (page: Page, all: Later[]) => page.evaluate((all) => {
  const p = (window as unknown as Its).pretend, song = () => [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[];
  const bass = song().find((x) => x.kind === "track" && x.name === "Bass")!.id, moving: Record<string, Record<string, number>> = {}, movers: Record<string, Record<string, unknown>> = {};
  const nodes = all.map((one) => song().find((x) => x.kind === "node" && (one.name ? x.name === one.name : x.is === one.is && x.in === bass))!.id);
  p.by("a2", ...all.map((one, i) => ({ set: nodes[i], field: `set.${one.setting}`, now: one.to })) as never[]);
  all.forEach((one, i) => {
    (moving[nodes[i]!] ??= {})[one.setting] = one.heard;
    (movers[nodes[i]!] ??= {})[one.setting] = { does: one.curve ? "curve" : "waits", next: { change: p.number, to: one.to } };
  });
  p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "louder", tracks: [bass as never], cue: false, asked: "bar 20", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
  p.place(p.playback.place.at, p.playback.place.running, undefined, {}, moving, movers as never);
}, all);
const level = (page: Page) => page.getByRole("slider", { name: "Bass level" }).first();
const plays = (page: Page) => pretend(page, (p) => p.say({ is: "playback", playback: (p.playback = { ...p.playback, playing: true }) }));
const says = (page: Page, name: string, words: RegExp) => page.waitForFunction(([name, words]) => [...document.querySelectorAll(`[role=slider][aria-label="${name}"]`)].some((e) => new RegExp(words!).test(e.getAttribute("aria-valuetext")!)), [name, words.source]);
const shot = async (page: Page, name: string) => { if (SHOT) await page.screenshot({ path: `${SHOT}/${name}.png` }); };

for (const [view, what] of [["Song", "lying down"], ["Clips", "upright"]] as const) test(`in ${view} a level ${what} stays at what's heard, marks what's coming, and the mark goes with the first move`, async () => {
  const { page, faults } = await gallery.open(`view=${view}&pretend=boxes`);
  await page.setViewportSize({ width: 1080, height: 720 });
  await level(page).waitFor();
  const coming = () => level(page).getAttribute("data-coming"), bubble = level(page).locator(".bubble");
  await waits(page, [{ is: "level", setting: "level", heard: -30, to: 0 }]);
  await says(page, "Bass level", /^−30(\.0)? dB\. Moss changes it to 0(\.0)? dB once you press Play\.$/);
  await plays(page);
  await says(page, "Bass level", /Moss changes it to 0(\.0)? dB at bar 20\.$/);
  assert.equal(await coming(), "up");
  assert.match((await bubble.textContent())!, /^−30(\.0)? dB, Moss: 0(\.0)?\u00a0dB at bar 20$/);
  // The tick stands where the handle will be, and the dashes go from the one to the other.
  const at = (part: string) => level(page).locator(part).evaluate((e, up) => { const b = e.getBoundingClientRect(); return up ? [b.top, b.bottom] : [b.left, b.right]; }, view === "Clips") as Promise<[number, number]>;
  const mid = ([a, b]: [number, number]) => (a + b) / 2, ends = await at(".dashes"), [handle, tick] = [mid(await at(".handle")), mid(await at(".tick"))];
  assert.ok(Math.abs(Math.min(handle, tick) - ends[0]) < 1.5 && Math.abs(Math.max(handle, tick) - ends[1]) < 1.5, `${ends} from ${handle} to ${tick}`);
  await level(page).hover();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await level(page).hover();
  await shot(page, `level-${view}-louder`);
  await waits(page, [{ is: "level", setting: "level", heard: -3, to: -30 }]);
  await says(page, "Bass level", /to −30(\.0)? dB at bar 20/);
  assert.equal(await coming(), "down");
  await shot(page, `level-${view}-quieter`);
  await waits(page, [{ is: "level", setting: "level", heard: -6, to: -4 }]);
  await says(page, "Bass level", /to −4(\.0)? dB at bar 20/);
  assert.equal(await coming(), "near", "only the tick");
  assert.equal(await level(page).locator(".dashes").isVisible(), false);
  await shot(page, `level-${view}-close`);
  // Automation has it now, so its handle is at the waiting value already. Only the words say that it waits.
  await waits(page, [{ is: "level", setting: "level", heard: -12, to: -4, curve: true }]);
  await says(page, "Bass level", /^Left at −4(\.0)? dB\. Automation is moving it\. Moss changes it to −4(\.0)? dB at bar 20\.$/);
  assert.equal(await coming(), null);
  assert.match((await bubble.textContent())!, /, automation, Moss: −4(\.0)?\u00a0dB at bar 20$/);
  await shot(page, `level-${view}-automation`);
  await waits(page, [{ is: "level", setting: "level", heard: -30, to: 0 }]);
  await says(page, "Bass level", /to 0(\.0)? dB at bar 20/);
  await level(page).focus();
  // Unanswered for now: once it's answered, the mark is back until dawai says that nothing waits.
  await pretend(page, (p) => { p.holding = true; });
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction((e) => !e!.hasAttribute("data-coming"), await level(page).elementHandle());
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await answered(page);
  // dawai says it doesn't wait any more, right after it has answered.
  await pretend(page, (p) => p.place(p.playback.place.at, p.playback.place.running));
  await frames(page);
  assert.equal(await coming(), null, "what waited won't come any more");
  assert.match((await level(page).getAttribute("aria-valuetext"))!, /^−29(\.\d+)? dB$/, "one small step from what was heard");
  assert.deepEqual(faults, []);
});

test("a pinned knob has it as its line and a small one says it on pointing, and nothing below moves", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=boxes");
  await page.setViewportSize({ width: 1080, height: 720 });
  const energy = page.getByRole("slider", { name: "Energy" }), note = page.locator(".knob.row .note").first(), below = page.getByRole("button", { name: "Add a macro" });
  await energy.waitFor();
  await plays(page);
  const was = await below.boundingBox();
  for (const [to, heard, name] of [[60, 20, "louder"], [15, 70, "quieter"]] as const) {
    await waits(page, [{ name: "Energy", setting: "value", heard, to }]);
    await page.waitForFunction((words) => document.querySelector(".knob.row .note")?.textContent === words, `${to}\u00a0% at bar 20`); // who is in the hint
    assert.equal(await energy.getAttribute("aria-valuetext"), `${heard} %. Moss changes it to ${to} % at bar 20.`);
    assert.equal(await energy.getAttribute("data-hint"), `${heard} %, Moss: ${to}\u00a0% at bar 20`);
    assert.deepEqual(await below.boundingBox(), was);
    assert.ok(await energy.locator(".dashes").getAttribute("d"));
    await shot(page, `big-${name}`);
  }
  assert.ok(await note.isVisible());
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("small knobs show it too, and Undo that isn't on its way shows nothing", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.setViewportSize({ width: 1080, height: 720 });
  await wholeSong(page);
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  const decay = page.locator(".knob.small").getByRole("slider", { name: "Decay" }).first();
  await decay.waitFor();
  await plays(page);
  const hats = (heard: number, to: number) => waits(page, [{ name: "Hats", setting: "decay", heard, to }]);
  for (const [name, heard, to] of [["louder", 40, 900], ["quieter", 900, 40]] as const) {
    await hats(heard, to);
    await says(page, "Decay", /Moss changes it to .* at bar 20\.$/);
    assert.ok(await decay.locator(".dashes").getAttribute("d"));
    assert.equal(await page.locator(".knob[data-changed]").count(), 0, "it isn't said to be changed already");
    await decay.hover();
    await shot(page, `small-${name}`);
  }
  await pretend(page, (p) => p.say({ is: "waiting", waiting: (p.waiting = p.waiting.map((w) => ({ ...w, undone_by: { number: w.number + 1, who: "p1" } }))) }));
  await frames(page);
  assert.equal(await decay.locator(".tick").getAttribute("d"), "");
  assert.doesNotMatch((await decay.getAttribute("aria-valuetext"))!, /Moss/);
  assert.deepEqual(faults, []);
});

test("the gallery has every way it can look", async () => {
  const { page, faults } = await gallery.open("");
  await page.setViewportSize({ width: 1080, height: 720 });
  const shelf = page.locator("section", { has: page.getByRole("heading", { name: "A change waits for its bar" }) });
  await shelf.scrollIntoViewIfNeeded();
  await settled(page);
  assert.equal(await shelf.locator("[data-coming]").count(), 7);
  if (SHOT) await shelf.screenshot({ path: `${SHOT}/gallery.png` });
  assert.deepEqual(faults, []);
});
