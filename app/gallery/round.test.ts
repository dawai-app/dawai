// Shift goes to round values, while dragging and with the arrows, and Cmd is the fine turn. plan/look.md, "Round values".
// Which values are round for each unit is tried in link/units.test.ts: here it's that each control takes them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { theGallery } from "./open.ts";
import { answered } from "./pretending.ts";

const gallery = theGallery();
/** The number a control shows, such as -8 of "−8 dB" and 30 of "30 % right". */
const shown = async (at: Locator) => (await at.getAttribute("data-value"))!.replace("−", "-");
const number = async (at: Locator) => Number(/-?[\d.]+/.exec(await shown(at))![0]);
const whole = async (at: Locator) => assert.ok(Number.isInteger(await number(at)), await shown(at));
const press = async (page: Page, at: Locator, key: string) => { await at.press(key); await answered(page); };
/** Drags from the middle of it, by each of these steps in turn, with a key held. */
async function drag(page: Page, at: Locator, key: "Shift" | "Meta", ...to: [x: number, y: number][]) {
  const box = (await at.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.keyboard.down(key);
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (const [dx, dy] of to) await page.mouse.move(x + dx, y + dy, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up(key);
  await answered(page);
}

test("Tune is turned finely with Cmd, and Shift takes it back to 0", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  const tune = page.getByRole("slider", { name: "Tune", exact: true }).first();
  await tune.waitFor();
  const start = await shown(tune);
  await drag(page, tune, "Meta", [0, -7]);
  assert.ok(!Number.isInteger(await number(tune)), `a fine turn from ${start}: ${await shown(tune)}`);
  await drag(page, tune, "Shift", [0, -20]);
  await whole(tune);
  // Up and back down in one drag, to where the hand began: the nearest semitone to that is none.
  await press(page, tune, "Delete");
  await drag(page, tune, "Meta", [0, -7]);
  await drag(page, tune, "Shift", [0, -30], [0, 0]);
  assert.equal(await shown(tune), "0 st");
  await press(page, tune, "Shift+ArrowUp");
  assert.equal(await shown(tune), "+1 st");
  await press(page, tune, "Meta+ArrowUp");
  assert.ok(!Number.isInteger(await number(tune)), await shown(tune));
  await press(page, tune, "Shift+ArrowDown");
  assert.equal(await shown(tune), "+1 st");
  const pan = page.getByRole("slider", { name: / pan$/ }).first();
  await press(page, pan, "Delete");
  await press(page, pan, "Shift+ArrowRight");
  assert.equal(await shown(pan), "5 % right");
  // In Chrome, Cmd with Left or Right is Back and Forward, so a knob keeps it from the browser.
  await page.evaluate(() => addEventListener("keydown", (e) => { if (e.key.startsWith("Arrow")) (window as unknown as { last: Event }).last = e; }, true));
  const kept = () => page.evaluate(() => (window as unknown as { last: Event }).last.defaultPrevented);
  for (const key of ["Meta+ArrowLeft", "Meta+ArrowRight"]) {
    await press(page, tune, key);
    assert.ok(await kept(), key);
  }
  assert.deepEqual(faults, []);
});

test("a level and the tempo each have their steps, and several selected keep their distance", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const level = (name: string) => page.getByRole("slider", { name: `${name} level`, exact: true }).first();
  await level("Bass").waitFor();
  // Drums is left between two whole dB, so it shows that it moved by the same amount and didn't go to a step of its own.
  await drag(page, level("Drums"), "Meta", [-37, 0]);
  assert.ok(!Number.isInteger(await number(level("Drums"))), await shown(level("Drums")));
  for (const name of ["Bass", "Drums"]) await level(name).click({ modifiers: ["Shift"] });
  const before = [await number(level("Bass")), await number(level("Drums"))] as const;
  await drag(page, level("Bass"), "Shift", [-25, 0]);
  await whole(level("Bass"));
  const by = (await number(level("Bass"))) - before[0];
  assert.ok(by !== 0, "it moved");
  assert.ok(Math.abs((await number(level("Drums"))) - before[1] - by) < 0.051, `by ${by}: ${before[1]} to ${await shown(level("Drums"))}`);

  const tempo = page.locator(".topbar button .facts").first(), box = (await tempo.boundingBox())!;
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + 20, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, box.y + box.height / 2 - 13, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await page.waitForFunction(() => /^1[23][05]$/.test(document.querySelector(".topbar .bpm .number")?.textContent ?? "") && document.querySelector(".topbar .bpm .number")!.textContent !== "120");
  assert.deepEqual(faults, []);
});

test("an EQ's point goes to a round pitch and a whole dB with Shift", async () => {
  const { page, faults } = await gallery.open("graph&pretend=pictures");
  await page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: "Chords", exact: true }).click();
  await page.locator('[data-part="chain"] .node > [data-item]', { hasText: "EQ" }).press("Enter");
  const panel = page.locator(".eq-panel"), point = panel.getByRole("button", { name: /^Low mid, / });
  await point.waitFor();
  await answered(page);
  await drag(page, point, "Shift", [37, -17]);
  const knob = (name: string) => page.locator(".box-panel .all").getByRole("slider", { name, exact: true });
  await whole(knob("Low mid"));
  // And a point, which Cmd alone does nothing to, keeps it from the browser too.
  await page.evaluate(() => addEventListener("keydown", (e) => { if (e.key === "ArrowLeft") (window as unknown as { last: Event }).last = e; }, true));
  await point.press("Meta+ArrowLeft");
  assert.ok(await page.evaluate(() => (window as unknown as { last: Event }).last.defaultPrevented));
  assert.match(await shown(knob("Low mid at")), /^(1|1\.2|1\.5|2|2\.5|3|4|5|6|8)0* (Hz|kHz)$|^(120|150|250|1\.2|1\.5|2\.5) (Hz|kHz)$/);
  assert.deepEqual(faults, []);
});
