// What other epics add to Song and the editor, with the examples in examples/: a tab, drawings over a track and tool buttons.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

/** Real scrolling at the middle of something. How long after the last (in seconds) goes by the events' own clock, so a slow
 *  computer changes nothing. */
async function scroller(page: Page) {
  const devtools = await page.context().newCDPSession(page);
  let time = Date.now() / 1000, sent = 0;
  await page.evaluate(() => { let n = 0; addEventListener("wheel", (e) => { if (e.isTrusted) Object.assign(window, { heard: ++n }); }, { capture: true, passive: true }); });
  return async (on: Locator | { x: number; y: number }, by: { x?: number; y?: number; cmd?: boolean }, later = 0.016) => {
    const box = "x" in on ? { ...on, width: 0, height: 0 } : (await on.boundingBox())!;
    // For two seconds after it scrolls by itself, Chrome calls nothing idle and doesn't answer this. So it isn't waited for,
    // and neither is `settled`: the page has heard of it, and drawn three frames.
    void devtools.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: box.x + box.width / 2, y: box.y + box.height / 2, deltaX: by.x ?? 0, deltaY: by.y ?? 0, modifiers: by.cmd ? 4 : 0, timestamp: (time += later) }).catch(() => {});
    await page.waitForFunction((n) => (window as unknown as { heard?: number }).heard === n, ++sent);
    await page.evaluate(async () => { for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame); });
  };
}

/** Drops a file, or without a name, words. Gives back what of it the browser is left to do. */
const drop = (on: Locator, type: string, name?: string) => on.evaluate((e, [type, name]) => {
  const data = new DataTransfer();
  if (name) data.items.add(new File(["x"], name, { type: type! }));
  else data.setData(type!, "x");
  return ["dragover", "drop"].filter((what) => e.dispatchEvent(new DragEvent(what, { bubbles: true, cancelable: true, dataTransfer: data })));
}, [type, name]);

test("a tab takes scrolling, keys and what's dropped on it, and finds its place again", async () => {
  const { page, faults } = await gallery.open("view=Song&examples&open=bass&tab=example"), tab = page.getByRole("group", { name: "Example", exact: true }), says = (words: string) => tab.getByText(words).waitFor();
  const scroll = await scroller(page), top = () => page.locator(".song").evaluate((e) => e.scrollTop);
  const start = () => page.locator(".ruler-strip").getAttribute("aria-valuetext"), wide = await start();
  await says("opened 0 times");

  // It scrolls itself as far as it goes, and what's left moves nothing in the song above.
  const was = await top();
  await scroll(tab, { y: 500 });
  await says("Scrolled 500");
  await scroll(tab, { y: 500 });
  await says("Scrolled 1000");
  await scroll(tab, { y: 100 });
  await scroll(tab, { x: 200 }, 1);
  assert.deepEqual([await top(), await start()], [was, wide]);

  // Its own keys, while it has the keyboard.
  const muted = () => page.getByRole("button", { name: /^Mute / }).evaluateAll((all) => all.filter((e) => e.getAttribute("aria-pressed") === "true").length), were = await muted();
  await tab.focus();
  await page.keyboard.press("m");
  await says("pressed m");
  await page.keyboard.press("1");
  await says("pressed 1");
  assert.equal(await muted(), were);
  await page.keyboard.press("2"); // not one of them
  await page.locator(".clips").waitFor();
  await page.locator(".editor").getByRole("tab", { name: "Example" }).click();
  await says("Scrolled 1000, pressed 1, opened 0 times"); // the same in both views, and not opened again
  await page.locator(".editor").getByRole("tab", { name: "Stutter" }).click();
  await page.locator(".editor").getByRole("tab", { name: "Example" }).click();
  await says("Scrolled 1000, pressed 1");

  // A sound is the tab's. The rest is the window's.
  await drop(tab, "audio/wav", "rain.wav");
  await says("took a sound");
  assert.equal(await page.getByText("Dropped on the window").count(), 0);
  await drop(tab, "text/plain", "notes.txt");
  await page.getByText("Dropped on the window: notes.txt").waitFor();
  assert.deepEqual(faults, []);
});

test("the examples can be read, and a tool's form opens, stays while the song changes, and closes", async () => {
  const { page, faults } = await gallery.open("view=Song&examples&open=bass"), form = page.getByRole("dialog", { name: "Example form" });
  assert.deepEqual(await problems(page), []);
  assert.equal(await page.getByRole("button", { name: "Example switched off" }).isDisabled(), true);
  await page.getByRole("button", { name: "Example form" }).click();
  await form.getByLabel("How much").fill("12");
  assert.deepEqual(await drop(form.getByLabel("How much"), "text/plain"), ["dragover", "drop"], "words are the field's");
  assert.deepEqual(await drop(form.getByLabel("How much"), "text/plain", "rain.txt"), [], "a file isn't: the browser would open it");
  await page.getByText("Dropped on the window: rain.txt").waitFor();
  assert.equal(await form.evaluate((e) => e.dispatchEvent(new WheelEvent("wheel", { deltaY: 10, ctrlKey: true, bubbles: true, cancelable: true }))), false, "a pinch over it doesn't make the page bigger");
  await page.evaluate(() => (window as unknown as { agent: (f: (s: { tracks: object[] }) => object) => void }).agent((s) => ({ tracks: s.tracks.map((t) => ({ ...t, muted: true })) })));
  await settled(page);
  assert.equal(await form.getByLabel("How much").inputValue(), "12", "also when the button is switched off meanwhile");
  await form.getByRole("button", { name: "Done" }).click();
  const button = page.getByRole("button", { name: "Example form" });
  await button.and(page.locator(":disabled")).waitFor(); // it can't be opened again now
  await page.getByRole("button", { name: "Mute Bass", exact: true }).click();
  await button.click();
  assert.equal(await form.getByLabel("How much").inputValue(), "1", "it starts afresh");
  await form.getByRole("button", { name: "Done" }).click();
  await form.waitFor({ state: "hidden" });
  assert.equal(await button.evaluate((e) => e === document.activeElement), true, "the keyboard goes back to the button");
  assert.deepEqual(faults, []);
});

