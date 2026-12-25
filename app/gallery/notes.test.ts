// The note editor: where notes are, scrolling through the pitches, and what it says when there are none.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { Song } from "../views/model.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";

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

test("below Clips and Sound, a scroll that turns round at the last pitch moves the notes at once", async () => {
  for (const view of ["Clips", "Sound"]) {
    const { page, faults } = await gallery.open(`view=${view}&selected=bass&tab=notes`), rows = page.locator(".notes .rows");
    const box = (await rows.boundingBox())!;
    const end = await rows.evaluate((e) => { e.scrollTop = e.scrollHeight; return e.scrollTop; });
    await settled(page);
    await page.mouse.move(box.x + 300, box.y + 60);
    // No pause between them, so it's all one scroll.
    await page.mouse.wheel(0, 40);
    await page.mouse.wheel(0, -40);
    await page.waitForFunction((end) => document.querySelector(".notes .rows")!.scrollTop < end, end, { timeout: 5000 });
    assert.deepEqual(faults, []);
  }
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
  await says("Voice", "This track has nothing that plays notes.");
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

test("a repeated clip: each time round is cut where the loop ends, with a line there, and outside the clip it's dimmed", async () => {
  const { page, faults } = await gallery.open("view=Song&state=notes&open=bass");
  // From beat 80, 16 beats wide. The loop starts again at 87 and the clip ends at 92. Its last note, four beats long, starts at 86.
  const dot = (beat: number, pitch: number) => page.locator(".notes .area canvas").evaluate((e: HTMLCanvasElement, [beat, pitch]) => {
    const down = (127 - pitch!) * 12 + 6 - document.querySelector(".notes .rows")!.scrollTop;
    return [...e.getContext("2d")!.getImageData(Math.round(((beat! - 80) / 16) * e.width), down, 1, 1).data];
  }, [beat, pitch]);
  const last = await page.evaluate(() => { let is = 0; (window as unknown as { agent: (f: (s: Song) => object) => void }).agent((s) => { is = s.tracks[0]!.clips[0]!.notes.at(-1)!.pitch; return {}; }); return is; });
  assert.ok((await dot(86.5, last))[3]! > 200, "the note");
  assert.ok((await dot(88, last))[3]! > 200, "the first one of the next time round");
  assert.ok((await dot(89.1, last))[3]! < 40, "nothing of the last note after the loop's end");
  const empty = last + 2, [line, beside] = [await dot(87, empty), await dot(87.12, empty)];
  assert.ok(line[3]! > beside[3]! + 60, `a line: ${line} beside ${beside}`);
  const [inside, outside] = [await dot(91.4, empty), await dot(93.4, empty)];
  assert.ok(outside[3]! > inside[3]! + 100, `dimmed: ${outside}, not ${inside}`);
  assert.deepEqual(faults, []);
});

test("the drums' names scroll with their hits", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=notes&selected=hats&tab=notes"), first = page.locator(".notes .strip-rows > div > div").first();
  const from = (await first.boundingBox())!.y;
  await page.locator(".notes .rows").evaluate((e) => { e.scrollTop = 45; });
  await settled(page);
  assert.equal((await first.boundingBox())!.y, from - 45);
  assert.deepEqual(faults, []);
});

test("changing the editor's height leaves the notes where they were", async () => {
  const { page, faults } = await gallery.open("view=Clips&selected=bass&tab=notes"), edge = (await page.getByRole("slider", { name: "Height of the editor" }).boundingBox())!, rows = page.locator(".notes .rows");
  const high = () => rows.evaluate((e) => e.clientHeight), was = await high(), x = edge.x + edge.width / 2, y = edge.y + edge.height / 2;
  await rows.evaluate((e) => { e.scrollTop = 30; });
  await settled(page);
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (const by of [40, 80, 120]) { await page.mouse.move(x, y + by); await settled(page); assert.equal(await top(page), 30); }
  assert.ok(await high() < was - 60);
  for (const by of [80, 40, 0]) { await page.mouse.move(x, y + by); await settled(page); assert.equal(await top(page), 30); }
  await page.mouse.up();
  assert.equal(await high(), was);
  assert.deepEqual(faults, []);
});

/** What's drawn in one column of the notes, `at` beats from the left of the four bars that show. */
const column = async (page: Page, at: number) => {
  await settled(page);
  return page.locator(".notes .area canvas").evaluate((e: HTMLCanvasElement, at) => [...e.getContext("2d")!.getImageData(Math.round((at / 16) * e.width), 0, 1, e.height).data].join(), at);
};
const seek = (page: Page, beat: number) => page.evaluate((beat) => (window as unknown as { seek: (to: number) => void }).seek(beat), beat);
/** An agent, or a person elsewhere in the window, changes a track. */
const change = (page: Page, id: string, by: Partial<Song["tracks"][number]>) => page.evaluate(({ id, by }) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === id ? { ...t, launched: undefined, muted: undefined, hushed: undefined, ...by } : t)) })), { id, by });

test("in an open track, notes light up only when that clip is heard, and the playhead goes over them anyway", async () => {
  // "Answer" is in the song from beat 64, and has a note at 2.75 in its loop. Opened there, the four bars from 64 show.
  const { page, faults } = await gallery.open("view=Song&open=bass&still"), roll = (name: string) => page.locator(".song-track.open").getByRole("group", { name: `${name}, notes` }).waitFor();
  await page.locator(".song-track.open .timeline").dblclick({ position: { x: 600, y: 30 } }); // so it stays the one that shows
  await roll("Answer");
  await seek(page, 74);
  const rest = await column(page, 3), away = await column(page, 2.85);
  await seek(page, 66.85);
  const lit = await column(page, 3);
  assert.notEqual(lit, rest, "it's heard");
  for (const [why, by] of Object.entries({ muted: { muted: true }, "another is soloed": { hushed: true }, stopped: { launched: "stopped" }, "another plays from Clips": { launched: 1 }, "the same one plays from Clips, but not here": { launched: 0 } } as const)) {
    await change(page, "bass", by);
    await roll("Answer");
    assert.equal(await column(page, 3), rest, why);
    assert.notEqual(await column(page, 2.85), away, `the playhead, when ${why}`);
    await change(page, "bass", {});
    assert.equal(await column(page, 3), lit, `heard again after: ${why}`);
  }
  assert.deepEqual(faults, []);
});

