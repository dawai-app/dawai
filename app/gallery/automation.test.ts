// The lanes of automation: along the song in Song, and below Clips.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";
import type { Id } from "../link/records.ts";
import { graphOf } from "./wholesong.ts";

const gallery = theGallery();

const lanes = (page: Page) => page.locator("canvas[aria-label*=' automation']").evaluateAll((all) => all.map((c) => c.getAttribute("aria-label")!.replace(/ automation,.*/, "")));
const menu = (page: Page, button: string) => page.getByRole("button", { name: button, exact: true }).click();
const choose = async (page: Page, name: string) => {
  await page.getByRole("menuitem", { name, exact: true }).or(page.getByRole("menuitemcheckbox", { name, exact: true })).click();
  await settled(page);
};

test("open lanes are chosen from the menu, added and closed, and are the same after a visit to Clips", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&tab=automation");
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Filter: Reso", "Energy"]);
  await menu(page, "Filter: Reso");
  await choose(page, "Level");
  await page.getByRole("button", { name: "Hide Energy" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level"]);
  await menu(page, "Add a lane");
  await choose(page, "Master limiter: Push");
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level", "Master limiter: Push"]);
  // Bass's clip has a line of its own, so it starts on that one.
  const which = page.getByRole("radiogroup", { name: "Which Filter: Cutoff line to show" });
  assert.equal(await which.getByRole("radio", { name: "Clip" }).getAttribute("aria-checked"), "true");
  await which.getByRole("radio", { name: "Song" }).click();
  // One with no line in the clip has the choice too, to draw one there, and starts on the song's.
  const level = page.getByRole("radiogroup", { name: "Which Level line to show" });
  assert.equal(await level.getByRole("radio", { name: "Song" }).getAttribute("aria-checked"), "true");
  assert.equal(await page.getByRole("radiogroup", { name: "Which Master limiter: Push line to show" }).count(), 0, "a shared setting has none");

  await page.getByRole("tab", { name: "Clips" }).click();
  await settled(page);
  await page.getByRole("tab", { name: "Automation" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Cutoff"], "one lane below Clips, the first of them");
  await menu(page, "Filter: Cutoff");
  await choose(page, "Filter: Reso");
  await page.getByRole("tab", { name: "Song" }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), ["Filter: Reso", "Level", "Master limiter: Push"], "only that one changed");
  assert.deepEqual(faults, []);
});

test("Escape just after a menu is opened closes the menu and leaves the editor open", async () => {
  const { page, faults } = await gallery.open("view=Song&state=lanes&open=bass&tab=automation");
  const shown = await lanes(page);
  assert.equal(shown.length, 3);
  const button = page.getByRole("button", { name: "Add a lane", exact: true });
  await button.click();
  const popover = page.getByRole("menu", { name: "Add a lane" });
  await popover.locator(":focus").waitFor();
  await button.focus(); // where the keyboard still is for a moment after the press, before the menu takes it
  await page.keyboard.press("Escape");
  await popover.waitFor({ state: "hidden" });
  await settled(page);
  assert.deepEqual(await lanes(page), shown);
  await page.keyboard.press("Escape"); // with no menu open it closes the editor in Song
  await settled(page);
  assert.deepEqual(await lanes(page), []);
  assert.deepEqual(faults, []);
});

test("nothing wrong with no lane, three lanes, a long name and a long menu, which scrolls", async () => {
  const { page, faults } = await gallery.open("view=Song&state=lanes&open=bass&tab=automation");
  assert.deepEqual(await lanes(page), ["Level", "Box 1: Amount", "Filter with the long name someone gave it: Cutoff"]);
  assert.deepEqual(await problems(page), []);
  await menu(page, "Add a lane");
  const popover = page.getByRole("menu", { name: "Add a lane" });
  assert.ok(await popover.evaluate((e) => e.scrollHeight > e.clientHeight + 100 && getComputedStyle(e).overflowY === "auto"));
  await page.keyboard.press("Escape");
  for (const name of ["Level", "Box 1: Amount", "Filter with the long name someone gave it: Cutoff"]) await page.getByRole("button", { name: `Hide ${name}` }).click();
  await settled(page);
  assert.deepEqual(await lanes(page), []);
  await page.getByText("No lane is open.").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/** The bass, open, on a song whose cutoff has points at beats 8 and 32 and a jump at 64. */
async function drawing() {
  const { page, faults } = await gallery.open("view=Song&pretend=drawn&open=bass&tab=automation"), lane = page.getByRole("application", { name: "Filter: Cutoff line" });
  await page.setViewportSize({ width: 1316, height: 900 }); // the view as wide as this test was written for
  await settled(page);
  await lane.scrollIntoViewIfNeeded();
  await settled(page);
  const box = (await lane.boundingBox())!, strip = (await page.locator(".ruler-strip").boundingBox())!;
  // The whole song is in sight: 40 bars, with its grid a bar.
  const x = (beat: number) => strip.x + (beat / 160) * strip.width, y = (value: number) => box.y + 8 + (1 - value) * (box.height - 16);
  const hz = (f: number) => Math.log(f / 20) / Math.log(1000);
  /** The next action changes nothing, as the program knows no curves. */
  const ready = () => page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [] }; });
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
  const answered = async () => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
  const drag = async (from: [number, number], to: [number, number]) => {
    await ready();
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...to, { steps: 4 });
    await frames(page);
  };
  return { page, faults, x, y, hz, asked, answered, drag, ready };
}

