// Whether the song is saved, and what the window says when it isn't, when the connection breaks, and when dawai stops.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Pretend } from "../link/pretend.ts";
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
  // Two that stay and are off, and two that go. Side by side, as each waits for the connection.
  await Promise.all(["Mute Bass", "Play", "Keep what I’m hearing", "Stop agents"].map(async (name) => {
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
    // Those that went come back as new ones, and have it too.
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
  assert.equal(await page.getByText("Something went wrong").count() + await page.getByRole("button", { name: "Start it again" }).count(), 0);
  assert.deepEqual(await page.locator(".launch, .button.solo").evaluateAll((all) => [...new Set(all.map((e) => getComputedStyle(e).boxShadow))]), ["none"], "only words, with no outlines");
  await pretend(page, (p) => { p.run = "another"; p.down = false; });
  await page.getByText("dawai has stopped").waitFor({ state: "detached" });
  assert.equal(await page.locator(".notice").count(), 0);
  // Too quick to have been seen: then it's said afterwards.
  await pretend(page, (p) => p.restart([...p.song.values()]));
  await says(page, "dawai stopped and started again. Everything you and agents did before that wasn’t saved, and is gone.");
});

test("an agent opens another song: the window begins afresh, and nothing of the last one is left", async () => {
  const { page } = await open();
  // An agent comes, which is an ordinary notice about the last song. And another view is chosen.
  await pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Juno", person: false, is: "here" as const }]; p.say({ is: "people", people: p.people }); });
  await says(page, "Juno is here.");
  const view = (name: string) => page.getByRole("tablist", { name: "View" }).getByRole("tab", { name });
  await view("Clips").click();
  await pretend(page, (p) => { p.started = p.run; p.openedBy = "Moss"; p.saving = { saving: "yes" }; p.song.set("song", { ...p.song.get("song")!, name: "Rain" } as never); p.restart([...p.song.values()]); });
  await says(page, "Moss opened “Rain”. The song before it is saved.");
  assert.equal(await page.locator(".notice").count(), 1, "only the new one");
  assert.equal(await page.title(), "Rain");
  assert.equal(await view("Song").getAttribute("aria-selected"), "true");
});

test("a drag that's held while another song opens changes nothing in it, and nothing is selected there", async () => {
  const { page } = await open(), clips = () => page.getByRole("tablist", { name: "View" }).getByRole("tab", { name: "Clips" }).click(), chosen = page.locator(".track-name[aria-pressed=true]");
  await clips();
  await page.locator(".track-name[aria-pressed]").first().click();
  assert.equal(await chosen.count(), 1);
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
  assert.equal(await chosen.count(), 0);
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
  for (const [scene, says] of [["fault", "The song can’t be changed any more, because of a fault in dawai"], ["other", "dawai was updated while it was running"], ["fault", "Any music goes on until you silence it or quit dawai. Then open dawai again. This song wasn’t saved, so everything you and agents did is gone."]] as const) {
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

test("in a fault the button, Space and Shift Space silence, once and until it's quiet", async () => {
  const silenced = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.filter((m) => m.is === "silence").length);
  for (const how of ["button", "Space", "Shift+Space"]) {
    const { page, faults } = await open("fault", "&quit"), button = page.getByRole("button", { name: "Silence it" }), quiet = page.getByText("It’s quiet now. Quit dawai and open it again.");
    await button.waitFor();
    await page.setViewportSize({ width: 1080, height: 700 });
    assert.deepEqual(await problems(page), []);
    await pretend(page, (p) => { p.holding = true; });
    await button.focus();
    if (how === "button") await button.click(); else await page.keyboard.press(how);
    await frames(page);
    assert.deepEqual([await silenced(page), await quiet.count(), await button.count()], [1, 0, 1], `${how}: nothing is said before dawai has answered`);
    await pretend(page, (p) => { p.holding = false; p.answer(); });
    await quiet.waitFor();
    await button.waitFor({ state: "detached" });
    assert.equal(await page.evaluate(() => document.activeElement!.getAttribute("role")), "alert", "the keyboard is on the message");
    await page.keyboard.press("Space");
    await frames(page);
    assert.equal(await silenced(page), 1);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("in a fault it says why it couldn't be silenced, and how to quit", async () => {
  const how = "To quit dawai, press Control C in the Terminal window you started it from.", { page } = await open("fault", "&quit");
  await page.getByRole("button", { name: "Silence it" }).waitFor();
  await pretend(page, (p) => { p.refusal = { wrong: "dawai couldn't silence it, because of another fault", fix: "Quit dawai to stop it" }; });
  await page.keyboard.press("Space");
  await says(page, `The music goes on. dawai couldn’t silence it, because of another fault. Quit dawai to stop it. ${how}`);
  await pretend(page, (p) => p.cut(true));
  await page.keyboard.press("Space");
  await says(page, `The sound may go on, because the connection to dawai broke. Quit dawai to stop it. ${how}`);
  assert.equal(await page.locator(".notice").count(), 1);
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
  await page.getByRole("alert").getByText("0 for any free one. To try again, start dawai again in Terminal.").waitFor();
  assert.equal(await page.getByRole("button").count(), 0);
  // What it says about a song has what to do in it.
  const asked = (await open("asked")).page;
  await asked.getByRole("alert").getByText("Quit that one, then start dawai again.").waitFor();
  assert.equal(await asked.getByText("To try again").count(), 0);
  const longest = (await open("cant-not_allowed")).page;
  await longest.getByRole("alert").getByText("The Mac doesn’t let dawai read “Rain song”.").waitFor();
  assert.deepEqual(await problems(longest), []);
});