test("an open track that shows what plays from Clips lights it up", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&still"); // opened at no clip
  await change(page, "bass", { launched: 1 });
  await page.locator(".song-track.open").getByRole("group", { name: "Rolling, notes" }).waitFor();
  await seek(page, 90);
  const rest = await column(page, 2.8); // it has a note from 2.5 to 2.9
  await seek(page, 82.6);
  const lit = await column(page, 2.8);
  assert.notEqual(lit, rest);
  await change(page, "bass", { launched: 1, muted: true });
  assert.equal(await column(page, 2.8), rest);
  assert.deepEqual(faults, []);
});

test("below Clips, the clip that's open lights up only when it's the one that's heard", async () => {
  const { page, faults } = await gallery.open("view=Clips&selected=bass&tab=notes&still"), roll = (name: string) => page.locator(".editor").getByRole("group", { name: `${name}, notes` }).waitFor();
  await page.getByRole("button", { name: /^Rolling, Bass/ }).click({ modifiers: ["Alt"] }); // the song plays "Answer"
  await roll("Rolling");
  await seek(page, 90);
  const rest = await column(page, 2.8), away = await column(page, 2.6);
  await seek(page, 82.6);
  assert.equal(await column(page, 2.8), rest, "another one is heard");
  assert.notEqual(await column(page, 2.6), away, "the playhead goes over it");
  await change(page, "bass", { launched: 1 });
  assert.notEqual(await column(page, 2.8), rest, "it's heard");
  await change(page, "bass", { launched: 1, hushed: true });
  assert.equal(await column(page, 2.8), rest, "another track is soloed");
  await change(page, "bass", { launched: "stopped" });
  assert.equal(await column(page, 2.8), rest, "stopped");
  assert.deepEqual(faults, []);
});

/** One track with a small clip at the start, nothing for a long while, and then a larger one. `rows`: a drum track. */
async function withGap(id: "bass" | "perc") {
  const { page, faults } = await gallery.open("view=Song"), section = page.locator(".song-track.open"), notes = section.locator(".notes");
  await page.evaluate((id) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => {
    if (t.id !== id) return t;
    const hit = (at: number, pitch: number) => ({ at, pitch, long: 1, loud: 1 }), on = (i: number) => t.rows?.[i]?.note ?? 60 + i;
    const small = { name: "Small", beats: 4, notes: [hit(0, on(0))] }, large = { name: "Large", beats: 4, notes: [hit(0, on(0)), hit(1, on(1)), hit(2, t.rows ? 99 : 100)] }; // on a drum track 99 is on no row
    return { ...t, clips: [], launched: undefined, placed: [{ clip: small, from: 0, beats: 16 }, { clip: large, from: 160, beats: 16 }] };
  }) })), id);
  await page.evaluate(() => (window as unknown as { seek: (to: number) => void }).seek(0));
  await page.getByRole("button", { name: { bass: "Bass", perc: "Perc" }[id], exact: true }).click();
  const at = async (words: string, x: number) => { await section.locator(".timeline").hover(); await page.mouse.wheel(x, 0); await section.getByRole("group", { name: new RegExp(`^${words}, `) }).waitFor(); await settled(page); };
  /** Where the next track is, and how high the notes and each drum's name are. */
  const layout = () => page.evaluate(() => { const open = document.querySelector(".song-track.open")!, all = [open.nextElementSibling!, open.querySelector(".notes")!, open.querySelector(".strip-rows div div")].map((e) => e?.getBoundingClientRect()); return [all[0]!.top, all[1]!.height, all[2]?.height]; });
  const clip = (which: "Small" | "Large", notes: number[]) => page.evaluate(({ id, which, notes }) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id !== id ? t : { ...t, placed: t.placed.map((p) => (p.clip.name !== which ? p : { ...p, clip: { ...p.clip, notes: notes.map((pitch, i) => ({ at: i, pitch, long: 1, loud: 1 })) } })) })) })), { id, which, notes });
  return { page, faults, section, notes, at, layout, clip };
}

for (const id of ["bass", "perc"] as const) test(`an open track keeps its height wherever it's scrolled to, and whatever an agent changes (${id})`, async () => {
  const { page, faults, section, notes, at, layout, clip } = await withGap(id);
  await section.getByRole("group", { name: /^Small, / }).waitFor();
  await settled(page);
  const was = await layout();
  assert.deepEqual(was.slice(1), id === "perc" ? [212, 44] : [252, undefined], "as the largest needs: three drums and the rest, and the 36 of velocity");
  await at("No clip", 1200);
  assert.deepEqual(await layout(), was);
  await at("Large", 7000);
  assert.deepEqual(await layout(), was);
  await clip("Large", [60]); // on a drum track only on no row, and then on all
  await settled(page);
  assert.deepEqual(await layout(), was);
  await page.evaluate((id) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === id ? { ...t, placed: t.placed.slice(0, 1) } : t)) })), id); // the largest goes
  await notes.getByText("No clip here.").waitFor();
  await settled(page);
  assert.deepEqual(await layout(), was);
  await at("Small", -9000);
  assert.deepEqual(await layout(), was);
  assert.deepEqual(faults, []);
});

