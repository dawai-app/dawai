// The sections' row over the bar numbers: naming, renaming, moving and removing the named parts of a song.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const BARS = 40; // the song's 32, and 8 empty ones
const SONG = ["Break 96", "Drop 32", "Intro 0"]; // bars 25, 9 and 1

async function open(ask = "pretend", bars = BARS) {
  const { page, faults } = await gallery.open(`view=Song&${ask}`), row = page.getByRole("slider", { name: "Sections" }), box = (await row.boundingBox())!;
  const at = (bar: number) => box.x + ((bar - 1) / bars) * box.width, y = box.y + box.height / 2;
  const reads = (what: string) => page.waitForFunction((what) => document.querySelector(".sections-row")?.getAttribute("aria-valuetext") === what, what);
  const drag = async (from: number, to: number) => { await page.mouse.move(at(from), y); await page.mouse.down(); await page.mouse.move(at(to), y, { steps: 4 }); await page.mouse.up(); };
  return { page, faults, row, at, y, reads, drag };
}
const named = (...more: string[]) => [...SONG, ...more].sort();
/** What was just done has been asked for, answered and drawn. */
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const sections = (page: Page) => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((x) => (x.kind === "section" ? [`${x.name} ${x.at}`] : [])).sort());
const clips = (page: Page) => page.evaluate(() => JSON.stringify([...(window as unknown as Its).pretend.song.values()].filter((x) => x.kind === "clip")));
const changes = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.changes.length);

