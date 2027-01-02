// The window on a song that a program sends it: what a person does reaches the program, and what goes wrong is said.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, frames, knob, pretend, says, turn, type Its, capture } from "./pretending.ts";
import type { Id } from "../link/records.ts";
import { graphOf, wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const open = (scene = "", more = "") => gallery.open(`view=Song&pretend=${scene}${more}`);
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "hello" || m.is === "turn" ? [] : [m.is === "edit" || m.is === "let_go" ? { is: "edit", group: m.group } : { is: m.is }])) as { is: string; group?: string }[]);

test("the notice about an undo goes once that's redone, however it is", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice", { hasText: "Undone" });
  await turn(page, 20);
  await page.mouse.up();
  await page.keyboard.press("Control+z");
  await notice.waitFor();
  await page.getByRole("list", { name: "History" }).getByRole("button", { name: /^Redo/ }).click();
  await notice.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("a drag is one group, each drag another, and Cmd Z takes back the last", async () => {
  const { page, faults } = await open(), text = () => knob(page).getAttribute("aria-valuetext");
  for (const up of [20, 10]) { await turn(page, up); await page.mouse.up(); }
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() => new Set((window as unknown as Its).pretend.changes.map((m) => "group" in m && m.group)).size === 3); // the last one waits for the one before
  const groups = (await asked(page)).map((a) => a.group);
  assert.equal(new Set(groups).size, 3, String(groups));
  const last = await text(), e = await knob(page).elementHandle(), reads = (what: string) => page.waitForFunction(({ e, what }) => e!.getAttribute("aria-valuetext") === what, { e, what });
  assert.notEqual(last, "35 %");
  await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z");
  await reads("35 %"); // each drag whole
  const lines = page.getByRole("list", { name: "History" }).getByRole("listitem");
  await page.waitForFunction(() => [...document.querySelectorAll(".side .line.past")].filter((e) => e.textContent!.includes("undone by you")).length === 3);
  assert.equal(await lines.count(), 3, "a drag is one line, and its undo isn't another");
  assert.equal(await lines.getByRole("button", { name: /^Redo/ }).count(), 3);
  await page.keyboard.press("Control+Shift+z"); await page.keyboard.press("Control+Shift+z"); await page.keyboard.press("Control+Shift+z");
  await reads(last!);
  assert.deepEqual((await asked(page)).slice(-6).map((a) => a.is), Array(6).fill("undo"));
  assert.deepEqual(faults, []);
});

/** The music starts or stops, and this is who did it. The window has shown how it was before that, and shows this after it: of
 *  two that come while it draws, only the last would be news. */
const music = async (page: Page, playing: boolean, who?: string) => {
  const main = page.locator(".topbar .button.main:enabled");
  await main.waitFor();
  await page.evaluate(([playing, who]) => {
    const { pretend: p } = window as unknown as Its;
    p.playback = { ...p.playback, playing, turn: p.playback.turn + 1, by: playing ? who : undefined, stopped_by: playing ? undefined : who };
    p.say({ is: "playback", playback: p.playback });
  }, [playing, who] as const);
  await main.filter({ hasText: playing ? "Stop" : "Play" }).waitFor();
};

test("an agent starts the music: the button says Stop, all is lit as for your own Play, and one press stops it", async () => {
  const { page, faults } = await open(), main = page.locator(".topbar .button.main"), pause = page.getByRole("button", { name: "Stop", exact: true });
  const looks = () => main.evaluate((e) => [e.textContent, e.getBoundingClientRect().width, e.getAttribute("data-hint"), getComputedStyle(document.querySelector(".position")!).color]);
  await page.keyboard.press("3");
  await wholeSong(page);
  const lit = page.locator(".song-head > .track-name.playing");
  await page.keyboard.press("Space");
  await pause.waitFor();
  await lit.first().waitFor();
  const mine = await looks();
  await page.keyboard.press("Space");
  await lit.first().waitFor({ state: "detached" });
  await music(page, true, "a2");
  await says(page, "Moss started the music.");
  await pause.waitFor();
  await lit.first().waitFor();
  assert.deepEqual(await looks(), mine);
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  await page.locator(".notice", { hasText: "the music" }).waitFor({ state: "detached" });
  assert.deepEqual((await asked(page)).map((a) => a.is), ["play", "pause", "pause"]);
  assert.deepEqual(faults, []);
});

test("a notice says which agent started or stopped the music: one at a time, with no button, and none for a person, a jump or a connection that's back", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice", { hasText: "the music" }), gone = () => notice.waitFor({ state: "detached" });
  await music(page, true, "a2");
  await says(page, "Moss started the music.");
  await music(page, false, "a2");
  await says(page, "Moss stopped the music.");
  assert.equal(await notice.count(), 1);
  assert.equal(await notice.getByRole("button").count(), 0);
  // Your own Play takes it away, and is no news.
  await page.keyboard.press("Space");
  await gone();
  await answered(page); // or its answer comes after the stop, and it plays again
  await music(page, false, "a9");
  await says(page, "An agent stopped the music.");
  await music(page, true, "p1");
  await gone();
  await music(page, false);
  await music(page, true, "a2");
  await says(page, "Moss started the music.");
  // While the connection is broken nobody knows, and after it only what's new is said.
  await pretend(page, (p) => p.cut(true));
  await gone();
  await pretend(page, (p) => { p.down = false; });
  await page.getByRole("button", { name: "Stop", exact: true }).and(page.locator(":enabled")).waitFor();
  await answered(page);
  await pretend(page, (p) => { p.playback = { ...p.playback, turn: p.playback.turn + 1, place: { ...p.playback.place, at: 0 } }; p.say({ is: "playback", playback: p.playback }); }); // a jump
  await answered(page);
  assert.equal(await notice.count(), 0);
  // What nobody saw is no news either, and the button is right: a stop and a start within one drawing, and a stop while the
  // connection was broken.
  const main = page.locator(".topbar .button.main:enabled");
  await page.evaluate(() => {
    const { pretend: p } = window as unknown as Its;
    for (const its of [{ playing: false, stopped_by: "a2" }, { playing: true, by: "a2" }]) {
      p.playback = { ...p.playback, by: undefined, stopped_by: undefined, ...its, turn: p.playback.turn + 1 };
      p.say({ is: "playback", playback: p.playback });
    }
  });
  await answered(page);
  await main.filter({ hasText: "Stop" }).waitFor();
  await pretend(page, (p) => p.cut(true));
  await main.waitFor({ state: "detached" });
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: false, turn: p.playback.turn + 1, by: undefined, stopped_by: "a2" }; p.down = false; });
  await main.filter({ hasText: "Play" }).waitFor();
  await answered(page);
  assert.equal(await notice.count(), 0);
  assert.deepEqual(faults, []);
});

