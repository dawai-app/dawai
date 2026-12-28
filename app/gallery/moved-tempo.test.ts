// The tempo that a hand moves, or something else has: the top bar's number, the way back beside it, and the panel's "Now".
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const button = (page: Page) => page.getByRole("button", { name: /: tempo, signature and key$/ });
const panel = (page: Page) => page.getByRole("dialog", { name: "Tempo, signature and key" });
const back = (page: Page) => page.getByRole("button", { name: "Back to 120" });
/** What has been asked about the tempo, such as "turn_tempo 90". */
const asked = (page: Page) => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "turn_tempo" ? [`${m.is} ${m.now}`] : m.is === "let_go_tempo" || m.is === "give_tempo_back" || m.is === "edit" ? [m.is] : [])));
const says = (page: Page, what: RegExp) => button(page).and(page.locator(`[data-hint^="${what.source}"]`)).waitFor();
/** So far up from the middle of the button. The button stays down. */
async function drag(page: Page, up: number) {
  const box = (await button(page).boundingBox())!, x = box.x + 20, y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - up, { steps: 4 });
  await frames(page);
}
const open = async () => {
  const opened = await gallery.open("view=Song&pretend");
  await says(opened.page, /120 bpm 4/);
  return opened;
};

test("a drag on the button moves the tempo without an edit, lets go, and opens nothing", async () => {
  const { page, faults } = await open();
  await drag(page, -40);
  await says(page, /100 bpm, moved by you. The song’s tempo is 120./);
  assert.equal((await asked(page)).includes("let_go_tempo"), false, "the hand is still on it");
  await page.mouse.up();
  await frames(page);
  const all = await asked(page);
  assert.deepEqual([all.at(-2), all.at(-1), all.includes("edit")], ["turn_tempo 100", "let_go_tempo", false]);
  assert.equal(await panel(page).isVisible(), false);
  assert.deepEqual(await problems(page), []);

  await back(page).click();
  await says(page, /120 bpm 4/);
  await back(page).waitFor({ state: "detached" });
  assert.equal((await asked(page)).at(-1), "give_tempo_back");
  assert.deepEqual(faults, []);
});

test("a press that hardly moves is a click, and ↑ ↓ under Now move the tempo and let go", async () => {
  const { page, faults } = await open();
  await drag(page, 3);
  await page.mouse.up();
  const now = panel(page).getByRole("textbox", { name: "Now" });
  await now.waitFor();
  await settled(page);
  assert.deepEqual(await asked(page), []);
  assert.equal(await now.evaluate((e) => e === document.activeElement), true);
  await now.press("ArrowUp");
  // Each step once the last is answered: an answer that comes after a later step takes the box back to it (#1511).
  await says(page, /121 bpm, moved by you/);
  await frames(page);
  await now.press("Shift+ArrowUp");
  await says(page, /121.1 bpm, moved by you/);
  await frames(page);
  await now.press("ArrowDown");
  await says(page, /120.1 bpm, moved by you/);
  assert.deepEqual(await asked(page), ["turn_tempo 121", "let_go_tempo", "turn_tempo 121.1", "let_go_tempo", "turn_tempo 120.1", "let_go_tempo"]);
  assert.deepEqual(await problems(page), []);

  await now.fill("90");
  await now.press("Enter");
  await says(page, /90 bpm, moved by you/);
  assert.equal(await panel(page).getByRole("textbox", { name: "In the song" }).inputValue(), "120");
  await panel(page).getByRole("button", { name: "Make this the song’s tempo" }).click();
  // Not `back`: as soon as the edit is in, that says "Back to 90", and the tempo isn't given back yet.
  await page.locator(".tempo-back").waitFor({ state: "detached" });
  await settled(page);
  assert.equal(await panel(page).getByRole("textbox", { name: "In the song" }).inputValue(), "90");
  assert.deepEqual((await asked(page)).slice(-2), ["edit", "give_tempo_back"]);
  assert.deepEqual(faults, []);
});

