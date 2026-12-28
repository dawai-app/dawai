// A rack in the graphs, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Id } from "../link/records.ts";
import { racked } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
const rack = (page: Page, id: string) => page.locator(`section[data-rack][data-box-id="${id}"]`);
const device = (page: Page, id: string) => page.locator(`[data-part="chain"][data-box-id="${id}"]`);
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : m.is === "turn" ? m.all : [])));
const focused = (page: Page) => page.evaluate(() => document.activeElement?.closest("[data-box-id]")?.getAttribute("data-box-id"));
/** A menu's key on the rack's name. */
const key = async (page: Page, id: string, press: string) => {
  await rack(page, id).locator(".rack-name").focus();
  await page.keyboard.press(press);
  await answered(page);
};

test("folded and open in the large graph, its knobs turn, and its menu works from the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  assert.equal(await growl.locator(".rack-inside").innerText(), "EQ, Echo");
  assert.equal(await device(page, ids.eq).count(), 0, "folded, its devices aren't drawn by themselves");
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator('[data-part="chain"]').count(), 2, "open, they're inside the frame");
  assert.equal(await page.locator(`.macro[data-macro="${ids.dirt}"]`).count(), 0, "a rack's knob isn't pinned");
  // Its knob turns.
  await growl.getByRole("slider", { name: "Dirt" }).focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  assert.ok((await asked(page)).some((s) => "set" in s && s.set === ids.dirt && s.field === "set.value"));
  assert.deepEqual(await problems(page), []);
  // Enter folds it again.
  await key(page, ids.growl, "Enter");
  assert.equal(await device(page, ids.eq).count(), 0);
  await key(page, ids.growl, "Meta+r");
  await page.keyboard.type("Snarl");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { set: ids.growl, field: "name", now: "Snarl" });
  await key(page, ids.growl, "Meta+d");
  assert.deepEqual((await asked(page)).at(-1), { do: "copy_rack", as: "?copy", id: ids.growl });
  await page.evaluate(({ growl, eq, echo }) => {
    const p = (window as unknown as Its).pretend, gone = [...p.song.values()].filter((t) => [growl, eq, echo].includes(t.id) || (t.kind === "cable" && [eq, echo].some((id) => t.from === id || t.to === id)));
    p.acts = { did: gone.map((one) => ({ gone: one })) };
  }, ids);
  await key(page, ids.growl, "Backspace");
  await says(page, "Removed Snarl and the 2 devices in it.");
  assert.equal(await growl.count(), 0);
  assert.equal(await focused(page), ids.filter, "the keyboard goes to the device before");
  assert.deepEqual(faults, []);
});