test("the song comes to its end: the playhead stays there and Play is offered again, and it's only read aloud", async () => {
  const { page, faults } = await open(), notice = page.locator(".notice"), aloud = page.getByRole("status").filter({ hasText: "The song has ended." });
  await music(page, true, "p1");
  await answered(page);
  await page.evaluate(() => {
    const { pretend: p } = window as unknown as Its;
    p.playback = { ...p.playback, playing: false, turn: p.playback.turn + 1, by: undefined, stopped_by: undefined, stopped: "ended", place: { ...p.playback.place, at: 128 } };
    p.say({ is: "playback", playback: p.playback });
  });
  await page.locator(".topbar .button.main:enabled").filter({ hasText: "Play" }).waitFor();
  await aloud.waitFor({ state: "attached" });
  await page.waitForFunction(() => document.querySelector(".position")!.textContent === "33.1");
  await answered(page);
  assert.equal(await notice.count(), 0);
  assert.deepEqual(await problems(page), []);
  await music(page, true, "p1");
  await aloud.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("play and pause, the place in the bar, and the ruler", async () => {
  const { page } = await open(), place = page.locator(".position");
  assert.equal(await place.innerText(), "11.1");
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await page.waitForFunction(() => document.querySelector(".position")!.textContent !== "11.1");
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  await page.locator(".ruler-strip").first().click({ position: { x: 3, y: 30 } });
  await page.waitForFunction(() => document.querySelector(".position")!.textContent === "1.1");
  assert.deepEqual((await asked(page)).map((a) => a.is), ["play", "pause", "play_marker", "jump"]);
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
  await refuse();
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
  const [row, held] = [1, 0].map((i) => page.getByRole("list", { name: "Upcoming changes" }).getByRole("listitem").nth(i)) as [ReturnType<Page["locator"]>, ReturnType<Page["locator"]>];
  await row.getByText("in 4 bars").waitFor();
  await held.getByText("when loaded").waitFor();
  await held.getByText("Waits for a.wav to load").waitFor();
  assert.equal(await page.getByRole("group", { name: "The next 8 bars" }).getByRole("button").count(), 2, "both are on the strip");
  await pretend(page, (p) => { p.playback = { ...p.playback, turn: 2, place: { at: 45, running: 45 } }; p.say({ is: "playback", playback: p.playback }); });
  await row.getByText("in 3 bars").waitFor(); // the song has moved on, and nothing else has changed
  await pretend(page, (p) => { p.refusal = { wrong: "It has landed", fix: "Undo it instead" }; });
  await row.getByRole("button", { name: /^Cancel/ }).click();
  await row.getByRole("alert").getByText("It has landed. Undo it instead.").waitFor();
  await row.getByRole("button", { name: "Close" }).click();
  await row.getByRole("alert").waitFor({ state: "detached" });
  await pretend(page, (p) => { p.refusal = { wrong: "no", why: "added_to_since", causes: [{ number: 451 }], causes_in_all: 1 }; });
  await row.getByRole("button", { name: /^Cancel/ }).click();
  await row.getByRole("alert").getByText("Not cancelled. “add Rain”, by Moss, needs it.").waitFor();
  await row.getByRole("button", { name: "Show it: add Rain, by Moss" }).click();
  await settled(page);
  assert.ok(await held.evaluate((e) => e === document.activeElement || e.contains(document.activeElement)), "it goes to that line");
});

test("solo is asked for, shows once dawai says so, and a soloed track that's removed is said", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  const solo = page.getByRole("button", { name: "Solo Bass" });
  const is = (on: boolean) => page.waitForFunction((on) => document.querySelector('[aria-label="Solo Bass"]')?.getAttribute("aria-pressed") === String(on), on);
  await solo.click();
  await is(true);
  await page.locator(".solo-note").waitFor();
  await solo.click();
  await is(false);
  await solo.click();
  await is(true);
  await page.getByRole("button", { name: "Clear solo" }).click();
  await is(false);
  assert.deepEqual((await asked(page)).map((a) => a.is), ["solo", "unsolo", "solo", "unsolo"]);
  // An agent removes one of two soloed tracks, and then the only one. Neither is selected.
  const remove = (name: string) => page.evaluate((name) => {
    const { pretend } = window as unknown as Its;
    pretend.by("a2", { remove: [...pretend.song.values()].find((x) => x.kind === "track" && x.name === name)!.id });
  }, name);
  await solo.click();
  await page.getByRole("button", { name: "Solo Chords" }).click();
  await answered(page);
  await remove("Chords");
  await says(page, "Moss removed “Chords”. Bass is still soloed.");
  await remove("Bass");
  await says(page, "Moss removed “Bass”. It was soloed, so the other tracks are heard again.");
  await page.locator(".solo-note").waitFor({ state: "detached" });
  // Brought back, it's soloed as it was.
  await page.getByRole("button", { name: "Undo theirs" }).click();
  await is(true);
  assert.deepEqual(faults, []);
});

test("Stop agents works from its button and from Cmd . while typing, and says what it ended", async () => {
  const { page, faults } = await open();
  await knob(page).waitFor();
  await pretend(page, (p) => { p.stopping = { cancelled: 3, ramps: 1, players: 2, stays: [] }; });
  await page.getByRole("button", { name: "Stop agents" }).click();
  await says(page, "Stopped 2 players and 1 fade, and cancelled 3 changes.");
  // In a field, which keeps the other keys for itself.
  await pretend(page, (p) => { p.stopping = { cancelled: 0, ramps: 0, players: 0, stays: [] }; });
  await knob(page).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Rename" }).click();
  const field = page.getByRole("textbox", { name: "Name of Energy" });
  await field.fill("Fi");
  await page.keyboard.press("Meta+.");
  await says(page, "Agents had nothing running.");
  assert.equal(await field.inputValue(), "Fi");
  assert.deepEqual((await asked(page)).map((a) => a.is), ["stop_agents", "stop_agents"]);
  // With its old name the field closes before the check's first Tab. With a new one it would be sent, and go from under a later Tab, which ends the walk.
  await field.fill("Energy");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("what dawai can't do yet is off, says so, and does nothing", async () => {
  for (const view of ["Song", "Clips"]) {
    const { page } = await gallery.open(`view=${view}&pretend`);
    // A dawai that can't launch: one that takes none of those requests.
    await knob(page).waitFor();
    await pretend(page, (p) => { p.takes = p.takes.filter((t) => !["launch", "stop", "back", "solo", "unsolo", "keep", "stop_agents", "ramp", "record"].includes(t)); p.cut(); });
    await page.waitForFunction(() => !(window as unknown as Its).dawai.known().takes.has("launch") && (window as unknown as Its).dawai.known().state === "on");
    await settled(page);
    for (const name of ["Solo Bass", "Capture", "Stop agents", ...(view === "Clips" ? ["Stop Bass", "Stop all", "Launch scene 1"] : ["Launch Reply"])]) {
      const button = page.getByRole("button", { name, exact: true });
      assert.deepEqual([name, await button.getAttribute("aria-disabled"), await button.getAttribute("data-hint")], [name, "true", "dawai can’t do this yet."]);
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
    for (const gone of [page.locator(".fade"), page.getByRole("button", { name: "Record automation" })]) assert.equal(await gone.count(), 0);
    if (view === "Clips") assert.equal(await page.getByRole("button", { name: /^Reply, Bass/ }).getAttribute("data-hint"), "dawai can’t launch clips yet. This opens it below.");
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
    await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
    await page.keyboard.press("Meta+.");
    await says(page, "dawai can’t stop agents yet. To stop the music, press Stop.");
    await gallery.done(page);
  }
});

test("\"Fade to…\" in a knob's menu is off, and without macros the pinned row says nothing is pinned", async () => {
  const { page } = await open();
  await knob(page).waitFor();
  // A dawai from before it took ramps.
  await pretend(page, (p) => { p.takes = p.takes.filter((t) => t !== "ramp"); p.cut(); });
  await page.waitForFunction(() => !(window as unknown as Its).dawai.known().takes.has("ramp") && (window as unknown as Its).dawai.known().state === "on");
  await settled(page);
  await knob(page).press("ControlOrMeta+Enter");
  assert.equal(await page.getByRole("menuitem", { name: "Fade to…" }).getAttribute("data-hint"), "dawai can’t do this yet.");
  await page.keyboard.press("Escape");
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "node" && x.is === "macro" ? [{ remove: x.id }] : []))));
  await page.locator(".pinned").getByText("Nothing pinned.").waitFor();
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

/** A ramp or a curve has moved it, and the knob still shows what's stored. One pixel or one key mustn't be a jump. */
test("a hand that takes a moving knob or level begins where it is, and Escape goes back there", async () => {
  const { page } = await open(), last = () => page.evaluate(() => { const m = (window as unknown as Its).pretend.heard.findLast((m) => m.is === "turn" || m.is === "let_go"); return m && !("back" in m) ? m.all[0]!.now : undefined; });
  const moves = (now: number, level: number) => page.evaluate(([now, level]) => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.place(0, 0, undefined, {}, { [all.find((x) => x.is === "macro" && x.name === "Energy")!.id]: { value: now! }, [all.find((x) => x.in === bass && x.is === "level")!.id]: { level: level! } });
  }, [now, level]);
  const drag = async (on: Locator, right: number, up: number) => { const b = (await on.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2; await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + right, y - up); await answered(page); };
  const level = page.getByRole("slider", { name: "Bass level" }).first(), near = (is: number | undefined, to: number, by: number) => assert.ok(is !== undefined && Math.abs(is - to) <= by, `${is}, not ${to}`);
  await moves(60, -50);
  await page.mouse.move(0, 0);
  // It goes on while the button is down and the hand still, and where it is then counts.
  const b = (await knob(page).boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await moves(70, -50);
  await page.mouse.move(x, y - 1);
  await answered(page);
  near(await last(), 70, 1);
  await page.mouse.move(x, y - 40);
  await answered(page);
  near(await last(), 95, 1); // 160 pixels from end to end
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered(page);
  assert.equal(await knob(page).getAttribute("aria-valuetext"), "Left at 35 %. Something else is moving it.", "the song has what it had");
  await moves(70, -50);
  await knob(page).press("ArrowUp");
  await answered(page);
  near(await last(), 71, 0.1);
  // Escape before any movement: nothing was turned, so nothing is asked for.
  const turns = () => pretend(page, (p) => p.heard.filter((m) => m.is === "turn" || m.is === "let_go").length), before = await turns();
  await moves(70, -50);
  const l = (await level.boundingBox())!;
  await page.mouse.move(l.x + l.width / 2, l.y + l.height / 2);
  await page.mouse.down();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await answered(page);
  assert.equal(await turns(), before);
  await drag(level, 1, 0);
  near(await last(), -50, 2);
  await page.mouse.up();
  await answered(page);
  await moves(71, -50);
  await level.press("ArrowRight");
  await answered(page);
  near(await last(), -49.3, 0.2);
});

test("a knob and a level show where they are while something moves them, and a hand that takes one ends that", async () => {
  const { page } = await open(), level = page.getByRole("slider", { name: "Bass level" }).first(), hand = () => knob(page).locator(".hand").getAttribute("d"), live = () => level.evaluate((e) => (e.dataset.live === undefined ? undefined : e.style.getPropertyValue("--live")));
  const moves = (now?: number) => page.evaluate((now) => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; is?: string; in?: string; name?: string; kind: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.place(0, 0, undefined, {}, now === undefined ? {} : { [all.find((x) => x.is === "macro" && x.name === "Energy")!.id]: { value: now }, [all.find((x) => x.in === bass && x.is === "level")!.id]: { level: -50 } });
  }, now);
  const still = [await hand(), await live()], says = [await knob(page).getAttribute("aria-valuetext"), await level.getAttribute("aria-valuetext")];
  assert.equal(still[1], undefined);
  await moves(80);
  await frames(page);
  const at = await hand();
  assert.notEqual(at, still[0]);
  assert.ok(Math.abs(Number(await live()) - 10 / 66) < 0.001, `${await live()}`);
  const words = async () => [await knob(page).getAttribute("aria-valuetext"), await level.getAttribute("aria-valuetext")];
  assert.deepEqual(await words(), says.map((stored) => `Left at ${stored}. Something else is moving it.`));
  await moves(90);
  await frames(page);
  assert.deepEqual(await words(), says.map((stored) => `Left at ${stored}. Something else is moving it.`), "a step isn't read out");
  assert.notEqual(await hand(), at);
  // The hand has the level now, and only that.
  const b = (await level.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 + 3, b.y + b.height / 2);
  await answered(page);
  assert.equal(await live(), undefined);
  assert.notEqual(await hand(), still[0]);
  await page.mouse.up();
  await moves();
  await frames(page);
  assert.deepEqual(await hand(), still[0]);
  assert.equal(await knob(page).getAttribute("aria-valuetext"), says[0]);
});

test("a change made while it plays: said once after each Play, whose it is, and a button from then on", async () => {
  const { page } = await open("later"), button = page.getByRole("button", { name: "Restart to hear" });
  await says(page, "You’ll hear Moss’s change after you stop and press Play again.");
  await button.click();
  await page.getByText("Some changes were made while the song was playing. You’ll hear them after you stop and press Play again.").waitFor();
  await page.keyboard.press("Escape");
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  assert.equal((await asked(page)).length, 1, "the change was made");
  assert.deepEqual((await page.locator(".notice").allInnerTexts()).filter((text) => !text.startsWith("You’ll hear Moss’s change")), [], "nothing is said for the next change");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await button.click();
  await page.getByText("You’ll hear them when you press Play.").waitFor();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await button.waitFor({ state: "detached" });
  await answered(page); // or the answer to Play takes away what comes next
  // The person's own, after the next Play.
  await pretend(page, (p) => { p.playback.unheard = true; p.say({ is: "playback", playback: p.playback }); });
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await says(page, "You’ll hear this after you stop and press Play again.");
});

test("a level and Mute in Song's header change that track, open or closed, and Clips and Sound show the same", async () => {
  const { page, faults } = await open();
  const levels = () => page.getByRole("slider", { name: /^(?!Master).+ level$/ }).evaluateAll((all) => all.map((e) => [e.getAttribute("aria-label"), e.getAttribute("aria-valuetext"), !!e.closest(".level.muted")].join()));
  const mute = page.getByRole("button", { name: "Mute Drums", exact: true });
  await page.getByRole("slider", { name: "Bass level" }).waitFor();
  const before = await levels();
  await page.getByRole("slider", { name: "Bass level" }).press("ArrowLeft");
  await mute.click();
  await answered(page);
  const after = await levels();
  assert.deepEqual(after.filter((l) => !before.includes(l)).map((l) => l.split(",")[0]), ["Drums level", "Bass level"]);
  assert.equal(await mute.innerText(), "Muted");
  assert.deepEqual(await problems(page), []);
  await page.locator("[data-track-name]", { hasText: /^Drums$/ }).click();
  await page.locator(".editor").waitFor();
  await settled(page);
  assert.equal(await mute.innerText(), "Muted");
  assert.deepEqual(await levels(), after);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("2");
  await page.locator(".strip").first().waitFor();
  assert.deepEqual(await levels(), after);
  // Sound has one track's level at a time, at the end of its graph.
  await page.keyboard.press("3");
  for (const track of ["Drums", "Bass"]) {
    await graphOf(page, track);
    await page.locator(".graph-end").getByRole("slider", { name: `${track} level` }).waitFor();
    assert.deepEqual(await levels(), after.filter((l) => l.startsWith(`${track} level`)), track);
  }
  assert.deepEqual(faults, []);
});

test("S alone is still Solo", async () => {
  const { page } = await open();
  assert.equal(await page.evaluate(() => { const e = new KeyboardEvent("keydown", { key: "s", bubbles: true, cancelable: true }); document.body.dispatchEvent(e); return document.querySelectorAll(".notice").length; }), 0);
});

test("a track's level shows how loud it is, on the scale of its handle", async () => {
  const { page } = await open();
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  const bass = await pretend(page, (p) => {
    const bass = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.place(p.playback.place.at, p.playback.place.running, undefined, { [bass]: [0.25, 0.5] });
    return bass;
  });
  assert.ok(bass);
  // -6 dB, from -60 to 6.
  await page.waitForFunction(() => [...document.querySelectorAll<HTMLElement>(".level .slot")].filter((e) => Math.abs(Number(e.style.getPropertyValue("--now")) - 54 / 66) < 0.001).length === 1);
  for (const view of ["1", "2", "3"]) {
    await page.keyboard.press(view);
    if (view === "3") await graphOf(page, "Bass");
    await page.locator(".level").first().waitFor();
    assert.deepEqual(await page.locator(".level").evaluateAll((all) => [...new Set(all.map((e) => e.classList.contains("unmetered")))]), [false], view);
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
  await wholeSong(page);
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
  await answered(page);
  assert.deepEqual(await turned(), [true, false], "only Hats' filter");
  assert.notEqual(new Map(await records()).get(hats)!.set!.cutoff, halfway, "and it went on turning");
  assert.deepEqual(faults, []);
});

test("a Notes box shows only the knobs that something moves in the Sound tab, and all of them in its panel", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes"), patch = page.locator(".patch"), panel = page.locator(".box-panel");
  const steps = () => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "let_go" ? m.all : m.is === "edit" ? m.steps : []).map((s) => ("set" in s ? [(p.song.get(s.set as never) as unknown as { name: string }).name, s.field] : []))));
  for (const [track, box, says, shown] of [["Bass", "Notes box", "11 settings", []], ["Drums", "Hats", "10 more", ["Decay"]], ["Drums", "Clap", "11 settings", []]] as const) {
    const row = page.getByRole("group", { name: `${track}: sound` });
    await wholeSong(page);
    assert.equal(await row.getByRole("button", { name: /settings/ }).count(), 0, "not on the whole song's cards");
    await row.getByRole("button", { name: new RegExp(`^${box}`) }).click();
    const node = patch.locator(".node", { has: page.getByRole("button", { name: `${box}, Notes box`, exact: true }) }), more = node.getByRole("button", { name: `${says.replace("more", "more settings")} of ${box}`, exact: true });
    assert.deepEqual([await node.getByRole("slider").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label"))), await more.innerText()], [shown, says]);
    if (shown.length) await node.getByRole("slider", { name: "Decay" }).press("ArrowUp");
    await more.click();
    assert.deepEqual([await panel.getAttribute("aria-label"), await panel.getByRole("slider").count()], [box, 11]);
    await page.keyboard.press("Escape");
    assert.equal(await patch.getByRole("button", { name: `${box}, Notes box`, exact: true }).getAttribute("aria-pressed"), "true");
  }
  await page.waitForFunction(() => (window as unknown as Its).pretend.changes.length > 0);
  assert.deepEqual(await steps(), [["Hats", "set.decay"]], "it turns its own setting, not the first");
  assert.deepEqual(faults, []);
});

