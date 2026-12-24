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
const button = (page: Page) => page.getByRole("button", { name: /^Tempo, signature and key: / });
const panel = (page: Page) => page.getByRole("dialog", { name: "Tempo, signature and key" });
/** What has been asked to change the song. */
const changes = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as { pretend: { unanswered: number } }).pretend.unanswered); await settled(page); };
const music = (page: Page) => pretend(page, (p) => JSON.stringify([...p.song.values()].filter((x) => x.kind === "clip" || x.kind === "note")));

test("7/8 from bar 9 moves the bar lines, counts the clips left off them, and removing it puts all back", async () => {
  const { page, faults } = await open(), before = await music(page), bars = () => page.evaluate(() => (window as unknown as { dawai: { known: () => { music: { time: { ticksAtBarBeat: (bar: number, beat: number) => number } } } } }).dawai.known().music.time.ticksAtBarBeat(12, 1) / 960);
  assert.equal(await bars(), 44);
  await button(page).click();
  await panel(page).getByRole("button", { name: "Change the signature from bar 9 on" }).click();
  await answered(page);
  const signature = panel(page).getByRole("region", { name: "Signature" }), top = signature.getByRole("textbox", { name: "Beats in a bar" });
  await signature.getByText("From bar 9").waitFor();
  await top.fill("7");
  await top.press("Enter");
  await says(page, "1 clip no longer starts on a bar line.");
  await signature.getByRole("combobox", { name: "Length of a beat" }).selectOption("8");
  await answered(page);
  assert.equal(await bars(), 42.5);
  await page.waitForFunction(() => document.querySelector(".topbar .facts")!.textContent!.includes("7/8"));
  assert.deepEqual(await problems(page), []);
  // The check tries the notice's Escape, which the panel takes first and closes on.
  await button(page).click();
  await signature.getByRole("button", { name: "Remove this signature change" }).click();
  await answered(page);
  assert.equal(await bars(), 44);
  await signature.getByRole("button", { name: "Change the signature from bar 9 on" }).waitFor();
  await page.locator(".notice", { hasText: "bar line" }).waitFor({ state: "detached" }); // nothing is off a line any more
  assert.equal(await music(page), before, "no clip or note changed");
  assert.deepEqual(faults, []);
});

test("the notice's Undo takes back that change, and the notice goes", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice", { hasText: "1 clip no longer starts on a bar line." });
  await button(page).click();
  await panel(page).getByRole("button", { name: "Change the signature from bar 9 on" }).click();
  await panel(page).getByRole("textbox", { name: "Beats in a bar" }).fill("7");
  await panel(page).getByRole("textbox", { name: "Beats in a bar" }).press("Enter");
  await notice.getByRole("button", { name: "Undo" }).click();
  await notice.waitFor({ state: "detached" });
  await button(page).and(page.locator('[title*=" 4/4 "]')).waitFor();
  assert.deepEqual(faults, []);
});

test("a typed tempo is one edit, on Enter or a click elsewhere, and Escape puts the old one back", async () => {
  const { page, faults } = await open(), tempo = panel(page).getByRole("textbox", { name: "Tempo" });
  const openIt = async () => { await button(page).click(); await tempo.waitFor(); };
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
  await page.mouse.click(700, 500);
  await panel(page).waitFor({ state: "hidden" });
  await answered(page);
  assert.deepEqual((await changes(page)).map((s) => s.map((x) => "set" in x && [x.field, x.now])), [[["bpm", 200]], [["bpm", 90]]]);
  await button(page).and(page.locator('[title*="90 bpm"]')).waitFor();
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
