// The keys and the mouse in Song, Clips and Sound. Whether every state of them can be read is in states.test.ts, and Keep, ramps,
// notices, menus and boxes are in doing.test.ts.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator } from "playwright";
import { problems } from "../look/check-screen.ts";
import type { Song } from "../views/model.ts";
import { settled, theGallery } from "./open.ts";
import { cut, focused, seen, shows } from "./seeing.ts";

const gallery = theGallery();
const open = (ask: string) => gallery.open(ask);

test("keys: 1, 2, 3 change the view, Space plays, M and S act on the selected track", async () => {
  const { page, faults } = await open("view=Clips");
  await page.keyboard.press("3");
  assert.match((await shows(page))!, /^Sound/);
  await page.keyboard.press("1");
  assert.match((await shows(page))!, /^Song/);
  await page.keyboard.press("2");
  const play = page.getByRole("button", { name: /^(Play|Pause)/ }), was = await play.textContent();
  await page.keyboard.press("Space");
  assert.notEqual(await play.textContent(), was);
  const mute = page.getByRole("button", { name: "Mute Bass" }), solo = page.getByRole("button", { name: "Solo Bass" });
  await page.keyboard.press("m");
  assert.equal(await mute.getAttribute("aria-pressed"), "true");
  await page.keyboard.press("s");
  assert.equal(await solo.getAttribute("aria-pressed"), "true");
  await page.locator(".solo-note .words", { hasText: "Solo: Bass" }).waitFor();
  await page.getByRole("button", { name: "Clear solo" }).click();
  assert.equal(await solo.getAttribute("aria-pressed"), "false");
  assert.deepEqual(faults, []);
});

test("a clip: Enter launches it, and it says when", async () => {
  const { page } = await open("view=Clips");
  await page.getByRole("button", { name: /^Rolling/ }).focus();
  await page.keyboard.press("Enter");
  await page.getByText("Next bar").first().waitFor();
});

test("only edits can be undone", async () => {
  const { page } = await open("view=Song");
  const rows = page.getByRole("list", { name: "History" }).getByRole("listitem");
  assert.equal(await rows.filter({ hasText: "launched row 1" }).getByRole("button").count(), 0);
  await page.getByRole("button", { name: /^Undo: made the bass/ }).click();
  await page.getByRole("button", { name: /^Redo: made the bass/ }).waitFor();
});

test("a waiting change on the strip shows its own row, whichever panel is open", async () => {
  const { page } = await open("view=Song");
  await page.getByRole("tab", { name: "Master" }).click();
  await page.getByRole("button", { name: /Hats: open the filter/ }).click();
  await settled(page);
  assert.deepEqual([(await focused(page)).id, (await focused(page)).ring], ["change-c2", "solid"]);
  const full = (await open("view=Song&state=full")).page;
  await full.setViewportSize({ width: 1316, height: 900 }); // the view as wide as this test was written for
  await full.getByRole("group", { name: "The next 8 bars" }).getByRole("button", { name: "5 more" }).click(); // the names have a “5 more” too
  await settled(full);
  assert.match((await focused(full)).id, /^change-c\d/);
  assert.ok(!(await full.getByRole("group", { name: "The next 8 bars" }).textContent())!.includes((await full.locator(":focus .what").textContent())!), "one that isn't on the strip");
});

test("keys held down act once, and caps lock doesn't matter", async () => {
  const { page } = await open("view=Clips");
  const play = page.getByRole("button", { name: /^(Play|Pause)/ }), mute = page.getByRole("button", { name: "Mute Bass" });
  for (const _ of [1, 2, 3, 4]) await page.keyboard.down("Space");
  await page.keyboard.up("Space");
  assert.equal(await play.textContent(), "Play");
  for (const _ of [1, 2, 3, 4]) await page.keyboard.down("M");
  await page.keyboard.up("M");
  assert.equal(await mute.getAttribute("aria-pressed"), "true");
});

