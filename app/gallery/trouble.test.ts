// What the window says when the connection breaks, and when dawai stops or can't start. Saving is in saving.test.ts.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { frames, knob, pretend, says, turn, type Its } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "", more = "") => gallery.open(`view=Song&pretend=${scene}${more}`);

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
  await page.waitForFunction(() => new Set((window as unknown as Its).pretend.changes.map((m) => "group" in m && m.group)).size === 2);
  await page.keyboard.press("Control+z");
  await reads("0 %");
  await page.keyboard.press("Control+z");
  await reads("35 %");
});

test("the connection breaks while someone goes through the window by keyboard: they don't start again from the top", async () => {
  // Four that stay and are off. Side by side, as each waits for the connection.
  await Promise.all(["Mute Bass", "Play", "Capture", "Stop agents"].map(async (name) => {
    const { page } = await open(), at = page.getByRole("button", { name, exact: true }), lost = page.getByText("Reconnecting to the sound…");
    await at.focus();
    // All that Tab gets to from there on, in the order it's on the page.
    const next = await at.evaluateHandle((from) => { const all = [...document.querySelectorAll<HTMLElement>("button, input, select, textarea, [tabindex]")]; return all.slice(all.indexOf(from as HTMLElement) + 1); });
    await pretend(page, (p) => p.cut(true));
    await lost.waitFor();
    await page.keyboard.press("Tab");
    const went = await page.evaluate((next) => { const now = document.activeElement as HTMLElement; const usable = next.find((e) => e.isConnected && e.tabIndex >= 0 && !e.closest("[inert]") && e.checkVisibility({ visibilityProperty: true }));
      // With nothing after it that can be used, Tab leaves the page, which is no start from the top either.
      return { on: usable ? next.includes(now) : now === document.body, first: (usable ?? document.body) === now, is: now.outerHTML.slice(0, 160) }; }, next);
    assert.deepEqual([went.on, went.first], [true, true], `${name}: ${went.is}`);
    // Without another key, it's where it was once dawai is back.
    const again = (await open()).page, there = again.getByRole("button", { name, exact: true });
    await there.focus();
    await pretend(again, (p) => p.cut(true));
    await again.getByText("Reconnecting to the sound…").waitFor();
    await pretend(again, (p) => { p.down = false; });
    await again.getByText("Reconnecting to the sound…").waitFor({ state: "detached" });
    assert.equal(await there.evaluate((e) => e === document.activeElement), true, name);
    await gallery.done(page);
    await gallery.done(again);
  }));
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
  assert.equal(await page.getByText("Something went wrong").count() + await page.getByRole("button", { name: "Restart dawai" }).count(), 0);
  assert.deepEqual(await page.locator(".launch, .button.solo").evaluateAll((all) => [...new Set(all.map((e) => getComputedStyle(e).boxShadow))]), ["none"], "only words, with no outlines");
  await pretend(page, (p) => { p.run = "another"; p.down = false; });
  await page.getByText("dawai has stopped").waitFor({ state: "detached" });
  assert.equal(await page.locator(".notice").count(), 0);
  // Too quick to have been seen: then it's said afterwards.
  await pretend(page, (p) => p.restart([...p.song.values()]));
  await says(page, "dawai restarted. Everything you and agents did before that wasn’t saved, and is gone.");
});

test("an agent opens another song: the window begins afresh, and nothing of the last one is left", async () => {
  const { page } = await open();
  // An agent comes, which is an ordinary notice about the last song. And another view is chosen.
  await pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Juno", person: false, is: "here" as const }]; p.say({ is: "people", people: p.people }); });
  await says(page, "Juno is here.");
  const view = (name: string) => page.getByRole("tablist", { name: "View" }).getByRole("tab", { name });
  await view("Clips").click();
  await pretend(page, (p) => { p.started = p.run; p.openedBy = "Moss"; p.before = "First song"; p.saving = { saving: "yes" }; p.song.set("song", { ...p.song.get("song")!, name: "Rain" } as never); p.restart([...p.song.values()]); });
  await says(page, "Moss opened “Rain”. “First song” is saved.");
  assert.equal(await page.locator(".notice").count(), 1, "only the new one");
  assert.equal(await page.title(), "Rain");
  assert.equal(await view("Song").getAttribute("aria-selected"), "true");
});

