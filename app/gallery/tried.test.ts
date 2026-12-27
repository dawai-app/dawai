// A note that's tried: heard while a key or a note is held in the note editor, let go of however the hold ends, and never in
// the song.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();

/** What was asked about tried notes, in order: a note's pitch and loudness when it begins, and "up" with which it was. */
const asked = (page: Page) => page.evaluate(() => {
  const numbers: number[] = [];
  return (window as unknown as Its).pretend.heard.flatMap((m) => {
    if (m.is === "try_note") return [`${m.pitch} at ${m.velocity}, ${numbers.push(m.note)}`];
    return m.is === "let_go_note" ? [`up ${numbers.indexOf(m.note) + 1}`] : [];
  });
});
/** Waits until so many were asked, and answered. */
const many = (page: Page, n: number) => page.waitForFunction((n) => {
  const { pretend } = window as unknown as Its;
  return pretend.heard.filter((m) => m.is === "try_note" || m.is === "let_go_note").length >= n && !pretend.unanswered;
}, n);
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length);
const notices = (page: Page) => page.locator(".notice");

/** “Answer” on Bass below Clips, 16 beats from side to side. Its first note is C2 (36) at beat 0.5. */
async function open() {
  const { page, faults } = await gallery.open("view=Clips&pretend"), area = page.locator(".editor .notes .area"), keys = page.locator(".editor .notes .strip-rows");
  await area.locator("canvas").first().waitFor();
  await settled(page);
  const box = (await area.boundingBox())!, strip = (await keys.boundingBox())!, scrolled = await page.locator(".notes .rows").evaluate((e) => e.scrollTop);
  const x = (beat: number) => box.x + (beat / 16) * box.width, y = (pitch: number) => box.y + (127 - pitch) * 12 + 6 - scrolled;
  const key = async (pitch: number) => { await page.mouse.move(strip.x + 10, y(pitch)); };
  return { page, faults, x, y, key, keys };
}

test("a key at the left plays while it's down, a drag along the keys plays one note for each, and nothing is changed", async () => {
  const { page, faults, key } = await open();
  await key(40);
  await page.mouse.down();
  await many(page, 1);
  assert.deepEqual(await asked(page), ["40 at 96, 1"]);
  await key(42);
  await key(42); // the same key again is no new note
  await many(page, 3);
  assert.deepEqual(await problems(page), []);
  await page.mouse.up();
  await many(page, 4);
  assert.deepEqual(await asked(page), ["40 at 96, 1", "up 1", "42 at 96, 2", "up 2"]);
  assert.equal(await edits(page), 0);
  assert.deepEqual(faults, []);
});

test("a held key is let go on Escape, a lost pointer, leaving the app and leaving the editor", async () => {
  const { page, faults, key } = await open();
  const ways: (() => Promise<unknown>)[] = [
    () => page.keyboard.press("Escape"),
    () => page.evaluate(() => dispatchEvent(new PointerEvent("pointercancel", { pointerId: 1 }))),
    () => page.evaluate(() => dispatchEvent(new Event("blur"))),
    () => page.keyboard.press("1"), // to Song, where the editor is closed
  ];
  for (const [i, way] of ways.entries()) {
    await key(40);
    await page.mouse.down();
    await many(page, 2 * i + 1);
    await way();
    await many(page, 2 * i + 2);
    await page.mouse.up();
  }
  assert.deepEqual(await asked(page), ways.flatMap((_, i) => [`40 at 96, ${i + 1}`, `up ${i + 1}`]));
  assert.deepEqual(faults, []);
});

test("a note pressed plays, a drag to another pitch plays that once, and Escape lets go of it for good", async () => {
  const { page, faults, x, y } = await open();
  await page.mouse.move(x(0.6), y(36));
  await page.mouse.down();
  await page.mouse.move(x(2.6), y(36), { steps: 4 }); // only in time
  await page.mouse.move(x(2.6), y(38)); // in one go: each pitch on the way would be played
  await many(page, 3);
  await page.keyboard.press("Escape");
  await many(page, 4);
  await page.mouse.move(x(2.6), y(41), { steps: 4 });
  await page.mouse.up();
  await settled(page);
  const all = await asked(page), loud = all[0]!.match(/ at (\d+)/)![1];
  assert.deepEqual(all, [`36 at ${loud}, 1`, "up 1", `38 at ${loud}, 2`, "up 2"]);
  assert.equal(await edits(page), 0);
  assert.deepEqual(faults, []);
});

test("a new note plays while it's drawn, and one added by keyboard plays a short one", async () => {
  const { page, faults, x, y } = await open();
  await page.mouse.move(x(3), y(45));
  await page.mouse.down();
  await page.mouse.move(x(4), y(45), { steps: 4 });
  await many(page, 1);
  assert.deepEqual(await asked(page), ["45 at 96, 1"]);
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.mouse.up();
  await many(page, 2);
  await page.locator(".notes .rows").focus();
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Enter");
  await many(page, 4); // it ends by itself
  assert.deepEqual((await asked(page)).slice(2), ["46 at 96, 2", "up 2"]);
  assert.deepEqual(faults, []);
});