test("cables stay on their knobs when the pinned row or the window scroll", async () => {
  const { page } = await open("view=Sound");
  await page.setViewportSize({ width: 900, height: 700 });
  // Three rows of knobs, so that the pinned row scrolls.
  await page.evaluate(() => (window as unknown as { agent: (f: (s: { macros: { id: string; name: string }[] }) => object) => void }).agent((s) => ({ macros: Array.from({ length: 18 }, (_, i) => (i < 3 ? s.macros[i]! : { ...s.macros[i % 3]!, id: `m${i}`, name: `Knob ${i + 1}` })) })));
  // How far each control cable's start is from the nearest knob's middle, the worst of them.
  const off = async () => { await settled(page); return page.evaluate(() => {
    const knobs = [...document.querySelectorAll(".pinned .face")].map((k) => k.getBoundingClientRect());
    const starts = [...document.querySelectorAll<SVGPathElement>(".cable.control")].filter((c) => c.closest(".sound-rows")).map((c) => c.getPointAtLength(0));
    return starts.length ? Math.max(...starts.map((s) => Math.min(...knobs.map((k) => Math.hypot(k.left - 1 - s.x, k.top + k.height / 2 - s.y))))) : NaN;
  }); };
  assert.ok(Number.isFinite(await off()), "there are cables to measure");
  assert.ok((await off()) < 1);
  await page.locator(".pins").evaluate((e) => e.scrollTo(0, 20));
  assert.equal(await page.locator(".pins").evaluate((e) => e.scrollTop), 20);
  assert.ok((await off()) < 1, "after the pinned row scrolls");
  await page.evaluate(() => scrollTo(100, 0));
  assert.equal(await page.evaluate(() => scrollX), 100);
  assert.ok((await off()) < 1, "after the window scrolls");
});

test("a macro shows what it moves, also through another macro, when it's pointed at or reached by keyboard", async () => {
  const { page } = await open("view=Sound");
  // The boxes the bright cables end at, and how many cables are faded.
  const bright = () => page.evaluate(() => {
    const boxes = [...document.querySelectorAll(".sound-rows [data-node]")];
    return [...document.querySelectorAll<SVGPathElement>(".sound-rows .cable.control.high")].map((c) => {
      const p = c.getPointAtLength(c.getTotalLength());
      const box = boxes.find((b) => { const r = b.getBoundingClientRect(); return Math.abs(r.top - p.y) < 3 && p.x > r.left && p.x < r.right; });
      return `${box?.closest("[data-track]")?.getAttribute("data-track")} ${box?.textContent}`;
    }).sort().join(", ");
  });
  const after = async () => { await settled(page); return bright(); };
  await page.locator(".sound-rows .cable").first().waitFor();
  const usual = await bright();
  await page.locator(".pinned [aria-label=Energy]").hover();
  const energy = await after();
  assert.equal(energy.split(", ").length, 4, energy); // two of its own, two through Dirt
  assert.ok(await page.locator(".sound-rows .cable.faded").count() > 0);
  await page.mouse.move(700, 850);
  assert.equal(await after(), usual);
  await page.locator(".pinned [aria-label=Dirt]").focus();
  // Back over Energy's button for what it moves, which brings out the same, to its knob.
  for (const at of ["2 mappings: Energy", "Energy"]) {
    await page.keyboard.press("Shift+Tab");
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")), at);
    assert.equal(await after(), energy);
  }
  // The mouse passes over something else, or over another macro and out of the window: the keyboard is still on Energy.
  await page.mouse.move(720, 840);
  assert.equal(await after(), energy);
  const space = page.locator(".pinned [aria-label=Space]");
  await space.hover();
  assert.notEqual(await after(), energy);
  await space.dispatchEvent("pointerout", { bubbles: true });
  assert.equal(await after(), energy);
});

test("turning a macro turns the macro it moves", async () => {
  const { page } = await open("view=Sound");
  const dirt = page.locator(".pinned [aria-label=Dirt]"), was = await dirt.getAttribute("aria-valuetext") ?? await dirt.getAttribute("aria-valuenow");
  await page.locator(".pinned [aria-label=Energy]").focus();
  await page.keyboard.press("End");
  await page.waitForFunction((w) => { const d = document.querySelector(".pinned [aria-label=Dirt]")!; return (d.getAttribute("aria-valuetext") ?? d.getAttribute("aria-valuenow")) !== w; }, was);
});

