// The window on a song that a program sends it: what a person does reaches the program, and what goes wrong is said.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import type { Pretend } from "../link/pretend.ts";
import type { Dawai } from "../link/dawai.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
type Its = { pretend: Pretend; dawai: Dawai };
const open = (scene = "", more = "") => gallery.open(`view=Song&pretend=${scene}${more}`);
/** Does something with the program that's pretended. */
const pretend = <T>(page: Page, f: (p: Pretend) => T) => page.evaluate(`(${f})(window.pretend)`) as Promise<T>;
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "hello" ? [] : [m.is === "edit" ? { is: m.is, group: m.group } : { is: m.is }])) as { is: string; group?: string }[]);
const knob = (page: Page) => page.getByRole("slider", { name: "Energy" });
/** What was just done has been asked for, answered and drawn. */
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const says = (page: Page, text: string | RegExp) => page.locator(".notice", { hasText: text }).waitFor();
const frames = (page: Page, n = 4) => page.evaluate(async (n) => { for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame); }, n);

async function turn(page: Page, up: number) {
  const b = (await knob(page).boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - up, { steps: 5 });
}

test("a drag is one group, each drag another, and Cmd Z takes back the last", async () => {
  const { page, faults } = await open(), text = () => knob(page).getAttribute("aria-valuetext");
  for (const up of [20, 10]) { await turn(page, up); await page.mouse.up(); }
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => new Set((window as unknown as Its).pretend.heard.map((m) => (m.is === "edit" ? m.group : undefined)).filter(Boolean)).size === 3); // the last one waits for the one before
  const groups = (await asked(page)).map((a) => a.group);
  assert.equal(new Set(groups).size, 3, String(groups));
  const last = await text(), e = await knob(page).elementHandle(), reads = (what: string) => page.waitForFunction(({ e, what }) => e!.getAttribute("aria-valuetext") === what, { e, what });
  assert.notEqual(last, "35 %");
  await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z");
  await reads("35 %"); // each drag whole
  const lines = page.getByRole("list", { name: "What’s happened" }).getByRole("listitem");
  await page.waitForFunction(() => [...document.querySelectorAll(".side .line.past")].filter((e) => e.textContent!.includes("undone by you")).length === 3);
  assert.equal(await lines.count(), 3, "a drag is one line, and its undo isn't another");
  assert.equal(await lines.getByRole("button", { name: /^Redo/ }).count(), 3);
  await page.keyboard.press("Control+Shift+z"); await page.keyboard.press("Control+Shift+z"); await page.keyboard.press("Control+Shift+z");
  await reads(last!);
  assert.deepEqual((await asked(page)).slice(-6).map((a) => a.is), Array(6).fill("undo"));
  assert.deepEqual(faults, []);
});

test("play and pause, the place in the bar, and the ruler", async () => {
  const { page } = await open(), place = page.getByRole("timer");
  assert.equal(await place.innerText(), "11.1");
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  await page.waitForFunction(() => document.querySelector("[role=timer]")!.textContent !== "11.1");
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  await page.locator(".ruler-strip").first().click({ position: { x: 3, y: 30 } });
  await page.waitForFunction(() => document.querySelector("[role=timer]")!.textContent === "1.1");
  assert.deepEqual((await asked(page)).map((a) => a.is), ["play", "pause", "jump"]);
});

test("a refused turn goes back and says why, once, until it's closed", async () => {
  const { page } = await open("refuses");
  await turn(page, 30);
  await page.mouse.up();
  await says(page, "“Energy” wasn’t changed. Moss is changing it right now. Try again in a moment.");
  assert.equal(await page.locator(".notice").count(), 1);
  assert.equal(await knob(page).getAttribute("aria-valuetext"), "35 %");
  await page.locator(".notice").getByRole("button", { name: "Close" }).click();
  assert.equal(await page.locator(".notice").count(), 0);
});

test("a turn that's refused stays under the hand, and is settled when it lets go", async () => {
  const { page } = await open(), text = () => knob(page).getAttribute("aria-valuetext"), refuse = () => pretend(page, (p) => { p.refusal = { wrong: "Moss is changing it right now" }; });
  await refuse();
  await turn(page, 30);
  await answered(page);
  const held = await text();
  assert.notEqual(held, "35 %");
  await page.mouse.move(0, 0, { steps: 2 });
  await answered(page);
  const last = await text();
  await page.mouse.up();
  await answered(page);
  assert.deepEqual([await text(), await page.locator(".notice").count()], [last, 0], "a later step was made, so the drag was");
  const b = (await knob(page).boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await refuse();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2 + 9);
  await answered(page);
  assert.notEqual(await text(), last);
  assert.equal(await page.locator(".notice").count(), 0, "nothing is said under a hand that holds still");
  await page.mouse.up();
  await says(page, "“Energy” wasn’t changed. Moss is changing it right now.");
  assert.equal(await text(), last);
});

test("a refused name stays in its field with the reason, and Escape leaves the old one", async () => {
  const { page } = await open("refuses"), field = page.getByRole("textbox", { name: "Name of Energy" });
  await knob(page).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await field.fill("Fire");
  await page.keyboard.press("Enter");
  await page.getByRole("alert").getByText("Moss is changing it right now.").waitFor();
  assert.equal(await field.inputValue(), "Fire");
  await page.keyboard.press("Escape");
  await field.waitFor({ state: "detached" });
  await knob(page).waitFor();
  assert.equal(await page.locator(".notice").count(), 0);
});

test("a name that's right closes its field, and is the knob's", async () => {
  const { page } = await open();
  await knob(page).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await page.keyboard.type("Fire");
  await page.keyboard.press("Enter");
  await page.getByRole("slider", { name: "Fire" }).waitFor();
  await page.locator("input.rename").waitFor({ state: "detached" }); // once dawai has said yes
});