test("the keyboard plays a note whose pitch it changes, and not one it only moves in time", async () => {
  const { page, faults, x, y } = await open();
  await page.mouse.click(x(0.6), y(36));
  await many(page, 2);
  const key = async (name: string, n: number) => {
    await pretend(page, (p) => { p.acts = { did: [] }; });
    await page.keyboard.press(name);
    await page.waitForFunction((n) => { const { pretend } = window as unknown as Its; return pretend.heard.filter((m) => m.is === "edit").length === n && !pretend.unanswered; }, n);
    await settled(page);
  };
  await key("Alt+ArrowRight", 1);
  await key("Alt+ArrowUp", 2);
  await many(page, 4);
  assert.deepEqual((await asked(page)).slice(2).map((a) => a.replace(/ at \d+/, "")), ["37, 2", "up 2"]);
  assert.deepEqual(faults, []);
});

test("painting on drums plays the row's note once, however far it goes, clearing plays nothing, and the row's name plays it", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.locator(".editor .notes").waitFor();
  const drums = await page.evaluate(() => {
    const t = (window as unknown as Its).dawai.known().music!.tracks.find((t) => t.rows)!;
    return { name: t.name, note: t.rows![0]!.note, row: t.rows![0]!.name };
  });
  await page.getByRole("button", { name: drums.name, exact: true }).first().click();
  const name = page.locator(".notes .strip-rows").getByTitle(drums.row, { exact: true });
  await name.waitFor();
  await settled(page);
  await name.hover();
  await page.mouse.down();
  await many(page, 1);
  assert.equal(await name.locator("..").getAttribute("class"), "down");
  assert.deepEqual(await problems(page), []);
  await page.mouse.up();
  await many(page, 2);
  assert.deepEqual(await asked(page), [`${drums.note} at 96, 1`, "up 1"]);

  // A sixteenth of the clip with no hit of this row near it, and one with a hit at its start.
  const clip = await page.evaluate((note) => {
    const t = (window as unknown as Its).dawai.known().music!.tracks.find((t) => t.rows)!, c = t.clips.find((c) => c)!;
    return { beats: c.beats, hits: c.notes.flatMap((n) => (n.pitch === note ? [n.at] : [])) };
  }, drums.note);
  const boxes = Array.from({ length: clip.beats * 4 }, (_, i) => i / 4);
  const empty = boxes.find((at) => clip.hits.every((h) => Math.abs(h - at) > 0.2))!, full = boxes.find((at) => clip.hits.some((h) => Math.abs(h - at) < 0.05))!;
  const area = (await page.locator(".notes .area").boundingBox())!, row = (await name.locator("..").boundingBox())!;
  const drag = async (at: number) => {
    await page.mouse.move(area.x + ((at + 0.1) / clip.beats) * area.width, row.y + row.height / 2);
    await page.mouse.down();
    await page.mouse.move(area.x + area.width - 4, row.y + row.height / 2, { steps: 10 });
    await pretend(page, (p) => { p.acts = { did: [] }; });
    await page.mouse.up();
    await settled(page);
    await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered);
  };
  await drag(full); // it clears
  assert.equal((await asked(page)).length, 2);
  await drag(empty); // it paints
  await many(page, 4);
  assert.deepEqual((await asked(page)).slice(2), [`${drums.note} at 96, 2`, "up 2"]);
  assert.equal(await edits(page), 2);
  assert.deepEqual(faults, []);
});

test("it says why nobody hears a note, and stops saying it once one is heard", async () => {
  const { page, faults, key } = await open();
  const press = async (n: number) => { await key(40); await page.mouse.down(); await many(page, 2 * n - 1); await page.mouse.up(); await many(page, 2 * n); };
  await pretend(page, (p) => { p.unheard = "muted"; });
  await press(1);
  await says(page, "“Bass” is muted, so you don’t hear it.");
  await pretend(page, (p) => { p.unheard = "not soloed"; });
  await press(2);
  await says(page, "Another track is soloed, so you don’t hear “Bass”.");
  assert.equal(await notices(page).count(), 1);
  assert.deepEqual(await problems(page), []);
  // That pressed Escape for the notice, and Escape shuts the panel first. With it back, the notice is said again.
  await page.locator("[data-panel=toggle] button", { hasText: "Show" }).click();
  await page.locator(".editor .notes .area canvas").first().waitFor();
  await settled(page);
  await press(3);
  await says(page, "Another track is soloed, so you don’t hear “Bass”.");
  await pretend(page, (p) => { p.unheard = undefined; });
  await press(4);
  await notices(page).waitFor({ state: "detached" });
  await pretend(page, (p) => { p.refusal = { wrong: "The song plays with its sound off", fix: "Press “Unmute” first" }; });
  await press(5);
  await says(page, "You didn’t hear it. The song plays with its sound off. Press “Unmute” first.");
  assert.deepEqual(faults, []);
});