test("a drag that's held while another song opens changes nothing in it, and nor is what was selected", async () => {
  const { page } = await open(), clips = () => page.getByRole("tablist", { name: "View" }).getByRole("tab", { name: "Clips" }).click(), chosen = page.locator(".track-name[aria-pressed=true]");
  await clips();
  await page.locator(".track-name[aria-pressed]").last().click();
  const first = await page.locator(".track-name[aria-pressed]").first().innerText();
  assert.notEqual(await chosen.innerText(), first);
  await turn(page, 20);
  const edits = () => pretend(page, (p) => p.heard.filter((m) => ["edit", "turn", "let_go"].includes(m.is)).length), at = (await knob(page).boundingBox())!;
  assert.ok(await edits() > 0);
  await pretend(page, (p) => { p.started = p.run; p.openedBy = "Moss"; p.song.set("song", { ...p.song.get("song")!, name: "Rain" } as never); p.restart([...p.song.values()]); });
  await says(page, "Moss opened “Rain”.");
  const before = await edits();
  await page.mouse.move(at.x + 10, at.y - 60, { steps: 5 });
  await frames(page);
  await page.mouse.up();
  await frames(page);
  assert.equal(await edits(), before);
  await clips();
  assert.equal(await chosen.innerText(), first); // as in any song that's just opened
  // The next press counts again.
  await turn(page, 30);
  await page.mouse.up();
  await frames(page);
  assert.ok(await edits() > before);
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
  for (const [scene, says] of [["fault", "The song can’t be changed any more, because of a fault in dawai"], ["other", "dawai was updated while it was running"], ["fault", "Any music goes on until you stop it or quit dawai. Then open dawai again. This song wasn’t saved, so everything you and agents did is gone."]] as const) {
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

test("in a fault the button and Space stop the sound, once and until it's quiet, and Shift Space does nothing", async () => {
  const stopped = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "pause").length);
  for (const how of ["button", "Space"]) {
    const { page, faults } = await open("fault", "&quit"), button = page.getByRole("button", { name: "Stop", exact: true }), quiet = page.getByText("It’s quiet now. Quit dawai and open it again.");
    await button.waitFor();
    await page.setViewportSize({ width: 1080, height: 700 });
    assert.deepEqual(await problems(page), []);
    await pretend(page, (p) => { p.holding = true; });
    await button.focus();
    await page.keyboard.press("Shift+Space");
    await frames(page);
    assert.equal(await stopped(page), 0, "Shift Space");
    if (how === "button") await button.click(); else await page.keyboard.press(how);
    await frames(page);
    assert.deepEqual([await stopped(page), await quiet.count(), await button.count()], [1, 0, 1], `${how}: nothing is said before dawai has answered`);
    await pretend(page, (p) => { p.holding = false; p.answer(); });
    await quiet.waitFor();
    await button.waitFor({ state: "detached" });
    assert.equal(await page.evaluate(() => document.activeElement!.matches(".road")), true, "the keyboard is on the message");
    await page.keyboard.press("Space");
    await frames(page);
    assert.equal(await stopped(page), 1);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("in a fault it says why it couldn't be stopped, and how to quit", async () => {
  const how = "To quit dawai, press Cmd Q.", { page } = await open("fault", "&quit");
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  await pretend(page, (p) => { p.refusal = { wrong: "dawai couldn't stop it, because of another fault", fix: "Quit dawai to stop it" }; });
  await page.keyboard.press("Space");
  await says(page, `The music goes on. dawai couldn’t stop it, because of another fault. Quit dawai to stop it. ${how}`);
  await pretend(page, (p) => p.cut(true));
  await page.keyboard.press("Space");
  await says(page, `The sound may go on, because the connection to dawai broke. Quit dawai to stop it. ${how}`);
  assert.equal(await page.locator(".notice").count(), 1);
});

test("how to quit is said wherever that's what to do, once this window has been told how", async () => {
  const how = "To quit dawai, press Cmd Q.";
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

test("dawai couldn't start: why, and what to do", async () => {
  const last = (await open("last")).page;
  await last.getByRole("alert").getByText("The last song couldn’t be opened").waitFor();
  await last.getByRole("button", { name: "Show what’s wrong" }).click();
  const box = last.getByRole("dialog", { name: "What’s wrong" });
  await box.getByText("Line 14").waitFor();
  assert.equal(await box.getByRole("button", { name: "Copy" }).count(), 1);
  assert.deepEqual(await problems(last), []);
  await last.keyboard.press("Escape");
  await last.getByRole("button", { name: "Open First song" }).click();
  await last.getByText("Opening your song…").waitFor();
  const { page } = await open("nostart");
  await page.getByRole("alert").getByText("0 for any free one.").waitFor();
  assert.equal(await page.getByRole("button").count(), 1, "nothing more to show");
  // What it says about a song has what to do in it.
  const asked = (await open("asked")).page;
  await asked.getByRole("alert").getByText("Quit that one, then try again.").waitFor();
  await asked.getByRole("button", { name: "Try again" }).click();
  await asked.getByText("Opening your song…").waitFor();
  const ended = (await open("ended")).page;
  await ended.getByRole("button", { name: "Restart dawai" }).click();
  const longest = (await open("cant-not_allowed")).page;
  await longest.getByRole("alert").getByText("The Mac doesn’t let dawai read “Rain song”.").waitFor();
  assert.deepEqual(await problems(longest), []);
});