test("a drum clip gets notes on no row while its track is open: the rows share the height there is", async () => {
  const { page, layout, clip, section } = await withGap("perc"), name = page.locator(".song-track.open .track-name");
  await clip("Large", [60]);
  await clip("Small", [60]);
  await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id !== "perc" ? t : { ...t, placed: t.placed.map((p) => ({ ...p, clip: { ...p.clip, notes: p.clip.notes.map((n) => ({ ...n, pitch: t.rows![0]!.note })) } })) })) })));
  await settled(page);
  const words = await name.innerText(), again = page.getByRole("button", { name: words, exact: true });
  await name.click();
  await section.waitFor({ state: "detached" });
  await again.click();
  await settled(page);
  const was = await layout();
  assert.deepEqual(was.slice(1), [168, 44], "opened again, it's as three drums need");
  await clip("Small", [99]);
  await section.getByText("Other notes").waitFor();
  await settled(page);
  assert.deepEqual(await layout(), [was[0], 168, 33]);
});

test("where there's no clip: only the keys or the names, and up and down moves the page", async () => {
  for (const id of ["bass", "perc"] as const) {
    const { page, notes, at } = await withGap(id), first = await top(page);
    await at("No clip", 1200);
    await notes.getByText("No clip here.", { exact: true }).waitFor();
    const drawn = (what: string) => notes.locator(what).evaluateAll((all) => all.some((e) => (e as HTMLCanvasElement).getContext("2d")!.getImageData(0, 0, (e as HTMLCanvasElement).width, (e as HTMLCanvasElement).height).data.some((v) => v)));
    assert.equal(await drawn(".area canvas"), false);
    if (id === "perc") assert.match(await notes.locator(".strip-rows").innerText(), /Clap\s+Tom\s+Shaker/); else assert.equal(await drawn(".strip-rows canvas"), true);
    await rests(page); // or it still belongs to the scroll sideways
    await notes.locator(".area").hover();
    await page.mouse.wheel(0, 40);
    await page.waitForFunction(() => document.querySelector(".song")!.scrollTop > 0);
    assert.equal(await top(page), first, "the keys stay");
    await gallery.done(page);
  }
});

test("an agent gives an open track its first sound: it grows once, and what's in sight below stays there", async () => {
  const { page } = await gallery.open("view=Song"), high = () => page.locator(".song-track.open .lane", { has: page.locator(".rows, .inside") }).first().evaluate((e) => e.getBoundingClientRect().height);
  const set = (noNotes: boolean) => page.evaluate((noNotes) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === "bass" ? { ...t, noNotes } : t)) })), noNotes);
  await set(true);
  await page.getByRole("button", { name: "Bass", exact: true }).click();
  await page.getByText("This track has nothing that plays notes.").waitFor();
  assert.equal(await high(), 72);
  // Scrolled to where the track's notes are above what's in sight. In a usual window there's too little below for that.
  await page.setViewportSize({ width: 1440, height: 560 });
  await settled(page);
  await page.locator(".song").evaluate((e) => { const below = document.querySelector(".song-track.open")!.nextElementSibling!; e.scrollTop += below.getBoundingClientRect().top - e.getBoundingClientRect().top - 60; });
  await settled(page);
  const below = () => page.locator(".song-track.open").evaluate((e) => e.nextElementSibling!.getBoundingClientRect().top), was = await below();
  assert.ok(await page.locator(".song").evaluate((e) => e.scrollTop) > 0);
  await set(false);
  await page.locator(".song-track.open .notes").waitFor({ state: "attached" });
  await settled(page);
  assert.ok(Math.abs(await below() - was) <= 1, `${was} ${await below()}`);
  await set(true); // it doesn't shrink again
  await page.getByText("This track has nothing that plays notes.").waitFor({ state: "attached" });
  assert.equal(await high(), 252);
});

/** In the editor below: a scroll, or with `pinch` a zoom, at a place over the notes. Whether the page may still move for it. */
const over = (page: Page, what: { x?: number; y?: number; pinch?: boolean; on?: string }) => page.locator(what.on ?? ".notes .area").evaluate((e, { x = 0, y = 0, pinch = false }) => {
  const r = e.getBoundingClientRect(), left = document.querySelector(".notes .area")?.getBoundingClientRect() ?? r;
  return e.dispatchEvent(new WheelEvent("wheel", { deltaX: x, deltaY: y, ctrlKey: pinch, bubbles: true, cancelable: true, clientX: left.left + left.width / 4, clientY: r.top + r.height / 2 }));
}, what);
const all = (page: Page) => page.locator(".editor").getByRole("button", { name: "Whole clip" });
/** Longer than a scroll goes on for. */
const rests = (page: Page) => page.evaluate(() => new Promise((r) => setTimeout(r, 350)));
const picture = (page: Page) => page.locator(".notes .area canvas").evaluate((e: HTMLCanvasElement) => { const d = e.getContext("2d")!.getImageData(0, 0, e.width, e.height).data; let sum = 0; for (let i = 0; i < d.length; i++) sum = (sum * 31 + d[i]!) | 0; return sum; });

test("below Clips, a pinch zooms the clip at the pointer and never the page, a sideways scroll moves along it, and + − 0 do the same", async () => {
  const { page, faults } = await gallery.open("view=Clips&selected=bass&tab=notes"), notes = page.locator(".notes .rows");
  const whole = await picture(page), put = page.locator(".editor").getByRole("button", { name: "Put in the song" }), at = await put.boundingBox();
  assert.equal(await all(page).count(), 0);
  for (let i = 0; i < 8; i++) assert.equal(await over(page, { y: -40, pinch: true }), false, "the page can't");
  await all(page).waitFor();
  assert.deepEqual(await put.boundingBox(), at, "nothing else moves");
  await settled(page);
  const zoomed = await picture(page);
  assert.notEqual(zoomed, whole);
  await rests(page);
  await over(page, { x: 200 });
  await settled(page);
  const moved = await picture(page), high = await top(page);
  assert.notEqual(moved, zoomed);
  assert.equal(await page.locator(".numbers").evaluate((e) => e.getBoundingClientRect().height), 18);
  // It's as it was left, in each view and after another clip.
  await page.keyboard.press("3");
  await page.keyboard.press("2");
  const tile = (name: string) => page.getByRole("button", { name: new RegExp(`^${name}, Bass`) });
  await tile("Rolling").click({ modifiers: ["Alt"] });
  await page.getByRole("group", { name: "Rolling, notes" }).waitFor();
  assert.equal(await all(page).count(), 0, "another clip has its own");
  await tile("Answer").click({ modifiers: ["Alt"] });
  await all(page).waitFor();
  await settled(page);
  assert.deepEqual([await picture(page), await top(page)], [moved, high]);
  // By keyboard, only while the editor has it. The button's focus isn't lost with it.
  await notes.focus();
  await page.keyboard.press("0");
  await all(page).waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await picture(page), whole);
  await page.keyboard.press("+");
  await all(page).focus();
  await page.keyboard.press("Enter");
  await all(page).waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await notes.evaluate((e) => e === document.activeElement), true);
  await page.locator(".topbar").getByRole("tab", { name: "Clips" }).focus();
  await page.keyboard.press("+");
  await settled(page);
  assert.equal(await all(page).count(), 0);
  assert.deepEqual(faults, []);
});

