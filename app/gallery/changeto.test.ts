// "Replace…" in a box's menu, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { boxed, mastered } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = boxed();
const panel = (page: Page, name: string) => page.getByRole("dialog", { name: `Replace ${name} with` });
const rows = (page: Page, name: string) => panel(page, name).locator(".what .name").allInnerTexts();
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).filter((s) => "do" in s && s.do === "swap_node"));
const box = (page: Page, id: string) => page.locator(`[data-part="chain"][data-box-id="${id}"] [data-item]`).first();
const change = async (page: Page, id: string) => {
  await box(page, id).focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Replace…" }).focus();
  await page.keyboard.press("Enter");
};
/** The row's button, from the search field with the keyboard. */
const press = async (page: Page, name: string) => {
  await page.keyboard.press("ArrowDown");
  await panel(page, "filter").getByRole("button", { name: `Replace with ${name}` }).focus();
  await page.keyboard.press("Enter");
};

test("from the keyboard, in a Notes box and outside one, and refused", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=boxes&selected=${ids.bass}&tab=sound`);
  await change(page, ids.filter);
  await panel(page, "filter").waitFor();
  // Only what changes sound, without the one that's there. An Echo can't go in a Notes box.
  assert.deepEqual(await rows(page, "filter"), ["Limiter", "Compressor", "Echo"]);
  assert.match(await panel(page, "filter").innerText(), /Echo works on the whole track, so not in a Notes box\./);
  assert.equal(await panel(page, "filter").getByRole("combobox").count(), 0, "no Goes in");
  assert.deepEqual(await problems(page), []);
  if (!(await panel(page, "filter").count())) await change(page, ids.filter);
  await pretend(page, (p) => { p.refusal = { wrong: "Moss is changing it right now", fix: "Try again in a moment" }; });
  await press(page, "Compressor");
  await answered(page);
  assert.match(await panel(page, "filter").getByRole("alert").innerText(), /Moss is changing it right now\. .*Nothing was changed\./);
  // Its cutoff was set and two things moved it, and a Compressor has none.
  await page.evaluate((filter) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].filter((t) => t.kind === "cable" && t.to === filter && t.into === "cutoff");
    p.acts = { did: [{ set: filter, field: "is", was: "filter", now: "compressor" }, { set: filter, field: "set.cutoff", was: 420 }, ...cables.map((gone) => ({ gone }))], outcome: { cleared: [{ id: filter, setting: "cutoff" }, ...cables.map((c) => ({ id: c.id }))] } };
  }, ids.filter);
  await panel(page, "filter").getByRole("button", { name: "Replace with Compressor" }).focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await says(page, "filter is a Compressor now. Cutoff and what moved it are gone.");
  assert.equal(await panel(page, "filter").count(), 0, "it closes");
  await page.waitForFunction((id) => document.activeElement?.closest("[data-box-id]")?.getAttribute("data-box-id") === id, ids.filter);
  assert.deepEqual(await asked(page), [{ do: "swap_node", id: ids.filter, is: "compressor" }, { do: "swap_node", id: ids.filter, is: "compressor" }]);
  // Outside a Notes box an Echo can come.
  await change(page, ids.duck);
  assert.deepEqual(await rows(page, "compressor"), ["Limiter", "Filter", "Echo"]);
  assert.doesNotMatch(await panel(page, "compressor").innerText(), /Notes box/);
  await page.keyboard.press("Escape");
  await panel(page, "compressor").waitFor({ state: "detached" });
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("after Master's level only a limiter can take a box's place, so the limiter's menu has no Replace…", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=master"), { eq, limiter } = mastered();
  await page.getByRole("button", { name: "Master: show its sound" }).click();
  const at = (id: string) => page.locator(`.editor .patch [data-box-id="${id}"] [data-item]`).first();
  const replace = page.getByRole("menuitem", { name: "Replace…" }), menu = async (id: string) => {
    await at(id).focus();
    await page.keyboard.press("Meta+Enter");
    await page.getByRole("menuitem", { name: "Rename" }).waitFor();
  };
  await menu(limiter);
  assert.equal(await replace.count(), 0);
  assert.equal(await page.getByRole("menuitem", { name: "Remove" }).count(), 1);
  await page.keyboard.press("Escape");
  // Before the level, anything can.
  await menu(eq);
  await replace.click();
  await panel(page, "EQ").waitFor();
  assert.deepEqual(await rows(page, "EQ"), ["Limiter", "Filter", "Compressor", "Echo"]);
  await page.keyboard.press("Escape");
  await panel(page, "EQ").waitFor({ state: "detached" });
  // A song from before can have something else there. It can be a limiter again, and nothing else.
  await page.evaluate((limiter) => { const p = (window as unknown as Its).pretend; p.louderIs(null); p.by("a1", { set: limiter, field: "is", now: "compressor" }); }, limiter);
  await page.locator(".editor .patch").getByRole("slider", { name: "Threshold" }).waitFor();
  await menu(limiter);
  await replace.click();
  await panel(page, "Limiter").waitFor();
  assert.deepEqual(await rows(page, "Limiter"), ["Limiter"]);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
