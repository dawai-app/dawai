// The panel for tempo, signature and key, on a song that a program sends it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says } from "./pretending.ts";

const gallery = theGallery();
/** Paused exactly where bar 9 starts, with a clip from beat 40: on a line in 4/4, and off one once bar 9 is in 7/8. */
async function open(scene = "") {
  const opened = await gallery.open(`view=Song&pretend=${scene}`), { page } = opened;
  await pretend(page, (p) => {
    const track = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.by("a2", { make: { id: "?c", kind: "clip", in: track, name: "Late", loop: 4, from: 0, at: 40, for: 4 } });
    p.playback = { ...p.playback, turn: p.playback.turn + 1, place: { at: 32, running: 32 } };
    p.say({ is: "playback", playback: p.playback });
  });
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "9.1");
  return opened;
}
const button = (page: Page) => page.getByRole("button", { name: /: tempo, signature and key$/ });
const panel = (page: Page) => page.getByRole("dialog", { name: "Tempo, signature and key" });
/** What has been asked to change the song. */
const changes = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as { pretend: { unanswered: number } }).pretend.unanswered); await settled(page); };
const music = (page: Page) => pretend(page, (p) => JSON.stringify([...p.song.values()].filter((x) => x.kind === "clip" || x.kind === "note")));

test("7/8 from bar 9 moves the bar lines, counts the clips left off them, and removing it puts all back", async () => {
  const { page, faults } = await open(), before = await music(page), bars = () => page.evaluate(() => (window as unknown as { dawai: { known: () => { music: { time: { ticksAtBarBeat: (bar: number, beat: number) => number } } } } }).dawai.known().music.time.ticksAtBarBeat(12, 1) / 960);
  assert.equal(await bars(), 44);
  await button(page).click();
  await panel(page).getByRole("button", { name: "Change from bar 9 on: the signature" }).click();
  await answered(page);
  const signature = panel(page).getByRole("region", { name: "Signature" }), top = signature.getByRole("textbox", { name: "Beats in a bar" });
  await signature.getByText("From bar 9").waitFor();
  await top.fill("7");
  await top.press("Enter");
  await says(page, "1 clip no longer starts on a bar line.");
  await signature.getByRole("combobox", { name: "Length of a beat" }).selectOption("8");
  await answered(page);
  assert.equal(await bars(), 42.5);
  await page.waitForFunction(() => document.querySelector(".topbar .facts")!.closest("button")!.dataset.hint!.includes("7/8"));
  assert.deepEqual(await problems(page), []);
  // The check tries the notice's Escape, which the panel takes first and closes on.
  await button(page).click();
  await signature.getByRole("button", { name: "Remove this change: the signature" }).click();
  await answered(page);
  assert.equal(await bars(), 44);
  await signature.getByRole("button", { name: "Change from bar 9 on: the signature" }).waitFor();
  await page.locator(".notice", { hasText: "bar line" }).waitFor({ state: "detached" }); // nothing is off a line any more
  assert.equal(await music(page), before, "no clip or note changed");
  assert.deepEqual(faults, []);
});

test("the notice's Undo takes back that change, and the notice goes", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice", { hasText: "1 clip no longer starts on a bar line." });
  await button(page).click();
  await panel(page).getByRole("button", { name: "Change from bar 9 on: the signature" }).click();
  await panel(page).getByRole("textbox", { name: "Beats in a bar" }).fill("7");
  await panel(page).getByRole("textbox", { name: "Beats in a bar" }).press("Enter");
  await notice.getByRole("button", { name: "Undo" }).click();
  await notice.waitFor({ state: "detached" });
  await button(page).and(page.locator('[data-hint*=" 4/4 "]')).waitFor();
  assert.deepEqual(faults, []);
});