test("a drag asks for nothing until it's let go, then once, and Escape asks for nothing", async () => {
  const { page, faults, x, y, hz, asked, answered, drag } = await drawing();
  await drag([x(8), y(hz(200))], [x(16), y(hz(2000))]);
  assert.deepEqual(await asked(), []);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered();
  assert.deepEqual(await asked(), []);
  await drag([x(8), y(hz(200))], [x(16), y(hz(2000))]);
  await page.mouse.up();
  await answered();
  const [steps, ...more] = await asked(), [step] = steps as { do: string; moves: { id: string; at: number; value: number }[] }[];
  assert.deepEqual([more, step!.do, step!.moves.map((m) => [m.id, m.at])], [[], "move_points", [["p1", 16]]]);
  assert.ok(Math.abs(Math.log2(step!.moves[0]!.value / 2000)) < 0.2, `${step!.moves[0]!.value} is about 2 kHz`);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a jump's upright goes sideways with both its ends, and a point dropped on another makes a jump", async () => {
  const { page, faults, x, y, hz, asked, answered, drag } = await drawing();
  const cursor = () => page.getByRole("application", { name: "Filter: Cutoff line" }).evaluate((lane) => lane.style.cursor);
  await page.mouse.move(x(64), y((hz(200) + hz(2000)) / 2));
  assert.equal(await cursor(), "ew-resize");
  await page.mouse.move(x(48), y(0.9));
  assert.equal(await cursor(), "");
  await drag([x(64), y((hz(200) + hz(2000)) / 2)], [x(80), y(0.9)]);
  await page.mouse.up();
  await answered();
  assert.deepEqual(await asked(), [[{ do: "move_points", moves: [{ id: "p3", at: 80, value: 2000 }, { id: "p4", at: 80 + 1 / 960, value: 200 }] }]]);
  await drag([x(8), y(hz(200))], [x(32), y(hz(200))]);
  await page.mouse.up();
  await answered();
  assert.deepEqual((await asked())[1], [{ do: "move_points", moves: [{ id: "p1", at: 32, value: 200 }], jump: true }]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a first click puts a point where the knob is, a point's menu makes it hold, and Delete removes it", async () => {
  const { page, faults, x, hz, asked, answered, ready } = await drawing();
  await page.getByRole("button", { name: "Add a lane" }).click();
  await choose(page, "Level");
  const level = page.getByRole("application", { name: "Level line" });
  await level.scrollIntoViewIfNeeded();
  await ready();
  const box = (await level.boundingBox())!;
  await page.mouse.click(x(16), box.y + box.height - 12); // low down, far from the knob
  await answered();
  const [put] = (await asked())[0] as { do: string; points: unknown[] }[];
  assert.deepEqual([put!.do, put!.points], ["put_points", [{ at: 16, value: 0, then: "line" }]]);
  await page.getByRole("button", { name: "Hide Level" }).click();
  await page.getByRole("application", { name: "Filter: Cutoff line" }).scrollIntoViewIfNeeded();
  await settled(page);
  const lane = (await page.getByRole("application", { name: "Filter: Cutoff line" }).boundingBox())!, up = lane.y + 8 + (1 - hz(2000)) * (lane.height - 16);
  await page.mouse.click(x(32), up, { button: "right" });
  await page.getByRole("menuitemcheckbox", { name: "Hold until the next" }).click();
  await answered();
  assert.deepEqual((await asked())[1], [{ set: "p2", field: "then", now: "hold" }]);
  await ready();
  await page.mouse.click(x(32), up);
  await page.keyboard.press("Delete");
  await answered();
  assert.deepEqual((await asked())[2], [{ do: "remove_points", ids: ["p2"] }]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a stroke with Option asks once, when it's let go, and Option+Right moves a point", async () => {
  const { page, faults, x, y, asked, answered, drag, ready } = await drawing();
  await page.keyboard.down("Alt");
  await drag([x(36), y(0.2)], [x(52), y(0.8)]);
  assert.deepEqual(await asked(), []);
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await answered();
  const all = (await asked()) as { do: string; from: number; until: number; within: number; points: { at: number }[] }[][], [stroke] = all[0]!, more = all.slice(1);
  assert.deepEqual([more, stroke!.do, stroke!.from, stroke!.until, stroke!.within], [[], "replace_stretch", 36, 52, 0.01]);
  assert.ok(stroke!.points.every((p) => p.at >= 36 && p.at <= 52));
  // With nothing selected an arrow takes the point nearest the playhead, at beat 40: the one at 32.
  await page.keyboard.press("ArrowRight");
  await ready();
  await page.keyboard.press("Alt+ArrowRight");
  await answered();
  const [moved] = (await asked())[1] as { do: string; moves: { id: string; at: number }[] }[];
  assert.deepEqual([moved!.do, moved!.moves.map((m) => [m.id, m.at])], ["move_points", [["p2", 36]]]);
  assert.equal((await asked()).length, 2);
  assert.deepEqual(await problems(page), []); // last, as it takes the keyboard's focus away
  assert.deepEqual(faults, []);
});

test("a box with Shift selects points, Escape gives back the ones from before, and they're copied, pasted and duplicated", async () => {
  const { page, faults, x, y, hz, asked, answered, drag, ready } = await drawing();
  const selected = (words: string) => page.getByRole("status").filter({ hasText: words }).waitFor({ state: "attached" });
  const box = async (from: number, to: number) => {
    const lane = (await page.getByRole("application", { name: "Filter: Cutoff line" }).boundingBox())!; // `problems` scrolls
    await page.keyboard.down("Shift");
    await drag([x(from), lane.y + 8], [x(to), lane.y + lane.height - 8]);
    await page.keyboard.up("Shift");
  };
  /** A key that asks, and what it asked. */
  const press = async (key: string) => {
    const before = (await asked()).length;
    await ready();
    await page.keyboard.press(key);
    await answered();
    type Stretch = { do: string; from: number; until: number; within?: number; points: { at: number; value: number }[] };
    return (await asked()).slice(before) as unknown as [[Stretch], ...[Stretch][]];
  };
  await page.mouse.click(x(32), y(hz(2000)));
  await box(4, 12);
  await selected("2 points selected"); // added to the one that was
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await selected("2 kHz, 9.1, selected");
  await page.keyboard.press("Escape"); // nothing selected
  await box(4, 40);
  await selected("2 points selected");
  assert.deepEqual(await problems(page), []); // with the box
  await page.mouse.up();
  assert.deepEqual(await asked(), []);
  await page.getByRole("application", { name: "Filter: Cutoff line" }).evaluate((lane: HTMLElement) => lane.focus({ preventScroll: true })); // `problems` took it
  // The playhead is at beat 40.5, and the grid is a bar.
  await page.keyboard.press("Meta+c");
  const [[pasted], ...more] = await press("Meta+v");
  assert.deepEqual([more, pasted!.do, pasted!.from, "within" in pasted!, pasted!.points.map((p) => [p.at, p.value])], [[], "replace_stretch", 40, false, [[40, 200], [64, 2000]]]);
  await box(60, 68);
  await page.mouse.up();
  await selected("2 points selected");
  const [[again]] = await press("Meta+d"); // both ends of the jump, in one bar
  assert.deepEqual([again!.do, again!.points.map((p) => [p.at, p.value])], ["replace_stretch", [[68, 2000], [68 + 1 / 960, 200]]]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a selected point's value is typed, from Enter or its menu: one move_points, and none for words that can't be read", async () => {
  const { page, faults, x, hz, asked, answered, ready } = await drawing();
  const lane = page.getByRole("application", { name: "Filter: Cutoff line" }), box = (await lane.boundingBox())!;
  const panel = page.getByRole("dialog", { name: "Point’s value" }), field = panel.getByRole("textbox", { name: "Filter: Cutoff" });
  const at = [x(32), box.y + 8 + (1 - hz(2000)) * (box.height - 16)] as const;
  await page.mouse.click(...at);
  await page.getByRole("status").filter({ hasText: "2 kHz, 9.1, selected" }).waitFor({ state: "attached" });
  await page.keyboard.press("Enter");
  assert.equal(await field.inputValue(), "2 kHz");
  await field.press("Enter"); // nothing typed: it closes, and sends nothing
  await panel.waitFor({ state: "hidden" });
  await page.keyboard.press("Enter"); // the point is still selected
  await field.fill("loud");
  await field.press("Enter");
  await panel.getByText("Type a value such as 800 Hz or A2").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await asked(), []);
  await ready();
  await field.fill("1.6 kHz");
  await field.press("Enter");
  await answered();
  await panel.waitFor({ state: "hidden" });
  assert.deepEqual(await asked(), [[{ do: "move_points", moves: [{ id: "p2", at: 32, value: 1600 }] }]]);
  // The menu has the same field. Leaving it without typing sends nothing, and leaving it typed sends it.
  // (The stand-in didn't move the point, so it's still where it was.)
  const fromMenu = async () => {
    const now = (await lane.boundingBox())!; // the page has scrolled since
    await page.mouse.click(at[0], now.y + 8 + (1 - hz(2000)) * (now.height - 16), { button: "right" });
    await page.getByRole("menuitem", { name: "Type a value…" }).click();
    await field.waitFor();
  };
  await fromMenu();
  await page.mouse.click(5, 5);
  await panel.waitFor({ state: "hidden" });
  await answered();
  assert.equal((await asked()).length, 1);
  await ready();
  await fromMenu();
  await page.keyboard.type("800"); // what's there is selected, so this replaces it
  await page.mouse.click(5, 5);
  await panel.waitFor({ state: "hidden" });
  await answered();
  assert.deepEqual((await asked()).slice(1), [[{ do: "move_points", moves: [{ id: "p2", at: 32, value: 800 }] }]]);
  assert.deepEqual(faults, []);
});

const lane = (page: Page) => page.getByRole("application", { name: "Filter: Cutoff line" });
/** A hand on the bass's cutoff, or none. `who`: nothing for you, or an agent's name. */
const hand = (page: Page, who?: string, on = true, back: "curve" | "song" = "curve") => page.evaluate(([who, on, back]) => {
  const { pretend } = window as unknown as Its, node = [...pretend.song.values()].find((t) => t.kind === "node" && t.is === "filter")!.id as Id;
  const by = () => (who ? pretend.people.find((p) => p.name === who)!.id : "p1");
  pretend.moved = who === undefined ? [] : [{ set: node, field: "set.cutoff", now: 1600, by: by(), does: "hand", on: on as boolean, back: back as "curve" | "song" }];
  pretend.say({ is: "moved", moved: pretend.moved });
}, [who, on, back] as const);

test("the song's lane says so where a clip's own line plays", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=covered&open=bass&tab=automation");
  await lane(page).scrollIntoViewIfNeeded();
  await settled(page);
  const drawing = () => lane(page).getByRole("img").getAttribute("aria-label");
  assert.doesNotMatch((await drawing())!, /clip’s line plays/, "it starts on the clip's own");
  await page.getByRole("radiogroup", { name: "Which Filter: Cutoff line to show" }).getByRole("radio", { name: "Song" }).click();
  await settled(page);
  assert.match((await drawing())!, /The clip’s line plays here\./);
  await hand(page, "", false); // the lines are off, so nothing of the clip's plays
  await settled(page);
  assert.doesNotMatch((await drawing())!, /clip’s line plays/);
  assert.equal(await lane(page).getByText("Overridden by").count(), 0, "the hand has let go");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

for (const [name, who, says] of [["you", "", "Overridden by you: 1.6 kHz"], ["an agent", "Moss", "Overridden by Moss: 1.6 kHz"]] as const) {
  test(`a lane says while ${name} holds its setting`, async () => {
    const { page, faults } = await gallery.open("view=Song&pretend=drawn&open=bass&tab=automation");
    await lane(page).scrollIntoViewIfNeeded();
    await settled(page);
    await hand(page, who);
    await lane(page).getByText(says).waitFor();
    assert.deepEqual(await problems(page), []);
    await hand(page);
    await settled(page);
    assert.equal(await lane(page).getByText("Overridden by").count(), 0);
    assert.deepEqual(faults, []);
  });
}

for (const [name, who, says] of [["you", "", "1.6 kHz, automation off"], ["an agent", "Moss", "1.6 kHz, automation off since Moss turned it"]] as const) {
  test(`a lane says the automation is off after ${name} let go, and turns it back on`, async () => {
    const { page, faults } = await gallery.open("view=Song&pretend=drawn&open=bass&tab=automation");
    await lane(page).scrollIntoViewIfNeeded();
    await settled(page);
    await hand(page, who, false);
    const words = page.getByText("Automation off: 1.6 kHz"), button = page.getByRole("button", { name: "Re-enable: Filter: Cutoff" });
    await words.waitFor();
    assert.equal(await words.getAttribute("title"), says);
    assert.equal(await lane(page).getByText("Overridden by").count(), 0);
    assert.match((await lane(page).getByRole("img").getAttribute("aria-label"))!, /Automation off\./);
    assert.deepEqual(await problems(page), []);
    await words.click();
    await button.press("Enter");
    await words.waitFor({ state: "hidden" });
    assert.equal(await button.count(), 0);
    assert.equal(await lane(page).evaluate((e) => e === document.activeElement), true, "the keyboard goes to the lane");
    const heard = await page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "give_back" ? ["set" in m ? m.field : "all"] : m.is === "edit" ? ["edit"] : [])));
    assert.deepEqual(heard, ["set.cutoff"], "and pressing the words adds no point");
    assert.deepEqual(faults, []);
  });
}

