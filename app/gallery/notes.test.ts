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

test("in Song the panel's notes go up and down through the pitches, each clip keeps its place, and an agent never moves it, each clip keeps its place, and an agent never moves it", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass"), rows = page.locator(".notes .rows");
  const box = (await rows.boundingBox())!, first = await top(page), wheel = async (x: number, y: number) => { await page.mouse.move(box.x + 300, box.y + 60); await page.mouse.wheel(x, y); };
  await wheel(0, 60);
  await page.waitForFunction((to) => document.querySelector(".notes .rows")!.scrollTop === to, first + 60);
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
  assert.deepEqual(faults, []);
});

test("below Clips and Song, a scroll that turns round at the last pitch moves the notes at once", async () => {
  for (const view of ["view=Clips", "view=Song&open=bass"]) {
    const { page, faults } = await gallery.open(`${view}&selected=bass&tab=notes`), rows = page.locator(".notes .rows");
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
  const choose = async (name: string) => { await page.locator(".editor").getByRole("button", { name: /^Grid/ }).click(); await page.getByRole("menuitemcheckbox", { name, exact: true }).click(); };
  // Zoomed out on a longer clip, the boxes are still sixteenths.
  await change(page, "kick", { placed: [{ clip: { name: "Long", beats: 32, notes: [{ at: 0, long: 0.25, pitch: 36, loud: 1 }] }, from: 0, beats: 320 }] });
  await page.locator(".editor").getByRole("button", { name: "Grid: 1/16", exact: true }).waitFor();
  const zoom = await look();
  await choose("1/4");
  const quarters = await look();
  await choose("1/16");
  assert.equal(await look(), zoom);
  assert.notEqual(quarters, zoom);
  await choose("Off");
  assert.notEqual(await look(), zoom);
  await page.locator(".notes .area").hover();
  assert.equal(await page.locator(".notes .area").getAttribute("data-hint"), "Turn the Grid on to change hits.");
  assert.deepEqual(faults, []);
});

test("what it says: rows by name, no notes to play, no clip", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=notes&selected=perc&tab=notes");
  assert.match(await page.locator(".notes .strip-rows").innerText(), /Clap\s+Tom\s+Shaker\s+Other\s+notes/);
  await page.keyboard.press("1");
  const says = async (track: string, words: string) => { await page.getByRole("button", { name: new RegExp(`^([A-D], )?${track}$`) }).click(); await page.locator(".editor").getByText(words, { exact: true }).waitFor(); };
  await says("Voice", "This track has nothing that plays notes.");
  await says("Lead", "No clip yet");
  await page.keyboard.press("2");
  await page.locator(".editor").getByText("No clip yet", { exact: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("which clip Song's panel shows: the one last selected on the track, or else what's heard, or else the nearest", async () => {
  const { page, faults } = await gallery.open("view=Song&state=notes&open=hats"), panel = page.locator(".editor"), lane = page.locator('[data-lane="hats"]');
  const shows = (name: string) => panel.getByRole("group", { name: `${name}, steps` }).waitFor();
  const clips = [{ name: "Early", beats: 4, notes: [] }, { name: "Later", beats: 4, notes: [] }, { name: "Grid’s own", beats: 4, notes: [] }];
  const set = (by: Partial<Song["tracks"][number]>) => change(page, "hats", { clips: [clips[2]!], placed: [{ clip: { ...clips[0]!, id: "early" }, from: 0, beats: 16 }, { clip: { ...clips[1]!, id: "later" }, from: 48, beats: 16 }], ...by });
  const press = async (beat: number, mouse: { modifiers?: ["Shift"] } = {}) => { const box = (await lane.boundingBox())!; await lane.click({ ...mouse, position: { x: (beat / end) * box.width, y: 40 } }); };
  await set({});
  await shows("Later"); // the playhead is at 80, and it ends nearer to that
  const end = 288; // zoomed all the way out, a lane is the 64 bars and the 8 empty ones after them
  await set({ launched: 0 });
  await shows("Grid’s own");
  await press(2);
  await shows("Early");
  await press(50, { modifiers: ["Shift"] }); // two are selected, so nothing changes here
  await settled(page);
  await shows("Early");
  await press(120); // an empty place lets go of it
  await shows("Grid’s own");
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

/** In the editor below: a scroll, or with `pinch` a zoom, at a place over the notes. Whether the page may still move for it. */
const over = (page: Page, what: { x?: number; y?: number; pinch?: boolean; on?: string }) => page.locator(what.on ?? ".notes .area").evaluate((e, { x = 0, y = 0, pinch = false }) => {
  const r = e.getBoundingClientRect(), left = document.querySelector(".notes .area")?.getBoundingClientRect() ?? r;
  return e.dispatchEvent(new WheelEvent("wheel", { deltaX: x, deltaY: y, ctrlKey: pinch, bubbles: true, cancelable: true, clientX: left.left + left.width / 4, clientY: r.top + r.height / 2 }));
}, what);
const all = (page: Page) => page.locator(".editor").getByRole("button", { name: "Show all" });
/** Longer than a scroll goes on for. */
const rests = (page: Page) => page.evaluate(() => new Promise((r) => setTimeout(r, 350)));
const picture = (page: Page) => page.locator(".notes .area canvas").evaluate((e: HTMLCanvasElement) => { const d = e.getContext("2d")!.getImageData(0, 0, e.width, e.height).data; let sum = 0; for (let i = 0; i < d.length; i++) sum = (sum * 31 + d[i]!) | 0; return sum; });

test("below Clips, a pinch zooms the clip at the pointer and never the page, a sideways scroll moves along it, and + − 0 do the same", async () => {
  const { page, faults } = await gallery.open("view=Clips&selected=bass&tab=notes"), notes = page.locator(".notes .rows");
  const whole = await picture(page), put = page.locator(".editor").getByRole("button", { name: "Add to Song" }), at = await put.boundingBox();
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
  for (const tab of ["Automation", "Stutter"]) {
    await page.locator(".editor").getByRole("tab", { name: tab }).click();
    assert.equal(await over(page, { y: -40, pinch: true, on: ".editor > :last-child" }), false);
    await page.keyboard.press("+");
  }
  await page.locator(".editor").getByRole("tab", { name: "Notes" }).click();
  await page.locator(".notes").waitFor();
  assert.equal(await all(page).count(), 0);
});

test("below Song another clip never comes during a drag or a pinch. It waits until that's over, with its own zoom", async () => {
  const { page } = await gallery.open("view=Song&open=bass&tab=notes"), shows = (name: string) => page.locator(".editor").getByRole("group", { name: `${name}, notes` });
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
  for (const view of ["Clips&selected=bass&tab=notes", "Song&open=bass"]) {
    const { page } = await gallery.open(`view=${view}`);
    await page.setViewportSize({ width: 1080, height: 900 });
    await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => (t.id === "bass" ? { ...t, clips: t.clips.map((c) => c && { ...c, name: "The answer to a very long question that was asked much earlier in the song" }), placed: t.placed.map((p) => ({ ...p, clip: { ...p.clip, name: "The answer to a very long question that was asked much earlier in the song" } })) } : t)) })));
    await over(page, { y: -40, pinch: true });
    await all(page).waitFor();
    await settled(page);
    const { cut, over: run } = await page.locator(".editor .bar").evaluate((e) => { const name = e.querySelector(".clip-name")!; return { cut: name.scrollWidth > name.clientWidth, over: Math.max(...[...e.children].map((x) => x.getBoundingClientRect().right)) - e.getBoundingClientRect().right }; });
    assert.ok(cut && run <= 0.5, `${view}: ${cut} ${run}`);
  }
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
  // Each click asked for three things: the note it tries, that it's let go, and the edit.
  await pretend(page, (p) => { p.holding = false; p.acts = { did: [] }; p.answer(3); p.acts = { did: [] }; p.answer(3); });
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

test("Song's panel keeps its clip while something is dragged, also when the playhead goes on", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass"), row = page.locator(".editor"), shows = (name: string) => row.getByRole("group", { name: `${name}, notes` }).waitFor();
  await shows("Answer");
  // The playhead is at 40. “Answer” now ends at 46, and “Late” follows.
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
  await agent("Low"); // it looks again whenever the song changes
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

test("Double on a drum clip: a hit that's taken out of the second half is still in the first, and it's off when the loop would be over 64 bars", async () => {
  const { page, faults, clip, notes } = await drumming(), double = page.getByRole("button", { name: "Double", exact: true });
  const loop = page.getByRole("textbox", { name: "Loop", exact: true });
  assert.equal(await double.getAttribute("data-hint"), "Make the loop twice as long, with a copy in the second half");
  // What dawai does with it is tried in `song`. Here it says the same: every hit again, 8 beats on.
  await page.evaluate((id) => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()].flatMap((r) => (r.kind === "note" && r.in === id ? [r] : []));
    p.acts = { did: [{ set: id as never, field: "loop", was: 8, now: 16 }, ...all.map((n, i) => ({ made: { ...n, id: `x${8000 + i}` as never, at: n.at + 8 } }))] };
  }, clip);
  const before = await notes();
  await double.click();
  await edits(page, 1);
  await page.waitForFunction(() => document.querySelector<HTMLInputElement>(".editor .typed input")!.value === "4");
  await settled(page);
  assert.deepEqual(await asked(page), [[{ do: "double_loop", id: clip }]]);
  // The whole clip is still in view, so beat 9 is where the fifth beat was.
  const kicks = async () => (await notes()).filter((n) => n.pitch === 36).map((n) => n.at).sort((a, b) => a - b);
  assert.equal((await notes()).length, 2 * before.length);
  assert.deepEqual(await kicks(), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
  const area = (await page.locator(".editor .notes .area").boundingBox())!, row = (await page.locator(".notes .strip-rows > div > div").first().boundingBox())!.height;
  await page.mouse.click(area.x + (9.1 / 16) * area.width, area.y + 2.5 * row);
  await edits(page, 2);
  assert.deepEqual(await kicks(), [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15]);
  assert.deepEqual(await problems(page), []);
  await loop.fill("33");
  await loop.press("Enter");
  await edits(page, 3);
  await page.locator("button[data-cannot]", { hasText: "Double" }).waitFor();
  assert.equal(await double.getAttribute("data-hint"), "A loop can’t be longer than 64 bars.");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/* ---- Note tools ---- */

test("the note tools are dawai's list: a new one shows up, drums have no octaves, Snap is off with the Grid, and a press sends the selected notes", async () => {
  const { page, faults, click, id, notes } = await writing(), tool = (name: string) => page.locator(".editor").getByRole("button", { name, exact: true });
  await pretend(page, (p) => { p.noteTools = [...p.noteTools, { id: "stutter", name: "Stutter", about: "Cuts each note in four.", pitch: false, settings: [] }]; p.cut(); });
  await tool("Stutter").waitFor();
  assert.equal(await tool("Stutter").getAttribute("data-hint"), "Cuts each note in four.");
  await click(0.6, 36);
  await acts(page);
  await tool("Quantize").click();
  await edits(page, 1);
  assert.deepEqual(await asked(page), [[{ do: "shape", in: id, tool: "snap", with: { grid: "1/16" }, notes: [notes[0]] }]]);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("button", { name: /^Grid:/ }).click();
  await page.getByRole("menuitemcheckbox", { name: "Off" }).or(page.getByRole("menuitem", { name: "Off" })).or(page.getByRole("menuitemradio", { name: "Off" })).click();
  assert.deepEqual([await tool("Quantize").isDisabled(), await tool("Quantize").getAttribute("data-hint"), await tool("Reverse").isDisabled()], [true, "The grid is off", false]);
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


test("under Song, what of its loop a shorter clip never plays is dimmed, and says so when pointed at", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&still"), area = page.locator(".notes .area");
  // A four-bar loop with no notes, so a column is only the ground.
  const put = async (beats: number, into: number) => {
    await change(page, "bass", { placed: [{ clip: { name: "Four", beats: 16, notes: [] }, from: 0, beats, into }] });
    await page.getByRole("group", { name: "Four, notes" }).waitFor();
  };
  const told = async (at: number) => {
    const box = (await area.boundingBox())!;
    await page.mouse.move(box.x + (at / 16) * box.width, box.y + 40);
    return (await area.getAttribute("data-hint")) ?? "";
  };
  const words = "Not played: the clip is shorter than its loop.";
  // Each column is the second beat of a bar.
  const bars = async () => [await column(page, 1.5), await column(page, 5.5), await column(page, 9.5), await column(page, 13.5)];
  await put(64, 0);
  const whole = await bars();
  assert.equal(await told(1.5), "");
  await put(8, 8); // the second half
  assert.deepEqual((await bars()).map((c, i) => c !== whole[i]), [true, true, false, false]);
  assert.deepEqual([await told(1.5), await told(9.5)], [words, ""]);
  assert.deepEqual(await problems(page), []);
  await put(12, 8); // round the loop's end: all but the second bar
  assert.deepEqual((await bars()).map((c, i) => c !== whole[i]), [false, true, false, false]);
  assert.deepEqual([await told(5.5), await told(1.5), await told(13.5)], [words, "", ""]);
  // Below Clips it's the whole loop.
  await page.keyboard.press("2");
  await page.getByRole("button", { name: /^Rolling, Bass/ }).click({ modifiers: ["Alt"] });
  await page.getByRole("group", { name: "Rolling, notes" }).waitFor();
  assert.equal(await told(1.5), "");
  assert.deepEqual(faults, []);
});
