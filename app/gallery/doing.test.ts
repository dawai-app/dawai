// What's done in Song, Clips and Sound: Keep, ramps, notices, menus, lists, and the boxes in Sound.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import type { Song } from "../views/model.ts";
import { settled, theGallery } from "./open.ts";
import { focused } from "./seeing.ts";

const gallery = theGallery();
const open = (ask: string) => gallery.open(ask);

const place = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent ?? "");
type Agent = { agent: (f: (song: Song) => Partial<Song>) => void };

const inField = (page: Page) => page.evaluate(() => { const at = document.activeElement as HTMLInputElement; return [at.labels?.[0]?.textContent, at.value]; });
const onKeep = (page: Page) => page.waitForFunction(() => document.activeElement?.textContent === "Keep what I’m hearing");

test("Keep: one press keeps, and the box changes it, by keyboard alone", async () => {
  const { page, faults } = await open("view=Clips&state=live"), keep = page.getByRole("button", { name: "Keep what I’m hearing" }), box = page.getByRole("dialog", { name: "Change what was kept" });
  await keep.press("Enter");
  await page.getByText("Kept the last 8 bars as bars 15–22.").waitFor();
  assert.equal(await place(page), "Keep what I’m hearing", "a notice never takes the keyboard");
  await page.getByRole("button", { name: "Change what was kept" }).press("Enter");
  await box.getByText("Bars 15–22. Replaces 3 clips").waitFor();
  assert.equal(await page.locator(".notice").count(), 0, "the notice has gone");
  assert.deepEqual(await inField(page), ["How many", "8"]);
  const wide = async () => (await box.boundingBox())!.width, was = await wide();
  await page.keyboard.type("16"); // over the 8, which is selected
  await box.getByText("Bars 7–22.").waitFor();
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Backspace"); // nothing typed: what it said last stays
  await settled(page);
  assert.equal(await box.locator(".says").textContent(), "Bars 22–22. Replaces 3 clips on Bass, Hats and Perc.");
  assert.equal(await wide(), was);
  await page.keyboard.type("4");
  await box.getByRole("radio", { name: "From a bar" }).press("Enter");
  await box.getByText("Bars 65–68. Nothing is there now.").waitFor(); // the first bar after the song's end
  await box.getByLabel("From bar").press("Enter");
  await page.getByText(/^Kept the last 4 bars/).waitFor();
  assert.equal(await box.count(), 0);
  await onKeep(page);

  // From its line too, and Esc and Cancel leave the keyboard on Keep.
  const change = page.getByRole("button", { name: "Change: kept the last 4 bars" });
  for (const leave of [() => page.keyboard.press("Escape"), () => box.getByRole("button", { name: "Cancel" }).press("Enter")]) {
    await change.press("Enter");
    await box.waitFor();
    assert.deepEqual(await inField(page), ["How many", "4"], "it starts at what was kept");
    await leave();
    await onKeep(page);
    assert.equal(await page.locator(":popover-open").count(), 0);
  }
  await page.getByRole("button", { name: "Undo: kept the last 4 bars" }).press("Enter");
  assert.equal(await change.count(), 0, "undone, it can't be changed");
  assert.deepEqual(faults, []);
});

test("Keep: after a jump it asks where first, and a refusal leaves the box open", async () => {
  const { page, faults } = await open("view=Clips&state=keep-jumped"), box = page.getByRole("dialog", { name: "Where should these 8 bars go?" });
  await box.getByText("The song jumped while you played").waitFor();
  assert.equal(await page.locator(".notice").count(), 0, "nothing is kept yet");
  assert.equal(await box.getByRole("radio").count(), 0);
  await page.keyboard.type("4"); // a shorter length has a place, and the choice is back
  const four = page.getByRole("dialog", { name: "Where should these 4 bars go?" });
  await four.getByRole("radio", { name: "Where I heard them" }).waitFor();
  await four.getByText("Bars 19–22.").waitFor();
  assert.equal(await four.getByLabel("From bar").count(), 0);

  const { page: moss } = await open("view=Clips&state=keep-moss"), open8 = moss.getByRole("dialog", { name: "Change what was kept" }), refused = open8.getByRole("alert");
  await refused.getByText("Not changed. Moss has edited those bars since.").waitFor();
  await open8.getByRole("radio", { name: "From a bar" }).press("Enter");
  assert.equal(await refused.count(), 0);
  await open8.getByText("Bars 15–22 stay as Moss left them.").waitFor();
  await moss.evaluate(() => (window as unknown as { cutSound: (to: string) => void }).cutSound("stopped"));
  await open8.waitFor({ state: "detached" });
  assert.equal(await moss.getByRole("button", { name: /^Change: / }).count(), 0, "not while the sound is wrong");
  assert.deepEqual(faults, []);
});

