// A track's output and sends under its clips, in the window on a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { mixing } from "../link/songs.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = mixing();
const open = (more = "mixing") => gallery.open(`view=Clips&pretend=${more}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const strip = (page: Page, track: string) => page.locator(`.strip[data-drop-track="${track}"]`);
const knob = (page: Page, name: string) => page.getByRole("slider", { name, exact: true });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const seen = (page: Page, track: string, to: string) => strip(page, track).locator(`.track-sends > .send-knobs > [data-to="${to}"]`).evaluate((e) => getComputedStyle(e).opacity);
/** Where a send's place is in its strip. */
const at = (page: Page, track: string, to: string) => strip(page, track).locator(`.track-sends > .send-knobs > [data-to="${to}"]`).evaluate((e) => { const a = e.getBoundingClientRect(), b = e.closest(".strip")!.getBoundingClientRect(); return [Math.round(a.x - b.x), Math.round(a.y - b.y)]; });
/** What has been asked to change, with the group each was in. */
const asked = (page: Page) => pretend(page, (p) => p.changes.map((m) => (m.is === "edit" ? { steps: m.steps, group: m.group } : m.is === "let_go" && "now" in m ? { steps: [{ set: m.set, field: m.field, now: m.now }], group: m.group } : undefined))) as Promise<{ steps: Record<string, unknown>[]; group?: string }[]>;

test("where the open panel and a row and a half of clips don't both fit, the mixer gives way to it", async () => {
  const { page, faults } = await open();
  const gave = page.locator(".clips.gave"), editor = page.locator(".editor"), bar = editor.getByRole("button", { name: "Mixer", exact: true });
  await page.setViewportSize({ width: 1440, height: 1200 });
  await page.locator(".names").getByRole("button", { name: "Kick", exact: true }).click();
  await editor.waitFor();
  await settled(page);
  assert.equal(await gave.count(), 0);
  await page.keyboard.press("x"); // nothing: the mixer is in sight
  await settled(page);
  assert.equal(await editor.count(), 1);

  // Dragged as high as it goes, the panel takes the room. A value that's turned changes nothing.
  await pretend(page, (p) => { p.acts = { did: [] }; });
  await page.getByRole("slider", { name: "Height of the editor" }).press("End");
  await gave.waitFor();
  await page.getByRole("slider", { name: "Height of the editor" }).press("Home");
  await gave.waitFor({ state: "detached" });
  await knob(page, "Closed hats to Crushed").press("End");
  await settled(page);
  assert.equal(await gave.count(), 0);

  await page.setViewportSize({ width: 1080, height: 600 });
  await gave.waitFor();
  await bar.waitFor();
  await clean(page, "given way");
  await page.keyboard.press("x");
  await editor.waitFor({ state: "detached" });
  await page.locator(".clips .strip").first().waitFor();
  assert.equal(await gave.count(), 0);
  await clean(page, "the mixer back");
  assert.deepEqual(faults, []);
});

test("letters in the order of the tracks, where an output goes, and each send at the same place on every track", async () => {
  const { page, faults } = await open();
  await knob(page, "Snare to Big hall").waitFor();
  assert.deepEqual(await page.locator(".names .track-name").allInnerTexts(), ["Kick", "Snare", "Closed hats", "Drum bus", "Bass", "Keys", "ABig hall", "BDub echo", "CSmall room", "DCrushed"]);
  await button(page, "Output of Kick: Drum bus").waitFor();
  assert.equal(await button(page, "Output of Kick: Drum bus").innerText(), "→ Drum bus");
  assert.equal(await button(page, "Output of Keys: Master").innerText(), "→ Master");
  assert.deepEqual(await at(page, ids.kick, ids.room), await at(page, ids.keys, ids.room));
  await page.getByRole("img", { name: "Big hall to Big hall: A track can’t send to itself." }).waitFor();
  await page.getByRole("img", { name: "Dub echo to Big hall: Would make a feedback loop: Big hall already goes to Dub echo." }).waitFor();
  await clean(page);

  // An unused one is out of sight until its track is pointed at, chosen or has the keyboard.
  await page.mouse.move(-1, -1);
  assert.equal(await seen(page, ids.snare, ids.hall), "1", "one in use");
  assert.equal(await seen(page, ids.snare, ids.crush), "0");
  const kick = page.locator(".names").getByRole("button", { name: "Kick", exact: true });
  await kick.click(); // chosen, and with the panel shut again
  await kick.click();
  await page.mouse.move(-1, -1);
  assert.equal(await seen(page, ids.kick, ids.crush), "1", "the chosen track");
  await page.locator(`.cell[data-drop-track="${ids.snare}"]`).first().hover();
  assert.equal(await seen(page, ids.snare, ids.crush), "1", "its column is pointed at");
  await page.mouse.move(-1, -1);
  await knob(page, "Closed hats to Crushed").focus();
  assert.equal(await seen(page, ids.hats, ids.crush), "1", "it has the keyboard");
  await clean(page, "the keyboard on an unused one");

  // Pointing at a knob brings out the track it goes to, and its letter opens that track.
  await knob(page, "Snare to Small room").hover();
  await page.locator(`.names .track-name[data-drop-track="${ids.room}"][data-brought]`).waitFor();
  await strip(page, ids.snare).getByRole("button", { name: "C: open Small room" }).click();
  await page.locator(`.names .track-name[data-drop-track="${ids.room}"][aria-pressed="true"]`).waitFor();
  assert.deepEqual(await asked(page), [], "nothing was changed by all that");

  await button(page, "Output of Bass: Master").click();
  await page.getByRole("dialog", { name: "Output of Bass" }).getByText("Sidechain: Kick").waitFor();
  // With all four under the track, the panel has no knobs of them.
  assert.equal(await page.getByRole("group", { name: "Sends of Bass" }).count(), 1);
  await clean(page, "the output panel");
  assert.deepEqual(faults, []);
});

test("a press on an unused send changes nothing, and a drag makes it once, quiet first, as one thing to undo", async () => {
  const { page, faults } = await open();
  const dial = knob(page, "Kick to Big hall");
  await dial.waitFor();
  const box = (await dial.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.mouse.click(x, y);
  await answered(page);
  assert.deepEqual(await asked(page), []);

  await pretend(page, (p) => { p.holding = true; });
  await page.evaluate(({ kick, hall }) => {
    const wire = (id: string, from: string, to: string) => ({ made: { id, kind: "cable", from, to, into: "sound", tap: "after" } });
    (window as unknown as Its).pretend.acts = { did: [{ made: { id: "n9000", kind: "node", in: kick, is: "feed", name: "Feed", on: true, x: 0, y: 0, set: { level: -60 } } }, wire("w9000", kick, "n9000"), wire("w9001", "n9000", hall)] as never, ids: {} };
  }, ids);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 2);
  await page.mouse.move(x, y - 60, { steps: 4 });
  await page.waitForFunction(() => (window as unknown as Its).pretend.unanswered === 1);
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await answered(page);
  await page.mouse.move(x, y - 80, { steps: 2 });
  await page.mouse.up();
  await answered(page);

  const all = await asked(page), [first, ...rest] = all;
  assert.equal(first!.steps.length, 1);
  const { level, ...send } = first!.steps[0]!;
  assert.deepEqual(send, { do: "send", from: ids.kick, to: ids.hall });
  assert.ok((level as number) < -50, `it starts all but silent: ${level}`);
  assert.ok(rest.length >= 2 && rest.every((e) => e.steps[0]!.set === "n9000" && e.group === first!.group), JSON.stringify(all));
  const levels = rest.map((e) => e.steps[0]!.now as number);
  assert.ok(levels.every((v, i) => v > (i ? levels[i - 1]! : (level as number))) && levels.at(-1)! < 0, JSON.stringify(levels));
  assert.equal(await dial.getAttribute("aria-valuenow"), String(Math.round(((levels.at(-1)! + 60) / 66) * 100)));
  assert.deepEqual(faults, []);
});

test("a send in use turns its own amount, and a fifth track sent to makes three and “+2”", async () => {
  const { page, faults } = await open();
  await knob(page, "Snare to Small room").press("ArrowUp");
  await answered(page);
  const [turned] = await asked(page);
  assert.equal(turned!.steps[0]!.field, "set.level");
  assert.ok((turned!.steps[0]!.now as number) > -20);

  await page.evaluate(({ kick }) => {
    (window as unknown as Its).pretend.by("a2", { make: { id: "?t", kind: "track", name: "Tape", colour: 9, order: 20 } }, { make: { id: "?f", kind: "node", in: kick, is: "feed", name: "Feed", on: true, x: 0, y: 0, set: { level: -12 } } },
      { make: { id: "?a", kind: "cable", from: kick, to: "?f", into: "sound", tap: "after" } }, { make: { id: "?b", kind: "cable", from: "?f", to: "?t", into: "sound" } });
  }, ids);
  const more = button(page, "+2 more sends of Snare");
  await more.waitFor();
  assert.equal(await strip(page, ids.snare).locator(".track-sends > .send-knobs > .send").count(), 3);
  // Neither of the two that have no place is used: it's dim, and names them.
  assert.equal(await more.getAttribute("title"), "D Crushed, E Tape");
  assert.equal(await strip(page, ids.snare).locator(".send-more.idle").count(), 1);
  assert.equal(await strip(page, ids.kick).locator(".send-more.idle").count(), 0, "Kick's Tape is in use");
  assert.equal(await strip(page, ids.kick).getByRole("button", { name: "+2 more sends of Kick" }).getAttribute("title"), "D Crushed, E Tape −12 dB");
  await clean(page, "five");
  await more.press("Enter");
  const all = page.getByRole("dialog", { name: "Output of Snare" }).getByRole("group", { name: "Sends of Snare" });
  await all.waitFor();
  assert.equal(await all.locator(".send").count(), 5);
  assert.deepEqual(await all.locator("button.send-letter").allInnerTexts().then((t) => t.map((x) => x.replace(/\s+/g, ""))), ["ABighall", "BDubecho", "CSmallroom", "DCrushed", "ETape"]);
  await clean(page, "all five in the panel");
  assert.deepEqual(faults, []);
});

test("a song with nothing sent has no letters and no sends", async () => {
  const { page, faults } = await open("");
  await button(page, "Output of Bass: Master").waitFor();
  assert.equal(await page.locator(".send-knobs, .send-letter").count(), 0);
  await clean(page);
  assert.deepEqual(faults, []);
});
