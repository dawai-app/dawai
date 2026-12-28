// Where a cable has a knob, a level or a pan, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
type Swings = Record<string, Record<string, [number, number]>>;
/** dawai says where the song is, and with `swings` where cables have the watched settings. */
const says = async (page: Page, swings?: Swings) => {
  await page.evaluate((swings) => (window as unknown as Its).pretend.place(41, 41, undefined, {}, {}, {}, undefined, swings), swings);
  await frames(page);
};
const watches = (page: Page, id: string, yes = true) => page.waitForFunction(([id, yes]) => (window as unknown as Its).pretend.watched.includes(id as string) === yes, [id, yes] as const);
const open = async () => {
  const got = await gallery.open("view=Sound&pretend=racks");
  await got.page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Bass", exact: true }).click();
  await answered(got.page);
  return got;
};
const hand = (page: Page, slider: string) => page.locator(`[data-part="chain"][data-box-id="${ids.filter}"]`).getByRole("slider", { name: slider }).locator("path.hand").getAttribute("d");
const cutoff = (page: Page) => page.locator(`[data-part="chain"][data-box-id="${ids.filter}"]`).getByRole("slider", { name: "Cutoff" });
/** It changes at most twice a second, so it's waited for. */
const hint = (page: Page, words: string) => page.waitForFunction(([id, words]) => document.querySelector(`[data-part="chain"][data-box-id="${id}"] [role=slider][aria-label=Cutoff]`)?.getAttribute("data-hint") === words, [ids.filter, words] as const, { timeout: 10_000 })
  .catch(async () => assert.equal(await cutoff(page).getAttribute("data-hint"), words));

test("a mapped knob's hand goes where the macro has it, its number stays, and a hand starts from what's set", async () => {
  const { page, faults } = await open();
  await watches(page, ids.filter);
  const set = await hand(page, "Cutoff");

  await says(page, { [ids.filter]: { cutoff: [800, 800] } });
  await hint(page, "Mapped: Energy, now 800 Hz");
  assert.notEqual(await hand(page, "Cutoff"), set);
  assert.equal(await cutoff(page).getAttribute("data-value"), "420 Hz");
  assert.equal(await cutoff(page).getAttribute("aria-valuetext"), "420 Hz, mapped: Energy");
  assert.equal((await cutoff(page).getAttribute("aria-description"))?.includes("now") ?? false, false);

  await says(page, { [ids.filter]: { cutoff: [800, 2100] } });
  await hint(page, "Mapped: Energy, now 800 Hz to 2.1 kHz");
  assert.deepEqual(await problems(page), []);
  const there = await hand(page, "Cutoff");
  await says(page); // without the field it all stays
  assert.equal(await hand(page, "Cutoff"), there);

  // A key moves it from 420 Hz, not from where the hand is.
  await cutoff(page).press("ArrowUp");
  await answered(page);
  const turned = (await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "turn" ? m.all : [])))) as { now?: number }[];
  assert.ok(turned.length && turned.every((t) => t.now! > 420 && t.now! < 500), JSON.stringify(turned));

  await says(page, {}); // nothing swings: it's drawn where it's set
  await page.waitForFunction((id) => !document.querySelector(`[data-part="chain"][data-box-id="${id}"] [role=slider][aria-label=Cutoff]`)!.getAttribute("data-hint")?.includes("now"), ids.filter);
  assert.deepEqual(faults, []);
});

test("a level and a pan get a line and a bar, and only what's in sight is asked for", async () => {
  const { page, faults } = await open();
  const strip = await page.evaluate((bass) => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()];
    const energy = all.find((t) => t.kind === "node" && t.name === "Energy")!.id, level = all.find((t) => t.kind === "node" && t.in === bass && t.is === "level")!.id;
    p.restart([...all, ...["level", "pan"].map((into, i) => ({ id: `w${900 + i}`, kind: "cable", from: energy, to: level, into, amount: 6 }) as never)]);
    return level as string;
  }, ids.bass);
  await watches(page, strip);
  const level = page.locator(".graph-end .level .slot"), pan = page.locator(".graph-end .amount .slot"), number = await level.getAttribute("data-value");
  await says(page, { [strip]: { level: [-20, -6], pan: [30, 30] } });
  await page.locator(".graph-end .level .slot[data-swing]").waitFor();
  assert.equal(await level.getAttribute("data-value"), number);
  for (const slot of [level, pan]) assert.ok(await slot.evaluate((e) => (e as HTMLElement).dataset.live !== undefined), "a line where it is");
  assert.equal(await pan.evaluate((e) => e.hasAttribute("data-swing")), false, "one value has no bar");
  assert.deepEqual(await problems(page), []);

  await page.keyboard.press("1"); // Song, where the filter isn't
  await settled(page);
  await watches(page, ids.filter, false);
  assert.deepEqual(faults, []);
});