test("a note is named by the song's key, and by the new one as soon as the key changes", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes"), patch = page.locator(".patch"), lowest = page.locator(".box-panel").getByRole("slider", { name: "Lowest" });
  await wholeSong(page);
  await page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Notes box/ }).click();
  await patch.getByRole("button", { name: "11 settings of Notes box", exact: true }).click();
  await pretend(page, (p) => {
    const all = [...p.song.values()] as unknown as { id: string; kind: string; is?: string; name?: string; in?: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.by("Moss", { set: all.find((x) => x.in === bass && x.is === "notes")!.id, field: "set.lowest", now: 44 } as never);
  });
  const reads = (text: string) => lowest.and(page.locator(`[aria-valuetext="${text}"]`)).waitFor();
  await reads("A♭2"); // in F minor
  await pretend(page, (p) => p.by("Moss", { set: "song", field: "key", was: "F minor", now: "E minor" } as never));
  await reads("G♯2");
  assert.deepEqual(faults, []);
});

test("a box that nobody has joined up isn't on its track's card, and stands after the mixer without a cable, and takes its place once it's joined, in a hand that holds its neighbour", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=unjoined"), patch = page.locator(".patch"), row = page.getByRole("group", { name: "Bass: sound" });
  const says = (at: Locator) => at.locator(".node > [data-item]").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")!.replace(", mapped", "")));
  await wholeSong(page);
  assert.deepEqual(await says(row), ["Bass synth, Notes box", "Saw, Sampler, No sample", "Filter, Filter", "Duck, Compressor"]);
  await row.getByRole("button", { name: /^Duck/ }).click();
  await settled(page);
  assert.deepEqual(await says(patch), ["Bass synth, Notes box", "Saw, Sampler, No sample, in Bass synth", "Filter, Filter, in Bass synth", "Inner filter, Filter, Not connected, in Bass synth", "Duck, Compressor", "New filter, Filter, Not connected", "Squash, Compressor, Off, not connected"]);
  assert.equal(await patch.locator(".cable.sound").count(), 4, "synth, Saw, Filter, Duck, Mixer");
  /** Which boxes a cable goes behind, or stops at an end of. */
  const touched = () => patch.locator(".cable.sound").evaluateAll((all) => {
    const boxes = [...document.querySelectorAll<HTMLElement>('.patch [data-part="chain"]')].map((e) => [e.querySelector("b")!.textContent!, e.getBoundingClientRect()] as const);
    return all.map((e) => { const p = e as SVGPathElement, home = p.ownerSVGElement!.getBoundingClientRect(), long = p.getTotalLength(); return boxes.filter(([, r]) => Array.from({ length: 101 }, (_, i) => p.getPointAtLength((long * i) / 100)).some((q) => q.x + home.left > r.left - 1 && q.x + home.left < r.right + 1 && q.y + home.top > r.top && q.y + home.top < r.bottom)).map(([name]) => name).join(" to "); });
  });
  assert.deepEqual(await touched(), ["Bass synth to Saw", "Saw to Filter", "Filter to Duck", "Duck to Level"]);
  assert.equal(await patch.getByRole("button", { name: /^New filter(?! on$)/ }).getAttribute("data-hint"), "Its sound doesn’t reach the mixer.");
  // Moss joins the new filter up while a hand is on the Duck, which then changes places with it.
  const id = (name: string) => page.evaluate((name) => [...(window as unknown as Its).pretend.song.values()].find((x) => x.kind === "node" && x.name === name && (x as { in?: string }).in !== undefined)!.id, name);
  const added = await id("New filter"), before = await patch.getByRole("button", { name: "Duck, Compressor", exact: true }).boundingBox();
  const knob = patch.locator(".node", { has: page.getByRole("button", { name: "Duck, Compressor", exact: true }) }).getByRole("slider", { name: "Threshold" }), b = (await knob.boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 10, { steps: 2 });
  await settled(page);
  await page.evaluate((added) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].filter((x) => x.kind === "cable") as unknown as { id: string; from: string; to: string; into: string }[], synth = [...p.song.values()].find((x) => x.kind === "node" && x.name === "Bass synth")!.id, out = cables.find((w) => w.from === synth)!;
    // From the synth into the new filter, and from there into the Duck.
    p.by("Moss", { set: out.id, field: "to", now: added } as never, { make: { id: "$1", kind: "cable", from: added, to: out.to, into: "sound" } } as never);
  }, added);
  await patch.getByRole("button", { name: "New filter, Filter", exact: true }).waitFor();
  await settled(page);
  assert.deepEqual(await says(patch), ["Bass synth, Notes box", "Saw, Sampler, No sample, in Bass synth", "Filter, Filter, in Bass synth", "Inner filter, Filter, Not connected, in Bass synth", "New filter, Filter", "Duck, Compressor", "Squash, Compressor, Off, not connected"]);
  assert.ok((await patch.getByRole("button", { name: "Duck, Compressor", exact: true }).boundingBox())!.x > before!.x + 50, "it has moved along");
  const halfway = await knob.getAttribute("aria-valuetext");
  await page.mouse.move(x, y - 40, { steps: 5 });
  await page.mouse.up();
  await settled(page);
  const last = await knob.getAttribute("aria-valuetext");
  assert.notEqual(last, halfway, "it's still in the hand");
  const kept = (last: string) => page.waitForFunction((last) => `${([...(window as unknown as Its).pretend.song.values()].find((x) => x.kind === "node" && x.name === "Duck" && (x as unknown as { set?: { threshold?: number } }).set?.threshold !== undefined) as unknown as { set: { threshold: number } } | undefined)?.set.threshold} dB`.replace("-", "−") === last, last);
  await kept(last!); // dawai has it too
  await page.mouse.move(x, y - 70, { steps: 3 });
  await settled(page);
  assert.equal(await knob.getAttribute("aria-valuetext"), last, "and let go when the hand lets go");
  assert.deepEqual(await touched(), ["Bass synth to Saw", "Saw to Filter", "Filter to New filter", "New filter to Duck", "Duck to Level"]);
  // With nothing going to its level, no cable runs into it, and its card has nothing on the way.
  const cables = await patch.locator(".cable.sound").count();
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()] as unknown as { id: string; kind: string; name?: string; in?: string; is?: string; from?: string; to?: string }[];
    const bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id, mute = all.find((x) => x.in === bass && x.is === "mute")!.id, duck = all.find((x) => x.in === bass && x.name === "Duck")!.id;
    p.by("Moss", { remove: all.find((x) => x.kind === "cable" && x.from === duck && x.to === mute)!.id } as never);
  });
  await page.waitForFunction((n) => document.querySelectorAll(".graph-main .patch .cable.sound").length === n - 1, cables);
  assert.deepEqual(faults, []);
  await wholeSong(page);
  assert.deepEqual(await says(row), []);
});

