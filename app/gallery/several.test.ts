// Selecting several knobs, levels, pans or sends, and taking several macros off the pinned row at once.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
/** Each request that changes the song: an edit's steps, or a hand's turn. */
type Asked = { field?: string; remove?: string }[];
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps as object[]] : m.is === "turn" || m.is === "let_go" ? [[{}]] : []))) as Promise<Asked[]>;
const selected = (page: Page) => page.evaluate(() => [...new Set([...document.querySelectorAll<HTMLElement>("[data-selected] [data-select]")].map((e) => e.getAttribute("aria-label")!))].sort());
const bar = (page: Page) => page.locator(".about-bar .several");
const shift = (at: Locator) => at.click({ modifiers: ["Shift"] });
/** Says it, with two more macros beside Energy. */
async function macros(page: Page) {
  await page.getByRole("slider", { name: "Energy" }).waitFor();
  await pretend(page, (p) => p.by("a2", ...["Dirt", "Space"].map((name, i) => ({ make: { id: `?${i}`, kind: "node", in: "song", is: "macro", name, on: true } }) as never)));
  await page.getByRole("slider", { name: "Space" }).waitFor();
  await answered(page);
}

test("Shift-click selects and lets go, a drag with Shift turns finely, and Escape or a click elsewhere lets all go", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await macros(page);
  const row = page.getByRole("region", { name: "Pinned" }), [energy, dirt, space] = ["Energy", "Dirt", "Space"].map((name) => row.getByRole("slider", { name })) as [Locator, Locator, Locator];
  await shift(energy);
  assert.deepEqual(await selected(page), ["Energy"]);
  assert.equal(await bar(page).count(), 0, "one alone needs no bar");
  await shift(dirt);
  await shift(space);
  await bar(page).getByText("3 macros selected").waitFor();
  await shift(space);
  // The pointer is still on the one that was let go, so the bar is about that until it moves.
  await page.mouse.move(700, 500);
  await bar(page).getByText("2 macros selected").waitFor();
  assert.deepEqual(await selected(page), ["Dirt", "Energy"]);
  assert.deepEqual(await asked(page), [], "selecting turns nothing");
  // Two Shift-clicks fast are no double-click, which would put it back where it started.
  await energy.dblclick({ modifiers: ["Shift"] });
  assert.deepEqual(await selected(page), ["Dirt", "Energy"]);
  assert.deepEqual(await asked(page), []);
  await page.mouse.move(700, 500);
  assert.deepEqual(await problems(page), []);
  // With Shift, a drag is still a fine turn, and selects nothing.
  const box = (await space.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.keyboard.down("Shift");
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 40, { steps: 8 });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await answered(page);
  assert.ok((await asked(page)).length > 0, "it was turned");
  assert.ok(!(await selected(page)).includes("Space"));
  assert.deepEqual(await selected(page), [], "and a press on what isn't selected let all go");
  await shift(energy);
  await shift(dirt);
  assert.equal((await selected(page)).length, 2);
  await page.keyboard.press("Escape");
  assert.deepEqual(await selected(page), [], "Escape");
  await shift(energy);
  await shift(dirt);
  await page.locator(".about-bar").click({ position: { x: 1200, y: 14 } });
  assert.equal((await selected(page)).length, 2, "the bar is where Remove and Deselect are");
  await page.locator("main.view").click({ position: { x: 5, y: 5 } });
  assert.deepEqual(await selected(page), [], "a click elsewhere");
  await shift(energy);
  await shift(dirt);
  await page.mouse.move(700, 500);
  await bar(page).getByRole("button", { name: "Deselect" }).click();
  assert.deepEqual(await selected(page), [], "Deselect");
  assert.deepEqual(faults, []);
});

test("Delete puts all that are selected back where they started, as one change", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await macros(page);
  const row = page.getByRole("region", { name: "Pinned" }), dirt = row.getByRole("slider", { name: "Dirt" }), space = row.getByRole("slider", { name: "Space" });
  for (const k of [dirt, space]) {
    await k.focus();
    await page.keyboard.press("PageUp");
    await answered(page);
  }
  await shift(dirt);
  await shift(space);
  const before = (await asked(page)).length;
  await dirt.focus();
  await page.keyboard.press("Delete");
  await answered(page);
  const since = (await asked(page)).slice(before);
  assert.equal(since.length, 1, JSON.stringify(since));
  assert.equal(since[0]!.length, 2);
  for (const k of [dirt, space]) assert.equal(await k.getAttribute("aria-valuenow"), "0");
  assert.deepEqual(faults, []);
});