test("a point at the top right of a lane can be dragged while it says the automation is off", async () => {
  const { page, faults, x, asked, answered, drag } = await drawing();
  // The last point goes to the very top, at the end of the song, where the words used to cover it.
  const id = await page.evaluate(() => {
    const { pretend } = window as unknown as Its;
    const last = [...pretend.song.values()].flatMap((t) => (t.kind === "point" ? [t] : [])).sort((a, b) => b.at - a.at)[0]!;
    pretend.by("p1", { set: last.id, field: "at", now: 156 }, { set: last.id, field: "value", now: 20000 });
    return last.id as string;
  });
  await hand(page, "", false);
  await page.getByText("Automation off: 1.6 kHz").waitFor();
  await settled(page);
  const at = (await lane(page).boundingBox())!, words = (await page.locator(".lane-off").boundingBox())!;
  assert.ok(words.y + words.height <= at.y, "the words are above the line");
  await drag([x(156), at.y + 8], [x(140), at.y + 30]);
  await page.mouse.up();
  await answered();
  const [step] = (await asked()).at(-1)!;
  assert.equal(step && "do" in step && step.do === "move_points" && step.moves[0]!.id, id);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a lane says nothing once the hand is off a setting without a curve", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=drawn&open=bass&tab=automation");
  await lane(page).scrollIntoViewIfNeeded();
  await settled(page);
  await hand(page, "", false, "song");
  await settled(page);
  assert.equal(await page.getByText("Automation off").count(), 0);
  assert.equal(await page.getByRole("button", { name: /^Re-enable: / }).count(), 0);
  assert.deepEqual(faults, []);
});

