// Clips in Song: dragging, copying, trimming, splitting, renaming and deleting them, their menu, and the keys.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, frames, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const lane = (page: Page, name: string) => page.getByRole("group", { name: `${name}, clips` });
/** The steps of every edit that was asked for. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const spoken = (page: Page) => page.locator(".song .spoken");
const saying = (page: Page, text: string) => page.waitForFunction((text) => document.querySelector(".song .spoken")!.textContent === text, text);

/** The small song: 40 bars are in sight, with “Answer” on Bass in bars 9 to 24, and nothing before it. */
async function open(more = "") {
  const { page, faults } = await gallery.open(`view=Song&pretend${more}`), ids = await page.evaluate(() => {
    const { tracks } = (window as unknown as Its).dawai.known().music!, of = (name: string) => tracks.find((t) => t.name === name)!;
    return { answer: of("Bass").placed[0]!.clip.id!, bass: of("Bass").id, chords: of("Chords").id, drums: of("Drums").id };
  });
  const box = (await lane(page, "Bass").boundingBox())!, x = (bar: number) => box.x + ((bar - 1) / 40) * box.width;
  const y = async (name: string) => { const b = (await lane(page, name).boundingBox())!; return b.y + b.height / 2; };
  const drag = async (from: [string, number], to: [string, number]) => { await page.mouse.move(x(from[1]), await y(from[0])); await page.mouse.down(); await page.mouse.move(x(to[1]), await y(to[0]), { steps: 6 }); };
  return { page, faults, ids, x, y, drag };
}

/** The steps without the switches that dawai is told are fills. */
const noFills = (asked: readonly (readonly object[])[]) => asked.map((all) => all.map((s) => { const { fills: _, ...rest } = s as Record<string, unknown>; return rest; }));

test("a clip dragged to another track asks for nothing until it's let go, and then once. Escape asks for nothing", async () => {
  const { page, faults, ids, drag } = await open();
  await drag(["Bass", 10], ["Drums", 14]);
  await page.keyboard.press("Escape"); await page.mouse.up();
  await drag(["Bass", 10], ["Chords", 14]);
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(await problems(page), []);
  await page.evaluate(({ answer, chords }) => { (window as unknown as Its).pretend.acts = { did: [{ set: answer as never, field: "in", now: chords }, { set: answer as never, field: "at", now: 48 }] }; }, ids);
  await page.mouse.up();
  await saying(page, "Chords, 13.1, “Answer” selected");
  assert.deepEqual(await asked(page), [[{ do: "move_clips", moves: [{ id: ids.answer, to: { in: ids.chords, at: 48 } }] }]]);
  assert.deepEqual(faults, []);
});

test("an edge dragged asks for nothing until it's let go, and then once, with both edges. Escape asks for nothing", async () => {
  const { page, faults, ids, x, y } = await open(), at = await y("Bass");
  const drag = async (from: number, to: number) => { await page.mouse.move(from, at); await page.mouse.down(); await page.mouse.move(to, at, { steps: 6 }); };
  const acts = () => pretend(page, (p) => { p.acts = { did: [] }; });
  await drag(x(25) - 3, x(21) - 3);
  await page.keyboard.press("Escape"); await page.mouse.up();
  await drag(x(25) - 3, x(21) - 3);
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.deepEqual(await problems(page), []);
  await acts();
  await page.mouse.up();
  await drag(x(9) + 3, x(11) + 3);
  await settled(page);
  assert.equal((await asked(page)).length, 1);
  await acts();
  await page.mouse.up();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 2);
  const trim = (at: number, until: number) => [{ do: "trim_clip", id: ids.answer, at, until }];
  assert.deepEqual(await asked(page), [trim(32, 80), trim(40, 96)]);
  assert.deepEqual(faults, []);
});