test("the ramp box: Start and Enter ask, and the longest refusal is read in full in a small window", async () => {
  const { page, faults } = await open("view=Song&state=ramp-there"), box = page.locator(".ramp-box"), to = box.getByLabel("to", { exact: true });
  await box.getByText("Energy is already at 90 %.").waitFor();
  await to.fill("140");
  assert.equal(await box.locator(".problem").count(), 0, "typing takes the refusal away");
  await to.press("Enter");
  await box.getByText("Use 0 to 100.").waitFor();
  await box.getByRole("combobox").selectOption("Dirt");
  assert.equal(await box.locator(".problem").count(), 0, "and so does choosing another macro");
  await to.fill("50");
  await box.getByLabel("over", { exact: true }).press("Enter");
  await page.getByRole("button", { name: "Cancel: Dirt to 50 %" }).waitFor();
  assert.equal(await to.inputValue(), "50", "what's typed stays");

  const { page: held } = await open("view=Song&state=ramp-held");
  await held.getByText("Ana has hold of Energy.").waitFor();
  await held.setViewportSize({ width: 1080, height: 600 });
  await held.locator(".ramp-box input").first().fill("80");
  await held.locator(".ramp-box input").first().press("Enter");
  await held.getByText("Ana has hold of Energy.").waitFor();
  await settled(held);
  const seen = await held.locator(".ramp-box .problem").evaluate((e) => {
    const r = e.getBoundingClientRect(), column = e.closest(".macros")!.getBoundingClientRect(), knobs = [...document.querySelectorAll(".macros [role=slider]")].map((k) => k.getBoundingClientRect());
    return { whole: r.top >= column.top && r.bottom <= column.bottom, clear: knobs.every((k) => k.bottom <= r.top || k.top >= r.bottom) };
  });
  assert.deepEqual(seen, { whole: true, clear: true });
  assert.deepEqual(faults, []);
});

test("a notice goes after ten seconds, but not while it has the keyboard, and never when something failed", async () => {
  const { page } = await gallery.own("view=Clips"), notice = page.getByText(/^Kept the last/), keep = page.getByRole("button", { name: "Keep what I’m hearing" });
  await page.clock.install();
  await keep.press("Enter");
  await notice.waitFor();
  await page.clock.runFor(9000);
  assert.equal(await notice.count(), 1);
  await page.getByRole("button", { name: "Undo", exact: true }).last().focus();
  await page.clock.runFor(30000);
  assert.equal(await notice.count(), 1, "while it has the keyboard");
  await keep.focus();
  await page.clock.runFor(11000);
  assert.equal(await notice.count(), 0);

  // Its clock has to be there before the page is, or a timer it starts at once isn't moved on.
  const { page: failed } = await gallery.own("view=Clips&said=failed", (page) => page.clock.install());
  const failure = failed.getByText("couldn’t be exported"), kept = failed.getByText(/^Kept the last/);
  await failure.waitFor();
  await failed.getByRole("button", { name: "Keep what I’m hearing" }).press("Enter");
  await kept.waitFor();
  assert.equal(await failure.count(), 1, "the next one doesn't take its place");
  await failed.clock.runFor(60000);
  assert.equal(await kept.count(), 0);
  assert.equal(await failure.count(), 1);
  await failed.getByRole("button", { name: "Close" }).press("Enter");
  assert.equal(await failure.count(), 0);
  type Says = { say: (m: object) => void; unsay: (id: string) => void };
  const say = (m: object) => failed.evaluate((m) => (window as unknown as Says).say(m), m), busy = failed.getByText("The Mac is very busy");
  await say({ id: "busy", stays: true, text: "The Mac is very busy: Pad takes the most" });
  await busy.waitFor();
  await say({ id: "other", text: "Something else" });
  await say({ id: "busy", stays: true, text: "The Mac is very busy: Choir takes the most" });
  await failed.getByText("Choir takes the most").waitFor(); // it says what's true now
  await failed.evaluate(() => (window as unknown as Says).unsay("busy"));
  await busy.waitFor({ state: "detached" }); // over, so it goes, also after another one came
  assert.equal(await failed.getByText("Something else").count(), 1);
});