/** Right-clicks a control and takes "Automation…" from its menu. */
async function show(page: Page, control: Locator) {
  await control.click({ button: "right" });
  await choose(page, "Automation…");
}
/** Whether a lane is in sight, all of it, in the editor it's in. */
const inSight = (page: Page, name: string) => page.getByRole("application", { name: `${name} line`, exact: true }).evaluate((e) => {
  const at = e.getBoundingClientRect(), box = (e.closest(".along-song") ?? e.closest(".editor"))!.getBoundingClientRect();
  return at.height > 0 && at.top >= box.top - 1 && at.bottom <= box.bottom + 1;
});

test("a level's menu in Song opens the panel with its lane in sight, and asks dawai for nothing", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=drawn");
  await show(page, page.getByRole("slider", { name: "Bass level", exact: true }));
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level"]);
  assert.ok(await inSight(page, "Level"));
  // More lanes than there's height for: the one that's asked for is scrolled to, open already or not.
  await menu(page, "Add a lane");
  await choose(page, "Pan");
  await menu(page, "Add a lane");
  await choose(page, "Saw: Tune");
  await show(page, page.getByRole("slider", { name: "Chords level", exact: true }));
  await show(page, page.getByRole("slider", { name: "Bass level", exact: true }));
  await page.locator(".along-song").evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await show(page, page.getByRole("slider", { name: "Bass level", exact: true }));
  assert.ok(await inSight(page, "Level"), "open already");
  assert.deepEqual(await lanes(page), ["Filter: Cutoff", "Level", "Pan", "Saw: Tune"], "those that were open stay");
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("2"); // Master's level is in Clips
  await show(page, page.getByRole("slider", { name: "Master level", exact: true }));
  assert.deepEqual(await lanes(page), ["Master: Level"], "below, on the selected track");
  await page.getByRole("region", { name: "Bass editor" }).waitFor();
  assert.equal(await pretend(page, (p) => p.changes.length), 0);
  assert.deepEqual(faults, []);
});