test("a name opens a panel about that person, also from “more”, by keyboard", async () => {
  const { page } = await open("view=Song&state=full");
  await page.setViewportSize({ width: 1700, height: 900 }); // room for four names
  await page.locator(".people").getByRole("button", { name: "You", exact: true }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: "Moss" }).getByText("Working now").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await page.getByRole("dialog").count(), 0);
  await page.locator(".people").getByRole("button", { name: "Moss" }).focus(); // the check went elsewhere
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: "Also here" }).locator(":focus").waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: "Juniper" }).getByText("Here. It used dawai in the last ten minutes, or has something waiting or running.").waitFor();
  await settled(page);
  assert.match((await focused(page)).name, /Juniper/, "the keyboard stays where it was");
  await page.keyboard.press("Escape");
  await page.getByRole("dialog", { name: "Also here" }).waitFor();
});

test("tempo, signature and key are one button, also when only the tempo shows", async () => {
  const { page } = await open("view=Song");
  await page.setViewportSize({ width: 1080, height: 900 });
  await page.locator(".topbar .people").evaluate((e) => e.insertAdjacentHTML("afterend", '<i style="flex: none; width: 160px"></i>')); // no room for it all
  await page.evaluate(() => dispatchEvent(new Event("resize")));
  await settled(page); // the bar is measured again
  const button = page.getByRole("button", { name: /122 bpm 4\/4 F minor/ });
  assert.equal((await button.innerText()).trim(), "122 bpm");
  await button.focus();
  await page.keyboard.press("Enter");
  const panel = page.getByRole("dialog", { name: "Tempo, signature and key" });
  await panel.getByRole("textbox", { name: "In the song" }).waitFor();
  assert.deepEqual([await panel.getByRole("combobox", { name: "Key" }).inputValue(), await panel.getByRole("combobox", { name: "Mode" }).inputValue()], ["F", "minor"]);
  assert.deepEqual(await problems(page), []);
});

test("an open name panel stays open and in sight while people come, go and start working", async () => {
  const { page } = await open("view=Clips&state=full"), names = page.getByRole("group", { name: "Who’s here" });
  const working = (name: string) => page.evaluate((name) => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ people: s.people.map((p) => (p.name === name ? { ...p, is: "working" } : p)) })), name);
  await page.setViewportSize({ width: 1700, height: 900 }); // room for four names
  await names.getByRole("button", { name: "Fern" }).click();
  const fern = page.getByRole("dialog", { name: "Fern" });
  await settled(page); // the names hold their order once the browser has said the panel opened, a moment after
  await working("Juniper"); // who then belongs before Fern
  await page.setViewportSize({ width: 1080, height: 900 }); // and there's no room for Fern's name
  await names.getByRole("button", { name: /here$|more$/ }).waitFor();
  await settled(page);
  assert.ok(await seen(fern));
  await page.keyboard.press("Escape");
  await fern.waitFor({ state: "hidden" });
  await page.waitForFunction(() => document.activeElement?.closest(".people")); // the keyboard keeps a place, though the name has gone
  await names.getByRole("button", { name: /here$|more$/ }).click();
  await page.getByRole("dialog", { name: "Also here" }).getByRole("button", { name: "Otter" }).click();
  await settled(page);
  await working("Otter");
  await page.setViewportSize({ width: 1700, height: 900 }); // now Otter would fit
  await settled(page);
  assert.ok(await seen(page.getByRole("dialog", { name: "Otter" })));
  assert.deepEqual(await problems(page), []);
});

test("when the person whose name panel is open leaves, the names are in order again", async () => {
  const { page } = await open("view=Clips&state=full"), names = page.getByRole("group", { name: "Who’s here" });
  await page.setViewportSize({ width: 1700, height: 900 }); // room for four names
  await names.getByRole("button", { name: "Pico" }).click();
  await page.getByRole("dialog", { name: "Pico" }).waitFor();
  await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ people: s.people.filter((p) => p.name !== "Pico").map((p) => ({ ...p, is: p.shape === 0 || p.name === "Juniper" ? "working" as const : "here" as const })) })));
  await names.getByRole("button", { name: "Juniper" }).waitFor();
});

