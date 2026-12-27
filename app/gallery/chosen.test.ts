// What a window tells dawai that the person has chosen, for agents to know what "this" is.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";
import { pretend, type Its } from "./pretending.ts";
import { mastered } from "../link/songs.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
/** Waits until this is what was said last. */
const says = async (page: Page, what: object) => {
  const last = JSON.stringify({ is: "chosen", ...what }), said = () => pretend(page, (p) => JSON.stringify(p.chosen));
  await page.waitForFunction((last) => JSON.stringify((window as unknown as Its).pretend.chosen.at(-1)) === last, last, { timeout: 5000 }).catch(async () => assert.fail(`${last} isn't the last of ${await said()}`));
};

test("each kind that's chosen by hand is told, and nothing that the window picks itself", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), ids = await page.evaluate(() => {
    const { tracks } = (window as unknown as Its).dawai.known().music!, bass = tracks.find((t) => t.name === "Bass")!, { clip } = bass.placed[0]!;
    return { bass: bass.id, drums: tracks.find((t) => t.name === "Drums")!.id, answer: clip.id!, notes: clip.notes.map((n) => n.id!), reply: bass.clips.find((c) => c?.name === "Reply")!.id!, filter: bass.nodes.find((n) => n.name === "Filter")!.id };
  });
  await pretend(page, (p) => { p.delay = 30; }); // or its answers would come while the key is still down
  // “Answer” is in bars 9 to 24 of 40.
  const box = (await page.getByRole("group", { name: "Bass, clips" }).boundingBox())!, x = (bar: number) => box.x + ((bar - 1) / 40) * box.width, y = box.y + box.height / 2;
  await page.mouse.move(x(2.5), y);
  await page.mouse.down();
  await page.mouse.move(x(4.5), y, { steps: 6 });
  await page.mouse.up();
  await says(page, { ids: [ids.bass], from: 4, to: 16 });
  assert.equal(await pretend(page, (p) => p.chosen.length), 1, "nothing before that: the track it opened with doesn't count");

  await page.mouse.dblclick(x(10), y);
  await says(page, { ids: [ids.answer] });
  const editor = page.locator(".editor");
  await editor.locator(".notes .rows").focus();
  await page.keyboard.press("ControlOrMeta+a");
  await says(page, { ids: ids.notes });
  await editor.getByRole("tab", { name: "Sound", exact: true }).click();
  await editor.locator(`[data-box-id="${ids.filter}"] b`).first().click();
  await says(page, { ids: [ids.filter] });
  await page.mouse.click(x(10), y);
  await says(page, { ids: [ids.answer] });
  // Another track's box is still marked there, and a press on a clip chooses that clip all the same.
  await editor.locator(`[data-box-id="${ids.filter}"] b`).first().click();
  await says(page, { ids: [ids.filter] });
  await page.locator(`[data-track-name="${ids.drums}"]`).click();
  await says(page, { ids: [ids.answer] });
  await page.mouse.click(x(10), y);
  await page.waitForTimeout(600); // twice as long as it waits before it tells
  await says(page, { ids: [ids.answer] });

  await page.keyboard.press("2");
  await page.locator(".tile", { hasText: "Reply" }).click();
  await says(page, { ids: [ids.reply] });
  await page.locator(".names").getByRole("button", { name: "Drums" }).click();
  await says(page, { ids: [ids.drums] });
  await page.locator(".names").getByRole("button", { name: "Bass" }).click();
  await says(page, { ids: [ids.filter] }); // the box is on screen again, in the Sound tab
  await page.locator(".editor").getByRole("tab", { name: "Notes", exact: true }).click();
  await says(page, { ids: [ids.bass] }); // the notes chosen above are in a clip that isn't on screen now
  await page.keyboard.press("3");
  await wholeSong(page);
  await page.locator(`[aria-label="Bass: sound"] [data-box]`, { hasText: "Filter" }).locator("b").first().click();
  await says(page, { ids: [ids.filter] });

  await pretend(page, (p) => { p.acts = { did: [{ made: { id: "t900", kind: "track", name: "New", colour: 1, order: 99 } } as never], ids: { "?track": "t900" } as never }; });
  await page.keyboard.press("ControlOrMeta+t");
  await says(page, { ids: [] });
  assert.deepEqual(faults, []);
});

test("Master is told like a track, and so is a box on it", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master");
  await page.getByRole("button", { name: "Master: show its sound" }).click();
  await says(page, { ids: ["main"] });
  await page.locator(`.editor .patch [data-box-id="${mastered().limiter}"] b`).first().click();
  await says(page, { ids: [mastered().limiter] });
  assert.deepEqual(faults, []);
});
