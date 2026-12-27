// Automation that's off: the words, the "A", the menu, "Turn automation back on" under the big knobs, and its notice.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const all = (page: Page) => page.getByRole("button", { name: /^Turn automation back on/ });
const focused = (page: Page) => page.evaluate(() => `${document.activeElement?.getAttribute("role")} ${document.activeElement?.getAttribute("aria-label")}`);

test("every place at once: the words or the A, and each goes once it's given back, by keyboard and by mouse", async () => {
  const { page, faults } = await gallery.open(""), here = page.locator("section", { has: page.getByRole("heading", { name: "Automation off" }) });
  await here.scrollIntoViewIfNeeded(); // whether all of this page can be read and reached is in gallery.test.ts
  assert.equal(await here.locator(".off-mark").count(), 4, "the small knob, both levels and the pan");
  assert.equal(await here.getByRole("slider", { name: "Drive" }).getAttribute("aria-valuetext"), "50 %, automation off since Moss’s ramp");
  await here.getByRole("button", { name: "Turn back on: Cutoff" }).press("Enter");
  await settled(page);
  assert.equal(await focused(page), "slider Cutoff");
  assert.equal(await here.getByRole("button", { name: "Turn back on: Cutoff" }).count(), 0);
  // The level is 20 px shorter beside its A, and whole again once it's given back.
  const level = here.getByRole("slider", { name: "Sub level" }), wide = async () => (await level.boundingBox())!.width;
  assert.equal(await wide(), 108);
  await level.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Turn automation back on" }).click();
  await settled(page);
  assert.equal(await wide(), 128);
  const mute = here.getByRole("button", { name: "Mute Kick, automation off" });
  await mute.press("Control+Enter");
  await page.keyboard.press("Enter");
  await here.getByRole("button", { name: "Mute Kick", exact: true }).waitFor();
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("the button under the big knobs: no knob moves, it brings everything back, and says what that ended", async () => {
  const { page, faults } = await gallery.open("view=Song&state=off"), knob = page.locator(".macros [role=slider]").first(), was = await knob.boundingBox();
  assert.equal(await all(page).getAttribute("title"), "Kick mute, Hats pan and 7 more");
  assert.deepEqual(await problems(page), []);
  await all(page).press("Enter");
  await page.getByText("Automation is back on. 2 fades and a player ended.").waitFor();
  await settled(page);
  assert.equal(await all(page).count(), 0);
  assert.equal(await page.locator(".off-mark, .turn-back").count(), 0);
  assert.equal(await focused(page), "slider Energy");
  assert.deepEqual(await knob.boundingBox(), was);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("a knob somebody holds is left out, one turned back says whose ramp ended, and the menu stays when the core takes it back", async () => {
  const { page } = await gallery.open("view=Song&state=off-held");
  await page.getByRole("button", { name: "Turn back on: Space" }).click();
  await page.getByText("Automation is back on. Moss’s fade on Space ended.").waitFor();
  await all(page).click();
  await page.getByText("Automation is back on. 2 fades and a player ended.").or(page.getByText("Ana has hold of Energy, so its automation is still off.")).first().waitFor();
  assert.equal(await all(page).getAttribute("title"), "Energy");
  await page.getByRole("slider", { name: "Energy" }).click({ button: "right" });
  await page.evaluate(() => (window as unknown as { agent: (f: (s: { macros: { back?: unknown }[] }) => object) => void }).agent((s) => ({ macros: s.macros.map((m) => ({ ...m, back: undefined })) })));
  await settled(page);
  assert.equal(await page.getByRole("menuitem", { name: "Turn automation back on" }).isDisabled(), true);
  // Closed, the grey line is gone, also from the very next menu.
  await page.keyboard.press("Escape");
  await settled(page);
  await page.getByRole("slider", { name: "Energy" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).waitFor();
  assert.equal(await page.getByRole("menuitem", { name: "Turn automation back on" }).count(), 0);
  await gallery.done(page);
});

test("a low window: only the big knobs scroll, and the button stays in sight", async () => {
  const { page } = await gallery.open("view=Song&state=off");
  await page.setViewportSize({ width: 1080, height: 420 });
  await settled(page);
  const seen = async () => page.locator(".autoback").evaluate((e) => { const r = e.getBoundingClientRect(); return r.bottom <= innerHeight && r.height > 30; });
  assert.equal(await seen(), true);
  assert.equal(await page.locator(".bigs .ramp-box").count(), 1, "not even one knob would fit, so the ramp scrolls with them");
  assert.deepEqual(await problems(page), []);
  await gallery.done(page);
});

test("the keyboard stays in the ramp's field when the window gets so low that the ramp scrolls, and back", async () => {
  const { page } = await gallery.open("view=Song&state=off"), field = page.locator(".ramp-box input").last();
  // With "Turn automation back on" there too, this window is too short for the knobs and the box, so it's folded.
  await page.getByRole("button", { name: "Fade to…", exact: true }).click();
  await field.focus();
  const here = () => field.evaluate((e) => e === document.activeElement && !!e.closest(".bigs"));
  assert.equal(await here(), false);
  await page.setViewportSize({ width: 1080, height: 420 });
  await page.waitForFunction(() => document.activeElement?.matches(".bigs .ramp-box input"));
  assert.equal(await here(), true);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.waitForFunction(() => document.activeElement?.matches(".macros > .ramp-box input"));
  await gallery.done(page);
});

test("in a strip in Clips the way back starts where the words above it do", async () => {
  const { page } = await gallery.open("view=Clips&state=off"), left = (e: Element) => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect().left - e.closest(".strip")!.getBoundingClientRect().left; };
  const lefts = async (name: RegExp) => new Set(await Promise.all((await page.locator(".strip").getByRole("button", { name }).all()).map((b) => b.evaluate(left))));
  const above = await lefts(/^Output of .*: /), back = await lefts(/^Overridden, go back/);
  assert.equal(above.size, 1);
  assert.deepEqual(back, above);
  assert.equal(await page.locator(".strip", { has: page.getByRole("button", { name: /^Overridden, go back/ }) }).getByRole("button", { name: /Sidechain:/ }).count(), 0, "it has that line until it's pressed");
  await gallery.done(page);
});

test("the real window shows none of it until dawai says what's off", async () => {
  const { page } = await gallery.open("view=Song&pretend");
  await page.locator(".head").first().waitFor();
  await settled(page);
  assert.equal(await page.locator(".autoback, .off-mark, .turn-back").count(), 0);
  await gallery.done(page);
});

test("a level or pan that a macro moves has its A, and a level has none while a ramp has it", async () => {
  const { page } = await gallery.open("view=Song&state=off"), level = (name: string) => page.locator(".head .level", { has: page.getByRole("slider", { name: `${name} level` }) });
  await page.waitForFunction(() => !document.querySelector('[data-track-name="bass"]')?.closest(".head")?.querySelector(".level .off-mark"));
  assert.match((await level("Bass").getByRole("slider").getAttribute("aria-valuetext"))!, /, moved by Energy, automation off/);
  assert.equal(await level("Bass").locator(".off-mark").count(), 0, "a ramp is on its way");
  assert.match((await level("Lead").getByRole("slider").getAttribute("aria-valuetext"))!, /, moved by Energy, automation off$/);
  assert.equal(await level("Lead").locator(".off-mark").count(), 1, "only connected");
  assert.match((await level("Lead").getAttribute("class"))!, /\bhollow\b/);
  const clips = await gallery.open("view=Clips&state=off");
  assert.equal(await clips.page.locator(".amount", { has: clips.page.getByRole("slider", { name: "Hats pan" }) }).locator(".off-mark").count(), 1);
  await gallery.done(page);
  await gallery.done(clips.page);
});
