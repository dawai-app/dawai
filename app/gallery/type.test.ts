// Return on a knob, a level or a pan opens a field to type its value, in the units a person sees.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = async (view = "Song") => {
  const it = await gallery.open(`view=${view}&pretend`);
  await it.page.getByRole("slider", { name: "Bass level" }).waitFor();
  return it;
};
const slider = (page: Page, name: string) => page.getByRole("slider", { name, exact: true });
const field = (page: Page, name: string) => page.getByRole("textbox", { name: `${name}, type a value` });
/** Every number that was let go or edited in, in order. */
const set = (page: Page) => pretend(page, (p) => p.changes.map((m) => (m.is === "let_go" && !("back" in m) ? m.all[0]!.now : m.is === "edit" ? "edit" : null)));
/** Return on it, type over what's there, and Return. */
async function type(page: Page, name: string, words: string) {
  await slider(page, name).focus();
  await page.keyboard.press("Enter");
  await field(page, name).waitFor();
  await page.keyboard.type(words);
  await page.keyboard.press("Enter");
}
const reads = (page: Page, name: string, what: string) => page.waitForFunction(({ name, what }) => document.querySelector(`[role=slider][aria-label="${name}"]`)?.getAttribute("aria-valuetext") === what, { name, what });
const focused = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));

test("a level takes a bare number in dB, refuses one out of reach in words, and Escape leaves it", async () => {
  const { page, faults } = await open(), level = slider(page, "Bass level"), was = (await level.getAttribute("aria-valuetext"))!;
  await level.focus();
  await page.keyboard.press("Enter");
  assert.equal(await field(page, "Bass level").inputValue(), was);
  assert.equal(await field(page, "Bass level").evaluate((e) => (e as HTMLInputElement).selectionEnd! - (e as HTMLInputElement).selectionStart!), was.length, "all selected");
  await page.keyboard.type("20");
  await page.keyboard.press("Enter");
  await page.getByRole("alert").filter({ hasText: "From off to 6 dB" }).waitFor();
  await page.keyboard.press("Escape");
  await field(page, "Bass level").waitFor({ state: "detached" });
  assert.deepEqual([await level.getAttribute("aria-valuetext"), await set(page), await focused(page)], [was, [], "Bass level"]);

  // Nothing typed sets nothing.
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await field(page, "Bass level").waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await set(page), []);

  await type(page, "Bass level", "-12");
  await reads(page, "Bass level", "−12 dB");
  await answered(page);
  assert.deepEqual([await set(page), await focused(page)], [[-12], "Bass level"]);

  // The refused field is readable. Last, as the check takes the keyboard, and that closes the field.
  await type(page, "Bass level", "20");
  await page.getByRole("alert").filter({ hasText: "From off to 6 dB" }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("by mouse it's in the menu, after Rename where there is one, and otherwise first", async () => {
  const { page, faults } = await open(), items = () => page.getByRole("menuitem").evaluateAll((all) => all.map((e) => e.children[1]!.textContent));
  await slider(page, "Energy").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Type a value…" }).waitFor();
  assert.deepEqual((await items()).slice(0, 2), ["Rename", "Type a value…"]);
  await page.keyboard.press("Escape");
  await slider(page, "Bass level").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Type a value…" }).waitFor();
  assert.equal((await items())[0], "Type a value…");
  await page.getByRole("menuitem", { name: "Type a value…" }).click();
  // The menu goes, and the field stays with the keyboard in it.
  await page.getByRole("menuitem").first().waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await focused(page), "Bass level, type a value");
  await page.keyboard.type("-6 dB");
  await page.keyboard.press("Enter");
  await reads(page, "Bass level", "−6 dB");
  assert.deepEqual(faults, []);
});

test("a pan takes its own words, and a bare number stays on its side", async () => {
  const { page, faults } = await open("Clips");
  for (const [words, is] of [["30 left", "30 % left"], ["40", "40 % left"], ["+25", "25 % right"], ["10", "10 % right"], ["centre", "Centre"], ["-5", "5 % left"]] as const) {
    await type(page, "Bass pan", words);
    await reads(page, "Bass pan", is);
    await answered(page);
  }
  assert.deepEqual(await set(page), [-30, -40, 25, 10, 0, -5]);
  // The same in the "Fade to…" panel: the pan is on the left, so a bare 40 is too.
  await slider(page, "Bass pan").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Fade to…" }).click();
  await settled(page);
  await page.getByRole("textbox", { name: "To" }).fill("40");
  await page.getByRole("textbox", { name: "To" }).press("Enter");
  await answered(page);
  assert.deepEqual(await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "ramp" && "to" in m ? [m.to] : []))), [-40]);
  assert.deepEqual(faults, []);
});

test("the field on a level and a pan of the last track is whole, at 1080 px", async () => {
  const { page, faults } = await open("Clips");
  await page.setViewportSize({ width: 1080, height: 600 });
  await page.locator(".clips.gave").waitFor();
  await page.keyboard.press("x"); // the mixer has given way to the panel: X brings it back
  await settled(page);
  for (const what of ["level", "pan"]) {
    const last = page.getByRole("slider", { name: new RegExp(` ${what}$`) }).filter({ hasNot: page.locator("[aria-label^=Master]") }).last();
    const name = (await last.getAttribute("aria-label"))!;
    await last.focus();
    await page.keyboard.press("Enter");
    const box = (await field(page, name).boundingBox())!;
    assert.ok(box.height >= 24 && box.x >= 0 && box.y >= 0 && box.x + box.width <= 1080 && box.y + box.height <= 600, `${name}: ${JSON.stringify(box)}`);
    assert.equal(await field(page, name).evaluate((e) => { const b = e.getBoundingClientRect(); return document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2) === e; }), true, `${name} is on top`);
    await page.keyboard.press("Escape");
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  assert.deepEqual(faults, []);
});

test("a number in Hz is kept as it was typed, and a bare one is in kHz where that stands", async () => {
  const { page, faults } = await open("Sound&tab=sound");
  const cutoff = page.locator(".graph-view").getByRole("slider", { name: "Cutoff" }).first(), hz = () => page.locator(".graph-view").getByRole("textbox", { name: "Cutoff, type a value" });
  const around = () => page.locator(".graph-view .knob .face").evaluateAll((all) => all.map((e) => e.getBoundingClientRect().top));
  for (const words of ["1234 Hz", "8"]) {
    await cutoff.focus();
    await settled(page);
    const shut = await around();
    await page.keyboard.press("Enter");
    await hz().waitFor();
    // Chrome lays out in 64ths of a pixel, so it's no closer than that.
    const open = await around();
    assert.ok(open.length === shut.length && open.every((top, i) => Math.abs(top - shut[i]!) < 0.5), `nothing moves when the field opens: ${shut} and ${open}`);
    await page.keyboard.type(words);
    await page.keyboard.press("Enter");
    await hz().waitFor({ state: "detached" });
    await answered(page);
  }
  assert.deepEqual(await set(page), [1234, 8000]);
  await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered);
  assert.deepEqual(faults, []);
});

test("a level reads with one decimal, and its field has all of it, so Return alone changes nothing", async () => {
  const { page, faults } = await open(), level = slider(page, "Bass level");
  await type(page, "Bass level", "-19.41");
  await reads(page, "Bass level", "−19.4 dB");
  await answered(page);
  await level.focus();
  await page.keyboard.press("Enter");
  assert.equal(await field(page, "Bass level").inputValue(), "−19.41 dB");
  await page.keyboard.press("Enter");
  await field(page, "Bass level").waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await set(page), [-19.41]);
  assert.deepEqual(faults, []);
});
