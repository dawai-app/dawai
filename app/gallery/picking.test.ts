// Picking what an LFO or a macro moves, which macro moves a knob, and where a device’s sound goes: the cable, what's outlined, what Tab reaches, and
// what the bar at the bottom says.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const bar = (page: Page) => page.locator(".about-bar.ask");
const says = (page: Page, text: string) => bar(page).locator("b", { hasText: text }).waitFor();
const links = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).length);
const patch = (page: Page) => page.locator(".graph-main .patch");
const slider = (page: Page, name: string) => patch(page).getByRole("slider", { name, exact: true }).first();
const cable = (page: Page) => page.locator("svg.pick-cable path").getAttribute("d");
/** Nothing moves the Saw's Tune yet. */
const fromEnergy = async (page: Page) => {
  await page.getByRole("button", { name: /^\d+ mappings?: Energy$/ }).click();
  await page.getByRole("button", { name: "+ Map to…" }).click();
  await bar(page).waitFor();
};

test("by mouse: a cable to the pointer, the rest dim, and the bar says what a click does", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  await fromEnergy(page);
  await says(page, "Map Energy: click a knob.");
  assert.equal(await bar(page).locator("p > span").textContent(), "⇧-click for several.");
  assert.ok(await page.locator("[data-can]").count(), "something is outlined");
  assert.ok(await page.locator(".topbar [data-dim]").count(), "the rest is dim");
  assert.equal(await page.locator(".macro [data-source]").count(), 1, "the source has a solid edge");
  const to = (await slider(page, "Tune").boundingBox())!;
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2);
  await says(page, "Energy → Tune on Saw");
  assert.match((await cable(page))!, /^M/);
  // The pointer goes, or the check couldn't tell the focus from it.
  await page.mouse.move(0, 0);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  // Shift connects and goes on, and the same knob then takes it off again.
  await fromEnergy(page);
  const before = await links(page);
  await slider(page, "Tune").click({ modifiers: ["Shift"] });
  await answered(page);
  assert.equal(await links(page), before + 1);
  await bar(page).getByRole("button", { name: "Done" }).waitFor();
  await slider(page, "Tune").hover();
  await says(page, "Disconnect Energy from Tune on Saw");
  await slider(page, "Tune").click();
  await answered(page);
  assert.equal(await links(page), before + 2);
  await bar(page).waitFor({ state: "detached" });
  assert.equal(await page.locator("[data-can], [data-dim], [data-source], [data-shut]").count(), 0, "nothing stays marked");
  assert.deepEqual(faults, []);
});

test("by keyboard: Tab and the arrows go only to what can be picked, and Return picks", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  await page.getByRole("button", { name: /^\d+ mappings?: Energy$/ }).press("Enter");
  await page.getByRole("button", { name: "+ Map to…" }).press("Enter");
  await bar(page).waitFor();
  const at = () => page.evaluate(() => { const e = document.activeElement!; return e.closest("[data-can]") ? "target" : e.closest(".track-name, .about-bar, .rack-fold, .back, .topbar [role=tablist]") ? "way" : e === document.body ? "page" : e.outerHTML.slice(0, 80); });
  await page.waitForFunction(() => !!document.activeElement?.closest("[data-can]"));
  for (let i = 0; i < 40; i++) { await page.keyboard.press("Tab"); assert.match(await at(), /^(target|way|page)$/); }
  await slider(page, "Tune").focus();
  for (let i = 0; i < 12; i++) { await page.keyboard.press(i < 8 ? "ArrowRight" : "ArrowLeft"); assert.equal(await at(), "target"); }
  await slider(page, "Tune").focus();
  await says(page, "Energy → Tune on Saw");
  const before = await links(page);
  await page.keyboard.press("Enter");
  await answered(page);
  assert.equal(await links(page), before + 1);
  await bar(page).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("“Map to macro…”: a macro or “+ Macro” is picked, and Pinned opens for it", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  const start = async (knob: string) => {
    await slider(page, knob).focus();
    await page.keyboard.press("Meta+Enter");
    await page.getByRole("menuitem", { name: "Map to macro…" }).press("Enter");
    // It has failed here with all the screen tests at once, and not when run again. A failed run keeps only its last lines, so what
    // this one saw goes in the error itself.
    try {
      await bar(page).waitFor();
    } catch (e) {
      const saw = await page.evaluate(() => JSON.stringify({
        on: document.activeElement?.outerHTML.slice(0, 200), pinned: !!document.querySelector(".pinned"),
        menus: [...document.querySelectorAll("[role=menu]")].map((m) => `${m.getAttribute("aria-label")}, open: ${m.matches(":popover-open")}`),
        seen: (window as unknown as { seen: string[] }).seen.slice(-50),
      })).catch((no) => `the page couldn't say: ${no}`);
      throw new Error(`Picking didn't start for ${knob}: ${(e as Error).message}\nIt saw: ${saw}`);
    }
  };
  // What's pressed, where the keyboard goes, and what comes and goes.
  await page.evaluate(() => {
    const seen: string[] = [], of = (e: EventTarget | null) => (e instanceof Element ? `${e.tagName}.${e.getAttribute("class")} ${e.getAttribute("aria-label") ?? e.textContent?.slice(0, 30)}` : "");
    const note = (what: string) => seen.push(`${Math.round(performance.now())} ${what}`);
    for (const is of ["keydown", "keyup", "click", "focusin", "focusout", "beforetoggle"]) addEventListener(is, (e) => note(`${is} ${(e as KeyboardEvent).key ?? (e as ToggleEvent).newState ?? ""} ${of(e.target)}`), true);
    new MutationObserver((all) => all.forEach((m) => [...m.addedNodes, ...m.removedNodes].forEach((n) => n instanceof Element && n.matches(".about-bar, [role=menu], .pinned") && note(`${[...m.addedNodes].includes(n) ? "came" : "went"} ${of(n)}`)))).observe(document.body, { childList: true, subtree: true });
    Object.assign(window, { seen });
  });
  await page.getByRole("button", { name: /^Pinned/ }).click();
  await page.locator(".pinned").waitFor({ state: "detached" });
  await start("Tune");
  await says(page, "Map Tune: click a macro.");
  assert.equal(await page.getByRole("menu").count(), 0, "no list");
  await page.waitForFunction(() => !!document.activeElement?.closest(".pinned .macro"));
  // To "+ Macro" and back, and the bar says what Return does.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowLeft");
  await says(page, "Energy → Tune on Saw");
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await page.locator(".pinned").waitFor({ state: "detached" });
  await page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Tune");
  // A new one: made, mapped, and its name is typed next.
  await start("Tune");
  await page.getByRole("button", { name: "Add a macro", exact: true }).hover();
  await says(page, "New macro → Tune on Saw");
  await page.mouse.move(0, 0);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });
  await start("Tune");
  await page.getByRole("button", { name: "Add a macro", exact: true }).click({ modifiers: ["Shift"] });
  await page.getByRole("textbox", { name: "Name of Macro 1" }).waitFor();
  await answered(page);
  assert.equal(await bar(page).count(), 0);
  // With no macros left, the bar says so.
  await page.keyboard.press("Enter");
  await answered(page);
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "node" && x.is === "macro" ? [{ remove: x.id as never }] : []))));
  await answered(page);
  await start("Tune");
  await says(page, "Map Tune: click + Macro.");
  await page.waitForFunction(() => !!document.activeElement?.closest(".add-macro"));
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("what stays put while others scroll under it isn't see-through while picking, and the selected track's mark stays", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  await page.setViewportSize({ width: 1080, height: 600 });
  await fromEnergy(page);
  const corner = page.locator(".clips .corner.stop[data-dim]");
  await corner.waitFor();
  assert.equal(await corner.evaluate((e) => getComputedStyle(e).filter), "none");
  assert.notEqual(await corner.locator("> *").first().evaluate((e) => getComputedStyle(e).filter), "none", "what's on it still steps back");
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: "Song" }).click();
  await fromEnergy(page);
  // The mark is placed by the row's head unless something in between holds it.
  const launches = page.locator(".song-track.selected .head .launches[data-dim]");
  await launches.waitFor({ state: "attached" });
  assert.equal(await launches.evaluate((e) => getComputedStyle(e).filter), "none");
  assert.deepEqual(faults, []);
});