test("pressing a notice that goes by itself takes it away, so the knob under it can be turned. One that stays doesn't go", async () => {
  for (const [said, left] of [["kept", 0], ["failed", 1]] as const) {
    const { page } = await open(`view=Sound&said=${said}`), notice = page.locator(".notice"), knob = page.getByRole("slider", { name: "Energy" }), value = () => knob.getAttribute("aria-valuetext");
    const b = (await knob.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2, was = await value();
    // Its words right over the knob.
    await page.evaluate(([x, y]) => {
      const place = document.querySelector<HTMLElement>(".notices")!, words = place.querySelector("span")!.getBoundingClientRect(), now = place.getBoundingClientRect();
      Object.assign(place.style, { left: `${now.left + x! - (words.left + words.width / 2)}px`, top: `${now.top + y! - (words.top + words.height / 2)}px`, bottom: "auto", translate: "none" });
    }, [x, y]);
    const turn = async () => { await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x, y - 30, { steps: 5 }); await page.mouse.up(); await settled(page); };
    await turn();
    assert.deepEqual([await notice.count(), await value()], [left, was], "the notice had that press");
    await turn();
    assert.deepEqual([await notice.count(), (await value()) !== was], [left, !left]);
    if (left) { await notice.getByRole("button", { name: "Close" }).click(); assert.equal(await notice.count(), 0); }
  }
});

test("the press that takes a notice away does nothing else: not to a button under it, nor to the keyboard's place", async () => {
  const { page } = await open("view=Sound&said=kept"), notice = page.locator(".notice"), under = page.locator(".source").nth(2), knob = page.getByRole("slider", { name: "Energy" });
  const pressed = () => under.getAttribute("aria-pressed"), held = () => knob.evaluate((e) => e === document.activeElement), was = await pressed();
  const b = (await under.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.evaluate(([x, y]) => {
    const place = document.querySelector<HTMLElement>(".notices")!, words = place.querySelector("span")!.getBoundingClientRect(), now = place.getBoundingClientRect();
    Object.assign(place.style, { left: `${now.left + x! - (words.left + words.width / 2)}px`, top: `${now.top + y! - (words.top + words.height / 2)}px`, bottom: "auto", translate: "none" });
  }, [x, y]);
  await knob.focus();
  await page.mouse.click(x, y);
  await settled(page);
  assert.deepEqual([await notice.count(), await pressed(), await held()], [0, was, true]);
  // The next press is the button's again.
  await page.mouse.click(x, y);
  await settled(page);
  assert.notEqual(await pressed(), was);
});

test("Escape takes away a notice that goes by itself, but only when nothing else uses it", async () => {
  const notice = (page: Page) => page.locator(".notice"), gone = async (page: Page, what: string) => {
    await settled(page);
    assert.equal(await notice(page).count(), 1, `${what} uses it first`);
    await page.keyboard.press("Escape");
    await settled(page);
    assert.equal(await notice(page).count(), 0, `and then the notice goes, after ${what}`);
  };
  { const { page } = await open("view=Sound&said=kept"), box = page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter/ });
    await box.press("ControlOrMeta+Enter");
    await page.getByRole("menu").waitFor();
    await page.keyboard.press("Escape");
    assert.equal(await page.getByRole("menu").count(), 0);
    await gone(page, "a menu"); }
  { const { page } = await open("view=Sound&said=kept"), panel = page.locator(".box-panel");
    await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Filter/ }).dblclick();
    await panel.waitFor();
    await page.keyboard.press("Escape");
    assert.equal(await panel.count(), 0);
    await gone(page, "a box's panel"); }
  { const { page } = await open("view=Sound&said=kept"), knob = page.getByRole("slider", { name: "Energy" }), value = () => knob.getAttribute("aria-valuetext"), was = await value(), b = (await knob.boundingBox())!;
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    await page.mouse.move(b.x + b.width / 2, b.y - 10, { steps: 3 });
    assert.notEqual(await value(), was);
    await page.keyboard.press("Escape");
    assert.equal(await value(), was);
    await page.mouse.up();
    await gone(page, "a drag");
    await page.evaluate(() => { const field = document.createElement("input"); document.body.append(field); field.focus(); (window as unknown as { say: (m: object) => void }).say({ id: "next", text: "Put the last word in" }); });
    await notice(page).waitFor();
    await page.keyboard.press("Escape");
    await page.evaluate(() => (document.activeElement as HTMLElement).blur());
    await gone(page, "a field"); }
  const { page } = await open("view=Sound&said=failed");
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await notice(page).count(), 1, "one that stays has its Close button");
});

test("a notice that takes another's place gives the keyboard back, and still goes by itself", async () => {
  const { page } = await gallery.own("view=Clips"), notice = page.getByText(/^(Kept|Put) the last/), keep = page.getByRole("button", { name: "Keep what I’m hearing" });
  await page.clock.install();
  await keep.press("Enter");
  await page.getByRole("button", { name: "Undo", exact: true }).last().focus();
  await page.evaluate(() => (window as unknown as { say: (m: object) => void }).say({ id: "next", text: "Put the last word in", actions: [] }));
  await page.getByText("Put the last word in").waitFor();
  await page.waitForFunction(() => document.activeElement?.textContent === "Keep what I’m hearing");
  await page.clock.runFor(11000);
  assert.equal(await notice.count(), 0);
  await page.locator(".view").click({ position: { x: 3, y: 3 } }); // on nothing
  await page.evaluate(() => (window as unknown as { say: (m: object) => void }).say({ id: "later", text: "Put the last word in", actions: [] }));
  await notice.waitFor();
  await page.clock.runFor(11000);
  assert.equal(await page.evaluate(() => document.activeElement === document.body), true, "a later one doesn't bring it back there");
});