test("a refused cancel says so under its row", async () => {
  const { page } = await open();
  await pretend(page, (p) => { p.say({ is: "waiting", waiting: [{ number: 450, who: "a2", title: "open the filter", tracks: [], cue: false, asked: "4 bars", lands: { at: 56, running: 56 }, held: false, needs: [], loading: [] }, { number: 451, who: "a2", title: "add Rain", tracks: [], cue: false, asked: "bar", held: true, needs: [], loading: ["a.wav"] }] }); });
  const [row, held] = [0, 1].map((i) => page.getByRole("list", { name: "About to land" }).getByRole("listitem").nth(i)) as [ReturnType<Page["locator"]>, ReturnType<Page["locator"]>];
  await row.getByText("in 4 bars").waitFor();
  await held.getByText("once its sound has loaded").waitFor();
  assert.equal(await page.getByRole("group", { name: "The next 8 bars" }).getByRole("button").count(), 1, "only what has a bar is on the strip");
  await pretend(page, (p) => { p.playback = { ...p.playback, turn: 2, place: { at: 45, running: 45 } }; p.say({ is: "playback", playback: p.playback }); });
  await row.getByText("in 3 bars").waitFor(); // the song has moved on, and nothing else has changed
  await pretend(page, (p) => { p.refusal = { wrong: "It has landed", fix: "Undo it instead" }; });
  await row.getByRole("button", { name: /^Cancel/ }).click();
  await row.getByRole("alert").getByText("It has landed. Undo it instead.").waitFor();
  await row.getByRole("button", { name: "Close" }).click();
  await row.getByRole("alert").waitFor({ state: "detached" });
});

test("what dawai can't do yet is off, says so, and does nothing", async () => {
  for (const view of ["Song", "Clips"]) {
    const { page } = await gallery.open(`view=${view}&pretend`);
    for (const name of ["Solo Bass", "Keep what I’m hearing", "Stop agents", "Swing", ...(view === "Clips" ? ["Stop Bass", "Stop all", "Launch row 1", "Put in the song"] : ["Launch Reply"])]) {
      if (name === "Swing" && view === "Song") continue; // no track is open
      const button = page.getByRole("button", { name, exact: true });
      assert.deepEqual([name, await button.getAttribute("aria-disabled"), await button.getAttribute("title")], [name, "true", "dawai can’t do this yet."]);
      await button.focus();
      assert.ok(await button.evaluate((e) => e === document.activeElement), `${name} can be reached by keyboard`);
      await page.keyboard.press("Enter");
    }
    const dim = await page.evaluate(() => { const e = document.body.appendChild(document.createElement("i")); e.style.color = "var(--dim)"; const { color } = getComputedStyle(e); e.remove(); return color; });
    assert.ok(await page.locator("[data-cannot]:visible").count() > 5);
    assert.deepEqual(await page.locator("[data-cannot]").evaluateAll((all) => [...new Set(all.map((e) => { const s = getComputedStyle(e); return [s.color, s.boxShadow, s.backgroundColor].join(" "); }))]), [`${dim} none rgba(0, 0, 0, 0)`], "only dim words");
    // On the day it works nothing moves.
    const moved = await page.locator("[data-cannot]").evaluateAll((all) => { const at = () => all.map((e) => JSON.stringify(e.getBoundingClientRect())).join(); const was = at(); all.forEach((e) => e.removeAttribute("data-cannot")); const now = at(); all.forEach((e) => e.setAttribute("data-cannot", "true")); return was !== now; });
    assert.equal(moved, false);
    for (const gone of [page.locator(".ramp-box"), page.getByRole("button", { name: "Record moves" })]) assert.equal(await gone.count(), 0);
    if (view === "Clips") assert.equal(await page.getByRole("button", { name: /^Reply, Bass/ }).getAttribute("title"), "dawai can’t launch clips yet. This opens it below.");
    if (view === "Clips") { // for a track without any clip
      await pretend(page, (p) => { const all = [...p.song.values()], chords = all.find((x) => x.kind === "track" && x.name === "Chords")!; p.by("a2", ...all.flatMap((x) => (x.kind === "clip" && x.in === chords.id ? [{ remove: x.id }] : []))); });
      await page.locator(".clips .names").getByRole("button", { name: "Chords" }).click();
      assert.equal(await page.getByRole("button", { name: "Add a clip" }).getAttribute("title"), "dawai can’t do this yet.");
    }
    // Their keys name them, since nobody points at a button then. Twice is still one notice.
    const notice = page.locator(".notice");
    await page.locator("body").press("s");
    await page.keyboard.press("s");
    await says(page, "dawai can’t solo tracks yet.");
    await page.keyboard.press("Meta+.");
    await page.keyboard.press("Meta+.");
    await says(page, "dawai can’t stop agents yet.");
    assert.deepEqual(await notice.allInnerTexts(), ["dawai can’t stop agents yet."]);
    assert.deepEqual(await asked(page), []);
    await pretend(page, (p) => { p.playback = { ...p.playback, playing: true }; p.say({ is: "playback", playback: p.playback }); });
    await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
    await page.keyboard.press("Meta+.");
    await says(page, "dawai can’t stop agents yet. To stop the sound, press Pause.");
    await gallery.done(page);
  }
});

test("Ramp in a knob's menu is off, and without macros the column says there are none", async () => {
  const { page } = await open();
  await knob(page).press("ControlOrMeta+Enter");
  assert.equal(await page.getByRole("menuitem", { name: "Ramp…" }).getAttribute("title"), "dawai can’t do this yet.");
  await page.keyboard.press("Escape");
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "node" && x.is === "macro" ? [{ remove: x.id }] : []))));
  await page.locator(".macros").getByText("No macros yet.").waitFor();
});

