// Volume in the top bar: every state, by mouse and by keyboard, in a low window, and with a program behind it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { type Its, pretend } from "./pretending.ts";

const gallery = theGallery();
const slider = (page: Page) => page.getByRole("slider", { name: "Volume" });
const reads = (page: Page) => slider(page).getAttribute("aria-valuetext");
/** What the window has asked for, of this. */
const asked = (page: Page) => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "volume" ? [m.to] : [])));
const until = (page: Page, text: string) => page.waitForFunction((t) => document.querySelector(".volume [role=slider]")?.getAttribute("aria-valuetext") === t, text);

test("each state says what it is, in every view", async () => {
  for (const [ask, text, quiet] of [["view=Song", "−24 dB", true], ["view=Clips&volume=moved", "−10 dB", false], ["view=Sound&volume=full", "Full", false], ["view=Song&volume=off", "Off", false], ["view=Song&volume=muted", "Muted", false], ["view=Song&volume=none", "No sound", false]] as const) {
    const { page, faults } = await gallery.open(ask);
    assert.equal(await reads(page), text);
    assert.equal((await page.locator(".volume").getAttribute("data-hint"))!.includes("quiet at each start"), quiet, ask);
    assert.deepEqual(await problems(page), [], ask);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("muted or without sound there's no handle, and neither the mouse nor a key moves it", async () => {
  for (const [ask, text] of [["volume=muted", "Muted"], ["volume=none", "No sound"]] as const) {
    const { page } = await gallery.open(`view=Song&${ask}`);
    assert.equal(await page.locator(".volume :is(.handle, .fill)").count(), 0);
    await slider(page).focus();
    await page.keyboard.press("End");
    const box = (await slider(page).boundingBox())!;
    await page.mouse.dblclick(box.x + box.width / 4, box.y + box.height / 2);
    await settled(page);
    assert.equal(await reads(page), text);
    await gallery.done(page);
  }
});

test("in the narrowest window the words for why stay inside the level’s box", async () => {
  for (const ask of ["volume=none", "volume=muted"]) {
    const { page } = await gallery.open(`view=Song&${ask}`);
    await page.setViewportSize({ width: 1080, height: 720 });
    await slider(page).locator(".why").waitFor();
    await settled(page);
    assert.equal(await slider(page).evaluate((bar) => { const box = bar.getBoundingClientRect(), words = bar.querySelector(".why")!.getBoundingClientRect(); return words.left >= box.left && words.right <= box.right && words.height <= box.height; }), true, ask);
    assert.deepEqual(await problems(page), [], ask);
    await gallery.done(page);
  }
});

test("a low window with sixteen pinned knobs: they scroll, and Volume stays whole in the top bar", async () => {
  const { page } = await gallery.open("view=Song");
  await page.evaluate(() => (window as unknown as { agent: (f: (s: { macros: { id: string; name: string }[] }) => object) => void }).agent((s) => ({ macros: Array.from({ length: 16 }, (_, i) => ({ ...s.macros[i % 3]!, id: `m${i}`, name: `Knob ${i + 1}` })) })));
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  assert.ok(await page.locator(".pins").evaluate((e) => e.scrollHeight > e.clientHeight));
  assert.equal(await page.locator(".topbar .volume").evaluate((e) => { const r = e.getBoundingClientRect(); return r.width > 60 && r.right <= innerWidth; }), true);
  assert.deepEqual(await problems(page), []);
  await gallery.done(page);
});

test("a hand moves it: dawai is asked, it isn't an edit, and a double click goes back to where it starts", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  await slider(page).waitFor();
  assert.deepEqual([await reads(page), await asked(page)], ["−24 dB", []]);
  const box = (await slider(page).boundingBox())!, y = box.y + box.height / 2, x = box.x + box.width * 0.6;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 120 / 4, y, { steps: 5 }); // a quarter of the way
  // Another window's hand doesn't pull it out of this one.
  await pretend(page, (p) => p.say({ is: "volume", volume: { db: -50, moved: true } }));
  await settled(page);
  assert.equal(await reads(page), "−9 dB");
  await page.mouse.move(x + 120, y, { steps: 5 });
  await page.mouse.up();
  await until(page, "Full");
  await page.waitForFunction(() => (window as unknown as Its).pretend.volume.db === 0);
  assert.ok((await asked(page)).every((to) => to === "off" || to <= 0));
  assert.equal(await pretend(page, (p) => p.changes.length), 0);
  await slider(page).dblclick();
  await until(page, "−24 dB");
  assert.equal((await page.locator(".volume").getAttribute("data-hint"))!.includes("quiet at each start"), false);
  // The slider shows that at once, and dawai's answer comes later. Until then the other window's move isn't the last one.
  await page.waitForFunction(() => { const p = (window as unknown as Its).pretend; return p.volume.db === -24 && !p.unanswered; });
  // With no hand on it, it goes where another window puts it, and asks for nothing.
  await settled(page);
  const before = (await asked(page)).length;
  await pretend(page, (p) => p.say({ is: "volume", volume: { db: -40, moved: true } }));
  await until(page, "−40 dB");
  assert.equal((await asked(page)).length, before);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});

test("by keyboard: Home is off, End is Full, and Delete is where it starts", async () => {
  const { page } = await gallery.open("view=Song&pretend");
  await slider(page).focus();
  for (const [key, text] of [["Home", "Off"], ["ArrowRight", "−59 dB"], ["End", "Full"], ["ArrowLeft", "−1 dB"], ["Delete", "−24 dB"]] as const) {
    await page.keyboard.press(key);
    await until(page, text);
  }
  await gallery.done(page);
});

test("a drag of 12 px moves it a tenth of the way, however short the level is drawn", async () => {
  const { page } = await gallery.open("view=Song&pretend");
  const drag = async () => {
    await slider(page).focus();
    await page.keyboard.press("Delete");
    await until(page, "−24 dB");
    await settled(page); // the bar may still move along in the top bar, and the pointer has to land on it
    const box = (await slider(page).boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 12, y, { steps: 3 });
    await page.mouse.up();
    await until(page, "−18 dB");
    return box.width;
  };
  const wide = await drag();
  await page.addStyleTag({ content: ".topbar .volume .bar { width: 36px; }" }); // as narrow as a full bar makes it
  assert.ok((await drag()) < wide, "squeezed");
  await gallery.done(page);
});
