// The song's end in Song, on a song that a program sends: the tab "End marker" in the row of sections, and what's after the end.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, loudness, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const { SHOT } = process.env; // a folder for pictures
const BARS = 40; // the ruler shows them all: the song's 32, and 8 empty ones after

const row = (page: Page) => page.getByRole("slider", { name: "Sections" });
const end = (page: Page) => pretend(page, (p) => (p.song.get("song") as { end?: number }).end ?? null);
const said = (page: Page, words: string) => page.waitForFunction((words) => document.querySelector("[aria-label=Sections]")!.getAttribute("aria-valuetext") === words, words);
/** Where the start of a bar is, in the middle of the row's height. */
const at = async (page: Page, bar: number) => { const b = (await row(page).boundingBox())!; return { x: b.x + ((bar - 1) / BARS) * b.width, y: b.y + b.height / 2 }; };
const tab = async (page: Page, bar: number) => { const p = await at(page, bar); return { x: p.x - 3, y: p.y }; };
const drag = async (page: Page, from: number, to: number) => {
  const a = await tab(page, from), b = await tab(page, to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move(b.x, b.y, { steps: 6 });
};
const open = async () => {
  const shown = await gallery.open("view=Song&pretend");
  await shown.page.setViewportSize({ width: 1440, height: 900 });
  await row(shown.page).waitFor();
  await settled(shown.page);
  return shown;
};
const chooseTab = async (page: Page, bar: number) => { const p = await tab(page, bar); await page.mouse.click(p.x, p.y); };
const shot = async (page: Page, name: string) => { if (SHOT) await page.screenshot({ path: `${SHOT}/${name}.png` }); };

test("the tab is dragged by bars, or by beats with Shift, Escape leaves it, and a double-click puts it back", async () => {
  const { page, faults } = await open();
  await chooseTab(page, 33);
  await said(page, "End marker, bar 33, at the last clip");
  await drag(page, 33, 17);
  await page.mouse.up();
  await answered(page);
  assert.equal(await end(page), 64);
  await said(page, "End marker, bar 17, set");
  await drag(page, 17, 25);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered(page);
  assert.equal(await end(page), 64, "Escape leaves it where it was");
  await page.keyboard.down("Shift");
  await drag(page, 17, 17.5); // two beats
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await answered(page);
  assert.equal(await end(page), 66);
  await said(page, "End marker, bar 17, beat 3, set");
  const p = await tab(page, 17.5);
  await page.mouse.dblclick(p.x, p.y);
  await answered(page);
  assert.equal(await end(page), null);
  assert.equal(await page.getByRole("textbox").count(), 0, "no section is named by that");
  assert.deepEqual(faults, []);
});

test("where there's no room for the words, the narrow tab can still be grabbed 20 px left of the line", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  await chooseTab(page, 33);
  await drag(page, 33, 11); // just after "Drop" begins, so the words would cover its name
  await page.mouse.up();
  await answered(page);
  assert.equal(await end(page), 40);
  const from = await at(page, 11), to = await at(page, 13);
  await page.mouse.move(from.x - 20, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x - 20, to.y, { steps: 6 });
  await page.mouse.up();
  await answered(page);
  assert.equal(await end(page), 48);
  assert.deepEqual(faults, []);
});

test("by keyboard the arrows reach it, Option moves it by a bar or a beat, and Delete puts it back", async () => {
  const { page, faults } = await open();
  await chooseTab(page, 33);
  await page.keyboard.press("Alt+ArrowLeft");
  await answered(page);
  assert.equal(await end(page), 124);
  await page.keyboard.press("Alt+Shift+ArrowLeft");
  await answered(page);
  assert.equal(await end(page), 123);
  await page.keyboard.press("Alt+ArrowRight");
  await answered(page);
  assert.equal(await end(page), 124);
  await said(page, "End marker, bar 32, set");
  await page.keyboard.press("ArrowLeft");
  await said(page, "Bar 31");
  await page.keyboard.press("ArrowRight");
  await said(page, "End marker, bar 32, set");
  await page.keyboard.press("ArrowRight");
  await said(page, "Bar 32");
  await page.keyboard.press("ArrowLeft");
  await said(page, "End marker, bar 32, set");
  await page.keyboard.press("Delete");
  await answered(page);
  assert.equal(await end(page), null);
  assert.deepEqual(faults, []);
});

