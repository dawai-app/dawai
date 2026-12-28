// Selecting several tracks by their names, and muting, soloing, removing and mixing them together.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
type Step = { set?: string; field?: string; now?: unknown; remove?: string };
/** The steps of every edit that was asked for. */
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps as object[]] : []))) as Promise<Step[][]>;
/** The settings of each drag that was let go. */
const drags = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "let_go" ? [m.all as object[]] : []))) as Promise<Step[][]>;
const solos = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "solo" || m.is === "unsolo" ? [`${m.is} ${"track" in m ? m.track : ""}`] : [])));
const bar = (page: Page) => page.locator(".about-bar .several");
const shift = (at: Locator) => at.click({ modifiers: ["Shift"] });
/** The ids of the tracks whose names show as selected, wherever on screen. */
const selected = (page: Page) => page.evaluate(() => [...new Set([...document.querySelectorAll<HTMLElement>("[data-track-name][data-selected], .mx-name[data-selected]")].map((e) => e.dataset.select!.slice(6)))].sort());

async function open(view: string, scene = "sends") {
  const { page, faults } = await gallery.open(`view=${view}&pretend=${scene}`);
  await page.getByRole("slider", { name: "Bass level" }).first().waitFor();
  await answered(page);
  const tracks = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.tracks.map((t) => ({ id: t.id, name: t.name })));
  const id = (name: string) => tracks.find((t) => t.name === name)!.id;
  /** A track's name in a part of the window. */
  const name = (track: string, within = "main") => page.locator(`${within} [data-select="track:${id(track)}"]`).first();
  /** The mixer is a press of X away, in the panel below. A press on a name there opens the track in its place. */
  const show = async (part: string) => {
    if (part !== ".mx" || await page.locator(".mx").count()) return;
    await page.keyboard.press("x");
    await page.locator(".mx").waitFor();
  };
  return { page, faults, id, name, show, tracks };
}

for (const [view, parts] of [["Song", [".head", ".mx"]], ["Clips", [".clips .names"]], ["Sound", [".graph-rail", ".mx"]]] as const) {
  test(`Shift-click on a name selects the track in ${view}, a plain press selects nothing, and Escape lets go`, async () => {
    const { page, faults, id, name, show } = await open(view);
    for (const part of parts) {
      await show(part);
      await shift(name("Bass", part));
      assert.deepEqual(await selected(page), [id("Bass")]);
      assert.equal(await bar(page).count(), 0, "one alone needs no bar");
      await shift(name("Perc", part));
      await page.mouse.move(700, 100);
      await bar(page).getByText("2 tracks selected").waitFor();
      assert.deepEqual(await selected(page), [id("Bass"), id("Perc")].sort());
      await shift(name("Perc", part));
      assert.deepEqual(await selected(page), [id("Bass")]);
      await shift(name("Perc", part));
      await page.keyboard.press("Escape");
      assert.deepEqual(await selected(page), []);
      await shift(name("Bass", part));
      await shift(name("Perc", part));
      await name("Bass", part).click();
      assert.deepEqual(await selected(page), [], "a plain press on a selected name");
    }
    // The chosen track, the first, has a mark of its own, which gives way to the selected edge.
    for (const part of parts) {
      await show(part);
      const first = name("Bass", part);
      await shift(first);
      assert.match(await first.evaluate((e) => getComputedStyle(e).boxShadow), / 0px 0px 0px 2px inset$/, `${part}: the chosen one, selected`);
      await page.keyboard.press("Escape");
    }
    assert.deepEqual(await edits(page), [], "selecting changes nothing");
    await shift(name("Bass", parts[0]));
    await shift(name("Perc", parts[0]));
    await page.mouse.move(700, 100);
    await answered(page);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
  });
}