test("parts that fail say so, are reported once, and spoil nothing else", async () => {
  const { page, faults } = await gallery.open("view=Song&examples=broken&open=bass&tab=example");
  await page.getByText("Example couldn’t be shown.").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults.filter((f) => f === "this drawing always fails").length, 2, `once for each of its two layers: ${faults}`);
  const lane = (name: string) => page.getByRole("img", { name: new RegExp(`^${name} on the timeline`) });
  assert.match((await lane("Kick").getAttribute("aria-label"))!, /Broken failed$/);
  assert.doesNotMatch((await lane("Hats").getAttribute("aria-label"))!, /failed/);
  // Kick has the failing drawing. Against itself without it, every dot is the same but for the label, which has rows 38 to 57.
  const { page: well } = await gallery.open("view=Song&examples&open=bass&tab=example");
  const dots = (page: Page, track: string) => page.locator(`section[aria-label="${track}"] .timeline canvas`).evaluate((e: HTMLCanvasElement) => [...e.getContext("2d")!.getImageData(0, 0, e.width, e.height).data]);
  const apart = async (track: string) => {
    const [a, b] = [await dots(page, track), await dots(well, track)], wide = a.length / 4 / 60, at = new Set<number>();
    a.forEach((v, i) => { if (v !== b[i]) at.add(i >> 2); });
    return { many: at.size, elsewhere: [...at].filter((i) => i % wide < wide - 120 || Math.floor(i / wide) < 38 || Math.floor(i / wide) >= 58).length };
  };
  assert.deepEqual(await apart("Hats"), { many: 0, elsewhere: 0 });
  const kick = await apart("Kick");
  assert.ok(kick.many > 500, "Kick says that something failed");
  assert.equal(kick.elsewhere, 0, "and nothing else about it changed");
  const row = page.locator(".editor").getByRole("button", { name: "Try again", exact: true });
  await row.press("Enter");
  await page.getByText("Example couldn’t be shown.").waitFor();
  assert.equal(await row.evaluate((e) => e === document.activeElement), true, "the keyboard stays there");
  await page.locator(".editor").getByRole("tab", { name: "Notes" }).click();
  await page.getByRole("button", { name: "Broken tool" }).click();
  await page.getByText("Broken tool failed").waitFor();
  await page.getByRole("button", { name: "Swing" }).waitFor();
  await page.getByRole("button", { name: "Try again: Broken tool" }).click();
  await page.getByRole("button", { name: "Broken tool", exact: true }).waitFor();
});

test("Song: clicking a lane selects its track, double-clicking a clip opens it there, and the header stays the same", async () => {
  const { page, faults } = await gallery.open("view=Song"), track = (name: string) => page.locator(`section[aria-label="${name}"]`), muted = (name: string) => page.getByRole("button", { name: `Mute ${name}`, exact: true }).getAttribute("aria-pressed");
  await page.setViewportSize({ width: 1316, height: 900 }); // the view as wide as this test was written for
  await settled(page);
  const lane = track("Kick").locator(".timeline"), box = (await lane.boundingBox())!, head = async () => { const o = (await track("Kick").boundingBox())!; return track("Kick").locator(".head *").evaluateAll((all, y) => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y - y, r.width, r.height].map(Math.round).join(); }), o.y); };
  assert.equal(box.height, 60);
  await lane.click({ position: { x: 100, y: 30 } });
  await page.keyboard.press("m");
  assert.equal(await muted("Kick"), "true");
  assert.equal(await page.locator("[aria-current=true]").textContent(), "Kick");
  await page.keyboard.press("m");
  // What scrolls under the ruler is hidden by it, also the mark, 10 pixels left of the header.
  assert.ok((await page.locator(".ruler").boundingBox())!.x <= (await track("Kick").locator(".head").boundingBox())!.x - 10);
  const place = await page.locator(".position").textContent(), closed = await head();
  await lane.dblclick({ position: { x: 100, y: 30 } });
  await page.locator(".editor").waitFor();
  assert.equal(await page.locator(".position").textContent(), place, "the playhead doesn't jump");
  assert.deepEqual(await head(), closed);
  await settled(page);
  assert.ok((await page.locator(".editor .lane.notes .area canvas").getAttribute("aria-label"))!.includes(": "));
  assert.equal(await page.getByRole("button", { name: "Show all" }).count(), 0, "the song above doesn't zoom");
  await lane.dblclick({ position: { x: 100, y: 30 } });
  await settled(page);
  assert.equal(await page.locator(".editor").count(), 1, "a double click never closes it");
  // A box's panel takes the keyboard when it's opened, and not when it's only there again.
  const name = page.getByRole("button", { name: "Kick", exact: true }), panel = page.locator(".editor .box-panel"), has = (at: Locator) => at.evaluate((e) => e.contains(document.activeElement));
  await page.locator(".editor").getByRole("tab", { name: "Sound", exact: true }).click();
  await page.locator(".editor [data-part=chain] .node > [data-item]").nth(1).dblclick();
  await panel.waitFor();
  await settled(page);
  assert.equal(await has(panel), true);
  await name.press("Enter");
  await panel.waitFor({ state: "detached" });
  await name.press("Enter");
  await panel.waitFor();
  await settled(page);
  assert.equal(await has(name), true, "the keyboard stays on the name");
  assert.deepEqual(faults, []);
});
