// The sections' row over the bar numbers: naming, renaming, moving and removing the named parts of a song.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const BARS = 32; // the song's 24, and 8 empty ones

async function open(ask = "pretend", bars = BARS) {
  const { page, faults } = await gallery.open(`view=Song&${ask}`), row = page.getByRole("slider", { name: "Sections" }), box = (await row.boundingBox())!;
  const at = (bar: number) => box.x + ((bar - 1) / bars) * box.width, y = box.y + box.height / 2;
  const reads = (what: string) => page.waitForFunction((what) => document.querySelector(".sections-row")?.getAttribute("aria-valuetext") === what, what);
  const drag = async (from: number, to: number) => { await page.mouse.move(at(from), y); await page.mouse.down(); await page.mouse.move(at(to), y, { steps: 4 }); await page.mouse.up(); };
  return { page, faults, row, at, y, reads, drag };
}
/** What was just done has been asked for, answered and drawn. */
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const sections = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((x) => (x.kind === "section" ? [`${x.name} ${x.at}`] : [])).sort());
const clips = (page: Page) => page.evaluate(() => JSON.stringify([...(window as unknown as Its).pretend.song.values()].filter((x) => x.kind === "clip")));
const changes = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.length);

test("add, rename, drag, undo and delete, and no clip moves", async () => {
  const { page, faults, row, at, y, reads, drag } = await open(), was = await clips(page), position = await page.getByRole("timer", { name: "Position" }).textContent();
  const added = page.getByRole("textbox", { name: "Name of the new section" }), renaming = page.getByRole("textbox", { name: "Name of section" });
  await page.mouse.dblclick(at(9.5), y);
  await added.press("Escape");
  await page.mouse.dblclick(at(9.5), y);
  await added.press("Enter"); // no name
  await answered(page);
  assert.equal(await changes(page), 0, "nothing is in the song until it has a name");
  await page.mouse.dblclick(at(9.5), y);
  await added.fill("Drop");
  await added.press("Enter");
  await answered(page);
  assert.deepEqual(await sections(page), ["Drop 32", "Intro 0"]);
  assert.equal(await page.getByRole("timer", { name: "Position" }).textContent(), position, "a click here doesn't jump");

  await row.press("Enter"); // the keyboard is still on its bar
  await renaming.press("Enter"); // nothing typed
  await row.press("Meta+r");
  await renaming.fill("");
  await renaming.press("Enter");
  await answered(page);
  assert.equal(await changes(page), 1);
  await row.press("Alt+ArrowRight");
  await answered(page);
  assert.deepEqual(await sections(page), ["Drop 36", "Intro 0"]);

  await drag(10.1, 17.1);
  await answered(page);
  assert.deepEqual(await sections(page), ["Drop 64", "Intro 0"]);
  const made = await changes(page);
  await page.mouse.move(at(17.1), y); await page.mouse.down(); await page.mouse.move(at(21), y, { steps: 3 }); await page.keyboard.press("Escape"); await page.mouse.up();
  await answered(page);
  assert.equal(await changes(page), made, "Escape drops the drag");
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await sections(page), ["Drop 36", "Intro 0"]);

  await page.mouse.click(at(10.1), y);
  await reads("Bar 10, Drop");
  await row.press("Delete");
  await answered(page);
  assert.deepEqual(await sections(page), ["Intro 0"]);
  assert.equal(await clips(page), was);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("onto another one it stays where it was, an agent's rename loses to what you type, and one off a bar line is drawn there", async () => {
  const { page, faults, row, at, y, reads, drag } = await open();
  await pretend(page, (p) => p.by("a2", { make: { id: "?section", kind: "section", at: 34, name: "Half" } })); // two beats into bar 9
  await settled(page);
  await page.mouse.click(at(9.25), y);
  await reads("Bar 9, Intro");
  await page.mouse.click(at(9.75), y);
  await reads("Bar 9, Half");

  await drag(9.75, 1.75); // onto the bar line where Intro starts
  await says(page, "“Intro” already starts at bar 1, so “Half” stays where it was.");
  await answered(page);
  assert.equal(await changes(page), 0);
  assert.equal(await page.locator(".notice").getByRole("button", { name: "Undo" }).count(), 0);

  await page.mouse.dblclick(at(2), y);
  await page.getByRole("textbox", { name: "Name of the new section" }).fill("Verse"); // on a bar of its own: a new one
  await page.getByRole("textbox", { name: "Name of the new section" }).press("Escape");
  await page.mouse.dblclick(at(1.2), y);
  const field = page.getByRole("textbox", { name: "Name of section" });
  await field.fill("Opening");
  await pretend(page, (p) => { const intro = [...p.song.values()].find((x) => x.kind === "section" && x.at === 0)!; p.by("a2", { set: intro.id, field: "name", now: "Moss’s intro" }); });
  await settled(page);
  assert.equal(await field.inputValue(), "Opening");
  await field.press("Enter");
  await answered(page);
  assert.deepEqual(await sections(page), ["Half 34", "Opening 0"]);

  // Someone removes what's being dragged.
  await page.mouse.move(at(9.75), y); await page.mouse.down(); await page.mouse.move(at(14), y, { steps: 3 });
  await pretend(page, (p) => { const half = [...p.song.values()].find((x) => x.kind === "section" && x.at === 34)!; p.by("a2", { remove: half.id }); });
  await settled(page);
  await page.mouse.up();
  await answered(page);
  assert.equal(await changes(page), 1);
  await row.press("Escape");
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("with no sections and with many it can be read and reached", async () => {
  for (const [ask, bars] of [["state=empty", 8], ["state=big", 308]] as const) {
    const { page, faults, row, at, y } = await open(ask, bars);
    if (ask === "state=big") await page.mouse.click(at(30), y);
    else await row.focus();
    await settled(page);
    assert.deepEqual(await problems(page), [], ask);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});
