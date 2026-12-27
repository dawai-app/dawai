// A rack in the graphs, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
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