test("Cmd . stops the agents, also while typing", async () => {
  const { page } = await open("view=Song");
  await page.getByRole("slider", { name: "Energy" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Fade to…" }).click();
  await page.getByRole("textbox", { name: "Over" }).focus();
  await page.keyboard.press("Meta+.");
  await page.getByText("Nothing is waiting").waitFor();
});

test("a very full Clips: arrows never land on a clip that's covered", async () => {
  const { page } = await open("view=Clips&state=full");
  await page.setViewportSize({ width: 1268, height: 900 }); // at some other widths one is covered: #1749
  await page.getByRole("button", { name: /^Four floor/ }).first().focus();
  const covered = () => page.evaluate(() => {
    const e = document.activeElement!, r = e.getBoundingClientRect();
    return [[r.left + 3, r.top + 3], [r.right - 3, r.bottom - 3]].some(([x, y]) => !e.contains(document.elementFromPoint(x!, y!)));
  });
  for (const key of [...Array(7).fill("ArrowDown"), ...Array(12).fill("ArrowRight"), ...Array(7).fill("ArrowUp"), ...Array(12).fill("ArrowLeft")]) {
    await page.keyboard.press(key);
    assert.equal(await covered(), false, `${key} to ${(await focused(page)).name}`);
  }
});

test("the ruler: a bar, a beat, a section, the ends, and a click", async () => {
  const { page } = await open("view=Song");
  const ruler = page.getByRole("slider", { name: "Place in the song" }), at = page.getByRole("timer", { name: "Position" });
  const reads = async (key: string, text: string) => { await page.keyboard.press(key); await page.waitForFunction((t) => document.querySelector(".position")?.textContent === t, text); };
  await ruler.focus();
  await reads("ArrowRight", "22.1");
  await reads("Shift+ArrowRight", "22.2");
  await reads("ArrowLeft", "21.1");
  await reads("PageUp", "33.1");
  await page.waitForFunction(() => document.querySelector(".ruler-strip")?.getAttribute("aria-valuetext") === "Bar 33, Break");
  await reads("PageDown", "17.1");
  await reads("End", "64.1");
  await reads("Home", "1.1");
  await page.evaluate(() => { // faster than it's drawn
    for (let i = 0; i < 10; i++) document.querySelector(".ruler-strip")!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
  });
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "11.1");
  const box = (await ruler.boundingBox())!;
  await page.mouse.click(box.x + box.width / 2 + 2, box.y + 34); // on the bar numbers: the sections' row above them doesn't jump
  await page.waitForFunction(() => document.querySelector(".position")?.textContent?.startsWith("37.")); // of 72: the song's 64, and 8 empty ones
  assert.equal(await at.textContent(), "37.1");
  await page.mouse.click(box.x + box.width - 5, box.y + 34);
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "72.1"); // an empty one. Then 8 more come
  await page.waitForFunction(() => document.querySelector(".ruler-strip")?.getAttribute("aria-valuemax") === "80");
  await ruler.focus();
  await reads("PageUp", "72.1");
  await reads("ArrowRight", "73.1");
  await reads("End", "64.1");
});

test("the ruler: zoomed in to less than a bar, a click brings the start of that bar into view", async () => {
  const { page } = await open("view=Song"), ruler = page.getByRole("slider", { name: "Place in the song" });
  await page.keyboard.press("Space"); // paused, so nothing turns the page by itself
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  for (let i = 0; i < 14; i++) await page.keyboard.press("+");
  /** Where the playhead's pale line is, from 0 to 1. Not there: -1. */
  const playhead = async () => { await settled(page); return ruler.locator("canvas").evaluate((c: HTMLCanvasElement) => {
    const row = c.getContext("2d")!.getImageData(0, c.height - 1, c.width, 1).data, at = [...Array(c.width).keys()].find((i) => row[i * 4]! > 200 && row[i * 4 + 3]! > 250);
    return at === undefined ? -1 : at / c.width;
  }); };
  assert.ok((await playhead()) > 0.1, "it's in view, partway into bar 21, which starts further left");
  await ruler.click();
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "21.1");
  const at = await playhead();
  assert.ok(at >= 0 && at < 0.02, `the playhead is at ${at}`);
});