test("a typed tempo is one edit, on Enter or a click elsewhere, and Escape puts the old one back", async () => {
  const { page, faults } = await open(), tempo = panel(page).getByRole("textbox", { name: "In the song" });
  // The panel puts the keyboard on its first field, "Now", a moment after it opens.
  const openIt = async () => { await button(page).click(); await panel(page).locator("input:focus").waitFor(); };
  await openIt();
  await tempo.fill("200");
  assert.equal((await changes(page)).length, 0, "not on each key");
  await tempo.press("Escape");
  assert.equal(await tempo.inputValue(), "120");
  assert.equal(await panel(page).isVisible(), true);
  await tempo.press("Escape");
  await panel(page).waitFor({ state: "hidden" });
  assert.equal((await changes(page)).length, 0);
  await openIt();
  await tempo.fill("5");
  await tempo.press("Enter");
  await panel(page).getByText("From 20 to 400").waitFor();
  await tempo.blur();
  assert.equal(await tempo.inputValue(), "120");
  await tempo.fill("200");
  await tempo.press("Enter");
  await answered(page);
  assert.equal((await changes(page)).length, 1);
  await tempo.fill("90");
  await page.mouse.click(1100, 800); // outside the panel, which stands under the button
  await panel(page).waitFor({ state: "hidden" });
  await answered(page);
  assert.deepEqual((await changes(page)).map((s) => s.map((x) => "set" in x && [x.field, x.now])), [[["bpm", 200]], [["bpm", 90]]]);
  await button(page).and(page.locator('[data-hint*="90 bpm"]')).waitFor();
  assert.deepEqual(faults, []);
});