test("the next 8 bars say what they're for until something has waited there", async () => {
  const { page } = await open(), what = page.getByText("What’s about to change shows up here, in the bar where it lands."), waits = (lands: boolean) => page.evaluate((lands) => { const { pretend: p } = window as unknown as Its; p.say({ is: "waiting", waiting: [{ number: 450, who: "a2", title: "open the filter", tracks: [], cue: false, asked: "4 bars", ...(lands && { lands: { at: 56, running: 56 } }), held: !lands, needs: [], loading: lands ? [] : ["a.wav"] }] }); }, lands);
  await what.waitFor();
  const place = () => what.evaluate((e) => { const a = e.getBoundingClientRect(), b = e.parentElement!.getBoundingClientRect(); return { middle: a.left + a.width / 2 - b.left - b.width / 2, over: Math.max(b.left - a.left, a.right - b.right, a.bottom - b.bottom), below: a.top - b.top }; });
  const { middle, over, below } = await place();
  assert.ok(Math.abs(middle) < 1 && over <= 0 && below > 18, "in the middle, under the numbers");
  await waits(false);
  await page.getByText("once its sound has loaded").waitFor();
  assert.equal(await what.count(), 1, "that one isn't on the strip");
  await waits(true);
  await what.waitFor({ state: "detached" });
  await pretend(page, (p) => p.say({ is: "waiting", waiting: [] }));
  await page.getByText("Nothing is waiting to land.").waitFor();
  await pretend(page, (p) => p.cut(true)); // another message takes its place for a while
  await page.getByText("Reconnecting to the sound…").waitFor();
  await pretend(page, (p) => { p.down = false; });
  await page.getByText("Reconnecting to the sound…").waitFor({ state: "detached" });
  assert.equal(await what.count(), 0, "it has been seen by now");
});

test("when it's heard later isn't said any more once dawai has stopped, is lost or has a fault", async () => {
  for (const how of ["stopping", "lost", "fault"] as const) {
    const { page } = await open("later"), later = page.locator(".notice", { hasText: "You’ll hear Moss’s change" });
    await later.waitFor();
    await page.evaluate((how) => { const { pretend: p } = window as unknown as Its; if (how === "fault") return p.say({ is: "fault", wrong: "It can't go on", fix: "Quit dawai" }); if (how === "stopping") p.say({ is: "stopping" }); p.cut(true); }, how);
    await page.locator(".road").getByRole("alert").waitFor();
    await later.waitFor({ state: "detached" });
    await gallery.done(page);
  }
});

test("a change made while it plays: said once after each Play, whose it is, and a button from then on", async () => {
  const { page } = await open("later"), button = page.getByRole("button", { name: "Not heard yet" });
  await says(page, "You’ll hear Moss’s change after you pause and press Play again.");
  await button.click();
  await page.getByText("Some changes were made while the song was playing. You’ll hear them after you pause and press Play again.").waitFor();
  await page.keyboard.press("Escape");
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  assert.equal((await asked(page)).length, 1, "the change was made");
  assert.deepEqual((await page.locator(".notice").allInnerTexts()).filter((text) => !text.startsWith("You’ll hear Moss’s change")), [], "nothing is said for the next change");
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await button.click();
  await page.getByText("You’ll hear them when you press Play.").waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await button.waitFor({ state: "detached" });
  // The person's own, after the next Play.
  await pretend(page, (p) => { p.playback.unheard = true; p.say({ is: "playback", playback: p.playback }); });
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await says(page, "You’ll hear this after you pause and press Play again.");
});

test("not saved: always there, and its panel says what that means", async () => {
  for (const [scene, says] of [["", ""], ["stopped", "dawai has stopped"], ["away", "Can’t reach dawai"]] as const) {
    const { page } = await open(scene);
    if (says) await page.getByText(says, { exact: true }).waitFor(); // it comes a moment later, and what's open could close then
    await page.getByRole("button", { name: "Not saved" }).click();
    await page.getByText("dawai can’t save yet. When dawai stops, everything you and agents did here is gone.").waitFor();
    await gallery.done(page);
  }
  const { page } = await open();
  await pretend(page, (p) => p.say({ is: "saving", saving: { saving: "yes" } }));
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
});

test("the connection breaks: said after a moment, and back again everything is where it was", async () => {
  const { page } = await open("", "&open=bass"), lost = page.getByText("Reconnecting to the sound…"), view = () => page.locator(".song").evaluate((e) => [e.scrollTop, document.querySelectorAll(".inside").length, document.querySelector(".ruler-strip")!.textContent]);
  await page.locator(".song").evaluate((e) => { e.scrollTop = 40; });
  await page.keyboard.press("+");
  await frames(page);
  const was = await view();
  await pretend(page, (p) => p.cut(true));
  await lost.waitFor();
  await pretend(page, (p) => { p.by("a2", { set: "song", field: "name", now: "New" }); p.down = false; });
  await lost.waitFor({ state: "detached" });
  await frames(page);
  assert.deepEqual(await view(), was);
  assert.equal(await page.locator(".notice").count(), 0, "nothing to say");
});

test("a double-click and the drag after it are two changes to take back", async () => {
  const { page } = await open(), reads = (what: string) => page.waitForFunction((what) => document.querySelector('[role="slider"][aria-label="Energy"]')!.getAttribute("aria-valuetext") === what, what);
  await knob(page).dblclick();
  await reads("0 %");
  await turn(page, 30);
  await page.mouse.up();
  await page.waitForFunction(() => document.querySelector('[role="slider"][aria-label="Energy"]')!.getAttribute("aria-valuetext") !== "0 %");
  await page.waitForFunction(() => new Set((window as unknown as Its).pretend.heard.map((m) => (m.is === "edit" ? m.group : undefined)).filter(Boolean)).size === 2);
  await page.keyboard.press("Control+z");
  await reads("0 %");
  await page.keyboard.press("Control+z");
  await reads("35 %");
});

