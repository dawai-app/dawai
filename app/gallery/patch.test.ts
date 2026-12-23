// A patch: dragging, frames, keys, cables and zoom, by mouse and by keyboard.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { openGallery, settled } from "./open.ts";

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
    await page.context().close();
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
  await page.context().close();
});

test("frames: a box goes in and out, one that can't says why and goes back, and the frame moves what's in it", async () => {
  const { page } = await gallery.open("patch"), frame = await at(page, "notes"), phaser = await at(page, "phaser");
  await drag(page, "phaser", frame.x + 30 - phaser.x, 200, false);
  await page.locator('[data-place="notes"].takes').waitFor();
  await page.mouse.up();
  const isIn = (name: string) => page.waitForFunction((name) => { const r = (n: string) => document.querySelector(`[data-place="${n}"]`)!.getBoundingClientRect(), a = r(name), f = r("notes"); return a.left > f.left && a.right < f.right && a.top > f.top; }, name);
  await isIn("phaser");
  await head(page, "phaser").press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Move out" }).press("Enter");
  assert.equal(await steps(page), 2);

  const echo = await at(page, "echo"), to = await at(page, "notes");
  await drag(page, "echo", to.x + 30 - echo.x, 200);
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
  await page.context().close();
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
  const first = await at(page, "filter");
  await go("Alt+ArrowRight");
  await go("Alt+ArrowRight");
  assert.equal(await steps(page), 2, "a step each time the keys come up");
  assert.equal((await at(page, "filter")).x - first.x, 20);
  assert.equal(await go("0"), "filter");
  await box(page, "filter").getByText("Off", { exact: true }).waitFor();
  await page.keyboard.press("Tab");
  assert.equal(await page.evaluate(() => document.activeElement!.getAttribute("aria-label")), "Cutoff", "Tab goes to its own knobs");
  await head(page, "phaser").focus();
  await page.keyboard.press("Backspace");
  await box(page, "phaser").waitFor({ state: "detached" });
  await head(page, "room").press("Enter");
  await page.getByText("Its full panel goes here.").waitFor();
  await page.context().close();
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
  await page.context().close();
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
  await page.context().close();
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
  await page.context().close();
});

type Agent = { agent: (f: (all: { id: string; x?: number; y?: number }[]) => unknown[]) => void };
const heldBox = (page: Page) => page.evaluate(() => (document.activeElement?.closest("[data-place]") as HTMLElement | null)?.dataset.place);

test("renaming a box where it stands, from its menu: nothing else moves, and the keyboard is back on it", async () => {
  const { page, faults } = await gallery.open("patch"), echo = await at(page, "echo");
  await head(page, "filter").press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Rename" }).press("Enter");
  await page.getByRole("textbox", { name: "Name of Filter" }).fill("Wah");
  assert.deepEqual(await at(page, "echo"), echo);
  await page.keyboard.press("Enter");
  await settled(page);
  assert.match(await head(page, "filter").innerText(), /^Wah/);
  assert.equal(await heldBox(page), "filter");
  assert.deepEqual(faults, []);
  await page.context().close();
});

test("several boxes, a little way: each stays in its own frame, or out of it. Over another frame, they all go in", async () => {
  const { page } = await gallery.open("patch"), homes = () => page.evaluate(() => new Promise<Record<string, string | undefined>>((done) => (window as unknown as { agent: (f: (all: { id: string; in?: string }[]) => unknown[]) => void }).agent((all) => { done(Object.fromEntries(all.map((b) => [b.id, b.in]))); return all; })));
  await head(page, "saw").click();
  await head(page, "phaser").click({ modifiers: ["Shift"] });
  await drag(page, "phaser", 10, 6);
  await drag(page, "saw", 10, 6);
  assert.equal(await steps(page), 2);
  assert.deepEqual([(await homes()).saw, (await homes()).phaser], ["notes", undefined]);
  const from = await at(page, "phaser"), to = await at(page, "click");
  await drag(page, "phaser", to.x + 20 - from.x, to.y + 30 - from.y);
  assert.deepEqual([(await homes()).saw, (await homes()).phaser], ["click", "click"]);
  await page.context().close();
});

test("a quick drag lands where it's let go, even with one move", async () => {
  const { page } = await gallery.open("patch"), was = await at(page, "lfo"), r = (await head(page, "lfo").boundingBox())!;
  await page.evaluate(([x, y]) => { // all in one go, before anything is drawn
    const e = document.elementFromPoint(x!, y!)!, send = (type: string, dx: number) => e.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: type === "pointerup" ? 0 : 1, pointerId: 1, clientX: x! + dx, clientY: y! }));
    send("pointerdown", 0), send("pointermove", 40), send("pointerup", 100);
  }, [r.x + 20, r.y + 14]);
  await settled(page);
  assert.equal((await at(page, "lfo")).x - was.x, 100);
  await page.context().close();
});