test("add, rename, drag, undo and delete, and no clip moves", async () => {
  const { page, faults, row, at, y, reads, drag } = await open(), was = await clips(page), position = await page.getByRole("timer", { name: "Position" }).textContent();
  const added = page.getByRole("textbox", { name: "Name of the new section" }), renaming = page.getByRole("textbox", { name: "Name of section" });
  await page.mouse.dblclick(at(13.5), y);
  await added.press("Escape");
  await page.mouse.dblclick(at(13.5), y);
  await added.press("Enter"); // no name
  await answered(page);
  assert.equal(await changes(page), 0, "nothing is in the song until it has a name");
  await page.mouse.dblclick(at(13.5), y);
  await added.fill("Build");
  await added.press("Enter");
  await answered(page);
  assert.deepEqual(await sections(page), named("Build 48"));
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
  assert.deepEqual(await sections(page), named("Build 52"));

  await drag(14.1, 17.1);
  await answered(page);
  assert.deepEqual(await sections(page), named("Build 64"));
  const made = await changes(page);
  await page.mouse.move(at(17.1), y); await page.mouse.down(); await page.mouse.move(at(21), y, { steps: 3 }); await page.keyboard.press("Escape"); await page.mouse.up();
  await answered(page);
  assert.equal(await changes(page), made, "Escape drops the drag");
  await page.keyboard.press("Control+z");
  await answered(page);
  assert.deepEqual(await sections(page), named("Build 52"));

  await page.mouse.click(at(14.1), y);
  await reads("Bar 14, Build");
  await row.press("Delete");
  await answered(page);
  assert.deepEqual(await sections(page), SONG);
  assert.equal(await clips(page), was);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("onto another one it takes its place, an agent's rename loses to what you type, and one off a bar line is drawn there", async () => {
  const { page, faults, row, at, y, reads, drag } = await open();
  await pretend(page, (p) => p.by("a2", { make: { id: "?section", kind: "section", at: 50, name: "Half" } })); // two beats into bar 13
  await settled(page);
  // It's drawn where it starts, halfway through the bar: that's where its edge can be taken.
  const takes = async (bar: number) => { await page.mouse.move(at(bar), y); return row.evaluate((e) => (e as HTMLElement).style.cursor); };
  assert.deepEqual([await takes(13), await takes(13.5)], ["", "ew-resize"]);
  await page.mouse.click(at(13.75), y);
  await reads("Bar 13, Half");

  // Onto the bar line where Drop starts: it takes Drop's place, which dawai does.
  await pretend(page, (p) => {
    const all = [...p.song.values()], half = all.find((x) => x.kind === "section" && x.at === 50)!, drop = all.find((x) => x.kind === "section" && x.at === 32)!;
    p.acts = { did: [{ gone: drop }, { set: half.id, field: "at", was: 50, now: 32 }] };
  });
  await drag(13.75, 9.25);
  await says(page, "“Half” took the place of “Drop” at bar 9.");
  await answered(page);
  assert.deepEqual(await sections(page), ["Break 96", "Half 32", "Intro 0"]);
  assert.deepEqual(await page.evaluate(() => (window as unknown as Its).pretend.changes.map((m) => (m.is === "edit" ? m.steps.map((x) => ("do" in x ? x.do : "")) : []))), [["move_marks"]]);
  await page.locator(".notice").getByRole("button", { name: "Undo" }).click();
  await answered(page);
  assert.deepEqual(await sections(page), ["Break 96", "Drop 32", "Half 50", "Intro 0"]);

  await page.mouse.dblclick(at(5.5), y);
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
  assert.deepEqual(await sections(page), ["Break 96", "Drop 32", "Half 50", "Opening 0"]);

  // Someone removes what's being dragged.
  await page.mouse.move(at(13.75), y); await page.mouse.down(); await page.mouse.move(at(18), y, { steps: 3 });
  await pretend(page, (p) => { const half = [...p.song.values()].find((x) => x.kind === "section" && x.at === 50)!; p.by("a2", { remove: half.id }); });
  await settled(page);
  await page.mouse.up();
  await answered(page);
  assert.equal(await changes(page), 2); // the move and the name: nothing for the drag
  await row.press("Escape");
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("with no sections and with many it can be read and reached", async () => {
  const empty = await open();
  await pretend(empty.page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "section" ? [{ remove: x.id }] : []))));
  await empty.row.focus();
  await empty.reads("Double-click to name a part of the song");
  const many = await open("state=big", 308);
  await many.page.mouse.click(many.at(30), many.y);
  for (const { page, faults } of [empty, many]) {
    await settled(page);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("a notice with Undo goes when its change is undone by the keys", async () => {
  const { page, faults, y, at, drag } = await open();
  await pretend(page, (p) => {
    const all = [...p.song.values()], intro = all.find((x) => x.kind === "section" && x.at === 0)!, drop = all.find((x) => x.kind === "section" && x.at === 32)!;
    p.acts = { did: [{ gone: drop }, { set: intro.id, field: "at", was: 0, now: 32 }] };
  });
  await page.mouse.move(at(1), y);
  await drag(1.2, 9.2);
  const notice = page.locator(".notice", { hasText: "took the place of" });
  await notice.waitFor();
  await answered(page);
  await page.keyboard.press("Control+z");
  await notice.waitFor({ state: "detached" });
  assert.deepEqual(await sections(page), SONG);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("a section's menu and ⌘A select its bars on every track, and a click doesn't", async () => {
  const { page, faults, row, at, y, reads } = await open(), was = await clips(page), position = await page.getByRole("timer", { name: "Position" }).textContent();
  const tracks = await page.locator("[data-lane]").evaluateAll((all) => all.map((e) => (e as HTMLElement).dataset.lane!));
  assert.ok(tracks.length > 1);
  const lane = () => page.evaluate(() => (document.activeElement as HTMLElement | null)?.dataset.lane);
  const first = tracks[0]!;
  /** ⌘D there asks for bars 9 to 24, which are Drop's, on every track. */
  const duplicates = async () => {
    const before = await changes(page);
    await pretend(page, (p) => { p.acts = { did: [] }; }); // what it does isn't the stand-in's to know
    await page.keyboard.press("Meta+d");
    await answered(page);
    const steps = await page.evaluate((from) => (window as unknown as Its).pretend.changes.slice(from).flatMap((m) => (m.is === "edit" ? m.steps : [])), before);
    const [step] = steps as unknown as { do: string; tracks: string[]; from: number; until: number; to: number; along: string }[];
    assert.deepEqual([steps.length, step?.do, step?.from, step?.until, step?.to, step?.along], [1, "copy_bars", 32, 96, 96, "song"]);
    assert.deepEqual(step!.tracks.toSorted(), tracks.toSorted());
  };

  await page.mouse.click(at(10), y, { button: "right" });
  await page.getByRole("menuitem", { name: "Select its bars" }).click();
  await settled(page);
  assert.equal(await lane(), first);
  assert.equal(await page.getByRole("menu").count(), 0);
  assert.deepEqual(await problems(page), []);
  await page.locator(`[data-lane="${first}"]`).focus(); // `problems` takes the keyboard
  await duplicates();

  await page.keyboard.press("Escape");
  await page.mouse.click(at(10), y);
  await reads("Bar 9, Drop");
  await page.keyboard.press("Meta+a");
  await settled(page);
  assert.equal(await lane(), first);
  await duplicates();

  assert.equal(await clips(page), was);
  assert.equal(await page.getByRole("timer", { name: "Position" }).textContent(), position, "nothing jumps");
  // A click only chooses the name, so Delete takes only that.
  await page.mouse.click(at(10), y);
  await reads("Bar 9, Drop");
  await row.press("Delete");
  await answered(page);
  assert.deepEqual(await sections(page), ["Break 96", "Intro 0"]);
  assert.equal(await clips(page), was);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