test("a knob’s menu in Sound, and a macro’s before anything’s selected, show the lane below Song", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=drawn&selected=");
  await page.locator(".graph-view").waitFor();
  await show(page, page.getByRole("slider", { name: "Energy", exact: true })); // on no track: the first one shows it
  assert.deepEqual(await lanes(page), ["Energy"]);
  await page.getByRole("region", { name: "Drums editor" }).waitFor();
  await page.keyboard.press("3");
  await (await graphOf(page, "Bass")).locator("[data-item][aria-label^=Filter]").click();
  await settled(page);
  await show(page, page.getByRole("slider", { name: "Cutoff", exact: true }));
  assert.deepEqual(await lanes(page), ["Filter: Cutoff"]);
  assert.ok(await inSight(page, "Filter: Cutoff"));
  assert.equal(await pretend(page, (p) => p.changes.length), 0);
  assert.deepEqual(faults, []);
});

test("a setting no line can move hasn't got it, and a send's amount has", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=filled&tab=sound");
  await (await graphOf(page, "Bass")).locator("[data-item][aria-label^=Stutter]").first().click();
  await page.getByRole("slider", { name: "Slice", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Map to macro…" }).waitFor();
  assert.equal(await page.getByRole("menuitem", { name: "Automation…" }).count(), 0);

  const song = await gallery.open("view=Clips&pretend=sends");
  await song.page.getByRole("button", { name: /^Output of Perc: / }).click();
  await song.page.getByRole("dialog").getByRole("slider", { name: "Perc to Echo", exact: true }).click({ button: "right" });
  assert.deepEqual(await song.page.getByRole("menuitem").allTextContents(), ["Type a value…↩", "Map to macro…", "Fade to…", "Automation…"]);
  await choose(song.page, "Automation…");
  await song.page.getByRole("application", { name: "Echo: Level line", exact: true }).waitFor();
  await song.page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Echo: Level line");
  assert.ok(await inSight(song.page, "Echo: Level"));
  assert.equal(await song.page.locator(".goes").isVisible(), false, "the list it was in is out of the way");
  assert.equal(await pretend(song.page, (p) => p.changes.length), 0);
  assert.deepEqual([...faults, ...song.faults], []);
});

test("Return adds a point at the playhead: two on an empty lane, one moved, each undone in one step", async () => {
  const { page, faults, asked, answered } = await drawing();
  await page.getByRole("button", { name: "Add a lane" }).click();
  await choose(page, "Level");
  const level = page.getByRole("application", { name: "Level line" });
  await level.focus();
  assert.equal(await level.evaluate((e) => document.getElementById(e.getAttribute("aria-describedby")!)!.textContent), "Return adds a point at the playhead.");
  const node = await page.evaluate(() => {
    const all = [...(window as unknown as Its).pretend.song.values()], bass = all.find((t) => t.kind === "track" && t.name === "Bass")!;
    return all.find((t) => t.kind === "node" && t.is === "level" && t.in === bass.id)!.id as string;
  });
  /** What the next request comes to, which the test says: the program knows no curves. */
  const will = (did: unknown[]) => page.evaluate((did) => { (window as unknown as Its).pretend.acts = { did: did as never }; }, did);
  const made = (id: string, curve: string, at: number) => ({ made: { id, kind: "point", in: curve, at, value: 0, then: "line" } });
  const line = () => page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].flatMap((t) => (t.kind === "point" && t.in === "v9" ? [[t.id, t.at]] : [])).sort());
  const press = async (key: string) => { await page.keyboard.press(key); await answered(); };
  const selected = (where: string) => page.getByRole("status").filter({ hasText: `${where}, selected` }).waitFor({ state: "attached" });

  await will([{ made: { id: "v9", kind: "curve", node, setting: "level" } }, made("p8", "v9", 40)]);
  await press("Enter"); // the playhead is at beat 40.5, and the grid is a bar
  await selected("11.1");
  assert.equal(await level.getAttribute("aria-describedby"), null);
  await will([{ set: "p8", field: "at", was: 40, now: 44 }]);
  await press("Alt+ArrowRight");
  await press("Escape");
  await will([made("p9", "v9", 40)]);
  await press("Enter");
  await selected("11.1");
  await press("Escape");
  await press("Enter"); // one's there already: it's selected, and nothing is asked
  await selected("11.1");
  const sent = (await asked()) as { do: string; points?: { at: number }[] }[][];
  assert.deepEqual(sent.map((s) => [s[0]!.do, s[0]!.points?.map((p) => p.at)]), [["put_points", [40]], ["move_points", undefined], ["put_points", [40]]]);
  for (const left of [[["p8", 44]], [["p8", 40]], []]) {
    await press("Control+z");
    assert.deepEqual(await line(), left);
  }

  // On a line, it's where the line is there.
  await page.getByRole("application", { name: "Filter: Cutoff line" }).focus();
  await will([made("p7", "v1", 40)]);
  await press("Enter");
  assert.deepEqual((await asked()).at(-1), [{ do: "put_points", node: await page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].find((t) => t.kind === "node" && t.is === "filter")!.id), setting: "cutoff", points: [{ at: 40, value: 2000, then: "line" }] }]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