test("a level, pan or send of a selected track moves those of all selected, as one drag", async () => {
  const { page, faults, name } = await open("Clips");
  await shift(name("Bass", ".names"));
  await shift(name("Perc", ".names"));
  let count = 0;
  for (const slider of ["Bass level", "Bass pan", "Bass to Room"]) {
    const at = page.getByRole("slider", { name: slider, exact: true }).first(), box = (await at.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x, y + 30, { steps: 5 });
    await page.mouse.up();
    await answered(page);
    const since = (await drags(page)).slice(count);
    count += since.length;
    assert.equal(since.length, 1, slider);
    assert.equal(since[0]!.length, 2, slider);
    assert.equal(new Set(since[0]!.map((s) => s.set)).size, 2, slider);
    assert.equal((await selected(page)).length, 2, `${slider}: they stay selected`);
  }
  // Delete puts back the one that has the keyboard, and no other: like a double-click, it isn't a hand's move.
  const before = (await edits(page)).length;
  // Not the level: the drag took it down by more than Delete may raise it again.
  await page.getByRole("slider", { name: "Bass pan", exact: true }).first().press("Delete");
  await answered(page);
  assert.deepEqual((await edits(page)).slice(before).map((e) => e.map((s) => [s.field, s.now])), [[["set.pan", 0]]]);
  assert.equal((await selected(page)).length, 2);
  assert.deepEqual(faults, []);
});

test("\"Mute\" and \"Solo\" in the bar are for all of them, mute as one change, and they stay selected", async () => {
  const { page, faults, id, name } = await open("Song");
  await shift(name("Bass", ".head"));
  await shift(name("Perc", ".head"));
  await page.mouse.move(700, 100);
  await bar(page).getByRole("button", { name: "Mute", exact: true }).click();
  await answered(page);
  const [mute, ...more] = await edits(page);
  assert.deepEqual([mute!.map((s) => [s.field, s.now]), more.length], [[["set.mute", true], ["set.mute", true]], 0]);
  await bar(page).getByRole("button", { name: "Unmute", exact: true }).click();
  await answered(page);
  assert.deepEqual((await edits(page))[1]!.map((s) => s.now), [false, false]);
  await bar(page).getByRole("button", { name: "Solo", exact: true }).click();
  await answered(page);
  await bar(page).getByRole("button", { name: "Unsolo", exact: true }).waitFor();
  assert.deepEqual((await solos(page)).sort(), [`solo ${id("Bass")}`, `solo ${id("Perc")}`].sort());
  assert.equal((await selected(page)).length, 2);
  assert.deepEqual(faults, []);
});

test("by keyboard: \"Select\" in a track's menu, and \"Remove 2\" there or ⌫ takes both as one change", async () => {
  const { page, faults, id, name, tracks } = await open("Sound");
  const choose = async (at: Locator, item: string) => {
    await at.press("Meta+Enter");
    await page.getByRole("menuitem", { name: item }).press("Enter");
    await answered(page);
  };
  const bass = name("Bass", ".graph-rail"), perc = name("Perc", ".graph-rail");
  await choose(bass, "Select");
  await choose(perc, "Select");
  await bar(page).getByText("2 tracks selected").waitFor();
  await bass.press("Meta+Enter");
  for (const item of [/^Mute 2/, /^Solo 2/, /^Deselect/, /^Remove 2/]) await page.getByRole("menuitem", { name: item }).waitFor();
  await page.keyboard.press("Escape");
  await bass.press("Backspace");
  await says(page, "Removed 2 tracks");
  await answered(page);
  assert.deepEqual((await edits(page)).map((e) => e.map((s) => s.remove).sort()), [[id("Bass"), id("Perc")].sort()]);
  await perc.waitFor({ state: "detached" });
  assert.equal(await bar(page).count(), 0);
  assert.equal(await page.locator("main [data-track-name]:focus").count(), 1, "the keyboard is on a name that's left");
  assert.ok(tracks.length > 2);
  assert.deepEqual(faults, []);
});

test("Master can't be among them, and one an agent removes is let go", async () => {
  const { page, faults, id, name } = await open("Sound");
  await shift(name("Bass", ".graph-rail"));
  await shift(name("Perc", ".graph-rail"));
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((r) => r.kind === "track" && (r as { name?: string }).name === "Perc")!.id } as never));
  await answered(page);
  assert.deepEqual(await selected(page), [id("Bass")]);
  assert.equal(await bar(page).count(), 0);
  await shift(page.locator(".graph-rail [data-track-name=main]"));
  assert.deepEqual(await selected(page), []);
  assert.deepEqual(faults, []);
});