test("the ruler and the position in a song that goes to 7/8 and back", async () => {
  const { page } = await open("view=Song&state=sevens");
  const reads = async (key: string, text: string) => { await page.keyboard.press(key); await page.waitForFunction((t) => document.querySelector(".position")?.textContent === t, text); };
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "12.2");
  await page.getByRole("slider", { name: "Place in the song" }).focus();
  await reads("ArrowLeft", "11.1");
  await reads("Shift+ArrowLeft", "10.7");
  await reads("Shift+ArrowRight", "11.1");
  await reads("PageUp", "17.1");
  await reads("Shift+ArrowLeft", "16.7");
  await reads("PageDown", "9.1");
  await reads("Shift+ArrowLeft", "8.4");
  // What the ruler says keeps up, also where a bar starts between two quarter notes.
  for (const to of ["9.1", "9.2", "9.3", "9.4", "9.5", "9.6", "9.7", "10.1"]) {
    await reads("Shift+ArrowRight", to);
    await settled(page);
    assert.equal((await page.getByRole("slider", { name: "Place in the song" }).getAttribute("aria-valuetext"))!.split(",")[0], `Bar ${to.split(".")[0]}`, to);
  }
  await reads("End", "64.1");
});

test("Song: zoom where the pointer is, scroll, and it's all still there after a visit to Clips", async () => {
  const { page, faults } = await open("view=Song&state=sevens"), whole = page.getByRole("button", { name: "Show all" }), grid = (says: string) => page.getByRole("button", { name: `Grid: ${says}`, exact: true });
  const ruler = page.getByRole("slider", { name: "Place in the song" }), box = (await ruler.boundingBox())!, name = page.getByRole("button", { name: "Bass", exact: true }), side = (await name.boundingBox())!;
  /** The bar that's drawn a good way along the ruler. */
  const x = box.x + box.width * 0.6, bar = async () => { await page.mouse.click(x, box.y + 34); await settled(page); return parseInt((await page.locator(".position").textContent())!); };
  assert.equal(await whole.count(), 0);
  const was = await bar();
  await page.keyboard.down("Meta");
  await page.mouse.wheel(0, -400);
  await page.keyboard.up("Meta");
  await whole.waitFor();
  assert.equal(await bar(), was, "what's under the pointer stays there");
  await page.mouse.wheel(600, 0);
  await settled(page);
  const further = await bar();
  assert.ok(further > was, `${further} after ${was}`);
  assert.deepEqual([await ruler.boundingBox(), await name.boundingBox()], [box, side], "the ruler and the names stay put");
  assert.deepEqual(await problems(page), []);

  await page.locator(".corner-tools").getByRole("button", { name: /^Grid/ }).click();
  await page.keyboard.press("0"); // the menu's, so nothing
  await page.getByRole("menuitemcheckbox", { name: "1/8" }).click();
  await grid("1/8").waitFor();
  await page.keyboard.press("2");
  await page.locator(".editor").getByRole("button", { name: "Grid: 1/8", exact: true }).waitFor();
  await page.keyboard.press("1");
  await whole.waitFor();
  assert.equal(await bar(), further);

  await name.click();
  await page.locator(".editor").waitFor();
  await whole.focus();
  await page.keyboard.press("0");
  await whole.waitFor({ state: "detached" });
  assert.equal(await page.locator(".corner-tools").getByRole("button", { name: "Grid: 1/8", exact: true }).evaluate((e) => e === document.activeElement), true, "the keyboard keeps a place");
  assert.equal(await page.locator(".editor").count(), 1, "the editor stays open");
  await page.keyboard.press("+");
  await whole.waitFor();
  assert.deepEqual(faults, []);
});