test("the sound stops while Change is open, and comes back: the window is still there", async () => {
  const { page, faults } = await open("view=Clips"), cut = (to?: string) => page.evaluate((to) => (window as unknown as { cutSound: (to?: string) => void }).cutSound(to), to);
  await page.getByRole("button", { name: "Keep what I’m hearing" }).press("Enter");
  await page.getByRole("button", { name: "Change what was kept" }).press("Enter");
  await page.getByRole("dialog", { name: "Change what was kept" }).waitFor();
  await cut("stopped");
  await settled(page);
  await cut();
  await page.getByRole("button", { name: "Keep what I’m hearing" }).waitFor();
  assert.equal(await page.getByRole("dialog", { name: "Change what was kept" }).count(), 0);
  assert.deepEqual(faults, []);
});

test("a ramp that's under way ends at its bar", async () => {
  const { page } = await open("view=Clips&state=live");
  const off = await page.locator(".landing.lasts").first().evaluate((e) => {
    const road = e.closest(".road")!.getBoundingClientRect(), into = parseFloat(getComputedStyle(e).getPropertyValue("--into"));
    return e.getBoundingClientRect().right - (road.left + ((6 - into) / 8) * road.width);
  });
  assert.ok(Math.abs(off) < 5, `${off} px off`);
});

test("a clip: Option Enter, Option-click and its menu open it without launching", async () => {
  const { page } = await open("view=Clips"), clip = (name: string) => page.locator(".tile", { hasText: name }), waiting = page.locator(".tile", { hasText: "Next bar" }), shown = (name: string) => page.locator(".editor .bar", { hasText: name }).waitFor();
  await clip("Toms").press("Alt+Enter");
  await shown("Toms");
  await clip("Whole phrase").click({ modifiers: ["Alt"] });
  await shown("Whole phrase");
  await clip("Stabs").press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Open without launching" }).press("Enter");
  await shown("Stabs");
  assert.equal(await waiting.count(), 0);
  await clip("Stabs").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Launch", exact: true }).click();
  await waiting.waitFor();
});

test("a macro: its menu starts filling in a ramp, and a held one can be given back", async () => {
  const { page } = await open("view=Song&state=live"), dirt = page.getByRole("slider", { name: "Dirt" });
  await dirt.press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Ramp…" }).press("Enter");
  await page.waitForFunction(() => document.activeElement?.matches(".ramp-box input"));
  assert.equal(await page.getByRole("combobox", { name: "What to ramp" }).inputValue(), "Dirt");
  await page.getByRole("button", { name: "Back to 35 %" }).press("Enter");
  assert.equal(await page.getByRole("slider", { name: "Energy" }).getAttribute("aria-valuetext"), "35 %");
});

test("a macro can be renamed from its menu or by Cmd R, and keeps the keyboard", async () => {
  const { page } = await gallery.open("view=Song");
  const macro = (name: string) => page.getByRole("slider", { name, exact: true }).first();
  await macro("Energy").focus();
  await page.keyboard.press("Meta+r");
  const field = page.getByRole("textbox", { name: /name/i });
  await field.fill("Heat");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.equal(await macro("Heat").evaluate((e) => e === document.activeElement), true);
  await page.keyboard.press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Rename" }).press("Enter");
  await field.fill("Cold");
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await macro("Heat").evaluate((e) => e === document.activeElement), true, "Escape leaves the name, and the keyboard is back");
  await page.close();
});

test("a list in use stays still while an agent changes it", async () => {
  const { page } = await open("view=Song"), list = page.getByRole("list", { name: "About to land" }), rows = () => list.getByRole("listitem").allInnerTexts();
  const change = () => page.evaluate(() => (window as unknown as Agent).agent((s) => ({ coming: [{ ...s.coming[0]!, id: "new" + s.coming.length, text: "Kick: half time", bar: 1 }, ...s.coming.slice(1)] })));
  await list.getByRole("button", { name: /^Cancel: Hats/ }).focus();
  await change();
  await page.getByRole("button", { name: "1 new in About to land. Show" }).waitFor();
  assert.match((await rows())[0]!, /No longer waiting/);
  assert.match(await place(page), /^Cancel: Hats/);
  await page.keyboard.press("Enter"); // cancelled by the person: also stays, and keeps the keyboard's place
  await page.waitForFunction(() => document.activeElement?.matches("li"));
  assert.match((await rows())[1]!, /No longer waiting/);
  await page.getByRole("button", { name: "Stop agents" }).focus();
  await page.waitForFunction(() => !document.body.innerText.includes("No longer waiting"));
  assert.match((await rows())[0]!, /half time/);
});

