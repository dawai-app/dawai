// The top bar: what stands in it and in which order, the icons that are bright or dim, and Capture's panel.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

test("from Play to the panels, in order, with the words beside icons only in a wide window", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend&agents=0");
  const bar = page.locator(".topbar");
  await bar.getByRole("button", { name: "Agents", exact: true }).waitFor();
  const lefts = await Promise.all([".button.main", ".position", ".record button", ".keeps button", ".tempo .bpm", ".choices", ".volume", ".people", ".connect button", ".autoback button", ".stop-agents button", ".sides button"]
    .map(async (at) => (await bar.locator(at).first().boundingBox())!.x));
  assert.deepEqual(lefts, [...lefts].sort((a, b) => a - b));
  assert.match((await bar.locator(".tempo .facts").innerText()).trim(), /^\d+(\.\d+)? bpm$/, "only the tempo: the signature and the key are in its panel");
  const words = () => Promise.all([".record .word", ".keeps .word"].map((at) => bar.locator(at).isVisible()));
  assert.deepEqual(await words(), [true, true]);
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  assert.deepEqual(await words(), [false, false]);
  assert.equal(await bar.evaluate((e) => e.scrollWidth <= e.clientWidth), true);
  await bar.locator(".record button").press("Enter");
  await bar.getByRole("button", { name: "Ready to record" }).waitFor();
  await settled(page);
  assert.deepEqual(await words(), [true, false], "red means recording, so the word stays beside the dot");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Re-enable automation and Stop agents are dim with nothing to do, and bright when there is", async () => {
  const { page: quiet } = await gallery.open("view=Song&state=empty");
  const enable = (page: typeof quiet) => page.getByRole("button", { name: "Re-enable automation", exact: true }), stop = (page: typeof quiet) => page.getByRole("button", { name: "Stop agents" });
  await enable(quiet).waitFor();
  assert.equal(await enable(quiet).getAttribute("aria-disabled"), "true");
  assert.match((await stop(quiet).getAttribute("data-hint"))!, /Nothing is waiting or running/);
  assert.equal(await stop(quiet).getAttribute("aria-disabled"), null, "it can still be pressed");
  assert.deepEqual(await problems(quiet), []);
  await gallery.done(quiet);
  const { page } = await gallery.open("view=Song&state=off");
  await enable(page).waitFor();
  assert.equal(await enable(page).getAttribute("aria-disabled"), null);
  assert.match((await enable(page).getAttribute("data-hint"))!, /^Off for .+\.$/);
  assert.match(await enable(page).innerText(), /^[1-9]\d*$/, "how many are off");
  assert.equal((await stop(page).getAttribute("data-hint"))!, "(⌘.)");
  assert.deepEqual(await problems(page), []);
  await gallery.done(page);
});

test("Capture asks how many bars, says what they replace, and its own button does it", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=live");
  const panel = page.getByRole("dialog", { name: "Capture" });
  await page.locator(".topbar .keeps button").press("Enter");
  await panel.getByText(/^Bars 15–22\./).waitFor();
  assert.equal(await panel.getByRole("radio", { name: "8 bars" }).getAttribute("aria-checked"), "true");
  await panel.getByRole("radio", { name: "4 bars" }).press("Enter");
  await panel.getByText(/^Bars 19–22\./).waitFor();
  assert.deepEqual(await problems(page), []);
  await panel.getByRole("button", { name: "Capture" }).press("Enter");
  await page.locator(".notice", { hasText: "Captured the last 4 bars" }).waitFor();
  assert.equal(await panel.count(), 0);
  assert.deepEqual(faults, []);
});