test("the connection breaks while someone goes through the window by keyboard: they don't start again from the top", async () => {
  // One that stays and is off, and one that goes.
  for (const [name, back] of [["Mute Bass", true], ["Keep what I’m hearing", false]] as const) {
    const { page } = await open(), at = page.getByRole("button", { name, exact: true }), lost = page.getByText("Reconnecting to the sound…");
    await at.focus();
    // All that Tab gets to from there on, in the order it's on the page.
    const next = await at.evaluateHandle((from) => { const all = [...document.querySelectorAll<HTMLElement>("button, input, select, textarea, [tabindex]")]; return all.slice(all.indexOf(from as HTMLElement) + 1); });
    await pretend(page, (p) => p.cut(true));
    await lost.waitFor();
    await page.keyboard.press("Tab");
    const went = await page.evaluate((next) => { const now = document.activeElement as HTMLElement; return { on: next.includes(now), first: next.find((e) => e.isConnected && e.tabIndex >= 0 && !e.closest("[inert]") && e.checkVisibility({ visibilityProperty: true })) === now, is: now.outerHTML.slice(0, 160) }; }, next);
    assert.deepEqual([went.on, went.first], [true, true], `${name}: ${went.is}`);
    // Without another key, it's where it was once dawai is back.
    const again = (await open()).page, there = again.getByRole("button", { name, exact: true });
    await there.focus();
    await pretend(again, (p) => p.cut(true));
    await again.getByText("Reconnecting to the sound…").waitFor();
    await pretend(again, (p) => { p.down = false; });
    await again.getByText("Reconnecting to the sound…").waitFor({ state: "detached" });
    if (back) assert.equal(await there.evaluate((e) => e === document.activeElement), true, name);
    await again.keyboard.press("Tab");
    // Those that went come back as new ones, so there it's the first of them, and not the top of the page.
    await again.getByRole("button", { name: back ? "Solo Bass" : "Stop agents", exact: true }).and(again.locator(":focus")).waitFor();
    await gallery.done(page);
    await gallery.done(again);
  }
});

test("the connection breaks during a drag: one notice, and the knob is as dawai has it", async () => {
  const { page } = await open("broken");
  await turn(page, 30);
  await page.mouse.up();
  await says(page, "The connection broke while you were changing “Energy”. Check whether it happened.");
  assert.equal(await page.locator(".notice").count(), 1);
  assert.equal(await knob(page).getAttribute("aria-valuetext"), "35 %");
});

test("dawai stopped: it says what's gone, and only once", async () => {
  const { page } = await open("stopped");
  await page.getByText("This song wasn’t saved, so everything you and agents did is gone. Open dawai again to start it.").waitFor();
  assert.equal(await page.getByText("Something went wrong").count() + await page.getByRole("button", { name: "Start it again" }).count(), 0);
  assert.deepEqual(await page.locator(".launch, .button.solo").evaluateAll((all) => [...new Set(all.map((e) => getComputedStyle(e).boxShadow))]), ["none"], "only words, with no outlines");
  await pretend(page, (p) => { p.run = "another"; p.down = false; });
  await page.getByText("dawai has stopped").waitFor({ state: "detached" });
  assert.equal(await page.locator(".notice").count(), 0);
  // Too quick to have been seen: then it's said afterwards.
  await pretend(page, (p) => p.restart([...p.song.values()]));
  await says(page, "dawai stopped and started again. Everything you and agents did before that wasn’t saved, and is gone.");
});

test("dawai is away for long: it says only what it knows, and takes it back when dawai is there again", async () => {
  const { page } = await open("away"), says = page.getByText("This window keeps trying. If you still hear music, leave dawai open. If it has stopped, everything you and agents did is gone, because this song wasn’t saved.");
  await says.waitFor();
  await page.getByText("Can’t reach dawai", { exact: true }).waitFor();
  assert.equal(await page.getByText("dawai has stopped").count(), 0);
  await pretend(page, (p) => { p.down = false; });
  await says.waitFor({ state: "detached" });
  assert.equal(await page.locator(".notice").count(), 0);
});

test("what the window says about dawai is read aloud, and fits in the smallest window", async () => {
  for (const ask of ["pretend=lost", "pretend=away", "pretend=stopped", "pretend=fault", "pretend=fault&quit", "pretend=other", "pretend=other&quit", "state=starting&unsaved", "state=stopped&unsaved"]) {
    const { page } = await gallery.open(`view=Song&${ask}`), says = page.locator(".road").getByRole("alert");
    await page.setViewportSize({ width: 1080, height: 900 });
    await says.waitFor();
    const cut = await says.evaluate((e) => { const box = e.closest(".road")!.getBoundingClientRect(); return [...e.children].filter((x) => { const b = x.getBoundingClientRect(); return b.top < box.top || b.bottom > box.bottom || b.right > box.right; }).map((x) => x.textContent); });
    assert.deepEqual(cut, [], ask);
    await gallery.done(page);
  }
});

test("another version, or a fault in dawai: no song, and nothing that says there isn't one", async () => {
  // The fault's title is in dawai's own words.
  for (const [scene, says] of [["fault", "The song can’t be changed any more, because of a fault in dawai"], ["other", "dawai was updated while it was running"], ["fault", "Any music goes on until you quit dawai. Then open it again. This song wasn’t saved, so everything you and agents did is gone."]] as const) {
    const { page } = await open(scene);
    await page.getByText(says).waitFor();
    for (const gone of [page.getByText("No tracks yet"), page.getByText("No players yet."), page.getByRole("timer"), page.locator(".people .name")]) assert.equal(await gone.count(), 0);
    await page.keyboard.press("2");
    assert.equal(await page.getByText("No tracks yet").count(), 0);
    await gallery.done(page);
  }
});

test("a fault, and then it's quit as the message says: still nothing that says the song is empty", async () => {
  const { page } = await open("fault");
  await page.getByText("because of a fault in dawai").waitFor();
  await pretend(page, (p) => { p.say({ is: "stopping" }); p.cut(true); });
  await page.getByText("dawai has stopped").waitFor();
  for (const view of ["1", "2", "3"]) {
    await page.keyboard.press(view);
    for (const gone of [page.getByText("No tracks yet"), page.getByText("Nothing selected"), page.getByText("bpm"), page.getByRole("timer")]) assert.equal(await gone.count(), 0);
  }
});

test("how to quit is said wherever that's what to do, once this window has been told how", async () => {
  const how = "To quit dawai, press Control C in the Terminal window you started it from.";
  for (const scene of ["fault", "other"]) {
    const { page } = await open(scene, "&quit");
    await page.locator(".road").getByRole("alert").getByText(how).waitFor();
    if (scene === "fault") {
      await page.getByRole("button", { name: "Not saved" }).click();
      await page.getByRole("dialog", { name: "Not saved" }).getByText(how).waitFor();
    }
    await gallery.done(page);
  }
});