test("the key, what comes next, and what dawai refuses, in a narrow window", async () => {
  const { page, faults } = await open();
  await page.setViewportSize({ width: 1080, height: 900 });
  await pretend(page, (p) => {
    p.by("a2", { set: "song", field: "key", now: "Gb major" }, { make: { id: "?t", kind: "tempo", at: 48, bpm: 140, then: "hold" } });
  });
  await button(page).click();
  const key = panel(page).getByRole("combobox", { name: "Key" }), mode = panel(page).getByRole("combobox", { name: "Mode" });
  await panel(page).getByText("At bar 13: 140 bpm").waitFor();
  assert.equal(await key.inputValue(), "G♭");
  assert.equal((await changes(page)).length, 0, "opening it changes nothing");
  await mode.selectOption("minor");
  await answered(page);
  assert.equal(await key.inputValue(), "F♯");
  await panel(page).getByRole("radio", { name: "Glide to it" }).click();
  await answered(page);
  assert.deepEqual(await problems(page), []);
  await key.selectOption("No key");
  await answered(page);
  assert.equal(await mode.count(), 0);
  await pretend(page, (p) => { p.refusal = { wrong: "Moss is changing it right now" }; });
  await key.selectOption("D♭");
  await panel(page).getByRole("alert").getByText("Moss is changing it right now.").waitFor();
  assert.equal(await key.inputValue(), "No key");
  assert.deepEqual((await changes(page)).map((s) => s.map((x) => "set" in x && x.now)), [["F# minor"], ["line"], [undefined], ["Db major"]]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/** 7/8 from bar 9, in the ruler's own row. */
async function marked() {
  const opened = await open(), { page } = opened;
  await pretend(page, (p) => p.by("a2", { make: { id: "?s", kind: "signature", at: 32, top: 7, bottom: 8 } }));
  const row = page.getByRole("slider", { name: "Tempo and signature changes" });
  await row.waitFor();
  await settled(page);
  return { ...opened, row };
}
/** A beat, as a place on the screen in the row. */
async function place(page: Page, beat: number) {
  const box = (await page.getByRole("slider", { name: "Tempo and signature changes" }).boundingBox())!;
  const share = await page.evaluate((beat) => {
    const { time, bars } = (window as unknown as { dawai: { known: () => { music: { bars: number; time: { ticksAtBarBeat: (bar: number, beat: number) => number } } } } }).dawai.known().music;
    return (beat * 960) / time.ticksAtBarBeat(bars + 9, 1); // the whole song shows, with 8 empty bars after it
  }, beat);
  return { x: box.x + share * box.width, y: box.y + box.height / 2 };
}

test("a mark is dragged to another bar with one request on letting go, and Escape asks for none", async () => {
  const { page, faults } = await marked();
  // The mark snaps to the bar lines the song has without it, which are 4/4 all along: bar 13 is then at beat 48. The 13 in the
  // ruler is at 46 until the drop, halfway between two of them, where a pixel's rounding decides.
  const before = await music(page), from = await place(page, 32), to = await place(page, 48);
  await page.mouse.move(from.x + 3, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x + 3, to.y, { steps: 5 });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await settled(page);
  assert.equal((await changes(page)).length, 0, "Escape asks for nothing");
  await page.mouse.move(from.x + 3, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x + 3, to.y, { steps: 5 });
  assert.equal((await changes(page)).length, 0, "nothing before letting go");
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => {
    const id = [...p.song.values()].find((x) => x.kind === "signature" && x.at > 0)!.id;
    p.acts = { did: [{ set: id, field: "at", was: 32, now: 48 }] };
  });
  await page.mouse.up();
  await answered(page);
  assert.deepEqual((await changes(page)).map((s) => s.map((x) => "do" in x && x.do === "move_marks" && x.moves.map((m) => m.at))), [[[48]]]);
  await page.waitForFunction(() => document.querySelector(".marks-row")!.getAttribute("aria-valuetext") === "7/8 at bar 13");
  assert.equal(await music(page), before, "no clip or note changed");
  assert.deepEqual(faults, []);
});

test("a click on a mark opens the panel for its place, and a typed tempo is one edit, in a narrow window", async () => {
  const { page, faults } = await marked();
  await page.setViewportSize({ width: 1080, height: 900 });
  await pretend(page, (p) => p.looping({ now: { from: 0, to: 16, on: true, by: "a2", switched_by: "a2" } }));
  await settled(page);
  await pretend(page, (p) => p.by("a2", ...[33, 34, 35].map((at, i) => ({ make: { id: `?t${i}` as const, kind: "tempo" as const, at: at + 3, bpm: 140 + i, then: "line" as const } }))));
  await settled(page);
  assert.deepEqual(await problems(page), [], "marks close together");
  const at = await place(page, 32);
  await page.mouse.click(at.x + 3, at.y);
  const tempo = panel(page).getByRole("textbox", { name: "In the song" });
  await panel(page).getByRole("region", { name: "Signature" }).getByText("From bar 9").waitFor();
  assert.equal(await tempo.evaluate((e) => e === document.activeElement), true);
  assert.deepEqual(await problems(page), [], "the panel");
  const before = (await changes(page)).length;
  await tempo.fill("90");
  await page.mouse.click(200, 500); // beside the panel
  await panel(page).waitFor({ state: "hidden" });
  await answered(page);
  assert.equal((await changes(page)).length, before + 1);
  assert.deepEqual(faults, []);
});

test("the notice about clips goes once they're on a line again, whoever puts them there", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice", { hasText: "1 clip no longer starts on a bar line." });
  const make = async () => {
    await button(page).click();
    await panel(page).getByRole("button", { name: "Change from bar 9 on: the signature" }).click();
    await panel(page).getByRole("textbox", { name: "Beats in a bar" }).fill("7");
    await panel(page).getByRole("textbox", { name: "Beats in a bar" }).press("Enter");
    await notice.waitFor();
    await page.keyboard.press("Escape");
    await panel(page).waitFor({ state: "hidden" });
    await answered(page);
  };
  await make();
  await page.keyboard.press("Meta+z");
  await notice.waitFor({ state: "detached" });
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((x) => x.kind === "signature" && x.at > 0)!.id }));
  await make();
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((x) => x.kind === "signature" && x.at > 0)!.id }));
  await notice.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});
