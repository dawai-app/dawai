// Master's own sound: its row in Sound, its boxes in the Sound tab, and the ways to select it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, type Its } from "./pretending.ts";
import { mastered } from "../link/songs.ts";

const gallery = theGallery(), { eq, limiter } = mastered();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
/** What the next move, copy or removal of the box `id` on Master comes to: it changes places with the box that sends to it, has a
 *  copy after it, or goes, with its cables joined up. */
const actsAs = (page: Page, id: string, does: "move" | "copy" | "remove") => page.evaluate(({ id, does }) => {
  const { pretend } = window as unknown as Its, all = [...pretend.song.values()];
  const cables = all.flatMap((t) => (t.kind === "cable" ? [t] : [])), sound = cables.filter((c) => c.into === "sound");
  const into = (to: string) => sound.find((c) => c.to === to)!, out = sound.find((c) => c.from === id)!, box = all.find((t) => t.id === id)!;
  const set = (thing: string, field: string, now: string) => ({ set: thing, field, now });
  const did = does === "move" ? [set(into(into(id).from).id, "to", id), set(into(id).id, "from", id), set(into(id).id, "to", into(id).from), set(out.id, "from", into(id).from)]
    : does === "copy" ? [{ made: { ...box, id: "n950", name: "Filter 2" } }, set(out.id, "from", "n950"), { made: { id: "w950", kind: "cable", from: id, to: "n950", into: "sound" } }]
    : [set(into(id).id, "to", out.to), ...cables.filter((c) => c === out || (c.to === id && c.into !== "sound")).map((gone) => ({ gone })), { gone: box }];
  pretend.acts = { did: did as never, ...(does === "copy" && { ids: { "?copy": "n950" as never } }) };
}, { id, does });
/** What has been asked to change: each message's kind, and what it's about. */
const changes = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "turn" || m.is === "let_go" ? [m.set] : m.is === "edit" ? [JSON.stringify(m.steps)] : ["solo", "unsolo"].includes(m.is) ? [m.is] : [])));
const boxes = (page: Page, within: string) => page.locator(`${within} [data-box-id]`).evaluateAll((all) => all.map((e) => (e as HTMLElement).dataset.boxId));