test("with all that can stand in it at once, at 1080, the bar doesn't run over and what matters stays", async () => {
  const { page, faults } = await gallery.open("view=Song&state=tempo-agent&loop=on&soloed=bass&launched&unheard&unsaved=failing&connect&songs");
  await page.setViewportSize({ width: 1080, height: 600 });
  const bar = page.locator(".topbar");
  await bar.locator(".not-heard button").waitFor();
  await settled(page);
  assert.equal(await bar.evaluate((e) => e.scrollWidth <= e.clientWidth), true);
  const stays = [".button.main", ".position", ".not-saved", ".solo-note .button", ".loops button", ".tempo .bpm", ".tempo-back button", ".back-to-song button", ".not-heard button", ".connect button", ".pins-button button"];
  assert.deepEqual(await Promise.all(stays.map((at) => bar.locator(at).isVisible())), stays.map(() => true));
  // What had to give way last: the buttons keep their whole names, and the speaker opens the level.
  for (const name of ["Back to Song", "Back to 122", "Restart to hear"]) assert.equal(await bar.getByRole("button", { name, exact: true }).count(), 1, name);
  await bar.getByRole("button", { name: "Volume", exact: true }).press("Enter");
  await page.getByRole("dialog", { name: "Volume" }).getByRole("slider", { name: "Volume" }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in the fullest bar at 1080 it still doesn't run over while Record automation is on, ready or recording", async () => {
  for (const [paused, name] of [["&paused", "Ready to record"], ["", "Recording"]] as const) {
    const { page, faults } = await gallery.open(`view=Song&state=tempo-agent&loop=on&soloed=bass&launched&unheard&unsaved=failing&connect&songs${paused}`);
    await page.setViewportSize({ width: 1080, height: 600 });
    const bar = page.locator(".topbar");
    await bar.locator(".record button").press("Enter");
    await bar.getByRole("button", { name, exact: true }).waitFor();
    await settled(page);
    assert.equal(await bar.evaluate((e) => e.scrollWidth <= e.clientWidth), true, name);
    assert.deepEqual(await problems(page), [], name);
    assert.deepEqual(faults, [], name);
    await gallery.done(page);
  }
});

test("\"Not saved\" stands the bar's gap from \"Clear solo\"", async () => {
  const { page } = await gallery.open("view=Song&loop=on&soloed=bass&unsaved=failing&songs");
  const bar = page.locator(".topbar");
  await bar.locator(".not-saved").waitFor();
  await settled(page);
  const clear = (await bar.locator(".solo-note .button").boundingBox())!, saved = (await bar.getByRole("button", { name: /Not saved/ }).boundingBox())!;
  assert.ok(saved.x - clear.x - clear.width >= 6, `${saved.x - clear.x - clear.width}`);
  await gallery.done(page);
});

test("under the bars and beats, the time there by the song's own tempos: after a change, inside a glide and past an hour", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), place = page.getByRole("timer", { name: "Position" });
  const jumps = (at: number) => page.evaluate((at) => { const { pretend: p } = window as unknown as Its; p.playback = { ...p.playback, turn: p.playback.turn + 1, place: { at, running: at } }; p.say({ is: "playback", playback: p.playback }); }, at);
  const reads = async (bars: string, time: string, spoken: string) => {
    await page.waitForFunction(([bars, time]) => document.querySelector(".position")!.textContent === bars && document.querySelector(".clock")!.textContent === time, [bars, time]);
    assert.equal(await place.locator(".unseen").textContent(), `, ${spoken}`);
  };
  // 120 from the start, 60 from bar 5, then from bar 9 a glide from 60 up to 120 at bar 13.
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "tempo", at: 16, bpm: 60, then: "hold" } }, { make: { id: "?u", kind: "tempo", at: 32, bpm: 60, then: "line" } }, { make: { id: "?v", kind: "tempo", at: 48, bpm: 120, then: "hold" } }));
  await jumps(0);
  await reads("1.1", "0:00", "0 minutes 0 seconds");
  await jumps(20);
  await reads("6.1", "0:12", "0 minutes 12 seconds");
  await jumps(40); // halfway up the glide: 8 s, 16 s, and 60 × ln 1.5 ÷ 3.75 = 6.5 s of it
  await reads("11.1", "0:30", "0 minutes 30 seconds");
  await jumps(7428);
  await reads("1858.1", "1:02:05", "1 hour 2 minutes 5 seconds");
  // It takes no room of its own: it starts where the bars do, under them, and the bar is no taller or wider.
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  const [bars, clock, bar] = await Promise.all([".position", ".clock", ".topbar"].map((s) => page.locator(s).boundingBox()));
  assert.equal(clock!.x, bars!.x);
  assert.ok(clock!.y >= bars!.y + bars!.height - 1 && clock!.y + clock!.height <= bar!.y + bar!.height);
  assert.equal(await page.locator(".topbar").evaluate((e) => e.scrollWidth <= e.clientWidth), true);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("your name is under \"You\": Return and leaving save it, Escape puts it back, and what couldn't be saved stays typed", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const panel = page.getByRole("dialog", { name: "You" }), field = panel.getByRole("textbox", { name: "Your name" });
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "your_name" ? [m.name] : [])));
  const you = page.locator(".people").getByRole("button", { name: "You" });
  assert.equal(await you.getAttribute("data-hint"), "Your name in songs");
  await you.press("Enter");
  await field.and(page.locator(":focus")).waitFor();
  assert.equal(await field.inputValue(), "Ana");
  // What dawai calls it, without the spaces, is what's said.
  await field.fill("  Robin ");
  await field.press("Enter");
  await page.locator(".notice", { hasText: "Your name is now “Robin”. Other songs get it when you open them." }).waitFor();
  assert.equal(await field.inputValue(), "Robin");
  // The same again, an empty one and Escape ask nothing.
  await field.fill("Robin ");
  await field.press("Enter");
  await field.fill(" ");
  await field.press("Enter");
  await panel.getByText("Type a name.").waitFor();
  assert.deepEqual(await problems(page), []); // it shuts the panel
  await you.press("Enter");
  await field.press("Escape");
  assert.equal(await field.inputValue(), "Robin");
  assert.equal(await panel.isVisible(), true);
  assert.deepEqual(await asked(), ["  Robin "]);
  // Another window's change shows, but not over what's being typed.
  const elsewhere = (name: string) => page.evaluate((n) => { const p = (window as unknown as Its).pretend; p.say({ is: "your_name", your_name: (p.yourName = n) }); }, name);
  await elsewhere("Kim");
  await page.waitForFunction(() => document.querySelector<HTMLInputElement>(".your-name input")!.value === "Kim");
  await field.fill("Sam");
  await elsewhere("Lou");
  await settled(page);
  assert.equal(await field.inputValue(), "Sam");
  // It can't be written: leaving saves too.
  await pretend(page, (p) => { p.nameUnwritten = "The disk is full"; });
  await field.press("Tab");
  await panel.getByText("Your name wasn’t changed. The disk is full.").waitFor();
  assert.equal(await field.inputValue(), "Sam");
  assert.equal((await asked()).at(-1), "Sam");
  await pretend(page, (p) => { p.nameUnwritten = undefined; });
  await field.press("Enter");
  await page.locator(".notice", { hasText: "Your name is now “Sam”." }).waitFor();
  assert.equal(await panel.locator(".problem").count(), 0);
  // Not reached: the field is off.
  await pretend(page, (p) => { p.cut(true); });
  await panel.locator(".your-name[inert]").waitFor();
  assert.deepEqual(faults.filter((f) => !/ERR_|connect/i.test(f)), []);
  await gallery.done(page);
  // A dawai that can't change it: only shown.
  const old = await gallery.open("view=Song&pretend");
  await pretend(old.page, (p) => { p.takes = p.takes.filter((t) => t !== "your_name"); p.cut(); });
  await old.page.locator(".people").getByRole("button", { name: "You" }).press("Enter");
  await old.page.getByRole("dialog", { name: "You" }).getByText("Ana", { exact: true }).waitFor();
  assert.equal(await old.page.getByRole("textbox", { name: "Your name" }).count(), 0);
  await gallery.done(old.page);
});