test("by keyboard: ⌥⇧→ moves the end, ⌘E splits at the place and selects the second part, and outside the clip says so", async () => {
  const { page, faults, ids } = await open();
  await page.setViewportSize({ width: 1316, height: 900 }); // the view as wide as this test was written for
  await settled(page);
  await lane(page, "Bass").focus();
  await page.keyboard.press("ArrowRight");
  for (const key of ["Meta+ArrowRight", "Meta+ArrowRight"]) await page.keyboard.press(key);
  if (!/Answer/.test((await spoken(page).textContent())!)) await page.keyboard.press("Meta+ArrowLeft");
  await saying(page, "Bass, 9.1, “Answer” selected");
  await page.keyboard.press("Meta+e"); // at its start, which isn't inside it
  await says(page, "“Answer” can only be split somewhere inside it. Put the place or the playhead there.");
  assert.deepEqual(await asked(page), []);
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.keyboard.press("Alt+Shift+ArrowRight");
  await page.waitForFunction(() => (window as unknown as Its).pretend.number === 501); // answered, so the next `acts` is for the split
  await page.keyboard.press("ArrowRight");
  await saying(page, "Bass, 10.1, “Answer” selected");
  await page.evaluate((id) => {
    const { pretend } = window as unknown as Its, clip = pretend.song.get(id as never) as object;
    pretend.acts = { did: [{ made: { ...clip, id: "c9000", name: "Second", at: 36, for: 60 } } as never, { set: id as never, field: "for", now: 4 } as never], ids: { "?part0": "c9000" } };
  }, ids.answer);
  await page.keyboard.press("Meta+e");
  await saying(page, "Bass, 10.1, “Second” selected");
  assert.deepEqual(await asked(page), [[{ do: "trim_clip", id: ids.answer, at: 32, until: 100 }], [{ do: "split_clip", as: "?part0", id: ids.answer, at: 36 }]]);
  assert.deepEqual(faults, []);
});