test("moved by someone else, by a macro, ramping, or in a song with tempo changes, also with no room", async () => {
  for (const [state, hint, way] of [
    ["tempo-you", "96 bpm, moved by you", "Back to 122"],
    ["tempo-agent", "96 bpm, moved by Moss", "Back to 122"],
    ["tempo-macro", "96 bpm, mapped: Energy", "Back to 122"],
    ["tempo-ramp", "104 bpm, to 96, moved by Moss", "Back to 122"],
    ["tempo-changes", "96 bpm, moved by Moss", "Song’s tempo"],
  ] as const) {
    const { page, faults } = await gallery.open(`view=Song&state=${state}&loop=on&soloed=bass`);
    await page.setViewportSize({ width: 1080, height: 700 });
    await settled(page);
    await button(page).and(page.locator(`[data-hint*="${hint}. The song’s tempo is 122."]`)).waitFor();
    // The number and the way back never give way, and nothing is pushed off the bar.
    assert.equal(await page.locator(".topbar .facts .bpm").isVisible(), true, state);
    // Nothing but their own gap between the shape of who moved it and the number.
    const gap = await page.locator(".topbar .facts .bpm-part").evaluate((e) => {
      const who = e.querySelector(":scope > .mark, :scope > .wave"), number = e.querySelector(".number")!;
      return who ? number.getBoundingClientRect().left - who.getBoundingClientRect().right : 0;
    });
    assert.ok(gap <= 5, `${state}: ${gap} px before the number`);
    assert.equal(await page.getByRole("button", { name: way, exact: true }).isVisible(), true, state);
    assert.equal(await page.locator(".topbar").evaluate((e) => e.scrollWidth <= e.clientWidth), true, state);
    assert.deepEqual(await problems(page), [], state);
    assert.deepEqual(faults, [], state);
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});

test("with “Not saved”, a loop and a solo too, the words beside icons go, and nothing runs over", async () => {
  for (const state of ["tempo-changes&unsaved", "tempo-agent&unsaved=failing"]) {
    const { page, faults } = await gallery.open(`view=Song&state=${state}&loop=on&soloed=bass`);
    const word = page.locator(".topbar .keeps .word"), clear = page.getByRole("button", { name: "Clear solo" });
    const fits = async () => assert.equal(await page.locator(".topbar").evaluate((e) => e.scrollWidth <= e.clientWidth), true, state);
    await page.setViewportSize({ width: 1850, height: 900 }); // room for the words
    await settled(page);
    assert.equal(await word.isVisible(), true, state);
    await page.setViewportSize({ width: 1080, height: 700 });
    await settled(page);
    // What never gives way: Play, the position, “Not saved”, “Clear solo”, the loop and a moved tempo.
    const stays = async () => [await word.isVisible(), await clear.innerText(), ...(await Promise.all([".button.main", ".position", ".not-saved", ".loops .button", ".tempo .bpm"].map((s) => page.locator(`.topbar ${s}`).isVisible())))];
    assert.deepEqual(await stays(), [false, "Clear solo", true, true, true, true, true], state);
    await fits();
    assert.deepEqual(await problems(page), [], state);
    // Something more in the bar, as a long list of bars would be: it still fits, and Back is still there.
    await page.locator(".topbar .people").evaluate((e) => e.insertAdjacentHTML("afterend", '<i style="flex: none; width: 30px"></i>'));
    await page.evaluate(() => dispatchEvent(new Event("resize")));
    await fits();
    assert.equal(await page.getByRole("button", { name: "Back", exact: true }).isVisible(), true, state);
    assert.deepEqual(faults, [], state);
  }
});

test("at no width does the top bar run over, and narrower never gives way less", async () => {
  for (const state of ["tempo-changes&soloed=bass&unsaved", "tempo-ramp&soloed=bass&unsaved=failing", "solo-two", "full"]) {
    const { page, faults } = await gallery.open(`view=Song&state=${state}&loop=on`), steps: number[] = [];
    // Either side of the two widths that always take a step, and the widths the longer words didn't fit at.
    for (const width of [2000, 1850, 1700, 1600, 1440, 1380, 1321, 1320, 1260, 1201, 1200, 1140, 1080]) {
      await page.setViewportSize({ width, height: 700 });
      await settled(page);
      const { over, step } = await page.locator(".topbar").evaluate((e) => ({ over: e.scrollWidth - e.clientWidth, step: Number(e.dataset.step?.split(" ").at(-1) ?? 0) }));
      assert.ok(over <= 0, `${state} at ${width}: ${over} px over`);
      steps.push(step);
    }
    assert.equal(steps[0], 0, `${state}: all of it, with room`);
    assert.deepEqual(steps, steps.toSorted((a, b) => a - b), `${state}: narrower never gives way less`);
    assert.deepEqual(faults, [], state);
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});

test("a macro is given the tempo by picking it, and from the panel, and its row changes and removes it", async () => {
  const { page, faults } = await open();
  const answered = async () => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
  const edits = () => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])).map((s) => ("field" in s ? [s.field, "now" in s ? s.now : null] : [])));
  const list = page.getByRole("dialog", { name: "Mappings of Energy" }), row = list.getByRole("slider", { name: "How far Energy moves the tempo" });
  const pick = async () => {
    await page.getByRole("button", { name: /^\d+ mappings?: Energy$/ }).click();
    await list.getByRole("button", { name: "+ Map to…" }).click();
    await page.locator(".tempo [data-pick=can]").waitFor();
  };
  // Escape leaves it, and then the button is what it was.
  await pick();
  const picks = page.getByRole("button", { name: "120 bpm: tempo. Have Energy move the tempo" });
  await picks.waitFor();
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await says(page, /120 bpm 4/);
  // By keyboard: it connects, and opens no panel.
  await pick();
  await picks.focus();
  await page.keyboard.press("Enter");
  await row.waitFor();
  await answered();
  assert.equal(await panel(page).isVisible(), false);
  assert.deepEqual(await edits(), [["tempo", 10]]);
  await list.getByText("up to +10 bpm").waitFor();
  assert.deepEqual(await problems(page), []);
  // The check of the screen puts the notice away with Escape, and that closes the list first.
  await page.getByRole("button", { name: "2 mappings: Energy" }).click();
  // Typed, it goes further than the slider.
  await row.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.type("-100");
  await page.keyboard.press("Enter");
  await list.getByText("up to −100 bpm").waitFor();
  await answered();
  await list.getByRole("button", { name: "Remove: Energy moves the tempo" }).click();
  await row.waitFor({ state: "detached" });
  await answered();
  assert.deepEqual(await edits(), [["tempo", 10], ["tempo", -100], ["tempo", null]]);
  await page.keyboard.press("Escape");
  // The other way round, from the panel.
  await button(page).click();
  await panel(page).getByRole("button", { name: "Map to macro…" }).click();
  await page.locator(".pinned").getByRole("slider", { name: "Energy" }).click();
  await answered();
  await page.getByRole("button", { name: /^\d+ mappings?: Energy$/ }).click();
  await row.waitFor();
  await answered();
  assert.deepEqual((await edits()).at(-1), ["tempo", 10]);
  await page.keyboard.press("Escape");
  await button(page).click();
  await panel(page).getByRole("button", { name: "Mappings" }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("an answer to an earlier step doesn't take the box back over a later one", async () => {
  const { page, faults } = await open(), answer = (many: number) => page.evaluate((many) => (window as unknown as Its).pretend.answer(many), many);
  await button(page).click();
  const now = panel(page).getByRole("textbox", { name: "Now" });
  await now.waitFor();
  await settled(page);
  // The answers are held, as if they were slow, and come one at a time.
  await pretend(page, (p) => { p.holding = true; });
  await now.press("ArrowUp");
  await now.press("Shift+ArrowUp");
  await answer(1);
  await says(page, /121 bpm, moved by you/);
  await frames(page);
  assert.equal(await now.inputValue(), "121.1");
  await now.press("ArrowDown");
  assert.equal(await now.inputValue(), "120.1");
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await says(page, /120.1 bpm, moved by you/);
  await frames(page);
  assert.equal(await now.inputValue(), "120.1");
  assert.deepEqual((await asked(page)).filter((a) => a.startsWith("turn_tempo")), ["turn_tempo 121", "turn_tempo 121.1", "turn_tempo 120.1"]);
  assert.deepEqual(faults, []);
});