test("\"Remove\" in the bar takes the selected macros in one change, without those that are gone meanwhile", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await macros(page);
  const row = page.getByRole("region", { name: "Pinned" });
  for (const name of ["Energy", "Dirt", "Space"]) await shift(row.getByRole("slider", { name }));
  await bar(page).getByText("3 macros selected").waitFor();
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((n) => n.kind === "node" && (n as { name?: string }).name === "Space")!.id } as never));
  await bar(page).getByText("2 macros selected").waitFor();
  const before = (await asked(page)).length;
  await bar(page).getByRole("button", { name: "Remove" }).press("Enter");
  await says(page, "Removed 2 macros.");
  await answered(page);
  const since = (await asked(page)).slice(before);
  assert.equal(since.length, 1, JSON.stringify(since));
  assert.deepEqual(since[0]!.map((s) => Object.keys(s).join()), ["remove", "remove"]);
  await row.getByText("Nothing pinned. Right-click a rack’s knob to pin it.").waitFor();
  assert.equal(await bar(page).count(), 0);
  await page.waitForFunction(() => document.activeElement?.textContent === "+ Macro");
  assert.deepEqual(faults, []);
});

test("by keyboard, with \"Select\" in the menu, and \"Remove 2\" there deletes a macro and only unpins a rack's knob", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const row = page.getByRole("region", { name: "Pinned" }), energy = row.locator(`.macro:not([data-macro="${ids.dirt}"]) [role=slider]`).first();
  await energy.waitFor();
  const choose = async (knob: Locator, item: string) => {
    await knob.press("Meta+Enter");
    await page.getByRole("menuitem", { name: item, exact: true }).press("Enter");
    await answered(page);
  };
  const onRack = page.locator(`section[data-rack][data-box-id="${ids.growl}"]`).getByRole("slider", { name: "Dirt" });
  await onRack.waitFor();
  await choose(onRack, "Pin");
  const pinned = row.locator(`.macro[data-macro="${ids.dirt}"]`).getByRole("slider");
  await pinned.waitFor();
  await choose(pinned, "Select");
  // The same setting in two places is selected in both.
  assert.equal(await page.locator(`[data-selected] [data-select="knob:${ids.dirt} value"]`).count(), 2);
  await choose(energy, "Select");
  await bar(page).getByText("2 knobs selected").waitFor();
  // Off the macro that had the keyboard: what it moves would be lit, and the rest dim.
  await page.evaluate(() => (document.activeElement as HTMLElement).blur());
  await page.mouse.move(700, 500);
  assert.deepEqual(await problems(page), []);
  // The check presses Escape, among other keys, and that lets all go.
  await page.keyboard.press("Escape");
  await choose(pinned, "Select");
  await choose(energy, "Select");
  const before = (await asked(page)).length;
  await choose(energy, "Remove 2");
  const since = (await asked(page)).slice(before);
  assert.equal(since.length, 1, JSON.stringify(since));
  assert.deepEqual(since[0]!.map((s) => s.field ?? "removed").sort(), ["pinned", "removed"]);
  await says(page, /Removed .*, unpinned Dirt\./);
  await pinned.waitFor({ state: "detached" });
  await onRack.waitFor();
  assert.deepEqual(faults, []);
});

test("levels, pans and sends each select their own sort only, and Master's level is a level", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  const slider = (name: string | RegExp) => page.getByRole("slider", { name, exact: typeof name === "string" }).first();
  await slider("Bass level").waitFor();
  await shift(slider("Bass level"));
  await shift(slider("Perc level"));
  await shift(slider("Master level"));
  await bar(page).getByText("3 levels selected").waitFor();
  assert.equal(await bar(page).getByRole("button", { name: "Remove" }).count(), 0);
  await page.mouse.move(700, 100);
  assert.deepEqual(await problems(page), []);
  await shift(slider("Bass pan"));
  assert.deepEqual(await selected(page), ["Bass pan"]);
  await shift(slider("Perc pan"));
  await bar(page).getByText("2 pans selected").waitFor();
  await shift(slider("Bass to Room"));
  assert.equal((await selected(page)).length, 1);
  await shift(slider("Perc to Room"));
  await bar(page).getByText("2 sends selected").waitFor();
  await page.mouse.move(700, 100);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await asked(page), [], "selecting changes nothing");
  await shift(slider("Volume"));
  assert.deepEqual(await selected(page), [], "your listening volume can't be selected");
  await settled(page);
  assert.deepEqual(faults, []);
});

test("while something is picked for a connection, a Shift-click is the picking's", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await macros(page);
  const row = page.getByRole("region", { name: "Pinned" });
  await page.getByRole("button", { name: "Not mapped: Dirt", exact: true }).press("Enter");
  await page.getByRole("button", { name: "+ Map to…" }).press("Enter");
  await page.locator(".about-bar.ask").waitFor();
  await shift(row.getByRole("slider", { name: "Energy" }));
  await answered(page);
  assert.deepEqual(await selected(page), []);
  assert.deepEqual(faults, []);
});

