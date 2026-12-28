// Mute, and a box's switch or choice, while a change to it waits for its bar: they show what's heard, say what's coming, and a
// first press works on what's shown.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();

/** Moss sets this for bar 20, on the Bass's own Mute or on its filter. The song has it at once, and `heard` is what's still
 *  heard. Or, with no `heard`, nothing waits any more. */
const waits = (page: Page, one: { setting: "mute" | "kind"; to: boolean | string; heard?: boolean | string }) => page.evaluate((one) => {
  const p = (window as unknown as Its).pretend, song = () => [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[];
  const bass = song().find((x) => x.kind === "track" && x.name === "Bass")!.id, synth = song().find((x) => x.kind === "node" && x.is === "notes" && x.in === bass)!.id;
  const node = song().find((x) => x.kind === "node" && (one.setting === "mute" ? x.is === "mute" && x.in === bass : x.is === "filter" && x.in === synth))!.id;
  if (one.heard === undefined) p.say({ is: "waiting", waiting: (p.waiting = []) });
  else {
    p.by("a2", { set: node, field: `set.${one.setting}`, now: one.to } as never);
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "waits", tracks: [bass as never], cue: false, asked: "bar 20", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
  }
  p.place(p.playback.place.at, p.playback.place.running, undefined, {}, {}, {}, one.heard === undefined ? undefined : { [node]: { [`set.${one.setting}`]: { is: one.heard, next: { change: p.number, to: one.to } } } } as never);
}, one);
const plays = (page: Page) => pretend(page, (p) => p.say({ is: "playback", playback: (p.playback = { ...p.playback, playing: true }) }));
const mute = (page: Page) => page.locator("button.mute[aria-label^='Mute Bass']").first();
/** The Mute button as a person sees and hears it, once it reads so. */
const reads = async (page: Page, words: "Mute" | "Muted", later: string) => {
  const want = { words, pressed: words === "Muted", name: later ? `Mute Bass. ${later}.` : "Mute Bass", hint: later || null, edge: later ? "dashed" : "none" };
  await page.waitForFunction((label) => [...document.querySelectorAll("button.mute")].some((e) => e.getAttribute("aria-label") === label), want.name);
  await settled(page);
  assert.deepEqual(await mute(page).evaluate((e) => ({ words: e.textContent, pressed: e.getAttribute("aria-pressed") === "true", name: e.getAttribute("aria-label"), hint: e.getAttribute("data-hint"), edge: getComputedStyle(e).outlineStyle })), want);
};
/** What a press asked for, while dawai hasn't answered. Then it answers, and says that nothing waits any more. */
const presses = async (page: Page, press: () => Promise<void>) => {
  await pretend(page, (p) => { p.holding = true; });
  const had = await pretend(page, (p) => p.changes.length);
  await press();
  await page.waitForFunction((had) => (window as unknown as Its).pretend.changes.length > had, had);
  return async () => {
    await pretend(page, (p) => { p.holding = false; p.answer(); });
    await answered(page);
    return pretend(page, (p) => { const m = p.changes.at(-1)!; return m.is === "edit" ? m.steps.map((s) => ("set" in s ? { field: s.field, now: s.now } : s)) : [{ field: (m as { field: string }).field, now: (m as { now: unknown }).now }]; });
  };
};

for (const view of ["Song", "Clips"] as const) test(`in ${view} Mute says what's heard with a dashed edge, and a press is the opposite of that`, async () => {
  const { page, faults } = await gallery.open(`view=${view}&pretend=boxes`);
  await page.setViewportSize({ width: 1080, height: 720 });
  await mute(page).waitFor();
  const silent = () => page.getByRole("slider", { name: "Bass level" }).first().evaluate((e) => !!e.closest(".level.muted"));
  await waits(page, { setting: "mute", heard: false, to: true });
  await reads(page, "Mute", "Moss mutes it once you press Play");
  await plays(page);
  await reads(page, "Mute", "Moss mutes it at bar 20");
  assert.equal(await silent(), false, "it's still sounding");
  await mute(page).hover();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // The song has it muted already, and the press asks for it all the same.
  let done = await presses(page, () => mute(page).click());
  await reads(page, "Muted", "");
  assert.equal(await silent(), true);
  assert.deepEqual(await done(), [{ field: "set.mute", now: true }]);
  await waits(page, { setting: "mute", to: true });
  await reads(page, "Muted", "");
  // The other way round.
  await waits(page, { setting: "mute", heard: true, to: false });
  await reads(page, "Muted", "Moss unmutes it at bar 20");
  assert.equal(await silent(), true, "it isn't sounding yet");
  assert.deepEqual(await problems(page), []);
  done = await presses(page, () => mute(page).click());
  await reads(page, "Mute", "");
  assert.equal(await silent(), false);
  assert.deepEqual(await done(), [{ field: "set.mute", now: false }]);
  assert.deepEqual(faults, []);
});

test("an arrow key moves a choice one along, and at its end asks for nothing", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.setViewportSize({ width: 1080, height: 720 });
  await wholeSong(page);
  await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter/ }).click();
  const kind = page.getByRole("slider", { name: "Kind" }).first();
  await kind.waitFor();
  await plays(page);
  await waits(page, { setting: "kind", heard: "Low", to: "High" });
  await page.waitForFunction(() => document.querySelector("[role=slider][aria-label=Kind]")?.getAttribute("aria-valuetext") === "Low. Moss changes it to High at bar 20.");
  await kind.focus();
  // It's at the first choice already, so the change still waits.
  const had = await pretend(page, (p) => p.changes.length);
  for (const key of ["ArrowDown", "ArrowLeft", "PageDown"]) await page.keyboard.press(key);
  await answered(page);
  assert.equal(await pretend(page, (p) => p.changes.length), had);
  assert.equal(await kind.getAttribute("aria-valuetext"), "Low. Moss changes it to High at bar 20.");
  // One along from what's heard, not from what waits.
  const done = await presses(page, () => page.keyboard.press("ArrowUp"));
  assert.deepEqual(await done(), [{ field: "set.kind", now: "Band" }]);
  assert.deepEqual(faults, []);
});

test("a choice has its hand at what's heard, says what's coming, and picking that is asked for", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes");
  await page.setViewportSize({ width: 1080, height: 720 });
  await wholeSong(page);
  await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter/ }).click();
  const kind = page.getByRole("slider", { name: "Kind" }).first();
  await kind.waitFor();
  await plays(page);
  await waits(page, { setting: "kind", heard: "Low", to: "High" });
  await page.waitForFunction(() => document.querySelector("[role=slider][aria-label=Kind]")?.getAttribute("aria-valuetext") === "Low. Moss changes it to High at bar 20.");
  assert.match((await kind.getAttribute("data-hint"))!, /^Low, Moss: High at bar 20$/);
  assert.ok(await kind.locator(".dashes").getAttribute("d"));
  await kind.focus();
  // The very value that waits, which the song has already: End is the last of the choices.
  const done = await presses(page, () => page.keyboard.press("End"));
  await page.waitForFunction(() => document.querySelector("[role=slider][aria-label=Kind]")?.getAttribute("aria-valuetext") === "High");
  assert.deepEqual(await done(), [{ field: "set.kind", now: "High" }]);
  await waits(page, { setting: "kind", to: "High" });
  await frames(page);
  assert.equal(await kind.locator(".tick").getAttribute("d"), "");
  assert.deepEqual(faults, []);
});