test("Cmd S says whether the song is saved, and the browser doesn't save the page", async () => {
  const { page } = await open(), press = (on = page) => on.evaluate(() => { const e = new KeyboardEvent("keydown", { key: "s", metaKey: true, bubbles: true, cancelable: true }); document.body.dispatchEvent(e); return e.defaultPrevented; });
  assert.equal(await press(), true);
  await says(page, "dawai can’t save yet. When dawai stops, everything you and agents did here is gone.");
  await pretend(page, (p) => p.say({ is: "saving", saving: { saving: "yes" } }));
  assert.equal(await press(), true);
  await says(page, "Saved. dawai also saves by itself as you go.");
  assert.equal(await page.locator(".notice").count(), 1);
  // Also from a field, which keeps its other keys.
  const field = (await open()).page;
  await field.getByRole("slider", { name: "Energy" }).click({ button: "right" });
  await field.getByRole("menuitem", { name: "Rename" }).click();
  assert.equal(await field.evaluate(() => { const e = new KeyboardEvent("keydown", { key: "s", metaKey: true, bubbles: true, cancelable: true }); document.activeElement!.dispatchEvent(e); return document.activeElement!.matches("input") && e.defaultPrevented; }), true);
  await says(field, "dawai can’t save yet.");
  const stopped = (await open("stopped")).page;
  await stopped.getByText("dawai has stopped").waitFor();
  assert.equal(await press(stopped), true);
  await frames(stopped);
  assert.equal(await stopped.locator(".notice").count(), 0, "the message there says it already");
});

const cmdS = (page: Page) => page.evaluate(() => { document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "s", metaKey: true, bubbles: true, cancelable: true })); });
const PANEL = "The disk is full. Make room, and dawai saves again by itself. If you quit dawai now, your last changes are gone.";

test("Cmd S says that it's saved only once dawai has answered, and asks once", async () => {
  const { page } = await open("saves"), asked = () => page.evaluate(() => (window as unknown as { pretend: Pretend }).pretend.heard.filter((m) => m.is === "save").length);
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(page, (p) => { p.holding = true; });
  await cmdS(page);
  await cmdS(page);
  await frames(page);
  assert.equal(await page.locator(".notice").count(), 0);
  assert.equal(await asked(), 1);
  await pretend(page, (p) => { p.holding = false; p.answer(); });
  await says(page, "Saved. dawai also saves by itself as you go.");
  const before = await asked();
  await cmdS(page);
  await page.waitForFunction((n) => (window as unknown as { pretend: Pretend }).pretend.heard.filter((m) => m.is === "save").length === n + 1, before);
});

test("Cmd S, a change, and Cmd S again before the first is answered: only the second answer counts", async () => {
  const { page } = await open("saves"), heard = () => page.evaluate(() => (window as unknown as { pretend: Pretend }).pretend.heard.map((m) => m.is).filter((is) => is === "save" || is === "edit"));
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(page, (p) => { p.holding = true; });
  await cmdS(page);
  await page.getByRole("button", { name: /^Mute/ }).first().click();
  await cmdS(page);
  await pretend(page, (p) => p.answer(1));
  await page.waitForFunction(() => (window as unknown as { pretend: Pretend }).pretend.heard.at(-1)!.is === "save");
  await frames(page);
  assert.deepEqual([await heard(), await page.locator(".notice").count()], [["save", "edit", "save"], 0], "nothing is said yet");
  await pretend(page, (p) => p.answer());
  await says(page, "Saved. dawai also saves by itself as you go.");
});

test("another version of dawai: nothing about whether the song is saved, also if an earlier one had said so", async () => {
  const none = async (page: Page) => {
    await page.getByText("dawai was updated while it was running").waitFor();
    assert.deepEqual([await page.getByRole("button", { name: "Not saved" }).count(), await page.locator(".road").getByText(/saved|loses/).count()], [0, 0]);
  };
  await none((await open("other")).page);
  for (const scene of ["", "saves"]) {
    const { page } = await open(scene);
    await page.getByRole("button", { name: "Not saved" }).waitFor({ state: scene ? "detached" : "visible" });
    await pretend(page, (p) => { p.version = 2; p.restart([...p.song.values()]); });
    await none(page);
    await gallery.done(page);
  }
});

test("saving fails by itself: said once, in red as long as it lasts, and it goes when saving works", async () => {
  const { page } = await open("failing"), notice = page.locator(".notice"), button = page.getByRole("button", { name: "Not saved" }), panel = page.getByRole("dialog", { name: "Not saved" });
  await says(page, "Your last changes couldn’t be saved. The disk is full. Make room, and dawai saves again by itself.");
  assert.ok(await button.locator(".not-saved").evaluate((e) => { const red = document.body.appendChild(document.createElement("i")); red.style.color = "var(--alarm)"; const is = getComputedStyle(e).color === getComputedStyle(red).color; red.remove(); return is; }), "in red");
  await notice.getByRole("button", { name: "Close" }).click();
  await pretend(page, (p) => p.say({ is: "saving", saving: { saving: "failing", why: "The disk is still full." } }));
  await frames(page);
  assert.equal(await notice.count(), 0, "not said again");
  await pretend(page, (p) => p.say({ is: "saving", saving: p.saving }));
  // Cmd S shows why, beside the words that are there already.
  await cmdS(page);
  await panel.getByText(PANEL).waitFor();
  assert.equal(await notice.count(), 0);
  await page.keyboard.press("Escape");
  await pretend(page, (p) => p.say({ is: "saving", saving: (p.saving = { saving: "yes" }) }));
  await button.waitFor({ state: "detached" });
  await pretend(page, (p) => p.say({ is: "saving", saving: (p.saving = { saving: "failing", why: "The disk is full." }) }));
  await says(page, "Your last changes couldn’t be saved. The disk is full.");
  await pretend(page, (p) => p.say({ is: "saving", saving: (p.saving = { saving: "yes" }) }));
  await notice.waitFor({ state: "detached" });
});