test("and so it is while a macro is picked for a knob", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  const macro = page.getByRole("region", { name: "Pinned" }).getByRole("slider", { name: "Energy" });
  await macro.waitFor();
  await page.getByRole("slider", { name: "Tune", exact: true }).first().press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Map to macro…" }).press("Enter");
  await page.locator(".about-bar.ask").waitFor();
  await shift(macro);
  await answered(page);
  assert.deepEqual(await selected(page), []);
  assert.equal((await asked(page)).length, 1, "it was connected");
  assert.deepEqual(faults, []);
});

/** What was last asked of the settings a hand has: a `turn` or a `let_go`, each with where they are. */
const hands = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "turn" || m.is === "let_go" ? [{ is: m.is, group: m.group, all: m.all as { set: string; field: string; now: number }[] }] : [])));
const dB = async (at: Locator) => Number((await at.getAttribute("data-value"))!.replace("−", "-").replace(" dB", ""));
/** By how much each of them moved. */
const moved = async (at: Locator[], from: number[]) => Promise.all(at.map(async (a, i) => Math.round(((await dB(a)) - from[i]!) * 10) / 10));
async function drag(page: Page, at: Locator, up: number) {
  const box = (await at.locator(".handle").boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - up, { steps: 6 });
}

test("a drag or an arrow key on one selected level moves them all by the same dB, in one hand's turn", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  const bass = page.getByRole("slider", { name: "Bass level" }).first(), perc = page.getByRole("slider", { name: "Perc level" }).first();
  await bass.waitFor();
  await shift(bass);
  await shift(perc);
  await bar(page).getByText("2 levels selected").waitFor();
  const from = [await dB(bass), await dB(perc)];
  await drag(page, bass, -40);
  await answered(page);
  const during = await moved([bass, perc], from);
  assert.ok(during[0]! < 0 && Math.abs(during[1]! - during[0]!) <= 0.1, `both down alike while it moves: ${during}`);
  await page.mouse.up();
  await answered(page);
  const asks = await hands(page), last = asks.at(-1)!;
  assert.deepEqual([last.is, last.all.length, new Set(asks.map((a) => a.group)).size, asks.filter((a) => a.is === "let_go").length], ["let_go", 2, 1, 1]);
  // The keys move them too, from where they are now.
  const then = [await dB(bass), await dB(perc)];
  await perc.press("ArrowDown");
  await answered(page);
  const by = await moved([bass, perc], then);
  assert.ok(by[0]! < 0 && Math.abs(by[0]! - by[1]!) <= 0.1, `an arrow: ${by}`);
  assert.equal((await hands(page)).at(-1)!.all.length, 2);
  // What's typed is only for the one it's typed on.
  const before = await dB(perc);
  await bass.press("Enter");
  await page.getByRole("textbox", { name: "Bass level, type a value" }).fill("-3");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual([await dB(bass), await dB(perc)], [-3, before]);
  assert.deepEqual(await selected(page), ["Bass level", "Perc level"]);
  assert.deepEqual(faults, []);
});

test("knobs move by the same share of their travel, one that reaches its end stops there, and one that isn't selected moves alone", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await macros(page);
  const row = page.getByRole("region", { name: "Pinned" }), [energy, dirt, space] = ["Energy", "Dirt", "Space"].map((name) => row.getByRole("slider", { name })) as [Locator, Locator, Locator];
  const at = async () => Promise.all([energy, dirt, space].map(async (k) => Number(await k.getAttribute("aria-valuenow"))));
  await dirt.press("PageUp");
  await answered(page);
  const [e, d, s] = await at();
  await shift(energy);
  await shift(dirt);
  await energy.press("PageUp");
  await answered(page);
  assert.deepEqual(await at(), [e! + 10, d! + 10, s!]);
  await space.press("PageUp");
  await answered(page);
  assert.deepEqual(await at(), [e! + 10, d! + 10, s! + 10]);
  // To the top with the lower of them, and back down in one drag: the higher one stops there, and the distance comes back.
  const box = (await dirt.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 400, { steps: 4 });
  await answered(page);
  assert.deepEqual((await at()).slice(0, 2), [100, 100]);
  await page.mouse.move(x, y, { steps: 4 });
  await answered(page);
  assert.deepEqual(await at(), [e! + 10, d! + 10, s! + 10]);
  await page.mouse.up();
  await answered(page);
  assert.deepEqual(faults, []);
});