test("Automation and Fills don't zoom, and a pinch there does nothing to the page either", async () => {
  const { page } = await gallery.open("view=Clips&selected=bass&tab=automation");
  for (const tab of ["Automation", "Fills"]) {
    await page.locator(".editor").getByRole("tab", { name: tab }).click();
    assert.equal(await over(page, { y: -40, pinch: true, on: ".editor > :last-child" }), false);
    await page.keyboard.press("+");
  }
  await page.locator(".editor").getByRole("tab", { name: "Notes" }).click();
  await page.locator(".notes").waitFor();
  assert.equal(await all(page).count(), 0);
});

test("in Sound another clip never comes during a drag or a pinch. It waits until that's over, with its own zoom", async () => {
  const { page } = await gallery.open("view=Sound&selected=bass&tab=notes"), shows = (name: string) => page.locator(".editor").getByRole("group", { name: `${name}, notes` });
  const plays = (slot: number) => change(page, "bass", { launched: slot });
  await plays(0);
  await shows("Answer").waitFor();
  await over(page, { y: -40, pinch: true });
  await plays(1);
  await settled(page);
  assert.equal(await shows("Answer").count(), 1, "still in the pinch");
  await shows("Rolling").waitFor();
  assert.equal(await all(page).count(), 0);
  await plays(0);
  await all(page).waitFor(); // as it was left
  const box = (await page.locator(".notes .area").boundingBox())!;
  await page.mouse.move(box.x + 50, box.y + 50);
  await page.mouse.down();
  await page.mouse.move(box.x + 90, box.y + 60);
  await plays(1);
  await rests(page);
  assert.equal(await shows("Answer").count(), 1, "still in the drag");
  await page.mouse.up();
  await shows("Rolling").waitFor();
});

test("an agent makes a zoomed clip longer: what's in sight stays", async () => {
  const { page } = await gallery.open("view=Clips&selected=bass&tab=notes");
  const long = (beats: number) => page.evaluate((beats) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === "bass" ? { ...t, clips: t.clips.map((c, i) => (c && !i ? { ...c, beats } : c)) } : t)) })), beats);
  const whole = await picture(page);
  await long(32);
  await settled(page);
  assert.equal(await all(page).count(), 0, "whole stays whole");
  assert.notEqual(await picture(page), whole);
  // The Grid follows the zoom, down to 1/16.
  const grid = page.locator(".editor").getByRole("button", { name: /^Grid: / });
  await long(64);
  await settled(page);
  assert.equal(await grid.innerText(), "Grid: 1/4");
  for (let i = 0; i < 8; i++) await over(page, { y: -40, pinch: true });
  await page.locator(".editor").getByRole("button", { name: "Grid: 1/16" }).waitFor();
  await all(page).click();
  await long(16);
  await settled(page);
  for (let i = 0; i < 6; i++) await over(page, { y: -40, pinch: true });
  await all(page).waitFor();
  await settled(page);
  const was = await picture(page);
  await long(32);
  await settled(page);
  assert.equal(await picture(page), was);
});

test("a long clip name ends in “…” before any button gives way", async () => {
  const { page } = await gallery.open("view=Clips&selected=bass&tab=notes");
  await page.setViewportSize({ width: 1080, height: 900 });
  await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === "bass" ? { ...t, clips: t.clips.map((c) => c && { ...c, name: "The answer to a very long question that was asked much earlier in the song" }) } : t)) })));
  await over(page, { y: -40, pinch: true });
  await all(page).waitFor();
  const { cut, over: run } = await page.locator(".editor .bar").evaluate((e) => { const name = e.querySelector(".clip-name")!; return { cut: name.scrollWidth > name.clientWidth, over: Math.max(...[...e.children].map((x) => x.getBoundingClientRect().right)) - e.getBoundingClientRect().right }; });
  assert.ok(cut && run <= 0.5, `${cut} ${run}`);
});

/* ---- Changing notes with the mouse ---- */

/** The steps of every edit that was asked for. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const bassClip = (page: Page) => page.evaluate(() => {
  const clip = (window as unknown as Its).dawai.known().music!.tracks.find((t) => t.name === "Bass")!.clips[0]!;
  return { id: clip.id!, notes: clip.notes.map((n) => n.id!) };
});

/** The small song below Clips: “Answer” on Bass, 16 beats from side to side. Its first notes are C2 at beats 0.5 and 1.5. */
async function writing() {
  const { page, faults } = await gallery.open("view=Clips&pretend"), area = page.locator(".editor .notes .area");
  await area.locator("canvas").waitFor();
  await settled(page);
  const box = (await area.boundingBox())!, scrolled = await top(page), x = (beat: number) => box.x + (beat / 16) * box.width, y = (pitch: number) => box.y + (127 - pitch) * 12 + 6 - scrolled;
  const click = (beat: number, pitch: number) => page.mouse.click(x(beat), y(pitch));
  const drag = async (from: [number, number], to: [number, number]) => { await page.mouse.move(x(from[0]), y(from[1])); await page.mouse.down(); await page.mouse.move(x(to[0]), y(to[1]), { steps: 6 }); };
  return { page, faults, x, y, click, drag, ...(await bassClip(page)) };
}
/** Answers the next action with nothing changed. */
const acts = (page: Page) => pretend(page, (p) => { p.acts = { did: [] }; });
const edits = (page: Page, n: number) => page.waitForFunction((n) => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === n && !(window as unknown as Its).pretend.unanswered, n);

