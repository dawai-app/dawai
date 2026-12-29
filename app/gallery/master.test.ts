// Master's own sound: its graph in Sound, its boxes in the Sound tab, and the ways to select it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { loudness, frames, pretend, type Its } from "./pretending.ts";
import { mastered } from "../link/songs.ts";
import { graphOf } from "./wholesong.ts";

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
const changes = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "turn" || m.is === "let_go" ? m.all.map((s) => s.set) : m.is === "edit" ? [JSON.stringify(m.steps)] : ["solo", "unsolo"].includes(m.is) ? [m.is] : [])));
const boxes = (page: Page, within: string) => page.locator(`${within} [data-box-id]`).evaluateAll((all) => all.map((e) => (e as HTMLElement).dataset.boxId));

test("Sound has Master last, its boxes open and turn, and M and S leave it alone", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), rail = page.getByRole("navigation", { name: "Tracks" });
  await rail.waitFor();
  assert.equal(await rail.getByRole("button").last().textContent(), "Master");
  const patch = await graphOf(page, "Master"), end = page.locator(".graph-end");
  await end.waitFor();
  assert.deepEqual(await boxes(page, ".graph-main .patch"), [eq, limiter]);
  assert.deepEqual(await end.getByRole("button").allTextContents(), ["– LUFS"], "it goes nowhere else: there's only its loudness");
  await end.getByRole("slider", { name: "Master level" }).waitFor();
  // Its level comes between the two: the mixer stands there.
  const left = async (name: string) => (await patch.locator(".node").filter({ has: page.locator(`b:text-is("${name}")`) }).boundingBox())!.x, level = async () => (await end.boundingBox())!.x;
  assert.ok(await left("EQ") < await level() && await level() < await left("Limiter"));
  assert.equal(await patch.locator(".cable.sound").count(), 2);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  // After Master's level, the limiter's way to the end can't be changed or removed: it couldn't be picked again.
  await patch.getByRole("button", { name: "Limiter, Limiter", exact: true }).focus();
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
  await patch.getByRole("button", { name: "Limiter, Limiter", exact: true }).focus();
  await page.keyboard.press("m");
  await page.keyboard.press("s");
  await answered(page);
  assert.deepEqual(await changes(page), before);

  assert.deepEqual(faults, []);
});

const tabs = (page: Page) => page.locator(".editor").getByRole("tab").allTextContents();
const chosenTab = (page: Page) => page.locator(".editor").getByRole("tab", { selected: true }).textContent();
const items = (page: Page) => page.locator("[role=menu]:popover-open [role^=menuitem]").allTextContents();