test("a device’s sound: “Change…” takes one click, “+ Add send…” several, and the level is picked as a whole", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  const saw = page.locator('[data-part="chain"] .node > [data-item]', { hasText: "Saw" });
  const filter = page.locator('[data-part="chain"] .node', { hasText: "Filter" }), end = page.locator(".graph-end");
  const start = async (name: string) => {
    await saw.press("Enter");
    await page.getByRole("button", { name, exact: true }).click();
    await bar(page).waitFor();
  };
  await start("Change: Saw goes to Filter");
  await says(page, "Output of Saw: click a device or Level.");
  assert.equal(await bar(page).locator("p > span").count(), 0, "one output, so one pick");
  assert.equal(await page.locator(".node[data-source]").count(), 1, "the source has a solid edge");
  // Dimmed by itself or by what it's in, and not only by what has no box of its own.
  assert.ok(await page.evaluate(() => [...document.querySelectorAll(".bar-end > *")].every((e) => { for (let at: Element | null = e; at; at = at.parentElement) if (getComputedStyle(at).filter !== "none" && getComputedStyle(at).display !== "contents") return true; return false; })), "the graph’s own buttons are dim too");
  await filter.locator("[data-item]").hover();
  await says(page, "Saw → Filter");
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });

  // Its own knobs aren't offered, though another device could send to one.
  await filter.locator("[data-item]").press("Enter");
  await page.getByRole("button", { name: "+ Add send…" }).click();
  await says(page, "Send from Filter: click a device or Level.");
  assert.equal(await page.locator(".node[data-source] :is([data-can], [data-pick=can])").count(), 0);
  await page.keyboard.press("Escape");
  await bar(page).waitFor({ state: "detached" });

  await start("+ Add send…");
  await says(page, "Send from Saw: click a device or Level.");
  assert.equal(await bar(page).locator("p > span").textContent(), "⇧-click for several.");
  // Anywhere in the level's box picks it, and only its name can be pressed.
  await end.locator(".pan").hover({ force: true });
  await says(page, "Send: Saw → Level");
  assert.equal(await page.locator(".graph-end[data-can]").count(), 1);
  assert.equal(await end.locator("[data-shut]").count() > 0, true);
  assert.match((await cable(page))!, /^M/);
  // The pointer goes, or the check couldn't tell the focus from it.
  await page.mouse.move(0, 0);
  assert.deepEqual(await problems(page), []);
  // By keyboard: only to what can be picked.
  await end.getByRole("button", { name: "Level" }).focus();
  await page.keyboard.press("Tab");
  assert.ok(await page.evaluate(() => !document.activeElement?.closest(".graph-end")), "the level’s knobs are passed");
  const before = await links(page);
  await end.getByRole("button", { name: "Level" }).click({ modifiers: ["Shift"] });
  await answered(page);
  assert.ok(await links(page) > before);
  await bar(page).getByRole("button", { name: "Done" }).click();
  await bar(page).waitFor({ state: "detached" });
  assert.equal(await page.locator("[data-can], [data-dim], [data-source], [data-shut]").count(), 0, "nothing stays marked");
  assert.deepEqual(faults, []);
});
