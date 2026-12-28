// Adding, naming, moving and deleting tracks in Song, on a song that a program sends the window. The program knows no music:
// what an action comes to is said in `acts`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "", more = "") => gallery.open(`view=Song&pretend=${scene}${more}`);
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [{ steps: m.steps, group: m.group }] : [])));
const names = (page: Page) => page.locator(".song-track .track-name").allTextContents();
const name = (page: Page, of: string) => page.locator(".song-track .track-name", { hasText: new RegExp(`^${of}$`) });
const focused = (page: Page) => page.evaluate(() => document.activeElement?.textContent);
const id = (page: Page, of: string) => page.evaluate((of) => [...(window as unknown as Its).pretend.song.values()].find((x) => x.kind === "track" && x.name === of)!.id, of);

/** The next action adds this track, after all the others or where `order` says. */
const adds = (page: Page, called: string, order = 20) => page.evaluate(({ called, order }) => {
  (window as unknown as Its).pretend.acts = { did: [{ made: { id: "t900" as never, kind: "track", name: called, colour: 7, order } }], ids: { "?track": "t900" as never } };
}, { called, order });

test("a new track: its name is ready to type, it says it has no sound, and one undo takes back both", async () => {
  const { page, faults } = await open(), before = await names(page);
  await adds(page, "Track 4");
  await page.getByRole("button", { name: "Add a track" }).click();
  const field = page.getByRole("textbox", { name: "Name of Track 4" });
  await field.waitFor();
  assert.equal(await field.evaluate((e) => e === document.activeElement), true);
  await page.keyboard.type("Hats");
  await page.keyboard.press("Enter");
  await name(page, "Hats").waitFor();
  await answered(page);
  assert.equal(await focused(page), "Hats");
  await page.locator(".song-track", { hasText: "Hats" }).getByText("No sound yet.").waitFor();
  assert.deepEqual(await problems(page), []);
  await name(page, "Hats").focus();
  const [added, named] = await asked(page);
  assert.deepEqual(added!.steps, [{ do: "add_track", as: "?track" }]);
  assert.equal(named!.group, added!.group);
  await page.keyboard.press("Control+z");
  await name(page, "Hats").waitFor({ state: "detached" });
  assert.deepEqual(await names(page), before);
  assert.equal(await page.locator(".notice", { hasText: "removed" }).count(), 0, "it was you");
  // Cmd T, in another view: it's selected, with the name dawai gave it.
  await page.keyboard.press("2");
  await adds(page, "Track 5");
  await page.keyboard.press("Control+t");
  await page.locator(".names .track-name[aria-pressed=true]", { hasText: "Track 5" }).waitFor();
  await page.keyboard.press("1");
  await name(page, "Track 5").waitFor();
  assert.equal(await page.locator("input.rename").count(), 0);
  assert.deepEqual(faults, []);
});

test("delete says who lost their sidechain, the keyboard goes to the next name, and an agent's delete of the track that's shown says who", async () => {
  const { page, faults } = await open(), [drums, bass] = [await id(page, "Drums"), await id(page, "Bass")];
  await page.evaluate(([drums, bass]) => {
    const p = (window as unknown as Its).pretend, box = [...p.song.values()].find((x) => x.kind === "node" && x.in === bass && !("own" in x && x.own))!;
    const act = p.answer;
    p.answer = (many) => {
      p.answer = act;
      // A `remove` is an edit like any other here, so what it did beside is added to the answer.
      const say = p.say;
      p.say = (...all) => say.call(p, ...all.map((m) => (m.is === "change" && m.answer ? { ...m, answer: { ...m.answer, outcome: { lost_trigger: [box.id], go_nowhere: [bass as never] } } } : m)));
      act.call(p, many);
      p.say = say;
    };
    return drums;
  }, [drums, bass]);
  await name(page, "Drums").focus();
  await page.keyboard.press("Backspace");
  await says(page, "Removed Drums and its 2 clips. Bass lost its sidechain. Bass now goes nowhere, so it’s silent.");
  await answered(page);
  assert.equal(await focused(page), "Bass");
  await page.keyboard.press("Enter"); // opens it
  await page.getByRole("region", { name: "Bass editor" }).waitFor();
  await page.evaluate((bass) => (window as unknown as Its).pretend.by("a2", { remove: bass as never }), bass);
  await says(page, "Moss removed “Bass”.");
  await page.getByRole("region", { name: "Chords editor" }).waitFor(); // the one after it
  await page.locator(".notice", { hasText: "Moss" }).getByRole("button", { name: "Undo theirs" }).click();
  await name(page, "Bass").waitFor();
  assert.deepEqual(faults, []);
});