test("the “Not saved” panel opens: the message that says the same goes, and doesn't come back when it closes", async () => {
  for (const by of ["Cmd S", "pressing it"]) {
    const { page } = await open("failing"), notice = page.locator(".notice"), button = page.getByRole("button", { name: "Not saved" }), panel = page.getByRole("dialog", { name: "Not saved" });
    await notice.getByRole("button", { name: "Close" }).focus();
    if (by === "Cmd S") await cmdS(page); else await button.click();
    await panel.getByText(PANEL).waitFor();
    await notice.waitFor({ state: "detached" });
    await panel.locator(":focus").waitFor(); // the keyboard, which was on the message
    await page.keyboard.press("Escape");
    await panel.waitFor({ state: "hidden" });
    await frames(page);
    assert.equal(await notice.count(), 0);
    assert.equal(await button.evaluate((e) => e === document.activeElement), true, by);
    await gallery.done(page);
  }
});

test("Cmd S is refused before all is on a slow disk: it says why, until a save is done", async () => {
  const { page } = await open("saves"), refused = page.getByText("Not saved yet.");
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(page, (p) => { p.refusal = { wrong: "The disk is slow, so the last changes aren't on it yet. dawai is still saving them" }; });
  await cmdS(page);
  await says(page, "Not saved yet. The disk is slow, so the last changes aren’t on it yet. dawai is still saving them.");
  await cmdS(page);
  await refused.waitFor({ state: "detached" });
  await says(page, "Saved. dawai also saves by itself as you go.");
  // The same if saving failed a moment ago, and this one is done before dawai has said that it works again.
  await pretend(page, (p) => { p.say({ is: "saving", saving: { saving: "failing", why: "The disk is full." } }); });
  await says(page, "Your last changes couldn’t be saved. The disk is full.");
  await cmdS(page);
  await page.getByText("couldn’t be saved").waitFor({ state: "detached" });
  await says(page, "Saved. dawai also saves by itself as you go.");
});

test("the connection breaks after Cmd S: the window can't tell, until dawai answers", async () => {
  const { page } = await open("saves"), unsure = page.getByText("dawai didn’t answer, so this window can’t tell whether your song was saved.");
  await pretend(page, (p) => { p.holding = true; });
  await cmdS(page);
  await pretend(page, (p) => { p.cut(true); p.answer(); }); // the answer never gets here
  await unsure.waitFor();
  await pretend(page, (p) => { p.holding = false; p.down = false; });
  await says(page, "Saved. dawai also saves by itself as you go.");
  assert.equal(await unsure.count(), 0);
  await pretend(page, (p) => p.cut(true));
  await page.getByText("Reconnecting to the sound…").waitFor();
  await cmdS(page);
  await unsure.waitFor();
});

test("dawai stopped while saving worked, without saying so: the last changes may be gone, and that's said", async () => {
  const { page } = await open("saves");
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(page, (p) => p.restart([...p.song.values()]));
  await says(page, "dawai stopped and started again. Your song was saved, except perhaps your last changes.");
});

test("after a fault nobody says how saving went, so the window doesn't either", async () => {
  const { page } = await open("saves"), maybe = page.locator(".road").getByText("Your song is saved, except perhaps your last changes.");
  await page.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(page, (p) => p.say({ is: "fault", wrong: "The song can't be changed any more", fix: "Quit dawai" }));
  await page.getByText("The song can’t be changed any more").waitFor();
  await maybe.waitFor();
  await pretend(page, (p) => { p.say({ is: "stopping" }); p.cut(true); });
  await page.getByText("dawai has stopped").waitFor();
  await maybe.waitFor();
  // Without a fault, dawai has said how its last save went.
  const plain = (await open("saves")).page;
  await plain.getByRole("button", { name: "Not saved" }).waitFor({ state: "detached" });
  await pretend(plain, (p) => { p.say({ is: "stopping" }); p.cut(true); });
  await plain.locator(".road").getByText("Your song is saved. Open dawai again to start it.").waitFor();
});

test("dawai stopped while saving failed: the last changes are gone, not the song", async () => {
  const { page } = await open("failing");
  await says(page, "Your last changes couldn’t be saved.");
  await pretend(page, (p) => { p.saving = { saving: "yes" }; p.restart([...p.song.values()]); }); // the new one can save
  await says(page, "dawai stopped and started again. Your last changes couldn’t be saved, and are gone.");
  const away = (await open("failing")).page;
  await says(away, "Your last changes couldn’t be saved.");
  await pretend(away, (p) => { p.say({ is: "stopping" }); p.cut(true); });
  await away.locator(".road").getByText("Your last changes couldn’t be saved, and are gone. Open dawai again to start it.").waitFor();
  assert.equal(await away.locator(".notice").count(), 0, "said once");
});

test("dawai couldn't start: why, and what to do", async () => {
  const last = (await open("last")).page;
  await last.getByRole("alert").getByText("The last song couldn’t be opened").waitFor();
  assert.equal(await last.getByText("To try again").count(), 0);
  await last.getByRole("button", { name: "Open First song" }).click();
  await last.getByText("Opening your song…").waitFor();
  const { page } = await open("nostart");
  await page.getByRole("alert").getByText("Another dawai has this song open. Quit that one first. To try again, start dawai again in Terminal.").waitFor();
  assert.equal(await page.getByRole("button").count(), 0);
});

test("in Sound a level is in line with its track's cable", async () => {
  const { page } = await open();
  await page.keyboard.press("3");
  await page.locator(".sound-row .level").first().waitFor();
  const off = await page.locator(".sound-row").evaluateAll((all) => all.map((row) => { const [a, b] = [".wire", ".level .slot"].map((s) => row.querySelector(s)!.getBoundingClientRect()); return Math.abs(a!.top + a!.height / 2 - b!.top - b!.height / 2); }));
  assert.ok(off.length > 1 && off.every((d) => d <= 0.5), String(off));
});

test("S alone is still Solo", async () => {
  const { page } = await open();
  assert.equal(await page.evaluate(() => { const e = new KeyboardEvent("keydown", { key: "s", bubbles: true, cancelable: true }); document.body.dispatchEvent(e); return document.querySelectorAll(".notice").length; }), 0);
});

test("dawai doesn't say yet how loud a track is, so its level never looks silent", async () => {
  const { page } = await open();
  for (const view of ["1", "2", "3"]) {
    await page.keyboard.press(view);
    await page.locator(".level").first().waitFor();
    assert.deepEqual(await page.locator(".level").evaluateAll((all) => [...new Set(all.map((e) => e.classList.contains("unmetered")))]), [true], view);
  }
});

