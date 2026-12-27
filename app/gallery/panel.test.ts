// Song's panel at the bottom: how it opens and closes, that what runs along the song lines up with it, and adding a clip.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const name = (page: Page, of: string) => page.locator(".song-track .track-name", { hasText: new RegExp(`^${of}$`) });
const focused = (page: Page) => page.evaluate(() => document.activeElement?.textContent);

test("by keyboard: a name opens the panel, a clip that's selected shows in Notes, and Escape gives the keyboard back to the name", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), panel = page.locator(".editor"), shows = (clip: string) => panel.getByRole("group", { name: `${clip}, notes` }).waitFor();
  assert.equal(await panel.count(), 0, "it starts closed");
  await name(page, "Bass").focus();
  await page.keyboard.press("Enter");
  await shows("Answer");
  assert.equal(await name(page, "Bass").getAttribute("aria-expanded"), "true");
  // Another clip on the lane, from beat 48.
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()], named = (n: string) => all.findLast((x) => "name" in x && x.name === n)!; // the one on the song
    pretend.by("a2", { set: named("Answer").id, field: "for", now: 14 }, { make: { id: "?c" as never, kind: "clip", in: named("Bass").id, name: "Late", loop: 4, from: 0, at: 48, for: 4 } });
  });
  await settled(page);
  await page.getByRole("group", { name: /^Bass, clips/ }).focus();
  await page.keyboard.press("Meta+ArrowRight");
  await page.keyboard.press("Meta+ArrowRight");
  await shows("Late");
  await panel.locator(".notes .rows").focus();
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "detached" });
  assert.equal(await focused(page), "Bass");
  // Another name shows that track, the same one again closes it, and so does Close.
  await name(page, "Bass").click();
  await name(page, "Drums").click();
  await page.getByRole("region", { name: "Drums editor" }).waitFor();
  await name(page, "Drums").click();
  await panel.waitFor({ state: "detached" });
  await name(page, "Drums").click();
  await panel.getByRole("button", { name: "Close", exact: true }).click();
  await panel.waitFor({ state: "detached" });
  assert.equal(await focused(page), "Drums");
  assert.deepEqual(faults, []);
});

test("Automation and Fills keep to the bars of the song above, also zoomed and in a narrow window", async () => {
  const { page, faults } = await gallery.open("view=Song&state=lanes&open=bass&tab=automation"), above = page.locator('[data-lane="bass"] canvas').first();
  const lines = async (lane: string) => {
    await settled(page);
    const [a, b] = [(await above.boundingBox())!, (await page.locator(`.along-song .lane.${lane} canvas`).first().boundingBox())!];
    assert.deepEqual([b.x, b.width], [a.x, a.width], lane);
  };
  await lines("auto");
  await page.keyboard.press("+");
  await page.keyboard.press("+");
  await page.setViewportSize({ width: 1080, height: 720 });
  await lines("auto");
  await page.locator(".editor").getByRole("tab", { name: "Stutter" }).click();
  await lines("fills");
  assert.deepEqual(faults, []);
});

test("Add a clip asks for one on the song, in the playhead's bar", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), panel = page.locator(".editor");
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
    pretend.by("a2", ...all.flatMap((x) => (x.kind === "clip" && x.in === bass ? [{ remove: x.id }] : [])));
    pretend.acts = { did: [] }; // it knows no music: what it's asked is what's looked at
  });
  await name(page, "Bass").click();
  await panel.getByRole("button", { name: "Add a clip" }).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "edit"));
  const steps = await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])));
  assert.deepEqual(steps.map((s) => ("do" in s && s.do === "put_clip" ? [(s.to as { at: number }).at, (s.to as { for: number }).for] : s)), [[40, 4]]);
  assert.deepEqual(faults, []);
});

test("Escape closes the panel from a track's name and from the timeline: a selection goes first, and a notice after", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&said=keep-nothing"), panel = page.locator(".editor"), notice = page.locator(".notice"), lane = page.locator('[data-lane="bass"]');
  await name(page, "Bass").click(); // closes it
  await name(page, "Bass").click();
  await panel.waitFor();
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "detached" });
  assert.deepEqual([await focused(page), await notice.count()], ["Bass", 1]);
  // With clips selected and the keyboard on the name, and again from the timeline.
  await name(page, "Bass").click();
  await lane.focus();
  await page.keyboard.press("Meta+a");
  await name(page, "Bass").focus();
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await panel.count(), 1, "the first press lets go of the clips");
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "detached" });
  await name(page, "Bass").click();
  await lane.focus();
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "detached" });
  assert.deepEqual([await focused(page), await notice.count()], ["Bass", 1]);
  await page.keyboard.press("Escape");
  await notice.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("Add player's menu opens again after one of its two was picked", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass"), add = page.getByRole("button", { name: "Add player" }), menu = page.getByRole("menu", { name: "Add player" });
  for (let n = 0; n < 2; n++) {
    await add.click();
    await menu.getByRole("menuitem", { name: "Vary the notes" }).click();
    await menu.waitFor({ state: "hidden" });
  }
  assert.deepEqual(faults, []);
});