test("Sound has Master last, its boxes open and turn, and M and S leave it alone", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), row = page.locator(".sound-row.master");
  await row.waitFor();
  assert.equal(await page.locator(".sound-row").last().getAttribute("data-track"), "main");
  assert.deepEqual(await boxes(page, ".sound-row.master"), [eq, limiter]);
  assert.equal(await row.getByRole("button", { name: /To / }).count(), 0, "it goes nowhere else");
  await row.getByRole("slider", { name: "Master level" }).waitFor();
  await row.getByRole("button", { name: "Master: show its sound" }).click();
  const patch = page.locator(".editor .patch");
  await patch.waitFor();
  // Its level comes between the two: the mixer stands there.
  const left = async (name: string) => (await patch.locator(".node").filter({ has: page.getByText(name, { exact: true }) }).boundingBox())!.x;
  assert.ok(await left("EQ") < await left("Mixer") && await left("Mixer") < await left("Limiter"));
  assert.equal(await patch.locator(".cable.sound").count(), 2);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  // After Master's level, the limiter's way to the end can't be changed or removed: it couldn't be picked again.
  await patch.getByRole("button", { name: "Limiter", exact: true }).focus();
  await page.keyboard.press("Enter");
  const way = page.locator(".box-panel .ways");
  await way.getByText("The end of Master").waitFor();
  assert.equal(await way.getByRole("button", { name: /^(Change|Remove):/ }).count(), 0);
  await way.getByRole("button", { name: "+ Add send…" }).waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await way.getByRole("button", { name: "+ Add send…" }).focus();
  await page.keyboard.press("Escape");
  await patch.waitFor();
  await patch.getByRole("slider", { name: "Push" }).focus();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => (window as unknown as Its).pretend.changes.length === 1);
  await answered(page);
  assert.deepEqual([...new Set(await changes(page))], [limiter], "the box it's on, and no other");
  const before = await changes(page);
  await patch.getByRole("button", { name: "Limiter", exact: true }).focus();
  await page.keyboard.press("m");
  await page.keyboard.press("s");
  await answered(page);
  assert.deepEqual(await changes(page), before);

  // Its other tabs say what it hasn't got.
  for (const [tab, says] of [["Notes", "Master has no notes."], ["Automation", "Master’s automation is in Song, under “Shared by the whole song”."], ["Stutter", "Master has no stutters."]] as const) {
    await page.locator(".editor").getByRole("tab", { name: tab }).click();
    await page.getByText(says).waitFor();
  }
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in Clips the word Master selects it, and a box on it can be switched off", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master"), name = page.getByRole("button", { name: "Master: show its sound" });
  await name.click();
  await page.locator(".editor .patch").waitFor();
  assert.equal(await name.getAttribute("aria-pressed"), "true");
  assert.deepEqual(await boxes(page, ".editor .patch"), [eq, limiter]);
  await page.locator(".editor .patch").getByRole("button", { name: "EQ", exact: true }).focus();
  await page.keyboard.press("0");
  await page.locator(".editor .patch").getByRole("button", { name: "EQ, Off" }).waitFor();
  await answered(page);
  assert.equal((await changes(page)).at(-1), JSON.stringify([{ set: eq, field: "on", now: false }]));
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("with 30 tracks Master stays at the bottom while they scroll", async () => {
  const { page, faults } = await gallery.open("view=Sound&state=full");
  const gap = () => page.evaluate(() => document.querySelector(".sound")!.getBoundingClientRect().bottom - document.querySelector(".sound-row.master")!.getBoundingClientRect().bottom);
  assert.ok(Math.abs(await gap()) <= 8);
  await page.locator(".sound").evaluate((e) => { e.scrollTop = e.scrollHeight / 2; });
  await settled(page);
  assert.ok(Math.abs(await gap()) <= 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("an effect from Sounds goes onto Master before its limiter, and can be moved, copied, moved by a macro and removed", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), row = page.locator(".sound-row.master"), patch = page.locator(".editor .patch");
  await row.getByRole("button", { name: "Master: show its sound" }).click();
  await patch.waitFor();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const sounds = page.locator(".sounds"), box = (name: string) => patch.getByRole("button", { name, exact: true });
  await sounds.getByText("At the end of Master, before the limiter").waitFor();
  await sounds.getByText("Adds a new track").waitFor();
  await sounds.locator("li[id='sound-filter']").focus(); // its Add stands there then
  await sounds.getByRole("button", { name: "Add Filter", exact: true }).click();
  await box("Filter").waitFor();
  await answered(page);
  assert.match((await changes(page)).at(-1)!, /"do":"add_sound".*"to":"main"/);
  const x = async (name: string) => (await patch.locator(".node").filter({ has: page.getByText(name, { exact: true }) }).boundingBox())!.x;
  assert.ok(await x("EQ") < await x("Filter") && await x("Filter") < await x("Mixer") && await x("Mixer") < await x("Limiter"), "before Master's level");

  // The pretend program doesn't move or copy a box, so the test says what dawai would: the filter changes places with the EQ,
  // and then a copy of it comes right after it.
  const added = (await boxes(page, ".editor .patch")).find((id) => id !== eq && id !== limiter)!;
  await actsAs(page, added, "move");
  await box("Filter").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move earlier" }).click();
  await answered(page);
  assert.equal((await changes(page)).at(-1), JSON.stringify([{ do: "move_node", id: eq, after: added }]));
  assert.ok(await x("Filter") < await x("EQ"));
  await actsAs(page, added, "copy");
  await box("Filter").focus();
  await page.keyboard.press("Meta+d");
  await box("Filter 2").waitFor();
  await answered(page);
  assert.match((await changes(page)).at(-1)!, new RegExp(`"do":"copy_node".*"${added}"`));
  assert.ok(await x("Filter") < await x("Filter 2") && await x("Filter 2") < await x("EQ"));

  // A macro moves the limiter's Push: the box is on Master's row as it's on a track's, and a cable comes to it.
  const cables = page.locator(".sound .cables .cable"), before = await cables.count();
  await patch.getByRole("slider", { name: "Push" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move this with…" }).click();
  await page.getByRole("menuitem", { name: "Energy" }).click();
  await answered(page);
  await page.waitForFunction((n) => document.querySelectorAll(".sound .cables .cable").length === n + 1, before);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  await actsAs(page, limiter, "remove");
  await box("Limiter").focus();
  await page.keyboard.press("Backspace");
  await box("Limiter").waitFor({ state: "detached" });
  await sounds.getByText("At the end of Master", { exact: true }).waitFor();
  await page.waitForFunction((n) => document.querySelectorAll(".sound .cables .cable").length === n, before);
  await answered(page);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Master's row stays clear of the cables to the tracks that scroll under it", async () => {
  const { page, faults } = await gallery.open("view=Sound&state=full");
  // Every place a cable ends is above Master's row, unless it's one of Master's own.
  const over = () => page.evaluate(() => {
    const top = document.querySelector(".sound-row.master")!.getBoundingClientRect().top;
    return [...document.querySelectorAll<SVGGeometryElement>(".sound .cables .cable")].flatMap((p) => {
      const m = p.getScreenCTM()!, all = p.getTotalLength(), end = p.getPointAtLength(all).matrixTransform(m);
      return end.y > top + 6 ? [Math.round(end.y - top)] : [];
    });
  });
  let drawn = 0;
  for (const part of [0, 0.3, 0.6]) {
    await page.locator(".sound").evaluate((e, part) => { e.scrollTop = e.scrollHeight * part; }, part);
    await settled(page);
    assert.deepEqual(await over(), []);
    drawn += await page.locator(".sound .cables .cable").count();
  }
  assert.ok(drawn > 0);
  assert.deepEqual(faults, []);
});

/** What the next move of the box `id` comes to: it's taken out, its neighbours are joined, and it goes in right after `after`. */
const movesAfter = (page: Page, id: string, after: string) => page.evaluate(({ id, after }) => {
  const { pretend } = window as unknown as Its, sound = [...pretend.song.values()].flatMap((t) => (t.kind === "cable" && t.into === "sound" ? [t] : []));
  const comes = sound.find((c) => c.to === id)!, goes = sound.find((c) => c.from === id)!;
  const joined = sound.filter((c) => c !== goes).map((c) => (c === comes ? { ...c, to: goes.to } : c));
  const set = (thing: string, field: string, now: string) => ({ set: thing, field, now });
  const on = joined.filter((c) => c.from === after);
  pretend.acts = { did: [set(comes.id, "to", goes.to), ...on.map((c) => set(c.id, "from", id)), set(goes.id, "from", after), set(goes.id, "to", id)] as never };
}, { id, after });
const own = (is: string) => mastered().song.find((t) => t.kind === "node" && t.in === "main" && t.is === is)!.id;
/** Master's boxes and its level, which the mixer stands for, from the left. */
const across = (patch: Locator, ...names: string[]) => Promise.all(names.map(async (name) => (await patch.locator(".node").filter({ has: patch.page().getByText(name, { exact: true }) }).boundingBox())!.x)).then((x) => x.every((at, i) => !i || x[i - 1]! < at));
const holds = (page: Page) => page.evaluate(() => document.activeElement?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId);
const lastStep = async (page: Page) => (await changes(page)).at(-1);

test("on Master a device steps past the level and back, and the Master tab says why Push can't be matched", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), patch = page.locator(".editor .patch");
  await page.locator(".sound-row.master").getByRole("button", { name: "Master: show its sound" }).click();
  await patch.waitFor();
  await page.getByRole("tab", { name: "Master" }).click();
  const part = page.locator(".mastering"), match = part.getByRole("button", { name: "Match −14 LUFS" });
  await part.getByRole("combobox", { name: "Target" }).selectOption("−14 LUFS, streaming");
  await match.waitFor();
  await answered(page);
  const move = async (name: string, way: "earlier" | "later", id: string, after: string) => {
    await movesAfter(page, id, after);
    await patch.getByRole("button", { name, exact: true }).click({ button: "right" });
    await page.getByRole("menuitem", { name: `Move ${way}`, exact: true }).click();
    await answered(page);
    assert.equal(await lastStep(page), JSON.stringify([{ do: "move_node", id, after }]));
    await page.waitForFunction((id) => document.activeElement?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId === id, id);
  };
  const undone = async (...names: string[]) => {
    const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "undo").length), was = await asked();
    await page.keyboard.press("Meta+z");
    await answered(page);
    assert.equal(await asked(), was + 1);
    assert.ok(await across(patch, ...names), "one undo puts it back");
  };

  await move("EQ", "later", eq, own("level"));
  assert.ok(await across(patch, "Mixer", "EQ", "Limiter"));
  await undone("EQ", "Mixer", "Limiter");
  await move("EQ", "later", eq, own("level"));
  await move("EQ", "earlier", eq, own("in"));
  assert.ok(await across(patch, "EQ", "Mixer", "Limiter"));
  await undone("Mixer", "EQ", "Limiter");
  await move("EQ", "earlier", eq, own("in"));

  // The limiter before the level: dawai then says of no box that its Push can be found.
  await move("Limiter", "earlier", limiter, eq);
  await page.evaluate(() => (window as unknown as Its).pretend.louderIs(null));
  assert.ok(await across(patch, "EQ", "Limiter", "Mixer"));
  const greyed = part.getByRole("button", { name: "Match −14 LUFS", disabled: true });
  await greyed.waitFor();
  assert.equal(await greyed.getAttribute("title"), "This needs a limiter after Master’s level, with all of the sound going through it.");
  assert.equal(await part.getByText("No limiter on Master").count(), 0);
  assert.equal(await part.getByRole("button", { name: "Add a limiter" }).count(), 0);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await move("Limiter", "later", limiter, own("level"));
  await page.evaluate((box) => (window as unknown as Its).pretend.louderIs({ set: box as never, field: "set.push" }), limiter);
  await match.and(page.locator(":not([disabled])")).waitFor();
  assert.equal(await holds(page), limiter);
  assert.ok(await across(patch, "EQ", "Mixer", "Limiter"));
  assert.deepEqual(faults, []);
});