/** How many pictures were drawn anew while something was done. Putting a kept one back on the page, under the playhead, isn't
 *  counted: a kept picture's canvas is never on the page itself. */
const drawn = (page: Page, does: string) => page.evaluate(async (does) => {
  const seen: HTMLCanvasElement[] = [], real = CanvasRenderingContext2D.prototype.clearRect, frame = () => new Promise(requestAnimationFrame);
  for (let i = 0; i < 5; i++) await frame();
  CanvasRenderingContext2D.prototype.clearRect = function (...a) { if (!this.canvas.isConnected) seen.push(this.canvas); return real.apply(this, a); };
  new Function(`return (${does})(window.pretend)`)();
  for (let i = 0; i < 5; i++) await frame();
  CanvasRenderingContext2D.prototype.clearRect = real;
  return seen.length;
}, does);

test("in a song of 6,000 notes, a change draws again only the track it's on", async () => {
  const { page } = await open("large");
  const first = (is: string) => `(p) => { const all = [...p.song.values()], track = all.filter((x) => x.kind === "track" && x.id !== "main")[4].id, clip = all.find((x) => x.kind === "clip" && x.in === track && x.at !== undefined).id; ${is} }`;
  assert.equal(await drawn(page, first(`p.by("a2", { set: all.find((x) => x.kind === "note" && x.in === clip).id, field: "pitch", now: 90 });`)), 1);
  assert.equal(await drawn(page, first(`p.by("a2", { set: clip, field: "name", now: "Again" });`)), 1);
  assert.equal(await drawn(page, first(`p.by("a2", { set: all.find((x) => x.kind === "node" && x.in === track && x.is === "level").id, field: "set.level", now: -20 });`)), 0, "its level isn't in the picture");
  assert.equal(await drawn(page, `(p) => p.whole()`), 0, "the whole song again, just the same");
});

test("paused, the connected window draws nothing at all", async () => {
  const { page } = await open();
  const count = await page.evaluate(async () => {
    let n = 0;
    const real = CanvasRenderingContext2D.prototype.clearRect;
    for (let i = 0; i < 10; i++) await new Promise(requestAnimationFrame);
    CanvasRenderingContext2D.prototype.clearRect = function (...a) { n++; return real.apply(this, a); };
    for (let i = 0; i < 40; i++) await new Promise(requestAnimationFrame);
    return n;
  });
  assert.equal(count, 0);
});

test("a knob that's held in the Sound tab stays the same one when an agent takes away what's before it", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes"), patch = page.locator(".patch");
  await page.getByRole("group", { name: "Drums: sound" }).getByRole("button", { name: /^Hats/ }).click();
  type Records = [string, { kind: string; is?: string; name?: string; in?: string; set?: { cutoff?: number } }][];
  const records = () => pretend(page, (p) => [...p.song].filter(([, x]) => x.kind === "node") as unknown as Records);
  const before = await records(), named = (name: string) => before.find(([, x]) => x.name === name)![0], filterIn = (box: string) => before.find(([, x]) => x.in === box && x.is === "filter")![0];
  const hats = filterIn(named("Hats")), clap = filterIn(named("Clap"));
  const held = patch.locator(".stack", { has: page.getByRole("slider", { name: "Cutoff" }) }).nth(1).getByRole("slider", { name: "Cutoff" });
  await settled(page);
  const b = (await held.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 5, { steps: 2 });
  await pretend(page, (p) => {
    const all = [...p.song.values()] as unknown as { id: string; name?: string; in?: string; from?: string; to?: string }[], kick = all.find((x) => x.name === "Kick")!.id;
    const gone = new Set([kick, ...all.filter((x) => x.in === kick).map((x) => x.id)]);
    p.by("Moss", ...all.filter((x) => gone.has(x.from!) || gone.has(x.to!)).concat(all.filter((x) => gone.has(x.id)).reverse()).map((x) => ({ remove: x.id }) as never));
  });
  await patch.getByRole("button", { name: "Kick", exact: true }).waitFor({ state: "detached" });
  const turned = async () => { const now = new Map(await records()); return [hats, clap].map((id) => now.get(id)!.set!.cutoff !== new Map(before).get(id)!.set!.cutoff); };
  const halfway = new Map(await records()).get(hats)!.set!.cutoff;
  await page.mouse.move(x, y - 40, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  assert.deepEqual(await turned(), [true, false], "only Hats' filter");
  assert.notEqual(new Map(await records()).get(hats)!.set!.cutoff, halfway, "and it went on turning");
  assert.deepEqual(faults, []);
});

test("a Notes box shows only the knobs that something moves in the Sound tab, and all of them in its panel", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes"), patch = page.locator(".patch"), panel = page.locator(".box-panel");
  const steps = () => pretend(page, (p) => p.heard.flatMap((m) => (m.is === "edit" ? m.steps.map((s) => ("set" in s ? [(p.song.get(s.set as never) as unknown as { name: string }).name, s.field] : [])) : [])));
  for (const [track, box, says, shown] of [["Bass", "Notes box", "11 settings", []], ["Drums", "Hats", "10 more", ["Decay"]], ["Drums", "Clap", "11 settings", []]] as const) {
    const row = page.getByRole("group", { name: `${track}: sound` });
    await row.getByRole("button", { name: new RegExp(`^${box}`) }).click();
    const node = patch.locator(".node", { has: page.getByRole("button", { name: box, exact: true }) }), more = node.getByRole("button", { name: `${says.replace("more", "more settings")} of ${box}`, exact: true });
    assert.deepEqual([await node.getByRole("slider").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label"))), await more.innerText()], [shown, says]);
    assert.equal(await row.getByRole("button", { name: /settings/ }).count(), 0, "not in Sound's rows");
    if (shown.length) await node.getByRole("slider", { name: "Decay" }).press("ArrowUp");
    await more.click();
    assert.deepEqual([await panel.getAttribute("aria-label"), await panel.getByRole("slider").count()], [box, 11]);
    await page.keyboard.press("Escape");
    assert.equal(await patch.getByRole("button", { name: box, exact: true }).getAttribute("aria-pressed"), "true");
  }
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "edit"));
  assert.deepEqual(await steps(), [["Hats", "set.decay"]], "it turns its own setting, not the first");
  assert.deepEqual(faults, []);
});