test("a note dragged asks for nothing until it's let go, and then once. Escape asks for nothing, and an agent's change to other notes leaves the drag alone", async () => {
  const { page, faults, drag, id, notes } = await writing();
  await drag([0.6, 36], [2.6, 38]);
  await page.keyboard.press("Escape"); await page.mouse.up();
  await drag([0.6, 36], [2.6, 38]);
  await page.evaluate((note) => (window as unknown as Its).pretend.by("a2", { remove: note as never }), notes[5]!);
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(await problems(page), []);
  await acts(page);
  await page.mouse.up();
  await edits(page, 1);
  assert.deepEqual(await asked(page), [[{ do: "move_notes", moves: [{ id: notes[0], at: 2.5, pitch: 38 }] }]], id);
  assert.deepEqual(faults, []);
});

test("an edge dragged changes the length of all that are selected", async () => {
  const { page, faults, x, y, click, notes } = await writing();
  await click(0.6, 36);
  await page.keyboard.down("Shift"); await click(1.6, 36); await page.keyboard.up("Shift");
  assert.deepEqual(await asked(page), []);
  await page.mouse.move(x(1) - 3, y(36)); await page.mouse.down(); await page.mouse.move(x(1.25), y(36), { steps: 6 }); await page.mouse.up();
  await edits(page, 1);
  assert.deepEqual(await asked(page), [[{ set: notes[0], field: "len", now: 0.75 }, { set: notes[1], field: "len", now: 0.75 }]]);
  assert.deepEqual(faults, []);
});

test("add, and add again right away. A double-click on an empty place leaves one note, and on a note removes it", async () => {
  const { page, faults, x, y, click, id, notes } = await writing();
  await pretend(page, (p) => { p.holding = true; });
  await click(4.1, 40);
  await click(5.1, 40);
  await settled(page);
  const put = (at: number, pitch: number) => [{ do: "put_notes", in: id, notes: [{ at, pitch, len: 0.25, vel: 96 }] }];
  assert.deepEqual(await asked(page), [put(4, 40), put(5, 40)]);
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => { p.holding = false; p.acts = { did: [] }; p.answer(1); p.acts = { did: [] }; p.answer(1); });
  await acts(page);
  await page.mouse.dblclick(x(7.1), y(40));
  await edits(page, 3);
  await acts(page);
  await page.mouse.dblclick(x(0.6), y(36));
  await edits(page, 4);
  assert.deepEqual((await asked(page)).slice(2), [put(7, 40), [{ remove: notes[0] }]]);
  assert.deepEqual(faults, []);
});

test("Delete removes what's selected, Cmd+A selects all, and after Escape there's nothing to remove", async () => {
  const { page, faults, click, notes } = await writing();
  await click(0.6, 36);
  await page.keyboard.press("Delete");
  await edits(page, 1);
  await page.keyboard.press("Meta+a");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Delete");
  await page.keyboard.press("Meta+a");
  assert.deepEqual(await problems(page), []);
  await page.locator(".editor .notes .rows").focus(); // the check takes the keyboard away
  await page.keyboard.press("Delete");
  await edits(page, 2);
  assert.deepEqual(await asked(page), [[{ remove: notes[0] }], notes.slice(1).map((n) => ({ remove: n }))]);
  assert.deepEqual(faults, []);
});

test("notes past the end of a clip's loop are only hidden: Cmd+A and Delete leave them", async () => {
  const { page, faults, click, id, notes } = await writing();
  await click(0.6, 36);
  await page.keyboard.press("Meta+a");
  await page.evaluate((id) => (window as unknown as Its).pretend.by("a2", { set: id as never, field: "loop", now: 8 }), id);
  const starts = await page.evaluate((id) => [...(window as unknown as Its).pretend.song.values()].flatMap((r) => (r.kind === "note" && r.in === id ? [{ id: r.id as string, at: r.at }] : [])), id);
  const inside = starts.filter((n) => n.at < 8).map((n) => n.id);
  assert.ok(inside.length > 0 && inside.length < notes.length);
  await settled(page);
  await page.keyboard.press("Delete");
  await edits(page, 1);
  assert.deepEqual((await asked(page))[0]!.map((s) => ("remove" in s ? s.remove : "")).sort(), inside.sort());
  assert.deepEqual(faults, []);
});

test("in an open track the row keeps its clip while something is dragged, also when the playhead goes on", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), row = page.locator(".song-track.open"), shows = (name: string) => row.getByRole("group", { name: `${name}, notes` }).waitFor();
  await shows("Answer");
  // The four bars from beat 40 show. “Answer” now ends at 46, and “Late” follows.
  const agent = (name: string) => page.evaluate((name) => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()], named = (n: string) => all.findLast((x) => "name" in x && x.name === n)!; // the one on the song
    if (name !== "Late") return pretend.by("a2", { set: named("Bass").id, field: "name", now: name });
    pretend.by("a2", { set: named("Answer").id, field: "for", now: 14 }, { make: { id: "?c" as never, kind: "clip", in: named("Bass").id, name, loop: 8, from: 0, at: 48, for: 8 } });
  }, name);
  await agent("Late");
  await settled(page);
  await shows("Answer");
  const box = (await row.locator(".notes .area").boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + 60);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.3, box.y + 60, { steps: 4 });
  await pretend(page, (p) => { p.playback = { ...p.playback, turn: p.playback.turn + 1, place: { at: 50, running: 50 } }; p.say({ is: "playback", playback: p.playback }); });
  await agent("Low"); // the row looks again whenever the song changes
  await settled(page);
  await shows("Answer");
  assert.deepEqual(await asked(page), []);
  await page.keyboard.press("Escape"); await page.mouse.up();
  await shows("Late");
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/* ---- By keyboard, the box, copying and where there's no clip ---- */