test("in the low graph it shows a failed device inside, and what an agent removes there", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=racks&selected=${ids.bass}&tab=sound`);
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  await page.evaluate((eq) => (window as unknown as Its).pretend.fails(eq), ids.eq);
  await growl.getByText("Failed, switched off").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.evaluate(({ bass, echo, duck, eq }) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].flatMap((t) => (t.kind === "cable" && (t.from === echo || t.to === echo) ? [t] : []));
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number + 1, who: "a2", title: "removed Echo", tracks: [bass], cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
    p.by("a2", ...cables.map((c) => ({ remove: c.id })), { remove: echo }, { make: { id: "?c", kind: "cable", from: eq, to: duck } });
  }, ids);
  await growl.getByText("Echo: Goes at bar 20").waitFor();
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator(".node.going").count(), 1, "open, it's still in its place");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in the whole song a rack is one device, and pressing it goes to its track", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  await page.getByRole("tab", { name: "Whole song" }).click();
  const card = page.locator(`.song-card [data-box-id="${ids.glue}"]`);
  await card.waitFor();
  assert.equal(await page.locator(`.song-card [data-node]`).count(), 3, "only Saw, Filter and Duck are devices of their own");
  assert.deepEqual(await problems(page), []);
  await card.locator("[data-item]").click();
  await rack(page, ids.glue).waitFor();
  assert.equal(await focused(page), ids.glue);
  assert.deepEqual(faults, []);
});

/** Takes hold of a device by its name and holds it over a spot, `side` of the way along another thing. */
const hold = async (page: Page, what: ReturnType<typeof device>, over: ReturnType<typeof device>, side: number) => {
  const from = (await what.locator(".node > [data-item]").boundingBox())!, to = (await over.boundingBox())!;
  await page.mouse.move(from.x + 12, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width * side, to.y + 14, { steps: 4 });
  await page.locator(".move-line").waitFor();
};
const lineAt = async (page: Page) => (await page.locator(".move-line").boundingBox())!.x;
/** Lets go, and gives the last step asked for. The pretend song stays as it was. */
const drop = async (page: Page) => {
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [], ids: {} }; });
  await page.mouse.up();
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  return (await asked(page)).at(-1);
};

test("a device moves past a folded rack and within an open one, by mouse and keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  const frame = async () => (await growl.boundingBox())!;
  // Dropped just before a folded rack, the line stands left of it, and just after, the device is out of it.
  await hold(page, device(page, ids.duck), growl, 0.1);
  assert.ok((await lineAt(page)) < (await frame()).x);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.filter });
  await hold(page, device(page, ids.filter), device(page, ids.duck), 0.05);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.filter, after: ids.echo });
  // Option with an arrow steps over the whole rack.
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [], ids: {} }; });
  await device(page, ids.duck).locator(".node > [data-item]").focus();
  await page.keyboard.press("Alt+ArrowLeft");
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  assert.deepEqual((await asked(page)).at(-1), { do: "move_node", id: ids.duck, after: ids.filter });
  // Open: a device can be put between two of its own.
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  await hold(page, device(page, ids.duck), device(page, ids.echo), 0.1);
  assert.ok((await lineAt(page)) > (await frame()).x);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.eq });
  // Before the first of them is before the frame.
  await hold(page, device(page, ids.duck), device(page, ids.eq), 0.1);
  assert.ok((await lineAt(page)) < (await frame()).x);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.filter });
  assert.deepEqual(faults, []);
});

test("at 60 % a folded rack is only its name, and an open one's devices are", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  await page.getByRole("button", { name: "Zoom out" }).click();
  await page.locator(".patch[data-far]").waitFor();
  await settled(page);
  assert.equal(await growl.locator(".knob, .rack-inside").count(), 0);
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator(".knob").count(), 0);
  assert.equal(await growl.locator('[data-part="chain"]').count(), 2);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("button", { name: "Zoom in" }).click();
  await growl.getByRole("slider", { name: "Dirt" }).waitFor();
  assert.deepEqual(faults, []);
});

const bar = (page: Page) => page.locator(".pickbar");
const cables = (page: Page) => page.locator(".patch .cables path.control").count();
/** What dawai comes to when it's asked for a knob. */
const makesKnob = (page: Page, knob: Id) => page.evaluate(({ knob, bass, growl }) => {
  (window as unknown as Its).pretend.acts = { did: [{ made: { id: knob, kind: "node", in: bass, is: "macro", name: "Knob 1", on: true, rack: growl } }], ids: { "?knob": knob } };
}, { knob, bass: ids.bass, growl: ids.growl });
const menu = async (page: Page, on: ReturnType<typeof device>, item: string) => {
  await on.click({ button: "right" });
  await page.getByRole("menuitem", { name: item }).click();
  await answered(page);
};

test("+ Knob makes a knob, and knobs inside the rack are then mapped to it, by keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  // Filter is put in the rack too, so there are two things to map.
  await page.evaluate(({ filter, growl }) => (window as unknown as Its).pretend.by("a2", { set: filter, field: "rack", now: growl }), ids);
  // "Add a knob" in a folded rack's menu opens it.
  await makesKnob(page, "n901");
  await menu(page, growl.locator(".rack-name"), "Add a knob");
  await bar(page).getByText("Pick what Knob 1 should move").waitFor();
  assert.equal(await growl.getByRole("button", { name: "Fold Growl" }).count(), 1);
  await bar(page).getByRole("button", { name: "Stop" }).click();
  assert.equal(await bar(page).count(), 0);
  const was = await cables(page);
  await page.evaluate(() => (window as unknown as Its).pretend.by("a2", { remove: "n901" }));
  // By keyboard, from "+ Knob": the keyboard goes to a knob that can be picked.
  await makesKnob(page, "n902");
  await growl.getByRole("button", { name: "Add a knob" }).press("Enter");
  await bar(page).getByText("Pick what Knob 1 should move").waitFor();
  await answered(page);
  assert.equal(await focused(page), ids.filter);
  assert.equal(await device(page, ids.duck).locator(".knob[data-pick=can]").count(), 0);
  assert.equal(await growl.locator(`[data-rack-knob="${ids.dirt}"] .knob`).getAttribute("data-pick"), "cannot");
  assert.deepEqual(await problems(page), []);
  // Outside the rack, it says why not.
  await page.locator(".graph-end [role=slider]").first().click({ force: true });
  await bar(page).getByText("Only knobs in this rack.").waitFor();
  // The first one mapped names the knob, and picking goes on.
  await device(page, ids.filter).getByRole("slider", { name: "Cutoff" }).press("Enter");
  await answered(page);
  await bar(page).getByText("Pick what Cutoff should move").waitFor();
  await growl.getByRole("slider", { name: "Cutoff" }).first().waitFor();
  await device(page, ids.eq).getByRole("slider", { name: "Bass" }).press("Enter");
  await answered(page);
  await bar(page).getByRole("button", { name: "Done" }).waitFor();
  assert.equal(await cables(page), was + 2);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await answered(page);
  assert.equal(await bar(page).count(), 0);

  // What it moves is taken off again from its menu, which asks which when there are several.
  const knob = growl.locator('[data-rack-knob="n902"] [role=slider]');
  await menu(page, knob, "Disconnect");
  await page.getByRole("menuitem", { name: /EQ bass/i }).click();
  await answered(page);
  assert.equal(await cables(page), was + 1);
  // And from the device's side.
  await menu(page, device(page, ids.filter).getByRole("slider", { name: "Cutoff" }), "Disconnect");
  assert.equal(await cables(page), was);
  await menu(page, knob, "Rename");
  await page.keyboard.type("Bite");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { set: "n902", field: "name", now: "Bite" });
  await menu(page, knob, "Map to…");
  await bar(page).getByText("Pick what Bite should move").waitFor();
  // One pick ends it.
  await device(page, ids.eq).getByRole("slider", { name: "Bass" }).click();
  await answered(page);
  assert.equal(await bar(page).count(), 0);
  assert.equal(await cables(page), was + 1);
  await menu(page, knob, "Remove");
  assert.equal(await knob.count(), 0);
  assert.equal(await cables(page), was);
  assert.equal(await growl.locator(".rack-knob [role=slider]:focus").count(), 1, "the keyboard goes to the knob before");
  assert.deepEqual(faults, []);
});