test("a setting that holds a recording or words says what's in it, and is nothing to turn", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=recordings"), patch = page.locator(".patch"), box = (at: Locator, name: string) => at.locator(".node", { has: page.getByRole("button", { name: new RegExp(`^${name}(,|$)`) }) });
  await wholeSong(page);
  await page.getByRole("group", { name: "Vox: sound" }).getByRole("button", { name: "Cloud" }).click();
  await settled(page);
  const has = async (at: Locator) => [await at.getByRole("slider").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label"))), await at.locator(".holds").allInnerTexts().then((all) => all.map((x) => x.replace(/\s*\n\s*/g, ": ")))];
  assert.deepEqual(await has(box(patch, "Cloud")), [["Size"], ["Sample: Break 1", "Remark: Slow and wide"]]);
  assert.deepEqual(await has(box(patch, "Dust")), [["Size"], ["Sample: Nothing", "Remark: Nothing"]]);
  // They're read out, stand level with the knob's words, and don't reach out of the box.
  const words = box(patch, "Cloud").locator(".holds"), low = async (at: Locator) => at.evaluateAll((all) => all.map((e) => Math.round(e.getBoundingClientRect().bottom)));
  assert.equal(await words.locator("[aria-hidden]").count(), 0);
  assert.deepEqual((await low(words.first().locator(".reads")))[0], (await low(box(patch, "Cloud").locator(".knob:not(.holds) .reads")))[0]);
  // A long name goes on to the next line, and stays inside its box.
  const inside = await box(patch, "Shards").evaluate((e) => { const name = e.querySelector(".holds .reads")!, range = document.createRange(), r = e.getBoundingClientRect(); range.selectNodeContents(name); const all = [...range.getClientRects()]; return [name.textContent, new Set(all.map((x) => Math.round(x.top))).size > 1, all.every((x) => x.left >= r.left && x.right <= r.right && x.bottom <= r.bottom), e.scrollWidth <= e.clientWidth]; });
  assert.deepEqual(inside, ["Amen break, resampled at 174 and cut", true, true, true]);
  // The knob after a recording still turns its own setting, here and in the whole panel.
  await box(patch, "Cloud").getByRole("slider", { name: "Size" }).press("ArrowUp");
  await patch.getByRole("button", { name: /^Cloud(,|$)/ }).press("Enter");
  const panel = page.getByRole("group", { name: "Cloud", exact: true });
  await panel.waitFor();
  // Here the recording is chosen, in place of the words.
  assert.deepEqual(await has(panel), [["Size"], ["Remark: Slow and wide"]]);
  assert.equal(await panel.getByRole("combobox", { name: "Plays" }).inputValue(), "Break 1");
  await panel.getByRole("slider", { name: "Size" }).press("ArrowUp");
  await answered(page);
  assert.deepEqual(await page.evaluate(() => [...(window as unknown as Its).pretend.song.values()].filter((x) => x.kind === "node" && x.name === "Cloud").map((x) => { const { set } = x as unknown as { set: Record<string, unknown> }; return [Object.keys(set).sort(), Number(set.size) > 80]; })), [[["remark", "sample", "size"], true]]);
  assert.deepEqual(faults, []);
});