test("by keyboard: add a note, move it, make it longer, copy it and remove it", async () => {
  const { page, faults, id } = await writing(), rows = page.locator(".editor .notes .rows"), said = page.locator(".editor [role=status]", { hasText: /./ });
  await rows.focus();
  await page.keyboard.press("ArrowRight"); // the first press only shows where it is
  await said.filter({ hasText: "the place" }).waitFor();
  assert.deepEqual(await asked(page), []);
  /** Presses it, and waits for the request it makes. Gives back its steps. */
  let n = 0;
  const press = async (key: string, ...did: unknown[]) => {
    await page.evaluate((did) => { (window as unknown as Its).pretend.acts = { did: did as never }; }, did);
    await page.keyboard.press(key);
    await edits(page, ++n);
    return (await asked(page)).at(-1)!;
  };
  const [put] = (await press("Enter")) as unknown as [{ notes: { at: number; pitch: number; len: number }[] }];
  const made = { id: "x900", kind: "note", in: id, at: put.notes[0]!.at, pitch: put.notes[0]!.pitch, len: put.notes[0]!.len, vel: 96 };
  // The pretended program knows no music, so it's told what there is now.
  await pretend(page, `(p) => p.by("a2", { make: ${JSON.stringify({ ...made, id: "?n" })} })` as never);
  const ids = () => bassClip(page).then((c) => c.notes);
  await settled(page);
  assert.equal((await ids()).length, 13);
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowLeft"); // back on it, so it's selected
  await said.filter({ hasText: "selected" }).waitFor();
  const moved = JSON.stringify(await press("Alt+ArrowUp"));
  assert.match(moved, new RegExp(`"do":"move_notes".*"pitch":${made.pitch + 1}`));
  assert.match(JSON.stringify(await press("Alt+Shift+ArrowRight")), /"field":"len"/);
  assert.match(JSON.stringify(await press("Meta+d")), /"do":"put_notes"/);
  await page.keyboard.press("Meta+a"); // the pretended copy isn't there to stay selected
  assert.match(JSON.stringify(await press("Delete")), /"remove"/);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Shift and a drag selects a box, and Option while dragging copies", async () => {
  const { page, faults, drag, id } = await writing();
  await page.keyboard.down("Shift");
  await drag([0.2, 40], [2, 34]);
  await page.mouse.up();
  await page.keyboard.up("Shift");
  assert.deepEqual(await asked(page), []);
  await page.keyboard.down("Alt");
  await drag([0.6, 36], [4.6, 36]);
  await acts(page);
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await edits(page, 1);
  assert.deepEqual(await asked(page), [[{ do: "put_notes", in: id, notes: [{ at: 4.5, pitch: 36, len: 0.5, vel: 127 }, { at: 5.5, pitch: 36, len: 0.5, vel: 127 }] }]]);
  assert.deepEqual(faults, []);
});

test("in an open track, a click on another clip's bars shows it, a click where there's none makes a one-bar clip, and Escape closes the track", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), row = page.locator(".song-track.open"), shows = (name: string) => row.getByRole("group", { name: `${name}, notes` }).waitFor();
  await shows("Answer");
  // The four bars from beat 40 show. “Answer” now ends at 46, and “Late” goes from 48 to 52.
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its, all = [...pretend.song.values()], named = (n: string) => all.findLast((x) => "name" in x && x.name === n)!; // the one on the song
    pretend.by("a2", { set: named("Answer").id, field: "for", now: 14 }, { make: { id: "?c" as never, kind: "clip", in: named("Bass").id, name: "Late", loop: 4, from: 0, at: 48, for: 4 } });
  });
  await settled(page);
  const box = (await row.locator(".notes .area").boundingBox())!, click = (beat: number) => page.mouse.click(box.x + ((beat - 40) / 16) * box.width, box.y + 60);
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await click(53); // no clip there
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "edit"));
  const [[step]] = (await asked(page)) as unknown as [[{ do: string; name: string; loop: number; notes: { at: number }[]; to: { at: number; for: number } }]];
  assert.deepEqual([step.do, step.loop, step.notes.map((n) => n.at), step.to.at, step.to.for], ["put_clip", 4, [1], 52, 4]);
  assert.equal((await asked(page)).length, 1);
  await click(49);
  await shows("Late");
  assert.equal((await asked(page)).length, 1);
  assert.deepEqual(await problems(page), []);
  await row.locator(".notes .rows").focus();
  await page.keyboard.press("Escape");
  await page.locator(".song-track.open").waitFor({ state: "detached" });
  assert.equal(await page.evaluate(() => document.activeElement?.hasAttribute("data-track-name")), true);
  assert.deepEqual(faults, []);
});

/* ---- Drums: the step grid ---- */

/** The small song below Clips: “Four floor” on Drums, 8 beats from side to side, with boxes of a sixteenth. Its rows are
 *  Hat, Snare and Kick, with a kick on each beat and no snare before beat 1. */
async function drumming() {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.getByRole("button", { name: "Drums", exact: true }).click();
  const area = page.locator(".editor .notes .area");
  await page.getByRole("group", { name: "Four floor, steps" }).waitFor();
  await settled(page);
  const box = (await area.boundingBox())!, row = (await page.locator(".notes .strip-rows > div > div").first().boundingBox())!.height;
  const x = (beat: number) => box.x + (beat / 8) * box.width, y = (i: number) => box.y + (i + 0.5) * row;
  const clip = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.tracks.find((t) => t.name === "Drums")!.clips[0]!.id!);
  const notes = () => page.evaluate((id) => [...(window as unknown as Its).pretend.song.values()].flatMap((r) => (r.kind === "note" && r.in === id ? [{ id: r.id as string, at: r.at, pitch: r.pitch }] : [])), clip);
  return { page, faults, x, y, clip, notes };
}
const hits = (...at: number[]) => at.map((at) => ({ at, pitch: 38, len: 0.25, vel: 96 }));

