// The note editor: where notes are, scrolling through the pitches, and what it says when there are none.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Song } from "../views/model.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const top = (page: Page) => page.locator(".notes .rows").evaluate((e) => e.scrollTop);
/** An agent adds a high note to every clip of the bass. A clip in the grid and in the song stays one and the same. */
const addHigh = (page: Page) => page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => {
  if (t.id !== "bass") return t;
  const now = new Map([...t.clips, ...t.placed.map((p) => p.clip)].map((c) => [c, c && { ...c, notes: [...c.notes, { at: 0, long: 1, pitch: 110, loud: 1 }] }]));
  return { ...t, clips: t.clips.map((c) => now.get(c)), placed: t.placed.map((p) => ({ ...p, clip: now.get(p.clip)! })) };
}) })));

test("in an open track, notes are exactly under the lane above", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass"), lane = page.locator(".song-track.open .timeline canvas"), roll = page.locator(".notes .area canvas");
  const [a, b] = [(await lane.boundingBox())!, (await roll.boundingBox())!];
  assert.deepEqual([b.x, b.width], [a.x, a.width]);
  // "Answer" from bar 21, four bars wide. Just before a note a column is empty, and in its middle it isn't.
  const starts = [2.75, 4.5, 7.25, 10.75, 12.5], where = starts.flatMap((at) => [at - 0.15, at - 0.1, at + 0.2].map((x) => Math.round((x / 16) * a.width)));
  for (const canvas of [lane, roll]) {
    const seen = await canvas.evaluate((e: HTMLCanvasElement, where) => {
      const column = (x: number) => e.getContext("2d")!.getImageData(x, 24, 1, e.height - 32).data;
      return where.map((x, i) => { const a = column(x), b = column(where[i - (i % 3)]!); return a.some((v, k) => Math.abs(v - b[k]!) > 40); });
    }, where);
    assert.deepEqual(seen, starts.flatMap(() => [false, false, true]));
  }
  assert.deepEqual(faults, []);
});

test("up and down goes through the pitches and then the page, each clip keeps its place, and an agent never moves it", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass"), rows = page.locator(".notes .rows"), song = page.locator(".song"), down = () => song.evaluate((e) => e.scrollTop);
  const box = (await rows.boundingBox())!, first = await top(page), wheel = async (x: number, y: number) => { await page.mouse.move(box.x + 300, box.y + 60); await page.mouse.wheel(x, y); };
  await wheel(0, 60);
  await page.waitForFunction((to) => document.querySelector(".notes .rows")!.scrollTop === to, first + 60);
  assert.equal(await down(), 0);
  const picture = page.locator(".notes .area canvas"), was = Number((await picture.getAttribute("aria-label"))!.match(/(\d+) notes/)![1]);
  await addHigh(page);
  await page.getByRole("img", { name: `Answer: ${was + 1} notes` }).waitFor();
  await settled(page);
  assert.equal(await top(page), first + 60, "an agent's change");
  // Back below Clips it's at the same place. Another clip has its own.
  await page.keyboard.press("2");
  await page.locator(".editor .notes").waitFor();
  assert.equal(await top(page), first + 60);
  const tile = (name: string) => page.getByRole("button", { name: new RegExp(`^${name}, Bass`) });
  await tile("Rolling").click({ modifiers: ["Alt"] });
  await page.getByRole("group", { name: "Rolling, notes" }).waitFor();
  assert.notEqual(await top(page), first + 60);
  await tile("Answer").click({ modifiers: ["Alt"] });
  await page.getByRole("group", { name: "Answer, notes" }).waitFor();
  assert.equal(await top(page), first + 60);
  // At the last pitch the page takes over.
  await page.keyboard.press("1");
  await rows.waitFor();
  await rows.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await settled(page);
  await wheel(0, 40);
  await page.waitForFunction(() => document.querySelector(".song")!.scrollTop > 0);
  assert.deepEqual(faults, []);
});

test("drum boxes stay sixteenths while the Grid follows the zoom, and follow it otherwise", async () => {
  const { page, faults } = await gallery.open("view=Song&open=kick"), roll = page.locator(".notes .area canvas"), look = async () => { await settled(page); return roll.evaluate((e: HTMLCanvasElement) => e.toDataURL()); };
  const choose = async (name: string) => { await page.locator(".corner-tools").getByRole("button", { name: /^Grid/ }).click(); await page.getByRole("menuitemcheckbox", { name, exact: true }).click(); };
  await page.keyboard.press("-"); // the zoom now says 1/8
  await page.getByRole("button", { name: "Grid: 1/8", exact: true }).waitFor();
  const zoom = await look();
  await choose("1/8");
  const eighths = await look();
  await choose("1/16");
  assert.equal(await look(), zoom);
  assert.notEqual(eighths, zoom);
  await choose("Off");
  assert.notEqual(await look(), zoom);
  assert.deepEqual(faults, []);
});

test("what it says: rows by name, no notes to play, no clip", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=notes&selected=perc&tab=notes");
  assert.match(await page.locator(".notes .strip-rows").innerText(), /Clap\s+Tom\s+Shaker\s+Other\s+notes/);
  await page.keyboard.press("1");
  const says = async (track: string, words: string) => { await page.getByRole("button", { name: track, exact: true }).click(); await page.locator(".song-track.open").getByText(words, { exact: true }).waitFor(); };
  await says("Voice", "This track has nothing that plays notes. Add a sound from Sounds.");
  await says("Lead", "No clip here.");
  await page.keyboard.press("2");
  await page.locator(".editor").getByText("No clip yet", { exact: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("an open track shows only what's in the lane above: what plays from Clips, or the clip in sight nearest the playhead", async () => {
  const { page, faults } = await gallery.open("view=Song&state=notes&open=hats"), row = page.locator(".song-track.open"), shows = (name: string) => row.getByRole("group", { name: `${name}, steps` }).waitFor();
  const wheel = async (x: number) => { await page.locator(".song-track.open .timeline").hover(); await page.mouse.wheel(x, 0); };
  await row.getByText("No clip here.", { exact: true }).waitFor(); // it has clips, but none in sight
  await wheel(700);
  await shows("More");
  await wheel(-2000);
  await shows("Whole kit");
  // What plays from Clips goes before those, and the clip it was opened at before that.
  await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === "hats" ? { ...t, clips: [{ ...t.clips[0]!, name: "Launched" }], launched: 0 } : t)) })));
  await shows("Launched");
  await page.locator(".song-track.open .timeline").dblclick({ position: { x: 600, y: 30 } });
  await shows("Whole kit");
  assert.deepEqual(faults, []);
});

test("below Clips, a drum track's Grid says what its boxes are, and nothing is drawn under its last row", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=long&selected=t4&tab=notes"), grid = (name: string) => page.locator(".editor").getByRole("button", { name: `Grid: ${name}`, exact: true });
  await grid("1/16").waitFor();
  // Under its last drum there's nothing, though the space goes on.
  await settled(page);
  const [rows, under] = await page.locator(".notes .area canvas").evaluate((e: HTMLCanvasElement) => [[0, 192], [193, e.height - 193]].map(([y, h]) => e.getContext("2d")!.getImageData(0, y!, e.width, h!).data.some((v) => v)));
  assert.deepEqual([rows, under], [true, false]);
  await page.getByRole("button", { name: /^Take 1, Track 6/ }).click({ modifiers: ["Alt"] });
  await grid("1 bar").waitFor();
  assert.deepEqual(faults, []);
});