test("what was done before the window opened is listed by day, under the names of who did it, and isn't news", async () => {
  const { page, faults } = await open(), list = page.getByRole("list", { name: "History" });
  await pretend(page, (p) => {
    p.people = [...p.people, { id: "a9", name: "Juniper", person: false }]; // not here any more
    const day = (n: number) => { const d = new Date(); return new Date(d.getFullYear(), d.getMonth(), d.getDate() - n, 12).getTime(); };
    p.happened = ([[1, "a9", 40, "wrote the drums"], [2, "p1", 1, "turned the bass down"], [3, "a9", 1, "opened the filter"], [4, "p1", 0, "named the song"]] as const).map(([edit, who, ago, title]) => ({ change: { edit, who, date: day(ago), bar: 9, title, undoes: [] } }));
    p.whole();
  });
  await list.getByText("named the song").waitFor();
  await settled(page);
  const rows = await list.getByRole("listitem").allInnerTexts();
  assert.equal(rows.length, 6);
  for (const [i, says] of [/^You\s[^]*named the song/, /^Yesterday$/, /^Juniper\s[^]*opened the filter/, /^You\s[^]*turned the bass down/, /^\w+day \d+ \w+( \d{4})?$/, /^Juniper\s[^]*wrote the drums/].entries()) assert.match(rows[i]!, says);
  assert.equal(await list.getByRole("button", { name: /^Undo/ }).count(), 4);
  assert.deepEqual([await page.locator(".notice").count(), await page.getByRole("button", { name: /new in What/ }).count()], [0, 0], "it isn't news");
  assert.equal(await page.locator(".topbar").getByText("Juniper").count(), 0, "who isn't here isn't at the top");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Keep: the press says what it did, Change asks again with the same words, and Undo takes it back", async () => {
  const { page, faults } = await open(), text = () => knob(page).getAttribute("aria-valuetext"), was = await text();
  // A turn stands in for what a Keep writes, so there's a line that Undo can take back.
  await turn(page, 20);
  await page.mouse.up();
  await answered(page);
  await pretend(page, (p) => {
    const number = p.number;
    p.keeping = (m) => {
      if (m.is !== "keep" && m.is !== "would_keep") return {};
      const keep = { moment: 40, bars: m.bars, from: 56, to: 56 + m.bars * 4, replaces: [{ track: "t10", clips: 3 }] };
      if (m.is === "would_keep") return { keep };
      p.say({ is: "keeps", keeps: [{ number, bars: m.bars }] });
      return { number, keep };
    };
  });
  await capture(page);
  await says(page, "Captured the last 8 bars as bars 15–22. They replaced 3 clips.");
  await page.getByRole("button", { name: "Change what was captured" }).first().click();
  const box = page.getByRole("dialog", { name: "Change what was captured" });
  await box.getByText(/^Bars 15–22\. Replaces 3 clips on /).waitFor();
  await box.getByLabel("How many").fill("4");
  await box.getByText(/^Bars 15–18\. Replaces 3 clips on /).waitFor();
  await box.getByLabel("How many").press("Enter");
  await says(page, "Captured the last 4 bars as bars 15–18. They replaced 3 clips.");
  await box.waitFor({ state: "detached" });
  await page.locator(".notice", { hasText: "Captured the last" }).getByRole("button", { name: "Undo" }).click();
  await page.waitForFunction(([knob, was]) => (knob as Element).getAttribute("aria-valuetext") === was, [await knob(page).elementHandle(), was] as const);
  assert.deepEqual((await asked(page)).map((a) => a.is).filter((is) => is !== "edit" && is !== "would_keep"), ["keep", "keep", "undo"]);
  assert.deepEqual(faults, []);
});