test("renaming from the menu: the field stands on the clip, a drag in it moves nothing, and Enter renames", async () => {
  const { page, faults, ids, x, y } = await open(), field = page.getByRole("textbox", { name: "Clip name" });
  await page.mouse.click(x(12), await y("Bass"), { button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await field.waitFor();
  const box = (await field.boundingBox())!;
  assert.ok(Math.abs(box.x - x(9)) < 12, `the field is at ${box.x}, and the clip at ${x(9)}`);
  assert.deepEqual(await problems(page), []); // it takes the keyboard, which closes the field
  await field.waitFor({ state: "detached" });
  await page.mouse.click(x(12), await y("Bass"), { button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await field.waitFor();
  await page.mouse.move(box.x + 8, box.y + box.height / 2); await page.mouse.down(); await page.mouse.move(box.x + 150, box.y + box.height / 2, { steps: 4 }); await page.mouse.up();
  await page.mouse.dblclick(box.x + 8, box.y + box.height / 2);
  await settled(page);
  assert.deepEqual(await asked(page), []);
  await field.fill("Hook");
  await pretend(page, (p) => { p.acts = { did: [] }; });
  // As on a busy computer: the field goes long after the next frame. React draws from a message, so that's held back.
  await page.evaluate(() => {
    const post = MessagePort.prototype.postMessage;
    MessagePort.prototype.postMessage = function (this: MessagePort, message: unknown) { setTimeout(() => post.call(this, message), 300); };
    Object.assign(window, { prompt_again: () => { MessagePort.prototype.postMessage = post; } });
  });
  await field.press("Enter");
  await field.waitFor({ state: "detached" });
  await page.evaluate(() => (window as unknown as { prompt_again: () => void }).prompt_again());
  assert.deepEqual(await asked(page), [[{ set: ids.answer, field: "name", now: "Hook" }]]);
  await page.waitForFunction(() => document.activeElement?.getAttribute("data-lane"));
  await page.keyboard.press("Meta+r");
  await field.waitFor();
  await page.evaluate((id) => (window as unknown as Its).pretend.by("a2", { remove: id as never }), ids.answer);
  await field.waitFor({ state: "detached" });
  assert.equal((await asked(page)).length, 1);
  assert.deepEqual(faults, []);
});

test("Moss removes the clip that's dragged: the drag ends and says who. The page doesn't turn while dragging, and follows again after one that changed nothing", async () => {
  const { page, faults, ids, x, y, drag } = await open(), follows = page.getByRole("button", { name: "Follow", exact: true });
  await drag(["Bass", 10], ["Bass", 14]);
  await page.evaluate((id) => (window as unknown as Its).pretend.by("a2", { remove: id as never }), ids.answer);
  await says(page, "Moss removed “Answer”, so it wasn’t moved.");
  await page.mouse.move(x(16), await y("Bass"));
  await page.mouse.up();
  await frames(page);
  assert.deepEqual(await asked(page), []);
  await page.getByRole("button", { name: "Undo theirs" }).click();
  await page.waitForFunction((id) => (window as unknown as Its).dawai.known().music!.tracks.some((t) => t.placed.some((p) => p.clip.id === id)), ids.answer);
  assert.equal(await page.locator(".notice", { hasText: "Answer" }).count(), 0);
  assert.equal(await follows.count(), 0, "it still follows");
  assert.deepEqual(faults, []);
});

test("bars: dragged over empty lanes and tracks, copied right after with ⌘D, and deleted", async () => {
  const { page, faults, ids, drag } = await open();
  await drag(["Bass", 3.5], ["Chords", 6.5]);
  await page.mouse.up();
  await saying(page, "bars 3 to 6 selected on 2 tracks");
  assert.deepEqual(await problems(page), []);
  await lane(page, "Bass").focus(); // as after the drag. `problems` took it away
  const acts = () => pretend(page, (p) => { p.acts = { did: [] }; });
  await acts();
  await page.keyboard.press("Meta+d");
  await saying(page, "bars 7 to 10 selected on 2 tracks");
  await acts();
  await page.keyboard.press("Backspace");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 2);
  const tracks = [ids.bass, ids.chords];
  assert.deepEqual(noFills(await asked(page)), [[{ do: "copy_bars", tracks, from: 8, until: 24, to: 24, along: "tracks" }], [{ do: "clear", tracks, from: 24, until: 40 }]]);
  assert.deepEqual(faults, []);
});

test("the menu on selected bars duplicates, copies and deletes them, by mouse and keyboard", async () => {
  const { page, faults, ids, x, y, drag } = await open();
  await drag(["Bass", 3.5], ["Chords", 6.5]);
  await page.mouse.up();
  await saying(page, "bars 3 to 6 selected on 2 tracks");
  const menu = page.getByRole("menu", { name: "Selected bars" });
  // Only once the last edit is answered: its answer would take the next one's `acts` with it.
  const acts = async () => {
    await answered(page);
    await pretend(page, (p) => { p.acts = { did: [] }; });
  };
  const choose = async (name: string) => { await menu.getByRole("menuitem", { name, exact: true }).click(); await menu.waitFor({ state: "detached" }); };
  await page.mouse.click(x(4.5), await y("Bass"), { button: "right" });
  await menu.waitFor();
  assert.deepEqual(await menu.locator("button").evaluateAll((all) => all.map((e) => [e.querySelectorAll("span")[1]!.textContent, e.querySelector("kbd")?.textContent])), [["Loop these bars", "L"], ["Duplicate", "⌘D"], ["Copy", "⌘C"], ["Remove", "⌫"], ["Insert empty bars before", undefined], ["Remove and close the gap", undefined]]);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await acts();
  await choose("Duplicate");
  await saying(page, "bars 7 to 10 selected on 2 tracks");
  await lane(page, "Bass").focus();
  await page.keyboard.press("Meta+Enter");
  await choose("Copy");
  await saying(page, "bars 7 to 10 selected on 2 tracks"); // copying leaves them selected
  await page.keyboard.press("Meta+Enter"); // the lane has the keyboard again
  await acts();
  await choose("Remove");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 2);
  const tracks = [ids.bass, ids.chords];
  assert.deepEqual(noFills(await asked(page)), [[{ do: "copy_bars", tracks, from: 8, until: 24, to: 24, along: "tracks" }], [{ do: "clear", tracks, from: 24, until: 40 }]]);
  // What was copied from the menu is what ⌘V puts back.
  await acts();
  await page.keyboard.press("Meta+v");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 3);
  // The stand-in took nothing away, so the clips are as they were when they were copied.
  assert.deepEqual(noFills(await asked(page)).at(-1), [{ do: "copy_bars", tracks, from: 24, until: 40, to: 24, along: "tracks" }]);
  await answered(page); // so a fault in it is in `faults` by now
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("by keyboard: the arrows, the clip's menu, copy, delete and paste where it was, and Enter for a new clip", async () => {
  const { page, faults, ids } = await open();
  await lane(page, "Bass").focus();
  for (const key of ["ArrowRight", "Meta+ArrowRight", "Meta+ArrowRight"]) await page.keyboard.press(key);
  if (!/Answer/.test((await spoken(page).textContent())!)) await page.keyboard.press("Meta+ArrowLeft");
  await saying(page, "Bass, 9.1, “Answer” selected");
  await page.keyboard.press("Meta+Enter");
  assert.deepEqual(await page.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.querySelectorAll("span")[1]!.textContent)), ["Open", "Rename", "Duplicate", "Split", "Copy", "Copy to Clips", "Bounce to sample…", "Remove", "Vary the notes", "Repeat some notes"]);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("menuitem", { name: "Copy", exact: true }).click();
  await lane(page, "Bass").focus();
  await page.keyboard.press("Backspace");
  await saying(page, "Bass, 9.1, empty");
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.keyboard.press("Meta+v");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 2);
  const [gone, back] = await asked(page) as [unknown, { do: string; name: string; to: object; notes: object[] }[]];
  assert.deepEqual([gone, back[0]!.do, back[0]!.name, back[0]!.to, back[0]!.notes.length], [[{ remove: ids.answer }], "put_clip", "Answer", { in: ids.bass, at: 32, for: 64 }, 12]);
  await saying(page, "Bass, 25.1, empty"); // it's been answered, and the next one goes after it
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "edit").length === 3);
  assert.equal(((await asked(page)).at(-1) as { name: string }[])[0]!.name, "Clip");
  assert.deepEqual(faults, []);
});