test("on drums, a drag over three boxes asks for nothing until it's let go, then once. A press on a hit removes it, and Escape asks for nothing", async () => {
  const { page, faults, x, y, clip, notes } = await drumming();
  const paint = async () => { await page.mouse.move(x(0.1), y(1)); await page.mouse.down(); await page.mouse.move(x(0.6), y(2), { steps: 1 }); };
  await paint();
  await page.keyboard.press("Escape"); await page.mouse.up();
  await paint();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(await problems(page), []);
  await acts(page);
  await page.mouse.up();
  await edits(page, 1);
  const kick = (await notes()).find((n) => n.pitch === 36 && n.at === 1)!;
  await page.mouse.click(x(1.1), y(2));
  await edits(page, 2);
  assert.deepEqual(await asked(page), [[{ do: "put_notes", in: clip, notes: hits(0, 0.25, 0.5) }], [{ remove: kick.id }]]);
  assert.deepEqual(faults, []);
});

test("on drums by keyboard: Enter puts a hit in the box, and Enter again takes it away", async () => {
  const { page, faults, clip } = await drumming(), said = page.locator(".editor [role=status]", { hasText: /./ });
  await page.locator(".editor .notes .rows").focus();
  await page.keyboard.press("ArrowRight");
  await said.filter({ hasText: "Hat" }).waitFor();
  await page.keyboard.press("ArrowDown");
  await said.filter({ hasText: /^Snare, .*, empty$/ }).waitFor();
  await page.evaluate((id) => { (window as unknown as Its).pretend.acts = { did: [{ made: { id: "x900", kind: "note", in: id, at: 0, pitch: 38, len: 0.25, vel: 96 } as never }] }; }, clip);
  await page.keyboard.press("Enter");
  await edits(page, 1);
  await said.filter({ hasText: /, velocity 96$/ }).waitFor();
  await settled(page);
  await page.keyboard.press("Enter");
  await edits(page, 2);
  await said.filter({ hasText: /, empty$/ }).waitFor();
  assert.deepEqual(await asked(page), [[{ do: "put_notes", in: clip, notes: hits(0) }], [{ remove: "x900" }]]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("on drums in an open track, a click where there's no clip makes a one-bar clip with this hit", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await page.getByRole("button", { name: "Drums", exact: true }).click();
  const row = page.locator(".song-track.open");
  await row.locator(".notes .area").waitFor();
  // The four bars from beat 40 show. “Four floor” now ends at 46.
  await page.evaluate(() => {
    const { pretend } = window as unknown as Its, clip = [...pretend.song.values()].findLast((x) => "name" in x && x.name === "Four floor")!; // the one on the song
    pretend.by("a2", { set: clip.id, field: "for", now: 46 });
  });
  await settled(page);
  const box = (await row.locator(".notes .area").boundingBox())!, high = (await row.locator(".notes .strip-rows > div > div").first().boundingBox())!.height;
  await acts(page);
  await page.mouse.click(box.x + (13.05 / 16) * box.width, box.y + 2.5 * high); // the kick, at beat 53
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "edit"));
  const [[step]] = (await asked(page)) as unknown as [[{ do: string; notes: unknown[]; to: { at: number; for: number } }]];
  assert.deepEqual([step.do, step.notes, step.to.at, step.to.for], ["put_clip", [{ at: 1, pitch: 36, len: 0.25, vel: 96 }], 52, 4]);
  assert.deepEqual(faults, []);
});

/** The velocity strip: where a beat and a velocity are in it. */
const velocities = async (page: Page, beats: number) => {
  const box = (await page.locator(".notes .velocity .bars").boundingBox())!;
  return { x: (beat: number) => box.x + (beat / beats) * box.width + 1, y: (vel: number) => box.y + 34 - (vel / 127) * 32 };
};