test("an agent that isn't known to be working is hollow among the top bar's names, and filled in a list", async () => {
  const { page } = await open(), filled = (where: Locator) => where.locator(".mark").evaluate((e) => getComputedStyle(e).fill !== "none");
  await pretend(page, (p) => p.by("a2", { set: [...p.song.values()].find((t) => t.kind === "track")!.id as Id, field: "name", now: "Low end" }));
  const line = page.getByRole("list", { name: "History" }).getByRole("listitem").filter({ hasText: "Moss" });
  await line.waitFor();
  assert.equal(await filled(page.locator(".people").getByRole("button", { name: "Moss" })), false);
  assert.equal(await filled(line), true);
});

test("turning automation back on: the notice counts what ended, and its line in What's happened names each", async () => {
  const { page, faults } = await open(), lines = page.getByRole("list", { name: "History" }).getByRole("listitem");
  await page.setViewportSize({ width: 1440, height: 640 });
  // Every cutoff and level is off: Moss's ramps are on their way, and one is yours.
  const many = await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, at = p.playback.place.running;
    const all = [...p.song.values()].flatMap((x) => (x.kind === "node" ? (x.is === "level" ? [{ set: x.id as Id, field: "set.level" }] : x.is === "filter" ? [{ set: x.id as Id, field: "set.cutoff" }] : []) : [])).slice(0, 20);
    p.say({ is: "taken", taken: (p.taken = all.map((t, i) => ({ ...t, by: i ? "a2" : "p1", back: "curve", does: "ramp", ends: at + 64 }))) });
    return all.length;
  });
  const press = page.getByRole("button", { name: "Re-enable automation", exact: true });
  await press.click();
  await page.getByText(`Automation is back on. ${many} fades ended.`).waitFor();
  const line = lines.filter({ hasText: "re-enabled automation. These ended: your fade on" });
  await line.waitFor();
  assert.equal((await line.innerText()).match(/fade on/g)!.length, many, "each is named");
  assert.equal(await line.getByRole("button").count(), 0, "it can't be undone");
  await page.locator(".autoback [data-cannot]").waitFor(); // nothing is left to turn on
  // An agent's says whose ramp it was, with no notice.
  await pretend(page, (p) => p.turnsOn({ by: "a2", ended: [{ ...p.turnedOn[0]!.ended[0]! }], left: [] }));
  await lines.filter({ hasText: /Moss re-enabled automation\. Your fade on .+ ended\.$/ }).waitFor();
  await settled(page);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Keep, then Play: Song shows, every track is back on the song, and it plays from the first kept bar", async () => {
  const { page, faults } = await open();
  // A turn stands in for what a Keep writes, so there's a line for it, under this number.
  await turn(page, 20);
  await page.mouse.up();
  await answered(page);
  await pretend(page, (p) => {
    const number = p.number;
    p.keeping = (m) => {
      if (m.is !== "keep") return {};
      p.say({ is: "keeps", keeps: [{ number, bars: m.bars }] });
      return { number, keep: { moment: 40, bars: m.bars, from: 56, to: 56 + m.bars * 4, replaces: [] } };
    };
  });
  await page.keyboard.press("2");
  await page.getByRole("button", { name: "Launch scene 1" }).click();
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await page.keyboard.press("Space"); // paused, so "back" is at once
  await capture(page);
  await says(page, "Captured the last 8 bars as bars 15–22. You’re still hearing Clips.");
  await asked(page);
  await page.getByRole("button", { name: "Play what was captured" }).click();
  await page.locator(".song").waitFor();
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await answered(page);
  // Clips isn't heard any more, so the notice stops saying so. The rest of it stays.
  const notice = page.locator(".notice", { hasText: "Captured the last" });
  await notice.getByText("Captured the last 8 bars as bars 15–22.", { exact: true }).waitFor();
  await notice.getByRole("button", { name: "Undo" }).waitFor();
  await notice.getByRole("button", { name: "Change what was captured" }).waitFor();
  assert.deepEqual((await asked(page)).slice(-3).map((a) => a.is), ["back", "jump", "play"]);
  assert.deepEqual(await pretend(page, (p) => [p.plays.length, p.playback.place.at, p.playback.playing]), [0, 56, true]);
  await settled(page);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a refused undo says why, and each Show it goes to the line of its change", async () => {
  const { page, faults } = await open(), happened = page.getByRole("list", { name: "History" });
  await turn(page, 20); await page.mouse.up(); // yours
  await answered(page);
  await pretend(page, (p) => {
    const track = [...p.song.values()].find((x) => x.kind === "track")!.id, mine = p.number;
    for (const name of ["Low end", "Sub"]) p.by("a2", { set: track, field: "name", now: name });
    p.refusal = { wrong: "it has changed since", fix: `Undo change ${mine + 2} first`, why: "changed_since", causes: [{ name: "Bass name", number: mine + 1, who: "a2" }, { name: "Bass name", number: mine + 2, who: "a2" }] };
  });
  const mine = happened.getByRole("listitem").nth(2);
  await mine.getByRole("button", { name: /^Undo/ }).click();
  const said = mine.getByRole("alert");
  await said.getByText("Not undone. It has changed since. Undo that first.").waitFor();
  assert.ok(!(await said.textContent())!.includes("Undo change"), "no numbers");
  for (const i of [1, 0]) {
    await said.getByRole("button", { name: "Show it: Bass name, by Moss" }).nth(i).click();
    await settled(page);
    assert.ok(await happened.getByRole("listitem").nth(1 - i).evaluate((e) => e === document.activeElement), "it goes to that line");
  }
  assert.deepEqual(await problems(page), []);
  await said.getByRole("button", { name: "Close" }).click();
  await said.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("Cmd Z refused says to undo the later change in History first, and Show it goes to its line", async () => {
  const { page, faults } = await open(), happened = page.getByRole("list", { name: "History" });
  await page.setViewportSize({ width: 1080, height: 720 });
  await turn(page, 20); await page.mouse.up(); // yours
  await answered(page);
  await pretend(page, (p) => {
    const track = [...p.song.values()].find((x) => x.kind === "track")!.id, mine = p.number;
    p.by("a2", { set: track, field: "name", now: "Low end" });
    p.refusal = { wrong: "Moss has added or connected something to it since", fix: `Undo change ${mine + 1} first`, why: "added_to_since", causes: [{ name: "Low end", number: mine + 1, who: "a2" }] };
  });
  await happened.getByRole("listitem").filter({ hasText: "Moss" }).waitFor();
  await page.keyboard.press("Control+z");
  const notice = page.locator(".notice", { hasText: "Not undone" });
  await notice.getByText("Moss has added or connected something to it since. In History, undo that first, then this one.").waitFor();
  await settled(page);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await notice.getByRole("button", { name: "Show it: Low end, by Moss" }).click();
  await settled(page);
  assert.ok(await happened.getByRole("listitem").nth(0).evaluate((e) => e === document.activeElement), "it goes to Moss's line");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("dawai is told that the person is at the window as it connects and at a press, but not twice within 30 seconds", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend"), told = () => pretend(page, (p) => p.here);
  await page.getByRole("slider", { name: "Volume" }).waitFor();
  await page.waitForFunction(() => (window as unknown as Its).pretend.here === 1);
  await page.keyboard.press("Shift");
  await page.mouse.click(5, 5);
  await settled(page);
  assert.equal(await told(), 1);
  await pretend(page, (p) => p.cut());
  await page.waitForFunction(() => (window as unknown as Its).pretend.here === 2);
  assert.deepEqual(faults, []);
});