/** The next clip that's asked for goes in this track's first row without one. `of`: the clip it's a copy of. */
const putsInGrid = (page: Page, track: string, name: "?clip" | "?copy0", of?: string) => page.evaluate(({ track, name, of }) => {
  const { pretend: p } = window as unknown as Its, all = [...p.song.values()];
  const rows = all.flatMap((x) => (x.kind === "row" ? [x] : [])).sort((a, b) => a.order - b.order), taken = new Set(all.flatMap((x) => (x.kind === "clip" && x.in === track ? [x.row] : [])));
  const row = rows.find((r) => !taken.has(r.id))?.id ?? ("r9000" as never), made = rows.some((r) => r.id === row) ? [] : [{ made: { id: row, kind: "row", name: "", order: rows.length + 1 } }];
  const { at: _, for: __, ...from } = (of ? p.song.get(of as never) : { name: "Clip", loop: 4, from: 0 }) as Record<string, unknown>;
  p.acts = { did: [...made, { made: { ...from, id: "c9000", kind: "clip", in: track, row } }] as never, ids: { [name]: "c9000" as never } };
}, { track, name, of });
const openTile = (page: Page, name: RegExp) => page.waitForFunction((name) => new RegExp(name).test(document.activeElement?.matches(".clips .tile.open") ? document.activeElement.getAttribute("aria-label")! : ""), name.source);

test("Copy to Clips from a clip's menu, then Show it. And a double-click on an empty slot makes a clip and opens it, without a launch", async () => {
  const { page, faults, ids, x, y } = await open();
  await putsInGrid(page, ids.bass, "?copy0", ids.answer);
  await page.mouse.click(x(10), await y("Bass"), { button: "right" });
  await page.getByRole("menuitem", { name: "Copy to Clips" }).click();
  await page.getByRole("button", { name: "Show it", exact: true }).click();
  await openTile(page, /^Answer, Bass/);
  assert.equal(await page.getByRole("button", { name: "Show it", exact: true }).count(), 0);
  assert.deepEqual(await problems(page), []);
  await putsInGrid(page, ids.chords, "?clip");
  await page.getByRole("button", { name: "Empty slot on Chords" }).first().dblclick();
  await openTile(page, /^Clip, Chords/);
  await answered(page); // the empty slot had the keyboard already, and the window gives it to the clip once more
  assert.deepEqual((await asked(page)).map((steps) => steps.map((s) => ("do" in s ? s.do : s))), [["copy_clips"], ["put_clip"]]);
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.some((m) => (m.is as string) === "launch")), false);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in a very large song: everything selected and dragged together", async () => {
  const { page, faults } = await gallery.open("view=Song&state=big"), first = page.locator("[data-lane]").first(), box = (await first.boundingBox())!;
  await first.focus();
  await page.keyboard.press("Meta+a");
  await settled(page);
  assert.match((await spoken(page).textContent())!, /^\d{4} clips selected$/);
  assert.deepEqual(await problems(page), []);
  await page.mouse.move(box.x + 300, box.y + 20); await page.mouse.down(); await page.mouse.move(box.x + 420, box.y + 60, { steps: 4 });
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape"); await page.mouse.up();
  assert.deepEqual(faults, []);
});