test("a box that nobody has joined up isn't in Sound's row, and stands after the mixer without a cable, and takes its place once it's joined, in a hand that holds its neighbour", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=unjoined"), patch = page.locator(".patch"), row = page.getByRole("group", { name: "Bass: sound" });
  await row.getByRole("button", { name: /^Duck/ }).click();
  await settled(page);
  const says = (at: Locator) => at.locator(".node > [data-item]").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")!.replace(", moved by a macro", "")));
  assert.deepEqual(await says(row), ["Bass synth", "Saw", "Filter", "Duck"]);
  assert.deepEqual(await says(patch), ["Bass synth", "Saw", "Filter", "Inner filter, Not connected", "Duck", "Mixer", "New filter, Not connected", "Squash, Off, not connected"]);
  assert.equal(await patch.locator(".cable.sound").count(), 4, "synth, Saw, Filter, Duck, Mixer");
  /** Which boxes a cable goes behind, or stops at an end of. */
  const touched = () => patch.locator(".cable.sound").evaluateAll((all) => {
    const boxes = [...document.querySelectorAll<HTMLElement>('.patch [data-part="chain"]')].map((e) => [e.querySelector("b")!.textContent!, e.getBoundingClientRect()] as const);
    return all.map((e) => { const p = e as SVGPathElement, home = p.ownerSVGElement!.getBoundingClientRect(), long = p.getTotalLength(); return boxes.filter(([, r]) => Array.from({ length: 101 }, (_, i) => p.getPointAtLength((long * i) / 100)).some((q) => q.x + home.left > r.left - 1 && q.x + home.left < r.right + 1 && q.y + home.top > r.top && q.y + home.top < r.bottom)).map(([name]) => name).join(" to "); });
  });
  assert.deepEqual(await touched(), ["Bass synth to Saw", "Saw to Filter", "Filter to Duck", "Duck to Mixer"]);
  assert.equal(await patch.getByRole("button", { name: /^New filter/ }).getAttribute("title"), "Its sound doesn’t reach the mixer.");
  assert.equal(await page.locator(".sound .cable.control").count(), 2, "Energy's to the two filters in the rows, and none to New filter");
  await row.getByRole("button", { name: /^Duck/ }).press("ArrowRight");
  assert.ok(await row.getByRole("button", { name: /^Duck/ }).evaluate((e) => e === document.activeElement), "it's the last one there");
  // Moss joins the new filter up while a hand is on the Duck, which then changes places with it.
  const id = (name: string) => page.evaluate((name) => [...(window as unknown as Its).pretend.song.values()].find((x) => x.kind === "node" && x.name === name && (x as { in?: string }).in !== undefined)!.id, name);
  const added = await id("New filter"), before = await patch.getByRole("button", { name: "Duck", exact: true }).boundingBox();
  const knob = patch.locator(".node", { has: page.getByRole("button", { name: "Duck", exact: true }) }).getByRole("slider", { name: "Threshold" }), b = (await knob.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 10, { steps: 2 });
  await settled(page);
  await page.evaluate((added) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].filter((x) => x.kind === "cable") as unknown as { id: string; from: string; to: string; into: string }[], synth = [...p.song.values()].find((x) => x.kind === "node" && x.name === "Bass synth")!.id, out = cables.find((w) => w.from === synth)!;
    // From the synth into the new filter, and from there into the Duck.
    p.by("Moss", { set: out.id, field: "to", now: added } as never, { make: { id: "$1", kind: "cable", from: added, to: out.to, into: "sound" } } as never);
  }, added);
  await patch.getByRole("button", { name: "New filter", exact: true }).waitFor();
  await settled(page);
  assert.deepEqual(await says(patch), ["Bass synth", "Saw", "Filter", "Inner filter, Not connected", "New filter", "Duck", "Mixer", "Squash, Off, not connected"]);
  assert.deepEqual(await says(row), ["Bass synth", "Saw", "Filter", "New filter", "Duck"]);
  assert.equal(await page.locator(".sound .cable.control").count(), 3, "and Energy's cable to it");
  assert.ok((await patch.getByRole("button", { name: "Duck", exact: true }).boundingBox())!.x > before!.x + 50, "it has moved along");
  const halfway = await knob.getAttribute("aria-valuetext");
  await page.mouse.move(x, y - 40, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  const last = await knob.getAttribute("aria-valuetext");
  assert.notEqual(last, halfway, "it's still in the hand");
  const kept = (last: string) => page.waitForFunction((last) => `${([...(window as unknown as Its).pretend.song.values()].find((x) => x.kind === "node" && x.name === "Duck" && (x as unknown as { set?: { threshold?: number } }).set?.threshold !== undefined) as unknown as { set: { threshold: number } } | undefined)?.set.threshold} dB` === last, last);
  await kept(last!); // dawai has it too
  await page.mouse.move(x, y - 70, { steps: 3 });
  await settled(page);
  assert.equal(await knob.getAttribute("aria-valuetext"), last, "and let go when the hand lets go");
  assert.deepEqual(await touched(), ["Bass synth to Saw", "Saw to Filter", "Filter to New filter", "New filter to Duck", "Duck to Mixer"]);
  // With nothing going to its level, no thick cable goes there either.
  const thick = page.locator(".sound-row", { has: row }).locator(".wire");
  assert.equal(await thick.count(), 1);
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()] as unknown as { id: string; kind: string; name?: string; in?: string; is?: string; from?: string; to?: string }[];
    const bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id, mute = all.find((x) => x.in === bass && x.is === "mute")!.id, duck = all.find((x) => x.in === bass && x.name === "Duck")!.id;
    p.by("Moss", { remove: all.find((x) => x.kind === "cable" && x.from === duck && x.to === mute)!.id } as never);
  });
  await thick.waitFor({ state: "detached" });
  assert.deepEqual(await says(row), []);
  assert.equal(await page.locator(".sound-row .wire").count(), 2, "the others keep theirs");
  assert.deepEqual(faults, []);
});