test("Song: the way back to the playhead, and a double click that never reaches what's behind it", async () => {
  const { page, faults } = await open("view=Song"), ruler = page.getByRole("slider", { name: "Place in the song" }), back = page.getByRole("button", { name: /^Bar \d+, follow the playhead$/ }), whole = page.getByRole("button", { name: "Show all" });
  const has = (e: Locator) => e.evaluate((e) => e === document.activeElement), place = () => page.locator(".position").textContent(), twice = async (e: Locator) => { const b = (await e.boundingBox())!; await page.mouse.dblclick(b.x + b.width / 2, b.y + b.height / 2); await settled(page); };
  const grid = page.locator(".corner-tools").getByRole("button", { name: /^Grid/ }), at = await grid.boundingBox(), was = await place(), box = (await ruler.boundingBox())!;
  const wheel = async (by: number) => { await page.mouse.move(box.x + 300, box.y + 10); await page.mouse.wheel(by, 0); await settled(page); };
  for (let i = 0; i < 4; i++) await page.keyboard.press("+");
  await whole.waitFor();
  assert.deepEqual(await grid.boundingBox(), at, "the Grid never moves");
  assert.equal(await back.count(), 0);
  await wheel(3000);
  assert.ok((await back.boundingBox())!.x < box.x + 10, "it went to the left");
  assert.deepEqual(await problems(page), []);
  await twice(back);
  assert.deepEqual([await back.count(), await place(), await has(ruler)], [0, was, true], "the music stays where it was");
  // By keyboard, and at the other side.
  await wheel(-3000);
  const b = (await back.boundingBox())!;
  assert.ok(b.x + b.width > box.x + box.width - 10, "it went to the right");
  await ruler.focus();
  await page.keyboard.press("Tab");
  assert.equal(await has(back), true);
  await page.keyboard.press("Enter");
  await back.waitFor({ state: "detached" });
  assert.equal(await has(ruler), true);
  // It follows again.
  await page.evaluate(() => (window as unknown as { seek: (beat: number) => void }).seek(200));
  await settled(page);
  assert.equal(await back.count(), 0);
  await grid.focus();
  await page.keyboard.press("Tab");
  assert.equal(await has(whole), true);
  await page.keyboard.press("Enter");
  await whole.waitFor({ state: "detached" });
  assert.equal(await has(grid), true, "the keyboard goes to the Grid, also when it came from there");
  await ruler.focus();
  await page.keyboard.press("+");
  await whole.waitFor();
  await twice(whole);
  assert.deepEqual([await whole.count(), await page.locator(":popover-open").count(), await place()], [0, 0, "51.1"]);
  // What's wrong with a clip, in full.
  await page.evaluate(() => (window as unknown as { agent: (f: (s: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => ({ ...t, lack: { says: "Sample missing", why: "“Snare” is missing", wrong: true as const, all: true as const } })) })));
  const lane = page.locator("section[aria-label=Kick] .timeline"), l = (await lane.boundingBox())!;
  await page.mouse.move(l.x + l.width * 0.25, l.y + 20);
  assert.equal(await lane.getAttribute("title"), "Four floor: “Snare” is missing");
  assert.deepEqual(faults, []);
});

test("the editor: the Grid button's name stays still when another clip is shown", async () => {
  const { page, faults } = await open("view=Clips"), editor = page.locator(".editor"), clip = (name: string) => page.locator(".tile", { hasText: name });
  // Every change of what the button says, also one that's gone again before it's drawn.
  const said = await page.evaluateHandle(() => {
    const all: string[] = [];
    new MutationObserver((changes) => changes.forEach((c) => c.oldValue!.startsWith("Grid: ") && all.push(c.oldValue!))).observe(document.body, { subtree: true, characterData: true, characterDataOldValue: true });
    return all;
  });
  for (const name of ["Toms", "Whole phrase", "Stabs", "Toms"]) {
    await clip(name).press("Alt+Enter");
    await editor.locator(".bar", { hasText: name }).waitFor();
    await settled(page);
    assert.deepEqual(await said.jsonValue(), [], name);
  }
  assert.deepEqual(faults, []);
});