test("Master has Sound and Automation and no others, and a track's Notes is there again on going back", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master"), name = page.getByRole("button", { name: "Master: open its panel" });
  const bass = page.locator(".names").getByRole("button", { name: "Bass" });
  // The panel is open on it.
  await page.locator(".editor").getByRole("tab", { name: "Notes" }).click();
  await settled(page);
  assert.deepEqual(await tabs(page), ["Notes", "Sound", "Automation", "Stutter"]);
  await name.click();
  await page.locator(".editor .patch").waitFor();
  assert.deepEqual([await tabs(page), await chosenTab(page)], [["Sound", "Automation"], "Sound"]);
  await bass.click();
  await page.locator(".editor").getByRole("tab", { name: "Notes", selected: true }).waitFor();

  await name.click();
  await page.locator(".editor").getByRole("tab", { name: "Automation" }).click();
  await page.getByText("No automation yet.").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.locator(".editor").getByRole("button", { name: "Add a lane" }).press("Enter");
  await page.locator("[role=menu]:popover-open").waitFor();
  const groups = await page.locator("[role=menu]:popover-open [role=group]").evaluateAll((all) => all.map((g) => g.getAttribute("aria-label")));
  assert.deepEqual(groups, ["Master", "EQ", "Limiter", "Macros"]);
  const all = await items(page);
  assert.deepEqual(all.slice(0, 3), ["Level", "Pan", "Mute"]);
  assert.ok(all.includes("Energy") && all.some((i) => i.startsWith("Limiter: ")) && !all.some((i) => i.startsWith("Master")), all.join(", "));
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("menuitem", { name: "Level", exact: true }).or(page.getByRole("menuitemcheckbox", { name: "Level", exact: true })).click();
  const lane = page.locator(".editor [data-lane]");
  await lane.waitFor();
  await settled(page);
  assert.equal(await page.locator(".editor").getByRole("radiogroup", { name: /line to show/ }).count(), 0, "it has no clips");

  // A point put there goes to Master's own level, in the song's line.
  const box = (await lane.boundingBox())!, level = own("level");
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.mouse.click(box.x + box.width / 3, box.y + box.height / 2);
  await answered(page);
  const sent = (await changes(page)).at(-1)!;
  assert.ok(sent.includes(level) && sent.includes('"level"') && !sent.includes('"in"'), sent);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a send without a clip of its own has Sound and Automation only", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends"), name = (track: string) => page.locator(".names").getByRole("button", { name: new RegExp(`${track}: show|^([A-Z], )?${track}`) });
  await name("Bass").click(); // nothing is chosen at first here
  await page.locator(".editor").getByRole("tab", { name: "Notes" }).click();
  await settled(page);
  await name("Room").click();
  await page.locator(".editor").getByRole("tab", { name: "Sound", selected: true }).waitFor();
  assert.deepEqual(await tabs(page), ["Sound", "Automation"]);
  await name("Hats").click(); // nothing is sent to it: it's a track like any other
  await page.locator(".editor").getByRole("tab", { name: "Notes", selected: true }).waitFor();
  assert.deepEqual(await tabs(page), ["Notes", "Sound", "Automation", "Stutter"]);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Automation… on Master's level in Clips opens Master's own lane, and in Song it runs along the timeline", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master");
  await page.getByRole("slider", { name: "Master level", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Automation…" }).click();
  const editor = page.getByRole("region", { name: "Master editor" }), lane = editor.getByRole("application", { name: "Level line" });
  await lane.waitFor();
  await settled(page);
  assert.equal(await chosenTab(page), "Automation");
  await page.keyboard.press("1"); // Song has Master's level in the mixer
  await page.getByRole("button", { name: "Mixer", exact: true }).click();
  await page.getByRole("slider", { name: "Master level", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Automation…" }).click();
  await editor.locator(".along-song [data-lane]").waitFor();
  await editor.getByRole("button", { name: "Hide Level" }).waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in Clips the word Master selects it, and a box on it can be switched off", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=master"), name = page.getByRole("button", { name: "Master: open its panel" });
  await name.click();
  await page.locator(".editor .patch").waitFor();
  assert.equal(await name.getAttribute("aria-pressed"), "true");
  assert.deepEqual(await boxes(page, ".editor .patch"), [eq, limiter]);
  await page.locator(".editor .patch").getByRole("button", { name: "EQ, EQ", exact: true }).focus();
  await page.keyboard.press("0");
  await page.locator(".editor .patch").getByRole("button", { name: "EQ, EQ, Off" }).waitFor();
  await answered(page);
  assert.equal((await changes(page)).at(-1), JSON.stringify([{ set: eq, field: "on", now: false }]));
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("with 30 tracks Master stays at the foot of the list while they scroll", async () => {
  const { page, faults } = await gallery.open("view=Sound&state=full"), rail = page.locator(".graph-rail");
  const gap = () => page.evaluate(() => document.querySelector(".graph-rail")!.getBoundingClientRect().bottom - document.querySelector(".graph-rail .master")!.getBoundingClientRect().bottom);
  assert.ok(Math.abs(await gap()) <= 1);
  await rail.evaluate((e) => { e.scrollTop = e.scrollHeight / 2; });
  await settled(page);
  assert.ok(Math.abs(await gap()) <= 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("an effect from Sounds goes onto Master before its limiter, and can be moved, copied, moved by a macro and removed", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), patch = page.locator(".graph-main .patch");
  await graphOf(page, "Master");
  await patch.waitFor();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  const sounds = page.locator(".sounds"), box = (name: string) => patch.getByRole("button", { name: `${name}, ${name.replace(/ \d+$/, "")}`, exact: true });
  await sounds.getByText("At the end of Master, before the limiter").waitFor();
  await sounds.getByText("Add makes a new track.").waitFor();
  await sounds.locator("li[id='sound-filter']").focus(); // its Add stands there then
  await sounds.getByRole("button", { name: "Add Filter", exact: true }).click();
  await box("Filter").waitFor();
  await answered(page);
  assert.match((await changes(page)).at(-1)!, /"do":"add_sound".*"to":"main"/);
  const x = async (name: string) => (await patch.locator(".node").filter({ has: page.locator(`b:text-is("${name}")`) }).boundingBox())!.x;
  const level = (await page.locator(".graph-end").boundingBox())!.x;
  assert.ok(await x("EQ") < await x("Filter") && await x("Filter") < level && level < await x("Limiter"), "before Master's level");

  // The pretend program doesn't move or copy a box, so the test says what dawai would: the filter changes places with the EQ,
  // and then a copy of it comes right after it.
  const added = (await boxes(page, ".graph-main .patch")).find((id) => id !== eq && id !== limiter)!;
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

  // A macro moves the limiter's Push, as it moves a knob on a track.
  await patch.getByRole("slider", { name: "Push" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to macro…" }).click();
  await page.locator(".pinned").getByRole("slider", { name: "Energy" }).click();
  await answered(page);
  assert.match((await changes(page)).at(-1)!, /"cable"/);
  await settled(page);
  assert.deepEqual(await problems(page), []);

  await actsAs(page, limiter, "remove");
  await box("Limiter").focus();
  await page.keyboard.press("Backspace");
  await box("Limiter").waitFor({ state: "detached" });
  await sounds.getByText("At the end of Master", { exact: true }).waitFor();
  await answered(page);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/** What the next move of the box `id` comes to: it's taken out, its neighbours are joined, and it goes in right after `after`. */
const movesAfter = (page: Page, id: string, after: string) => page.evaluate(({ id, after }) => {
  const { pretend } = window as unknown as Its, sound = [...pretend.song.values()].flatMap((t) => (t.kind === "cable" && t.into === "sound" ? [t] : []));
  const comes = sound.find((c) => c.to === id)!, goes = sound.find((c) => c.from === id)!;
  const joined = sound.filter((c) => c !== goes).map((c) => (c === comes ? { ...c, to: goes.to } : c));
  // With what each was, so that an undo can put it back.
  const set = (thing: string, field: string, was: string, now: string) => ({ set: thing, field, was, now });
  const on = joined.filter((c) => c.from === after);
  pretend.acts = { did: [set(comes.id, "to", comes.to, goes.to), ...on.map((c) => set(c.id, "from", after, id)), set(goes.id, "from", id, after), set(goes.id, "to", goes.to, id)] as never };
}, { id, after });
const own = (is: string) => mastered().song.find((t) => t.kind === "node" && t.in === "main" && t.is === is)!.id;
/** Master's boxes and its level, from the left. */
const across = (patch: Locator, ...names: string[]) => Promise.all(names.map(async (name) => (await (name === "Level" ? patch.locator(".graph-end") : patch.locator(".node").filter({ has: patch.page().locator(`b:text-is("${name}")`) })).boundingBox())!.x)).then((x) => x.every((at, i) => !i || x[i - 1]! < at));
const holds = (page: Page) => page.evaluate(() => document.activeElement?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId);
const lastStep = async (page: Page) => (await changes(page)).at(-1);

test("on Master a device steps past the level and back, and the Loudness panel says why Push can't be matched", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), patch = page.locator(".graph-main .patch");
  await graphOf(page, "Master");
  await patch.waitFor();
  await loudness(page);
  const part = page.locator(".mastering"), match = part.getByRole("button", { name: "Match −14 LUFS" });
  await part.getByRole("combobox", { name: "Target" }).selectOption("−14 LUFS, streaming");
  await match.waitFor();
  await answered(page);
  const move = async (name: string, way: "earlier" | "later", id: string, after: string) => {
    await movesAfter(page, id, after);
    await patch.getByRole("button", { name: `${name}, ${name}`, exact: true }).click({ button: "right" });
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
  assert.ok(await across(patch, "Level", "EQ", "Limiter"));
  await undone("EQ", "Level", "Limiter");
  await move("EQ", "later", eq, own("level"));
  await move("EQ", "earlier", eq, own("in"));
  assert.ok(await across(patch, "EQ", "Level", "Limiter"));
  await undone("Level", "EQ", "Limiter");
  await move("EQ", "earlier", eq, own("in"));

  // The limiter before the level: dawai then says of no box that its Push can be found.
  await move("Limiter", "earlier", limiter, eq);
  await page.evaluate(() => (window as unknown as Its).pretend.louderIs(null));
  assert.ok(await across(patch, "EQ", "Limiter", "Level"));
  await loudness(page);
  const greyed = part.getByRole("button", { name: "Match −14 LUFS", disabled: true });
  await greyed.waitFor();
  assert.equal(await greyed.getAttribute("data-hint"), "Needs a limiter after Master’s level that all of the sound goes through.");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await move("Limiter", "later", limiter, own("level"));
  await page.evaluate((box) => (window as unknown as Its).pretend.louderIs({ set: box as never, field: "set.push" }), limiter);
  await page.waitForFunction((id) => document.activeElement?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId === id, limiter);
  assert.equal(await holds(page), limiter);
  await loudness(page);
  await match.and(page.locator(":not([disabled])")).waitFor();
  assert.ok(await across(patch, "EQ", "Level", "Limiter"));
  assert.deepEqual(faults, []);
});