test("by keyboard, the menu of selected bars puts empty ones before them, which are selected then, and closes the gap, which selects nothing", async () => {
  const { page, faults, drag } = await open();
  await drag(["Bass", 3.5], ["Chords", 4.5]);
  await page.mouse.up();
  await saying(page, "bars 3 to 4 selected on 2 tracks");
  const menu = page.getByRole("menu", { name: "Selected bars" });
  const choose = async (name: string) => {
    await pretend(page, (p) => { p.acts = { did: [] }; });
    await lane(page, "Bass").focus();
    await page.keyboard.press("Meta+Enter");
    await menu.waitFor();
    const line = menu.locator("button", { hasText: name });
    for (let n = 0; n < 8 && !(await line.evaluate((e) => e === document.activeElement)); n++) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await menu.waitFor({ state: "detached" });
  };
  await choose("Insert empty bars before");
  await page.getByText("Added 2 bars at bar 3, on every track.").waitFor();
  await saying(page, "bars 3 to 4 selected on 2 tracks");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await choose("Remove and close the gap");
  await page.getByText("Removed bars 3–4 on every track.").waitFor();
  await settled(page);
  assert.doesNotMatch((await lane(page, "Bass").getAttribute("aria-label")) + ((await page.locator(".song").textContent()) ?? ""), /selected/);
  const steps = noFills(await asked(page));
  assert.deepEqual(steps, [[{ do: "insert_bars", at: 8, long: 8 }], [{ do: "remove_bars", from: 8, until: 16 }]]);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("bars selected: L loops exactly those, and again turns it off. Their menu has the same line, by mouse and keyboard", async () => {
  const { page, faults, x, y, drag } = await open();
  const reads = (what: string) => page.waitForFunction((what) => document.querySelector(".loops button")?.textContent?.replace("\u00a0", " ") === what, what);
  const loops = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "loop" ? ["from" in m ? [m.from, m.to] : m.set] : [])));
  await drag(["Bass", 5.5], ["Bass", 8.5]);
  await page.mouse.up();
  await saying(page, "bars 5 to 8 selected on Bass");
  await page.keyboard.press("l");
  await reads("Looping 5–8");
  await page.keyboard.press("l");
  await reads("Loop 5–8");
  const menu = async () => { await page.mouse.click(x(6.5), await y("Bass"), { button: "right" }); await page.getByRole("menu", { name: "Selected bars" }).waitFor(); };
  const line = page.getByRole("menuitemcheckbox", { name: "Loop these bars" });
  await menu();
  await line.click();
  await reads("Looping 5–8");
  await menu();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await lane(page, "Bass").focus();
  await page.keyboard.press("Meta+Enter");
  await line.click(); // they're looping, so it stops
  await reads("Loop 5–8");
  assert.deepEqual(await loops(), [[16, 32], "off", "on", "off"]);
  await saying(page, "bars 5 to 8 selected on Bass"); // the selection stays
  // Other bars than the band's: those loop instead. A clip in them has their menu, not its own.
  await drag(["Bass", 3.5], ["Bass", 4.5]);
  await page.mouse.up();
  await lane(page, "Bass").focus();
  await page.keyboard.press("l");
  await reads("Looping 3–4");
  assert.deepEqual((await loops()).at(-1), [8, 16]);
  await drag(["Chords", 1.5], ["Bass", 12.5]); // over the start of “Answer”
  await page.mouse.up();
  await page.mouse.click(x(10.5), await y("Bass"), { button: "right" });
  await page.getByRole("menu", { name: "Selected bars" }).waitFor();
  assert.equal(await line.count(), 1);
  assert.deepEqual(await page.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.querySelectorAll("span")[1]!.textContent)), ["Duplicate", "Copy", "Remove", "Insert empty bars before", "Remove and close the gap"], "not the clip’s");
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