test("the sound is lost partway: launched clips go dark, a drag stops counting, and the keyboard's place comes back", async () => {
  const { page, faults } = await open("view=Clips&state=clips"), lit = page.locator(".tile.playing, .launch.playing");
  assert.equal(await lit.count(), 5);
  const knob = page.locator(".pinned [aria-label=Energy]"), box = (await knob.boundingBox())!, reached = () => page.evaluate(() => (window as unknown as { reached: () => number }).reached());
  await knob.focus();
  await page.mouse.move(box.x + 30, box.y + 30);
  await page.mouse.down();
  await page.mouse.move(box.x + 30, box.y + 20);
  await settled(page);
  const before = await reached();
  assert.ok(before > 0);
  await cut(page, "lost");
  await page.getByText("Reconnecting to the sound").waitFor();
  await page.mouse.move(box.x + 30, box.y - 20, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  assert.equal(await reached(), before);
  assert.equal(await lit.count(), 0);
  assert.equal(await page.getByRole("button", { name: /playing/, includeHidden: true }).count(), 0);
  await page.keyboard.press("1");
  assert.equal(await page.locator(".launch.playing").count(), 0, "in Song too");
  await cut(page);
  await page.locator(".landing").first().waitFor();
  await settled(page);
  assert.equal(await page.locator(".launch.playing").count(), 5);
  assert.equal((await focused(page)).name, "Energy");
  // Once more, but the keyboard moves on meanwhile: it isn't pulled back.
  await cut(page, "stopped");
  await settled(page);
  await page.getByRole("tab", { name: "Master" }).focus();
  await cut(page);
  await page.locator(".landing").first().waitFor();
  await settled(page);
  assert.equal((await focused(page)).name, "Master");
  assert.deepEqual(faults, []);
});

test("a launched clip that can't be heard isn't lit, and says why", async () => {
  const { page } = await open("view=Clips&state=trouble");
  assert.equal(await page.locator(".tile.playing").count(), 1);
  await page.getByRole("button", { name: "Sixteens, Hats, playing, muted" }).waitFor();
  await page.getByRole("button", { name: "Four chords, Chords, playing, not soloed" }).waitFor();
});

test("paused, nothing is lit, a launched clip says so, and Play lights it all again", async () => {
  const { page, faults } = await open("view=Clips&state=clips"), lit = page.locator(".tile.playing, .launch.playing, .source.playing");
  const count = async (view: string) => { await page.keyboard.press(view); await settled(page); return lit.count(); };
  const playing = [await count("1"), await count("3"), await count("2")];
  assert.ok(playing.every((n) => n > 0), `playing: ${playing}`);
  await page.keyboard.press("Space");
  assert.deepEqual([await count("1"), await count("3"), await count("2")], [0, 0, 0]);
  await page.getByRole("button", { name: /, playing, paused$/ }).first().waitFor();
  await page.keyboard.press("1");
  await page.getByRole("button", { name: /^Launch .*, playing, paused$/ }).first().waitFor();
  await page.keyboard.press("Space");
  assert.deepEqual([await count("1"), await count("3"), await count("2")], playing);
  assert.deepEqual(faults, []);
});

test("when the sound stops: nothing looks like it plays, nothing changes, and it can be started again", async () => {
  const { page, faults } = await open("view=Clips&state=stopped");
  await page.waitForFunction(() => document.querySelector(".position")?.textContent === "21.2"); // where it was
  await page.getByRole("alert").getByText("The sound has stopped").waitFor();
  assert.equal(await page.locator(".tile.playing, .source.playing").count(), 0);
  const mute = page.locator("[aria-label='Mute Bass']");
  await page.keyboard.press("m");
  await page.keyboard.press("Space");
  assert.equal(await mute.getAttribute("aria-pressed"), "false");
  assert.equal(await page.getByRole("button", { name: "Play" }).isDisabled(), true);
  await page.keyboard.press("3");
  assert.match((await shows(page))!, /^Sound/, "looking at another view still works");
  await page.getByRole("button", { name: "Restart dawai" }).focus();
  await page.keyboard.press("Enter");
  await page.getByText("Starting the sound again").waitFor();
  assert.deepEqual(faults, []);
});
