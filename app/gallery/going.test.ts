// A track that's removed for later stays on the screen while it's heard: what can be pressed there, and how it ends.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, pretend, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const open = (view: string, more = "") => gallery.open(`view=${view}&pretend=going${more}`);
/** What was just done has been asked for, answered and drawn. */
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "hello" ? [] : [m as { is: string; number?: number; track?: string }])).map(({ is, number, track }) => ({ is, ...(number !== undefined && { number }), ...(track && { track }) })));

test("in Song: Stop and Solo ask, the rest says why not, and Cancel takes back exactly that change", async () => {
  const { page, faults } = await open("Song", "&open=bass"), words = page.locator(".song-track.leaving .goes-words");
  await words.waitFor();
  assert.equal(await words.innerText(), "Goes at bar 20");
  assert.deepEqual(await problems(page), []);
  const row = page.locator(".song-track.leaving"), name = row.locator(".track-name");
  assert.match((await name.getAttribute("aria-label"))!, /^Bass, goes at bar 20, asked for by Moss$/);
  assert.equal(await row.getByRole("button", { name: "Mute Bass" }).getAttribute("title"), "Bass goes at bar 20.");
  await page.getByRole("heading", { name: "Bass goes at bar 20, so it can’t be changed." }).waitFor();
  // Its keys do nothing: Delete, Duplicate, a copy after it and Mute.
  await name.focus();
  for (const key of ["Delete", "Control+d", "m"]) await page.keyboard.press(key);
  await answered(page);
  assert.deepEqual(await asked(page), []);
  await row.getByRole("button", { name: "Solo Bass" }).click();
  await answered(page);
  await page.getByRole("button", { name: "Clear solo" }).waitFor();
  const [track, number] = await pretend(page, (p) => [p.waiting[0]!.tracks[0]!, p.waiting[0]!.number] as const);
  await name.focus();
  await page.locator(".editor").getByRole("button", { name: "Cancel, so it stays" }).click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "solo", track }, { is: "cancel", number }]);
  await page.locator(".song-track.leaving").waitFor({ state: "detached" });
  assert.equal(await page.locator(".song-track", { hasText: "Bass" }).count(), 1);
  assert.equal(await page.locator(".editor").getByRole("tab", { name: "Sound" }).count(), 1, "its editors are back");
  assert.deepEqual(faults, []);
});

test("in Clips: Stop asks for the stop, the name's menu has Cancel, and when it lands it's gone without a notice", async () => {
  const { page, faults } = await open("Clips"), strip = page.locator(".strip.leaving");
  await strip.locator(".goes-words").waitFor();
  assert.deepEqual(await problems(page), []);
  const track = await pretend(page, (p) => p.waiting[0]!.tracks[0]!);
  await page.getByRole("button", { name: "Stop Bass" }).click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "stop", track }]);
  // Its level and pan are turned all the same, by a drag, a key and a double-click, and stay where they were left.
  const level = strip.getByRole("slider", { name: "Bass level" }), pan = strip.getByRole("slider", { name: "Bass pan" });
  const at = async () => [await level.getAttribute("aria-valuenow"), await pan.getAttribute("aria-valuenow")].map(Number);
  const [was] = await at(), box = (await level.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 + 30, { steps: 3 });
  await page.mouse.up();
  await pan.press("ArrowRight");
  await answered(page);
  const [lower, right] = await at();
  assert.ok(lower! < was! && right! > 50, `${was} to ${lower}, pan ${right}`);
  await pan.dblclick();
  await answered(page);
  assert.deepEqual(await at(), [lower, 50]);
  const sent = await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "turn" || m.is === "let_go" || m.is === "edit" ? [m.is] : [])));
  assert.ok(!sent.includes("edit") && sent.filter((is) => is === "let_go").length === 3, sent.join());
  assert.equal(await page.locator(".notice").count(), 0);
  await page.locator(".clips .names .leaving").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Cancel, so it stays" }).waitFor();
  await page.keyboard.press("Escape");
  await strip.locator(".goes-words").click();
  await page.locator(".side :focus", { hasText: "removed Bass" }).waitFor();
  await pretend(page, (p) => p.say({ is: "waiting", waiting: (p.waiting = []) }));
  await strip.waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await page.locator(".clips .names button").count(), 2);
  assert.equal(await page.locator(".notice").count(), 0);
  // Undoing it brings the track back.
  await page.getByRole("list", { name: "History" }).getByRole("button", { name: /^Undo/ }).press("Enter");
  await answered(page);
  await page.locator(".clips .names button", { hasText: "Bass" }).waitFor();
  assert.equal(await page.locator(".leaving").count(), 0);
  assert.deepEqual(faults, []);
});

test("in Sound: its name in the list has the dashed edge and says the bar it goes at, and so does a track that's new", async () => {
  const edge = (e: Element) => getComputedStyle(e).outlineStyle;
  const { page, faults } = await open("Sound"), name = page.locator(".graph-rail button.leaving");
  await name.waitFor();
  assert.equal(await name.getAttribute("aria-label"), "Bass, goes at bar 20, asked for by Moss");
  assert.equal(await name.evaluate(edge), "dashed");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  const other = await gallery.open("view=Sound&pretend=coming"), added = other.page.locator(".graph-rail button.coming").first();
  await added.waitFor();
  assert.equal(await added.evaluate(edge), "dashed");
  assert.deepEqual(other.faults, []);
});