test("a list in use: what's gone keeps its words, and “new” hands the keyboard on", async () => {
  const { page } = await open("view=Song"), happened = page.getByRole("list", { name: "What’s happened" }), part = page.getByRole("list", { name: "About to land" });
  await happened.getByRole("listitem").first().focus();
  await page.evaluate(() => (window as unknown as Agent).agent((s) => ({ happened: s.happened.slice(1) })));
  await page.waitForFunction(() => /No longer listed/.test(document.body.innerText));
  assert.match(await happened.getByRole("listitem").first().innerText(), /launched row 1 at bar 18[^]*No longer listed/);

  await part.getByRole("button", { name: /^Cancel: Hats/ }).focus();
  await page.evaluate(() => (window as unknown as Agent).agent((s) => ({ coming: [{ ...s.coming[0]!, id: "new", text: "Kick: half time", bar: 1 }, ...s.coming] })));
  await page.getByRole("button", { name: "1 new in About to land. Show" }).press("Enter");
  await page.waitForFunction(() => document.activeElement?.matches("li") && document.activeElement.textContent!.includes("half time"));
});

test("stopping a track says when, and a stopped one can't be stopped again", async () => {
  const { page } = await open("view=Clips&state=live");
  await page.getByRole("button", { name: "Stop Kick" }).press("Enter");
  assert.equal(await page.getByRole("button", { name: "Stops next bar: Kick, asked for by You" }).innerText(), "Stops next bar");
  const done = page.getByRole("button", { name: "Stopped Voice" });
  await done.press("Enter");
  assert.equal(await done.getAttribute("aria-disabled"), "true");
});

test("several Notes boxes: Sound has each once, and the tab has what's inside them", async () => {
  const { page } = await open("view=Sound&state=boxes");
  const row = page.getByRole("group", { name: "Perc: sound" }), says = (at: Locator) => at.locator(".node > button").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")));
  assert.deepEqual(await says(row), ["Clap, 1 failed", "Tom, moved by a macro", "Shaker", "Room, moved by a macro"]);
  await row.getByRole("button", { name: "Tom" }).click();
  const patch = page.locator(".patch");
  assert.equal(await patch.getByRole("button", { name: "Tom" }).getAttribute("aria-pressed"), "true");
  assert.deepEqual(await says(patch), ["Clap", "Sampler, Sample missing", "Filter", "Envelope", "Tom", "Sampler", "Filter, Off", "Shaker", "Sampler", "Room", "Mixer"]);
  await settled(page);
  assert.equal(await patch.locator(".cable").count(), 7 + 1, "none from one Notes box into the next, and one from the envelope");
  await patch.getByRole("slider", { name: "Mix" }).press("ArrowUp");
  assert.equal(await patch.getByRole("slider", { name: "Mix" }).getAttribute("aria-valuetext") === "25 %", false);
});

test("a box chosen in Sound is in sight in the tab, and one chosen in the tab stays where it is", async () => {
  const { page } = await open("view=Sound&state=boxes"), row = page.getByRole("group", { name: "Perc: sound" }), patch = page.locator(".patch"), scrolled = () => patch.evaluate((e) => e.scrollLeft);
  const inSight = (name: string) => patch.getByRole("button", { name, exact: true }).evaluate((e) => { const box = e.closest("[data-part]")!.getBoundingClientRect(), lane = e.closest(".patch")!.getBoundingClientRect(); return box.left >= lane.left && box.right <= lane.right; });
  await page.setViewportSize({ width: 1200, height: 900 });
  await row.getByRole("button", { name: "Clap" }).click();
  assert.deepEqual([await scrolled(), await inSight("Clap"), await inSight("Room")], [0, true, false]);
  await row.getByRole("button", { name: "Room" }).click();
  assert.equal(await inSight("Room"), true);
  // Half out of sight, a click on it in the tab leaves it there. Choosing it in Sound again brings it back.
  await patch.evaluate((e) => { e.scrollLeft -= 60; });
  const at = await scrolled(), edge = await patch.getByRole("button", { name: "Room", exact: true }).boundingBox();
  await page.mouse.click(edge!.x + 8, edge!.y + 8);
  assert.deepEqual([await patch.getByRole("button", { name: "Room", exact: true }).getAttribute("aria-pressed"), await scrolled(), await inSight("Room")], ["true", at, false]);
  await row.getByRole("button", { name: "Room" }).click();
  assert.equal(await inSight("Room"), true);
  await row.getByRole("button", { name: "Clap" }).click();
  assert.equal(await inSight("Clap"), true);
});