/** The next action puts this track here. */
const moves = (page: Page, track: string, order: number) => page.evaluate(({ track, order }) => {
  (window as unknown as Its).pretend.acts = { did: [{ set: track as never, field: "order", was: 0, now: order }] };
}, { track, order });

test("the menu, its keys and Option arrows: the keyboard stays on the name that moves", async () => {
  const { page, faults } = await open();
  const bass = await id(page, "Bass");
  await name(page, "Bass").focus();
  await moves(page, bass, 0);
  await page.keyboard.press("Alt+ArrowUp");
  await answered(page);
  assert.deepEqual([await names(page), await focused(page)], [["Bass", "Drums", "Chords"], "Bass"]);
  await moves(page, bass, 3);
  await page.keyboard.press("Alt+ArrowDown");
  await answered(page);
  await moves(page, bass, 7);
  await page.keyboard.press("Alt+ArrowDown");
  await answered(page);
  assert.deepEqual([await names(page), await focused(page)], [["Drums", "Chords", "Bass"], "Bass"]);
  await name(page, "Bass").click({ button: "right" });
  await page.getByRole("menuitem", { name: /^Remove/ }).waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Chords menu" }).click();
  await page.getByRole("menuitem", { name: /^Rename/ }).click();
  await page.getByRole("textbox", { name: "Name of Chords" }).waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await name(page, "Chords").waitFor();
  assert.deepEqual((await asked(page)).map((a) => Object.keys(a.steps[0]!)[0]), ["do", "do", "do"], "Escape renames nothing");
  assert.deepEqual((await asked(page)).map((a) => (a.steps[0] as { place: unknown }).place), ["first", { after: await id(page, "Drums") }, { after: await id(page, "Chords") }]);
  assert.deepEqual(faults, []);
});

test("a track is dragged among 30 with the list scrolling: one reorder when let go, none on Escape", async () => {
  const { page, faults } = await open("large"), song = page.locator(".song"), first = name(page, "Track 1");
  const down = async () => {
    const a = (await first.boundingBox())!, box = (await song.boundingBox())!;
    await page.mouse.move(a.x + 10, a.y + a.height / 2);
    await page.mouse.down();
    await page.mouse.move(a.x + 10, box.y + box.height - 4, { steps: 5 });
  };
  await down();
  await page.waitForFunction(() => { const s = document.querySelector(".song")!; return s.scrollTop >= s.scrollHeight - s.clientHeight - 1; });
  await page.locator(".song-track.drop-after, .song-track.drop-before").waitFor();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered(page);
  assert.deepEqual([await asked(page), await page.locator(".editor, .moving, .drop-after, .drop-before").count()], [[], 0]);
  await song.evaluate((s) => (s.scrollTop = 0));
  await down();
  await page.waitForFunction(() => { const s = document.querySelector(".song")!; return s.scrollTop >= s.scrollHeight - s.clientHeight - 1; });
  await page.locator(".song-track.drop-after, .song-track.drop-before").waitFor();
  await page.evaluate(() => ((window as unknown as Its).pretend.acts = { did: [] }));
  await page.mouse.up();
  await answered(page);
  const all = await asked(page), step = all[0]!.steps[0] as { do: string; id: string; place: { after: string } };
  assert.equal(all.length, 1);
  assert.deepEqual([step.do, step.id], ["reorder", await id(page, "Track 1")]);
  assert.ok(step.place.after, JSON.stringify(step));
  assert.equal(await page.locator(".editor").count(), 0, "letting go opens nothing");
  assert.deepEqual(faults, []);
});