test("a velocity bar dragged asks once. Painting across three sends three in one edit, and notes copied in one clip paste in another", async () => {
  const { page, faults } = await writing(), { x, y } = await velocities(page, 16);
  await acts(page);
  await page.mouse.move(x(0.5), y(120)); await page.mouse.down(); await page.mouse.move(x(0.5), y(64), { steps: 4 });
  assert.equal((await asked(page)).length, 0);
  await page.mouse.up(); await edits(page, 1);
  assert.deepEqual((await asked(page))[0]!.map((s) => ("set" in s ? [s.field, s.now] : s)), [["vel", 64]]);
  await acts(page);
  await page.mouse.move(x(1.5) - 12, y(32)); await page.mouse.down(); await page.mouse.move(x(3.5) + 12, y(32), { steps: 10 }); await page.mouse.up();
  await edits(page, 2);
  const painted = (await asked(page))[1]!;
  assert.ok(painted.length >= 2 && painted.every((s) => "set" in s && s.field === "vel" && s.now === 32), JSON.stringify(painted));
  // The drags left the keyboard on the strip, and the notes' keys work from there.
  await page.keyboard.press("Meta+a"); await page.keyboard.press("Meta+c");
  await acts(page);
  await page.keyboard.press("Meta+v"); await edits(page, 3);
  assert.equal((await asked(page))[2]!.map((s) => "do" in s && s.do).join(), "put_notes");
  await acts(page);
  await page.locator(".editor .notes .rows").focus(); await page.keyboard.press("Meta+a");
  await page.getByRole("slider", { name: "Velocity" }).focus();
  await page.keyboard.press("ArrowDown"); await edits(page, 4);
  const vels = async (n: number) => [...new Set((await asked(page))[n]!.map((s) => "set" in s && s.now))];
  assert.deepEqual(await vels(3), [54, 22, 117]); // the one dragged, the painted and the rest, each by 10. With Shift by 1
  await acts(page);
  await page.locator(".editor .notes .rows").focus(); await page.keyboard.press("Shift+Meta+ArrowDown"); await edits(page, 5);
  assert.deepEqual(await vels(4), [53, 21, 116]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a typed loop asks once, on Enter, and Escape asks nothing. It fits beside a long clip name", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend&tab=notes"), loop = page.getByRole("textbox", { name: "Loop", exact: true });
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.changes.map((m) => (m.is === "edit" ? m.steps : [])));
  const answered = async () => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
  await loop.waitFor();
  const was = await loop.inputValue();
  await loop.fill("7");
  await loop.press("Escape");
  await loop.blur();
  await answered();
  assert.deepEqual([await asked(), await loop.inputValue()], [[], was]);
  // Words that are no number of bars say so, and ask nothing: the old length comes back on leaving.
  await loop.fill("x");
  await loop.press("Enter");
  await page.getByText("Type a number of bars, such as 4").waitFor();
  await loop.blur();
  await answered();
  assert.deepEqual([await asked(), await loop.inputValue()], [[], was]);
  assert.deepEqual(await problems(page), []);
  await loop.fill("2 bars");
  await loop.press("Enter");
  await answered();
  await loop.blur();
  await answered();
  assert.deepEqual((await asked()).map((s) => s.map((x) => ("set" in x && "now" in x ? [x.field, x.now] : x))), [[["loop", 8]]]);
  assert.equal(await loop.inputValue(), "2");
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "clip" ? [{ set: x.id, field: "name", now: "The answer to a very long question that was asked much earlier in the song" }] : []))));
  await page.setViewportSize({ width: 1080, height: 900 });
  await answered();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

/* ---- Note tools ---- */

test("the note tools are dawai's list: a new one shows up, drums have no octaves, Snap is off with the Grid, and a press sends the selected notes", async () => {
  const { page, faults, click, id, notes } = await writing(), tool = (name: string) => page.locator(".editor").getByRole("button", { name, exact: true });
  await pretend(page, (p) => { p.noteTools = [...p.noteTools, { id: "stutter", name: "Stutter", about: "Cuts each note in four.", pitch: false, settings: [] }]; p.cut(); });
  await tool("Stutter").waitFor();
  assert.equal(await tool("Stutter").getAttribute("title"), "Cuts each note in four.");
  await click(0.6, 36);
  await acts(page);
  await tool("Snap to grid").click();
  await edits(page, 1);
  assert.deepEqual(await asked(page), [[{ do: "shape", in: id, tool: "snap", with: { grid: "1/16" }, notes: [notes[0]] }]]);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("button", { name: /^Grid:/ }).click();
  await page.getByRole("menuitemcheckbox", { name: "Off" }).or(page.getByRole("menuitem", { name: "Off" })).or(page.getByRole("menuitemradio", { name: "Off" })).click();
  assert.deepEqual([await tool("Snap to grid").isDisabled(), await tool("Snap to grid").getAttribute("title"), await tool("Reverse").isDisabled()], [true, "The grid is off", false]);
  await tool("Octave up").waitFor();
  await page.getByRole("button", { name: "Drums", exact: true }).click();
  await tool("Reverse").waitFor();
  assert.equal(await page.locator(".editor").getByRole("button", { name: /^Octave/ }).count(), 0);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a tool's panel: each let-go asks once in one group, a key is a whole step, a refused one says who, and Escape takes it back", async () => {
  const { page, faults, id } = await writing(), swing = () => page.locator(".editor").getByRole("button", { name: "Swing", exact: true });
  const panel = page.getByRole("dialog", { name: "Swing" }), amount = panel.getByRole("slider", { name: "Amount" });
  const sent = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [{ group: m.group, again: m.again, steps: m.steps }] : [])));
  const undos = () => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "undo").length);
  await swing().click();
  await amount.waitFor();
  assert.deepEqual(await problems(page), []);
  await amount.focus(); // the check takes the keyboard away
  await acts(page);
  await page.keyboard.press("ArrowUp");
  await edits(page, 1);
  assert.equal(await amount.getAttribute("aria-valuetext"), "51 %");
  // Keys for the window stay in the panel.
  await page.keyboard.press("2");
  await acts(page);
  await panel.getByRole("radio", { name: "1/8" }).click();
  await edits(page, 2);
  const [one, two] = await sent();
  assert.deepEqual([one!.again, two!.again, two!.group], [undefined, true, one!.group]);
  assert.deepEqual(two!.steps, [{ do: "shape", in: id, tool: "swing", with: { percent: 51, notes: "1/8" } }]);
  // A drag asks once, when it's let go.
  const box = (await amount.boundingBox())!;
  await acts(page);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y - 40, { steps: 5 });
  assert.equal((await sent()).length, 2);
  await page.mouse.up();
  await edits(page, 3);
  await pretend(page, (p) => { p.refusal = { why: "changed_since", wrong: "Moss changed it", causes: [{ who: "a2" }] }; });
  await amount.focus();
  await page.keyboard.press("ArrowUp");
  await panel.getByText(/Moss changed these notes too/).waitFor();
  assert.equal(await amount.getAttribute("aria-valuetext"), "50 %");
  assert.deepEqual(await problems(page), []);
  await amount.focus();
  await acts(page);
  await page.keyboard.press("ArrowUp");
  await edits(page, 5);
  const last = (await sent()).at(-1)!;
  assert.deepEqual([last.group === one!.group, last.again], [false, undefined]);
  await panel.getByText(/Moss changed/).waitFor({ state: "detached" });
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "hidden" });
  await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered);
  await settled(page);
  assert.equal(await undos(), 2); // the group there is now, and the one from before the refusal
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