test("the keyboard stays in the patch: after Delete, when an agent removes the box, and after drawing round some", async () => {
  const { page } = await gallery.open("patch");
  await page.addStyleTag({ content: ".patch-page { height: 640px !important }" });
  await head(page, "saw").focus();
  await page.keyboard.press("Delete");
  await settled(page);
  assert.equal(await heldBox(page), "filter");
  await page.evaluate(() => (window as unknown as Agent).agent((all) => all.filter((b) => b.id !== "filter")));
  await settled(page);
  assert.equal(await heldBox(page), "envelope");

  const a = await at(page, "phaser"), b = await at(page, "lfo"), round = async (letGo: boolean) => {
    await page.mouse.move(a.x + a.width + 12, b.y + b.height + 6);
    await page.mouse.down();
    await page.mouse.move(a.x + 40, a.y + 30, { steps: 3 });
    if (letGo) await page.mouse.up();
  };
  await round(true);
  assert.deepEqual((await chosen(page)).sort(), ["lfo", "phaser"]);
  await round(false);
  await page.locator(".band").waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await page.locator(".band").count(), 0);
  await page.mouse.up();
  await round(true);
  await page.keyboard.press("Delete");
  assert.equal(await box(page, "lfo").count() + await box(page, "phaser").count(), 0);
  await page.context().close();
});

test("something put left of everything, by hand or by an agent: nothing in sight moves", async () => {
  const { page } = await gallery.open("patch"), names = ["notes", "echo", "lfo"], all = () => Promise.all(names.map((n) => at(page, n)));
  await page.addStyleTag({ content: ".patch-page { height: 640px !important }" }); // room for all of it
  await settled(page);
  const was = await all(), click = await at(page, "click");
  await drag(page, "click", -90, 0);
  await settled(page);
  assert.deepEqual(await all(), was);
  assert.equal((await at(page, "click")).x, click.x - 90);
  await page.evaluate(() => (window as unknown as Agent).agent((all) => [...all, { id: "new", name: "New", x: -300, y: -200 } as never]));
  await settled(page);
  assert.deepEqual(await all(), was);
  await page.context().close();
});

test("zoomed out, frames and boxes that stood apart still do", async () => {
  const { page } = await gallery.open("patch");
  await page.evaluate(() => (window as unknown as Agent).agent(() => ["a", "b", "c"].flatMap((f) => [{ id: f, name: f, frame: "" }, { id: f + "1", name: "Saw", in: f }]) as never));
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Zoom out" }).press("Enter");
  await settled(page);
  const rs = await Promise.all(["a", "b", "c"].map((n) => at(page, n))), over = rs.flatMap((p, i) => rs.slice(i + 1).filter((q) => p.x < q.x + q.width && q.x < p.x + p.width && p.y < q.y + q.height && q.y < p.y + p.height));
  assert.deepEqual(over, []);
  await page.context().close();
});

test("Fit shows everything, also after a box was far to the left and came back", async () => {
  const { page } = await gallery.open("patch"), put = (x?: number) => page.evaluate((x) => (window as unknown as Agent).agent((all) => all.map((b) => (b.id === "lfo" ? { ...b, x, y: x === undefined ? undefined : 0 } : b))), x);
  await put(-3000);
  await settled(page);
  await put();
  await settled(page);
  for (let i = 0; i < 2; i++) { // also when it's at that zoom already
    await page.getByRole("button", { name: /^Fit/ }).press("Enter");
    await settled(page);
    const w = (await page.locator(".window").boundingBox())!, notes = await at(page, "notes"), mixer = await at(page, "mixer");
    assert.ok(notes.x >= w.x && notes.x < w.x + 40 && mixer.x + mixer.width <= w.x + w.width + 1, `${notes.x} to ${mixer.x + mixer.width}, in ${w.x} to ${w.x + w.width}`);
  }
  await page.context().close();
});

test("zoomed out, a box that was moved down lands under the hand", async () => {
  const { page } = await gallery.open("patch");
  await page.evaluate(() => (window as unknown as Agent).agent(() => [{ id: "a", name: "A", x: 0, y: 0 }, { id: "b", name: "B", x: 0, y: 36 }] as never));
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Zoom out" }).press("Enter");
  await settled(page);
  const a = await at(page, "a"), was = await at(page, "b");
  assert.ok(was.y >= a.y + a.height, "moved down");
  await drag(page, "b", 200, 40);
  await settled(page);
  const now = await at(page, "b");
  assert.ok(Math.abs(now.x - was.x - 200) <= 1 && Math.abs(now.y - was.y - 40) <= 1, `${now.x - was.x}, ${now.y - was.y}`);
  await page.context().close();
});

test("zoomed out, a box in a frame that was moved down goes just as far as it's moved, and so does the frame", async () => {
  const { page } = await gallery.open("patch");
  await page.evaluate(() => (window as unknown as Agent).agent(() => [{ id: "f", name: "F", frame: "" }, { id: "f1", name: "Saw", in: "f", x: 14, y: 40 }, { id: "g", name: "G", frame: "" }, { id: "g1", name: "Saw", in: "g", x: 14, y: 144 }, { id: "g2", name: "Echo", in: "g", x: 200, y: 144 }] as never));
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Zoom out" }).press("Enter");
  await settled(page);
  const above = await at(page, "f"), far = async (name: string, move: () => Promise<void>) => { const was = await at(page, name); await move(); await settled(page); const now = await at(page, name); return [now.x - was.x, now.y - was.y]; };
  assert.ok((await at(page, "g")).y >= above.y + above.height, "moved down");
  assert.deepEqual(await far("g1", () => drag(page, "g1", 10, 0)), [10, 0]);
  for (let i = 0; i < 2; i++) assert.deepEqual(await far("g1", () => head(page, "g1").press("Alt+ArrowRight")), [5, 0]);
  assert.deepEqual(await far("g1", () => drag(page, "g", 10, 30)), [10, 30]);
  await page.context().close();
});