test("a Notes box chosen in Sound brings what's inside it into sight too, or starts at the left when it doesn't fit", async () => {
  const { page } = await open("view=Sound&pretend=boxes"), row = page.getByRole("group", { name: "Drums: sound" }), patch = page.locator(".patch");
  /** Where a box and the last one inside it are, from the tab's left edge, and how wide the tab is. */
  const places = (name: string, inside: number) => patch.evaluate((e, [name, inside]) => {
    const all = [...e.querySelectorAll('[data-part="chain"]')], at = all.findIndex((x) => x.querySelector("button")!.getAttribute("aria-label") === name), from = e.getBoundingClientRect().left;
    return { left: Math.round(all[at]!.getBoundingClientRect().left - from), right: Math.round(all[at + inside]!.getBoundingClientRect().right - from), wide: e.clientWidth };
  }, [name, inside] as const);
  await page.setViewportSize({ width: 1080, height: 900 });
  await row.getByRole("button", { name: /^Kick/ }).click();
  assert.ok((await places("Clap", 2)).right > (await places("Clap", 2)).wide, "what's in Clap starts out of sight");
  await row.getByRole("button", { name: /^Clap/ }).click();
  const clap = await places("Clap", 2);
  assert.ok(clap.left >= 20 && clap.right <= clap.wide, JSON.stringify(clap));
  await row.getByRole("button", { name: /^Kick/ }).click();
  await patch.evaluate((e) => { e.style.width = "300px"; });
  await row.getByRole("button", { name: /^Hats/ }).click();
  const hats = await places("Hats", 2);
  assert.ok(hats.right > hats.wide, "too wide to fit");
  assert.equal(hats.left, 20);
});

test("in a narrow window, cables to boxes out of sight are cut off with their row", async () => {
  const { page } = await open("view=Sound&pretend=unjoined");
  await page.setViewportSize({ width: 1080, height: 900 });
  await settled(page);
  const sound = page.locator(".sound"), side = page.locator(".side"), box = page.getByRole("group", { name: "Chord: sound" }).getByRole("button", { name: /^Duck/ });
  const edge = await sound.evaluate((e) => e.getBoundingClientRect().right), ends = () => page.locator(".sound .cable").evaluateAll((all) => Math.max(...all.map((e) => e.getBoundingClientRect().right)));
  assert.ok((await box.boundingBox())!.x > edge && (await ends()) > edge, "one goes on past the edge");
  // A long row's thick cable goes from its name on to its level, which is as wide as the others.
  const joined = () => page.locator(".sound-row").evaluateAll((all) => all.map((e) => { const at = (what: string) => e.querySelector(what)!.getBoundingClientRect(); return { long: e.scrollWidth > e.closest(".sound")!.clientWidth, name: at(".wire").left < at(".source").right, level: at(".wire").right > at(".out").left && at(".wire").right < at(".out").right, after: at(".row-nodes").right <= at(".out").left, wide: at(".out").width }; }));
  const rows = await joined();
  assert.ok(rows.some((r) => r.long) && rows.some((r) => !r.long) && rows.every((r) => r.name && r.level && r.after && r.wide === 128), JSON.stringify(rows));
  // Scrolled halfway and all the way, with the tracks' names out of sight, they're as high as before. One to a box past the left edge isn't there.
  const heights = () => page.locator(".sound .cable.control").evaluateAll((all) => all.map((e) => { const p = e as SVGPathElement; return Math.round(p.getPointAtLength(p.getTotalLength() - 25).y); })), high = await heights(), left = await sound.evaluate((e) => e.getBoundingClientRect().left);
  for (const part of [0.5, 1]) {
    await sound.evaluate((e, part) => { e.scrollLeft = (e.scrollWidth - e.clientWidth) * part; }, part);
    await settled(page);
    const seen = await page.locator(".sound [data-node]:has(.moved)").evaluateAll((all, left) => all.filter((e) => { const r = e.getBoundingClientRect(); return r.left + r.width / 2 > left; }).length, left);
    assert.equal(await page.locator(".sound .cable.control").count(), seen);
    assert.ok(high.length > seen - 1 && (await heights()).every((y) => high.includes(y)), `${await heights()} and not ${high}`);
  }
  const listens = page.locator(".sound .cable.trigger"), longer = await page.addStyleTag({ content: '[aria-label="Bass: sound"] { padding-right: 1500px; }' });
  // With a quarter of a box still in sight, its middle is past the edge: no cable comes down there, over the macros.
  const ways = () => page.locator(".sound .cable").evaluateAll((all) => all.map((e) => { const p = e as SVGPathElement, end = p.getPointAtLength(p.getTotalLength()); return [e.classList.contains("trigger"), end.x] as const; }));
  const bass = page.getByRole("group", { name: "Bass: sound" }), chord = page.getByRole("group", { name: "Chord: sound" });
  for (const [box, trigger] of [[bass.locator("[data-node]:has(.moved)").first(), false], [chord.locator("[data-node]").last(), true]] as const) {
    await sound.evaluate((e) => { e.scrollLeft = 0; });
    await settled(page);
    const b = (await box.boundingBox())!, before = (await ways()).filter(([t]) => t === trigger).length;
    const over = trigger ? b.width - 6 : b.width * 0.75; // the last ends 12 px from the box's right
    await sound.evaluate((e, by) => { e.scrollLeft += by; }, b.x + over - left);
    await settled(page);
    const now = (await box.boundingBox())!;
    assert.ok(Math.abs(now.x + over - left) < 2, "it went that far");
    const after = await ways();
    assert.ok(after.every(([, x]) => x >= left), `${JSON.stringify(after)}, and the edge is at ${left}`);
    assert.ok(after.filter(([t]) => t === trigger).length < before, "that one is gone");
  }
  // Kick's cable goes down beside its level and again at the box that listens. With either end past the edge it's gone, though the other is in sight.
  const level = page.locator(".sound-row", { has: page.getByRole("group", { name: "Kick: sound" }) }).locator(".out"), duck = chord.locator("[data-node]").last();
  const kicksEnds = async () => { const from = (await level.boundingBox())!, to = (await duck.boundingBox())!; return { from: from.x - 14 - left, to: to.x + to.width - 12 - left }; }; // how far each is inside the edge
  for (const past of ["from", "to"] as const) {
    const kicks = await page.addStyleTag({ content: past === "to" ? '[aria-label="Kick: sound"] { padding-right: 1200px; }' : "/* as it is */" });
    await sound.evaluate((e) => { e.scrollLeft = 0; });
    await settled(page);
    assert.equal(await listens.count(), 1);
    const by = (await kicksEnds())[past] + 10;
    await sound.evaluate((e, by) => { e.scrollLeft += by; }, by);
    await settled(page);
    const { from, to } = await kicksEnds();
    assert.ok(past === "from" ? from < 0 && to > 0 : to < 0 && from > 0, `only one end is past the edge: ${from}, ${to}`);
    assert.equal(await listens.count(), 0, `none when the end it goes ${past} is past the edge`);
    await kicks.evaluate((e) => (e as Element).remove());
  }
  // Further on, Kick's level goes out of sight on the left, and so does the cable that goes down beside it.
  await sound.evaluate((e) => { e.scrollLeft = 0; });
  await settled(page);
  assert.equal(await listens.count(), 1);
  await sound.evaluate((e) => { e.scrollLeft = e.scrollWidth; });
  await settled(page);
  assert.equal(await listens.count(), 0);
  await longer.evaluate((e) => (e as Element).remove());
  await sound.evaluate((e) => { e.scrollLeft = 0; });
  await settled(page);
  const looks = async () => (await side.screenshot()).toString("base64"), now = await looks();
  await page.addStyleTag({ content: ".sound .cables { visibility: hidden; }" });
  assert.ok(now === (await looks()), "none of it shows over the panel beside it");
});