test("in Sound: its boxes and level can't be pressed, and the panel cancels", async () => {
  const { page, faults } = await open("Sound"), row = page.locator(".song-card.leaving");
  await wholeSong(page);
  await row.locator(".goes-words").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual([await row.getByRole("slider").count(), await row.locator(".song-devices [data-box]:not([inert])").count()], [0, 0]);
  const number = await pretend(page, (p) => p.waiting[0]!.number);
  await row.locator(".goes-words").click();
  await page.getByRole("menuitem", { name: "Cancel, so it stays" }).or(page.getByRole("button", { name: "Cancel, so it stays" })).first().click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "cancel", number }]);
  await row.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("a clip that goes: it stays in its place with the words, pressing it launches nothing, and its menu cancels", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=goingclip"), tile = page.locator(".clips .tile", { hasText: "Goes at 20" });
  await tile.waitFor();
  assert.deepEqual(await problems(page), []);
  assert.match((await tile.getAttribute("aria-label"))!, /, Bass, Goes at bar 20, asked for by Moss$/);
  await tile.click();
  await answered(page);
  assert.deepEqual(await asked(page), []);
  const number = await pretend(page, (p) => p.waiting[0]!.number);
  await tile.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Cancel, so it stays" }).click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "cancel", number }]);
  await tile.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("in Song a clip that goes is on its lane: pointing says why, a double-click adds nothing, and the menu cancels", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=goingclip"), lane = page.locator(".timeline", { has: page.getByRole("img", { name: /^Bass on the timeline: .*goes at bar 20, asked for by Moss/ }) });
  await lane.waitFor();
  assert.deepEqual(await problems(page), []);
  const number = await pretend(page, (p) => p.waiting.at(-1)!.number), box = (await lane.boundingBox())!;
  // Along the lane until the pointer is on it.
  let at = 4;
  for (; at < box.width; at += 8) {
    await page.mouse.move(box.x + at, box.y + box.height / 2);
    if ((await lane.getAttribute("title"))?.endsWith("goes at bar 20.")) break;
  }
  assert.ok(at < box.width, "it's on the lane");
  await page.mouse.dblclick(box.x + at, box.y + box.height / 2);
  await answered(page);
  assert.deepEqual(await asked(page), []);
  await page.mouse.click(box.x + at, box.y + box.height / 2, { button: "right" });
  await page.getByRole("menuitem", { name: "Cancel, so it stays" }).click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "cancel", number }]);
  assert.deepEqual(faults, []);
});

test("a box that goes: it stays dashed in its place in the row and the Sound tab, pressing it asks nothing, and its menu cancels", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=goingbox"), row = page.locator(".song-card .goes-box .node.going"), tab = page.locator(".graph-main .chain .node.going");
  await tab.waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  for (const box of [tab, row]) {
    if (box === row) await wholeSong(page);
    assert.match(await box.innerText(), /Filter[\s\S]*Goes at bar 20/);
    await box.getByRole("button").first().click();
  }
  await answered(page);
  assert.deepEqual(await asked(page), []);
  const number = await pretend(page, (p) => p.waiting[0]!.number);
  await page.getByRole("tab", { name: "Track", exact: true }).click();
  await tab.getByRole("button").first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Cancel, so it stays" }).click();
  await answered(page);
  assert.deepEqual(await asked(page), [{ is: "cancel", number }]);
  await tab.waitFor({ state: "detached" });
  assert.equal(await page.locator(".going").count(), 0);
  assert.equal(await page.locator(".graph-main .chain", { hasText: "Filter" }).count(), 1, "back where it was");
  assert.deepEqual(faults, []);
});

test("in Clips: a level that automation had stays still and says why, until a hand in another window has it", async () => {
  const { page, faults } = await open("Clips"), strip = page.locator(".strip.leaving");
  await strip.locator(".goes-words").waitFor();
  // The same removal again, with automation on the level.
  await pretend(page, (p) => {
    const bass = p.waiting[0]!.tracks[0]!;
    p.takesBack();
    const node = [...p.song.values()].find((x) => x.kind === "node" && x.in === bass && x.own && x.is === "level")!.id as `n${number}`;
    p.by("p1", { make: { id: "?c", kind: "curve", node, setting: "level" } });
    const curve = [...p.song.values()].find((x) => x.kind === "curve" && x.node === node)!.id as `c${number}`;
    p.by("p1", { make: { id: "?p", kind: "point", in: curve, at: 0, value: -12, then: "line" } });
    (window as unknown as { level: string }).level = node; // the song loses it with the track
    // Once the window has the track back.
    setTimeout(() => p.later("a2", { at: 76, running: p.playback.place.running + 35.5 }, bass), 500);
  });
  const why = "Something else had this level, so it can’t be turned before Bass goes.", still = strip.getByRole("group", { name: why });
  await still.waitFor();
  assert.equal(await still.getAttribute("title"), why);
  // What the pointer is over, on the fader, says it.
  const said = () => strip.locator(".level").first().evaluate((level) => { const b = level.getBoundingClientRect(); return document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2)?.closest("[title]")?.getAttribute("title"); });
  assert.equal(await said(), why);
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => {
    const node = (window as unknown as { level: `n${number}` }).level;
    p.say({ is: "moved", moved: (p.moved = [{ set: node, field: "set.level", now: -20, by: "p2", does: "hand", on: true, back: "curve" }]) });
  });
  await still.waitFor({ state: "detached" });
  const level = strip.getByRole("slider", { name: "Bass level" });
  assert.equal(await level.getAttribute("aria-valuetext"), "−20 dB");
  assert.notEqual(await said(), why);
  assert.deepEqual(faults, []);
});
