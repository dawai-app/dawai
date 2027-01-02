// "Bounce to sample" beside the note tools and in a box's menu, against a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { half, answered, says, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery(), NAME = "Bounce to sample";
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "make_sample" ? [{ ...m.bars, tail: m.tail }] : [])));
const ENDS = ["Cut at the last bar", "Let it ring out", "Loop, keeping the ring"];
const button = (page: Page) => page.locator(".editor").getByRole("button", { name: NAME });

test("beside the note tools it records the clip's bars, and the sample is in the browser until it's undone", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), sample = page.getByRole("complementary", { name: "Browser" }).getByText("Sample of bars 9-24");
  // “Answer” is in bars 9 to 24.
  await button(page).waitFor();
  assert.equal(await button(page).locator("..").getAttribute("data-hint"), "Records bars 9–24 of Bass, with its effects");
  await button(page).click();
  const menu = page.getByRole("menu", { name: NAME });
  await menu.waitFor();
  assert.deepEqual(await menu.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.children[1]!.textContent)), ENDS);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  if (!(await menu.isVisible())) await button(page).click();
  await menu.getByRole("menuitem", { name: ENDS[2] }).click();
  await says(page, "Made “Sample of bars 9-24”. It’s in the browser.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ first: 9, last: 24, tail: "wrap" }]);
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await half(page, "Files").click();
  await sample.waitFor();
  await page.locator(".notice", { hasText: "Made “Sample" }).getByRole("button", { name: "Undo" }).click();
  await sample.waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a clip in Clips is recorded once round from there too", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend&tab=notes");
  await button(page).waitFor();
  assert.match((await button(page).locator("..").getAttribute("data-hint"))!, /^Bounces the clip “.+” once, with the effects of /);
  await button(page).click();
  await page.getByRole("menu", { name: NAME }).getByRole("menuitem", { name: ENDS[2] }).click();
  await says(page, "Made “Once round”. It’s in the browser.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ tail: "wrap" }]);
  assert.deepEqual(faults, []);
});

test("a clip in Clips and a row are recorded once round, and an empty one says why it can't be", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend"), menu = page.getByRole("menu"), line = menu.getByRole("menuitem", { name: `${NAME}…` });
  const [clip, row] = await page.evaluate(() => {
    const { tracks, rows } = (window as unknown as Its).dawai.known().music!, t = tracks.findIndex((t) => t.clips[0]);
    return [{ t, id: tracks[t]!.clips[0]!.id! }, { id: rows![0]!.id }] as const;
  });
  const of = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "make_sample" ? [[m.of, m.bars, m.tail]] : [])));
  const inSlot = page.locator(`.clips [data-slot="${clip.t}:0"]`), inRow = page.getByRole("button", { name: /^Launch scene 1(,|$)/ });
  for (const [on, end] of [[inSlot.locator("[data-item]"), 2], [inRow, 1]] as const) {
    await on.click({ button: "right" });
    await line.click();
    const ends = page.getByRole("menu", { name: NAME });
    await ends.waitFor();
    assert.deepEqual(await ends.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.children[1]!.textContent)), ENDS);
    await ends.getByRole("menuitem", { name: ENDS[end] }).click();
    await says(page, "Made “Once round”. It’s in the browser.");
    await answered(page);
  }
  assert.deepEqual(await of(), [[clip.id, undefined, "wrap"], [row.id, undefined, "keep"]]);

  // A row with nothing in it, and a clip without notes.
  await page.evaluate((id) => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()];
    pretend.song.set("r900" as never, { id: "r900", kind: "row", name: "Row 90", order: 900 } as never);
    for (const x of all) if (x.kind === "note" && x.in === id) pretend.song.delete(x.id);
    pretend.whole();
  }, clip.id);
  await page.getByRole("button", { name: /^Launch scene \d+/ }).last().click({ button: "right" });
  assert.equal(await line.getAttribute("data-hint"), "This scene has no clips.");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await inSlot.locator("[data-item]").click({ button: "right" });
  assert.equal(await line.getAttribute("data-hint"), "This clip has no notes.");
  assert.deepEqual(faults, []);
});

test("a clip in Song is recorded by its bars, and is asked where its menu was", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), lane = (await page.getByRole("group", { name: "Bass, clips" }).boundingBox())!;
  // 40 bars are in sight, with “Answer” in bars 9 to 24.
  const at = { x: lane.x + (11.5 / 40) * lane.width, y: lane.y + lane.height / 2 };
  await page.mouse.click(at.x, at.y, { button: "right" });
  await page.getByRole("menuitem", { name: `${NAME}…` }).click();
  const ends = page.getByRole("menu", { name: NAME });
  await ends.waitFor();
  const box = (await ends.boundingBox())!;
  assert.ok(Math.abs(box.x - at.x) < 2, `it's where the menu was: ${box.x} and ${at.x}`);
  await ends.getByRole("menuitem", { name: ENDS[0] }).click();
  await says(page, "Made “Sample of bars 9-24”. It’s in the browser.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ first: 9, last: 24, tail: undefined }]);
  assert.deepEqual(faults, []);
});

test("a box's menu takes the loop, and says what to do without one", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend"), box = page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter(,|$)/ }), menu = page.getByRole("menu"), item = menu.getByRole("menuitem", { name: `${NAME}…` });
  await wholeSong(page);
  const opens = async () => { await box.focus(); await page.keyboard.press("ControlOrMeta+Enter"); await item.waitFor(); };
  await opens();
  assert.equal(await item.getAttribute("data-hint"), "Select some bars in Song, or turn on the loop.");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  await page.evaluate(() => (window as unknown as Its).pretend.looping({ now: { from: 32, to: 48, on: true, by: "p1" } }));
  await settled(page);
  await opens();
  assert.equal(await item.getAttribute("data-cannot"), null);
  await item.click();
  // The same question, at the box.
  const ends = page.getByRole("menu", { name: NAME });
  await ends.waitFor();
  const [at, under] = [(await ends.boundingBox())!, (await box.boundingBox())!];
  assert.ok(Math.abs(at.x - under.x) < 60, `it's at the box: ${at.x} and ${under.x}`);
  await ends.getByRole("menuitem", { name: ENDS[1] }).click();
  await says(page, "Made “Sample of bars 9-12”. It’s in the browser.");
  await answered(page);
  assert.deepEqual(await asked(page), [{ first: 9, last: 12, tail: "keep" }]);
  assert.deepEqual(await problems(page), []); // it closes the notice, so it's last
  assert.deepEqual(faults, []);
});