test("a box in a track's sound: its menu, its keys, and its panel", async () => {
  const { page } = await open("view=Sound");
  const boxes = page.getByRole("group", { name: "Bass: sound" }), box = (name: string) => boxes.getByRole("button", { name: new RegExp(`^${name}`) }), names = () => boxes.locator(".node > button b").allInnerTexts();
  const held = (at: Locator) => at.evaluate((e) => e === document.activeElement);
  await box("Filter").click();
  assert.equal(await box("Filter").getAttribute("aria-pressed"), "true");
  assert.equal(await page.locator(".patch").getByRole("button", { name: "Filter" }).getAttribute("aria-pressed"), "true", "the patch shows which one");

  await box("Filter").press("Enter");
  const panel = page.getByRole("group", { name: "Filter", exact: true });
  await panel.getByRole("slider", { name: "Cutoff" }).press("ArrowUp");
  await page.keyboard.press("Escape");
  assert.equal(await panel.count(), 0);
  await settled(page);
  assert.ok(await held(page.locator(".patch").getByRole("button", { name: "Filter" })), "the keyboard is on the box it was opened from");

  await box("Filter").press("0");
  assert.match((await box("Filter").getAttribute("aria-label"))!, /Off/);
  await box("Filter").press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Rename" }).press("Enter");
  await page.getByRole("textbox", { name: "Name of Filter" }).fill("Wah");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.ok(await held(box("Wah")), "and stays after renaming");
  const before = await names();
  await box("Wah").press("Delete");
  assert.deepEqual(await names(), before.filter((n) => n !== "Wah"));
  await settled(page);
  assert.ok(await page.evaluate(() => !!document.activeElement?.closest(".row-nodes")), "and after removing one");
  await page.getByRole("button", { name: "Undo", exact: true }).last().click();
  assert.deepEqual(await names(), before);
});

