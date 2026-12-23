// A patch: dragging, frames, keys, cables and zoom, by mouse and by keyboard.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { openGallery } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>;
before(async () => { gallery = await openGallery(); });
after(() => gallery.close());

const box = (page: Page, name: string) => page.locator(`[data-place="${name}"]`), head = (page: Page, name: string) => box(page, name).locator(".node > [data-item]");
const at = async (page: Page, name: string) => (await box(page, name).boundingBox())!;
const chosen = (page: Page) => page.locator("[data-place]", { has: page.locator(".node > [aria-pressed=true]") }).evaluateAll((all) => all.map((e) => (e as HTMLElement).dataset.place));
const steps = async (page: Page) => Number((await page.locator(".steps").innerText()).match(/\d+/)![0]);
async function drag(page: Page, name: string, dx: number, dy: number, drop = true) {
  const r = (await head(page, name).boundingBox())!;
  await page.mouse.move(r.x + 20, r.y + 14);
  await page.mouse.down();
  await page.mouse.move(r.x + 20 + dx, r.y + 14 + dy, { steps: 4 });
  if (drop) await page.mouse.up();
}

test("a patch is readable and reached by keyboard, at 100 % and under it, and with a hundred boxes", { concurrency: 3 }, async (t) => {
  await Promise.all(["patch", "patch small", "patch=many"].map((ask) => t.test(ask, async () => {
    const { page, faults } = await gallery.open(ask.split(" ")[0]!);
    if (ask.endsWith("small")) await page.getByRole("button", { name: "Zoom out" }).press("Enter");
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
  })));
});

test("dragging: one step to undo, Escape puts it back, and a click isn't a move", async () => {
  const { page } = await gallery.open("patch"), was = await at(page, "lfo");
  await head(page, "lfo").click();
  assert.deepEqual(await chosen(page), ["lfo"]);
  assert.equal(await steps(page), 0);
  await drag(page, "lfo", 60, 20);
  await page.waitForFunction(() => document.querySelector(".steps")!.textContent!.endsWith("1"));
  const now = await at(page, "lfo");
  assert.deepEqual([now.x - was.x, now.y - was.y], [60, 20]);
  await drag(page, "lfo", -200, 0, false);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  assert.deepEqual(await at(page, "lfo"), now);
  assert.equal(await steps(page), 1);
});

test("frames: a box goes in and out, one that can't says why and goes back, and the frame moves what's in it", async () => {
  const { page } = await gallery.open("patch"), frame = await at(page, "notes"), phaser = await at(page, "phaser");
  await drag(page, "phaser", frame.x + 30 - phaser.x, 70, false);
  await page.locator('[data-place="notes"].takes').waitFor();
  await page.mouse.up();
  const isIn = (name: string) => page.waitForFunction((name) => { const r = (n: string) => document.querySelector(`[data-place="${n}"]`)!.getBoundingClientRect(), a = r(name), f = r("notes"); return a.left > f.left && a.right < f.right && a.top > f.top; }, name);
  await isIn("phaser");
  await head(page, "phaser").press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Move out" }).press("Enter");
  assert.equal(await steps(page), 2);

  const echo = await at(page, "echo"), to = await at(page, "notes");
  await drag(page, "echo", to.x + 30 - echo.x, 60);
  await page.getByRole("alert").getByText("Echo works on the whole track, so it can’t go inside Notes.").waitFor();
  assert.deepEqual(await at(page, "echo"), echo);
  assert.equal(await steps(page), 2);
  assert.deepEqual(await problems(page), [], "with the refusal showing");
  await page.getByRole("alert").getByRole("button", { name: "Close" }).press("Enter");
  assert.equal(await head(page, "echo").evaluate((e) => e === document.activeElement), true);

  const saw = await at(page, "saw");
  await drag(page, "notes", 10, 30);
  await page.waitForFunction(() => document.querySelector(".steps")!.textContent!.endsWith("3"));
  assert.equal((await at(page, "saw")).y - saw.y, 30);
});