test("the menus set and remove it, what's after it says so, and Export and a new clip do too", async () => {
  const { page, faults } = await open();
  const ruler = page.getByRole("slider", { name: "Place in the song" }), bar = await at(page, 9);
  await page.mouse.click(bar.x + 3, bar.y + 24, { button: "right" });
  await page.getByRole("menuitem", { name: "Set end marker here" }).click();
  await answered(page);
  assert.equal(await end(page), 32);
  await page.locator('canvas[aria-label*="after the end marker"]').first().waitFor();
  const lane = (await page.locator("[data-lane]").nth(2).boundingBox())!; // Chords, whose clip goes on to bar 33
  await page.mouse.move(lane.x + (16 / BARS) * lane.width, lane.y + lane.height / 2);
  await page.getByText("After the end marker. Not played or exported.").first().waitFor();
  assert.deepEqual(await problems(page), []);
  await shot(page, "end-pretend-set");
  await pretend(page, (p) => {
    const chords = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Chords")!.id;
    p.acts = { did: [{ made: { id: "c900", kind: "clip", in: chords, name: "Clip", loop: 4, from: 0, at: 140, for: 4 } }], ids: { "?clip": "c900" } };
  });
  const after = await at(page, 36);
  await page.mouse.dblclick(after.x + 5, lane.y + lane.height / 2);
  await says(page, "It’s after the end marker, so it isn’t heard.");
  await (await loudness(page)).getByRole("button", { name: "Export WAV…" }).click();
  await page.getByText("It ends at bar 9, with no tail.").waitFor();
  await (await loudness(page)).getByRole("button", { name: "Cancel", exact: true }).click();
  await page.keyboard.press("Escape");
  await ruler.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove end marker" }).click();
  await answered(page);
  assert.equal(await end(page), null);
  // Without one it's where the last clip ends, which is the one that was just added.
  await (await loudness(page)).getByRole("button", { name: "Export stems…" }).click();
  await page.getByText("It ends at bar 37, with no tail.").waitFor();
  assert.deepEqual(faults, []);
});

test("an end that waits for its bar leaves the one that's heard, and Export says what's coming", async () => {
  const { page, faults } = await open();
  await pretend(page, (p) => {
    p.by("a2", { set: "song", field: "end", now: 64 });
    p.place(p.playback.place.at, p.playback.place.running, undefined, {}, {}, {}, { song: { end: { is: 96, next: { change: p.number, to: 64 } } } });
  });
  await chooseTab(page, 25);
  await said(page, "End marker, bar 25, set");
  await shot(page, "end-pretend-waits");
  await (await loudness(page)).getByRole("button", { name: "Export WAV…" }).click();
  await page.getByText("It ends at bar 17, with no tail.").waitFor();
  assert.deepEqual(faults, []);
});

test("what waits for a bar after the end says so in Upcoming changes and on the clip's button, and all of it can be read", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.setViewportSize({ width: 1080, height: 700 });
  const tile = page.locator(".tile", { hasText: "Reply" }), state = tile.locator(".state > span:last-child");
  await tile.waitFor();
  await pretend(page, (p) => {
    const all = [...p.song.values()] as { id: `c${number}`; in?: `t${number}`; kind: string; name?: string }[], reply = all.find((x) => x.kind === "clip" && x.name === "Reply")!;
    const late = { who: "a2", held: false, needs: [], loading: [], after_the_end: true as const, tracks: [reply.in!] };
    p.say({ is: "waiting", waiting: (p.waiting = [{ ...late, number: 9001, title: "launch Reply", cue: true, asked: "bar 70", does: [{ launch: reply.id }] }, { ...late, number: 9002, title: "added 3 notes to Bass/Answer", cue: false, asked: "bar 72" }]) });
  });
  const list = page.locator("aside.side");
  if (!(await list.isVisible())) await page.getByRole("button", { name: /^Agents/ }).first().click();
  await list.getByText("bar 72, after the end marker").waitFor();
  await list.getByText("bar 70, after the end marker").waitFor();
  await tile.getByText("After the end marker").waitFor();
  await settled(page);
  assert.ok(await state.evaluate((e) => e.scrollWidth <= e.clientWidth), "the words on the clip aren't cut");
  assert.deepEqual(await problems(page), []);
  await shot(page, "end-waits-after");
  assert.deepEqual(faults, []);
});