test("a track's strip: pan turns, a moved level says by what, Master has a level, and “Listens to” shows the trigger", async () => {
  const { page, faults } = await open("view=Clips&state=live");
  const pan = page.getByRole("slider", { name: "Bass pan" }), master = page.getByRole("slider", { name: "Master level" }), says = async (at: Locator) => (await at.getAttribute("aria-valuetext"))!;
  assert.equal(await says(page.getByRole("slider", { name: "Bass level" })), "−4.8 dB, moved by Energy");
  assert.equal(await says(pan), "Centre, moved by Space");
  assert.equal(await says(master), "0.0 dB, moved by Energy");
  assert.match(await page.locator(".strip").nth(1).innerText(), /Automated/);
  assert.match(await page.locator(".strip").nth(2).innerText(), /Moved: 3 things/);
  await master.press("ArrowDown");
  await pan.press("ArrowLeft");
  await settled(page);
  assert.notEqual(await says(master), "0.0 dB, moved by Energy");
  assert.match(await says(pan), /% left/);
  await page.getByRole("button", { name: "Bass: Listens to Kick. Show where" }).click();
  await page.locator('[data-part="trigger"] button:focus').waitFor();
  assert.equal(await page.getByRole("tab", { name: "Sound", selected: true }).count(), 1);
  assert.deepEqual(faults, []);
});

test("Song’s launch buttons: with twelve clips the playing one has a button, and “…” reaches them all by keyboard", async () => {
  const { page, faults } = await open("view=Song&state=clips12"), bass = page.getByRole("group", { name: "Bass clips" });
  const buttons = () => bass.getByRole("button").allInnerTexts();
  assert.deepEqual(await buttons(), ["1", "9", "…"]);
  assert.deepEqual(await page.getByRole("group", { name: "Lead clips" }).getByRole("button").allInnerTexts(), ["1", "5"], "also past empty slots");
  await bass.getByRole("button", { name: "Launch Answer" }).focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  const items = page.getByRole("menu", { name: "Bass clips" }).locator("button");
  assert.equal(await items.count(), 13);
  assert.match(await page.getByRole("menuitemcheckbox", { checked: true }).innerText(), /9\s+Late night/);
  assert.match(await items.last().innerText(), /Stop Bass/);
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.deepEqual(await buttons(), ["5", "9", "…"], "the one that waits has a button too");
  assert.deepEqual(faults, []);
});

test("“Back to the song” names the tracks that go back, and a moved knob doesn’t bring it up", async () => {
  const back = async (state: string) => (await open(`view=Song&state=${state}`)).page.getByRole("button", { name: "Back to the song", exact: true });
  assert.equal(await (await back("waiting")).getAttribute("title"), "Perc");
  assert.equal(await (await back("away")).getAttribute("title"), "Kick, Hats, Perc and 4 more");
  assert.equal(await (await back("knobs")).count(), 0, "knobs held and ramping, and no track launched");
});

test("the next 8 bars: yours get their places first, the arrows go left to right, and paused says why", async () => {
  const road = async (ask: string) => {
    const { page } = await open(`view=Song&state=${ask}`), group = page.getByRole("group", { name: "The next 8 bars" });
    return { page, labels: () => group.getByRole("button").allInnerTexts() };
  };
  const twenty = await (await road("twenty")).labels();
  assert.deepEqual(twenty, ["Stop Lead", "Launch row 2"]);
  const crowd = await road("crowd"), shown = await crowd.labels();
  assert.equal(shown.length, 2);
  assert.match(shown[1]!, /Launch “Rolling”/, "after the agent’s, which starts a bar earlier");
  const paused = (await road("waiting&paused")).page;
  await paused.getByText("Paused. These land once you press Play.").waitFor();
  const row = (name: string) => paused.getByRole("list", { name: "About to land" }).getByRole("listitem").filter({ hasText: name });
  assert.match(await row("Launch row 2").innerText(), /on Play/);
  assert.match(await row("Start Hat variations").innerText(), /in 4 bars/);
  assert.match(await row("Perc: add a rain loop").innerText(), /when loaded[\s\S]*Waits for rain\.wav to load/);
  await row("Space to 90 %").getByRole("button", { name: "Stop: Space to 90 %" }).waitFor();
});

test("a refused Cancel: “Show it” takes the keyboard to the change that’s in the way", async () => {
  const { page } = await open("view=Song&state=refused");
  const focus = async () => { await settled(page); return (await focused(page)).id; };
  await page.getByRole("button", { name: "Show it: Echo on Drive, by Pico" }).press("Enter");
  assert.equal(await focus(), "change-n0");
  await page.getByText("and 4 more").waitFor();
  await page.getByRole("button", { name: "Show it: More room, by Pico" }).press("Enter");
  assert.equal(await focus(), "change-n3");
});