test("keys: arrows follow the cables, Shift adds, Option moves, and the menu's keys work without it", async () => {
  const { page } = await gallery.open("patch");
  await head(page, "saw").focus();
  const go = async (key: string) => { await page.keyboard.press(key); return page.evaluate(() => document.activeElement!.closest<HTMLElement>("[data-place]")?.dataset.place); };
  assert.equal(await go("ArrowRight"), "filter");
  assert.equal(await go("ArrowDown"), "envelope");
  assert.equal(await go("ArrowUp"), "filter");
  assert.equal(await go("ArrowRight"), "phaser", "out of the frame, along the sound");
  assert.equal(await go("ArrowLeft"), "filter", "and back in");
  assert.equal(await go("ArrowUp"), "notes");
  assert.equal(await go("ArrowDown"), "saw");
  assert.equal(await go("Shift+ArrowRight"), "filter");
  assert.deepEqual((await chosen(page)).sort(), ["filter", "saw"]);
  const was = await at(page, "envelope"), first = await at(page, "filter");
  await go("Alt+ArrowRight");
  await go("Alt+ArrowRight");
  assert.equal(await steps(page), 2, "a step each time the keys come up");
  assert.equal((await at(page, "filter")).x - first.x + 0 * was.x, 20);
  assert.equal(await go("0"), "filter");
  await box(page, "filter").getByText("Off", { exact: true }).waitFor();
  await page.keyboard.press("Tab");
  assert.equal(await page.evaluate(() => document.activeElement!.getAttribute("aria-label")), "Cutoff", "Tab goes to its own knobs");
  await head(page, "phaser").focus();
  await page.keyboard.press("Backspace");
  await box(page, "phaser").waitFor({ state: "detached" });
  await head(page, "room").press("Enter");
  await page.getByText("Its full panel goes here.").waitFor();
});

test("several at once: Shift-click, and a frame drawn round them", async () => {
  const { page } = await gallery.open("patch"), lfo = await at(page, "lfo"), phaser = await at(page, "phaser");
  await head(page, "saw").click();
  await head(page, "phaser").click({ modifiers: ["Shift"] });
  assert.deepEqual((await chosen(page)).sort(), ["phaser", "saw"]);
  await page.mouse.move(phaser.x + phaser.width + 12, phaser.y + 60);
  await page.mouse.down();
  await page.mouse.move(lfo.x + 10, lfo.y + 10, { steps: 3 });
  await page.mouse.up();
  await page.waitForFunction(() => document.querySelector('[data-place="lfo"] [aria-pressed=true]'));
  assert.deepEqual((await chosen(page)).sort(), ["lfo", "phaser"]);
});

test("a cable: pressed anywhere, or by keyboard, it shows how much, and Delete takes it away", async () => {
  const { page } = await gallery.open("patch"), cable = page.getByRole("button", { name: "Envelope moves Cutoff" });
  const panel = page.getByRole("dialog", { name: "How far it moves it" });
  await cable.scrollIntoViewIfNeeded();
  await page.locator('[data-cable="e>f"]').click({ force: true });
  await panel.waitFor();
  assert.deepEqual(await problems(page), []);
  await panel.getByRole("slider").focus();
  await page.keyboard.press("Escape");
  await panel.waitFor({ state: "hidden" });
  await cable.press("Backspace");
  await cable.waitFor({ state: "detached" });
});

test("zoom: + and −, Cmd-scroll keeps what's under the pointer, and F fits everything", async () => {
  const { page } = await gallery.open("patch=many"), zoom = page.locator(".zoom");
  await head(page, "b1").focus();
  await page.keyboard.press("+");
  assert.equal(await zoom.innerText(), "125 %");
  await page.keyboard.press("-");
  await page.keyboard.press("-");
  assert.equal(await zoom.innerText(), "75 %");
  assert.equal(await box(page, "b1").getByRole("slider").count(), 0, "only names under 100 %");
  await page.keyboard.press("+");
  const r = (await head(page, "b22").boundingBox())!, x = r.x + 10, y = r.y + 10;
  await page.mouse.move(x, y);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, -20);
  await page.keyboard.up("Control");
  await page.waitForFunction(() => document.querySelector(".zoom")!.textContent !== "100 %");
  assert.equal(await page.evaluate(([x, y]) => document.elementFromPoint(x!, y!)?.closest<HTMLElement>("[data-place]")?.dataset.place, [x, y]), "b22");
  await page.keyboard.press("f");
  assert.equal(await zoom.innerText(), "50 %", "as small as it goes");
});
