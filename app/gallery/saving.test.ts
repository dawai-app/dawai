// What the window says about saving: Cmd S, a disk that fails, and what's lost when dawai stops.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Pretend } from "../link/pretend.ts";
import { theGallery } from "./open.ts";
import { frames, pretend, says } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "") => gallery.open(`view=Song&pretend=${scene}`);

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

test("saving fails: “Save as…” is on the message and in the panel, and leads to the new song", async () => {
  for (const where of ["message", "panel"]) {
    const { page, faults } = await open("failing"), notice = page.locator(".notice"), button = page.getByRole("button", { name: "Not saved" }), panel = page.getByRole("dialog", { name: "Not saved" });
    const form = page.getByRole("dialog", { name: "Song", exact: true }), field = form.getByRole("textbox", { name: "Name of the new song" });
    const was = (await page.locator(".song-name > .button").textContent())!;
    if (where === "message") await notice.getByRole("button", { name: "Save as…" }).click();
    else { await button.click(); await panel.getByRole("button", { name: "Save as…" }).click(); }
    // The usual form, with the keyboard in the name, which is filled in.
    await page.waitForFunction((name) => (document.activeElement as HTMLInputElement).value === name, `${was} 2`);
    await form.locator(".save-in", { hasText: "dawai" }).waitFor();
    await panel.waitFor({ state: "hidden" });
    await field.press("Enter");
    await says(page, `You’re in “${was} 2” now.`);
    await button.waitFor({ state: "detached" });
    await page.getByText("couldn’t be saved").waitFor({ state: "detached" });
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("no “Save as…” where saving fails with a dawai that can't do it, or while dawai can't be reached", async () => {
  for (const lose of [(p: Pretend) => { p.takes = p.takes.filter((t) => t !== "save_as"); p.restart([...p.song.values()]); }, (p: Pretend) => p.cut(true)]) {
    const { page } = await open("failing"), notice = page.locator(".notice"), button = page.getByRole("button", { name: "Not saved" }), panel = page.getByRole("dialog", { name: "Not saved" });
    await notice.getByRole("button", { name: "Save as…" }).waitFor();
    await pretend(page, lose);
    await notice.getByRole("button", { name: "Save as…" }).waitFor({ state: "detached" });
    if (await button.count()) {
      await button.click();
      await panel.getByText("If you quit dawai now").waitFor();
      assert.equal(await panel.getByRole("button", { name: "Save as…" }).count(), 0);
    }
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
  await says(page, "dawai restarted. Your song was saved, except perhaps your last changes.");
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
  await says(page, "dawai restarted. Your last changes couldn’t be saved, and are gone.");
  const away = (await open("failing")).page;
  await says(away, "Your last changes couldn’t be saved.");
  await pretend(away, (p) => { p.say({ is: "stopping" }); p.cut(true); });
  await away.locator(".road").getByText("Your last changes couldn’t be saved, and are gone. Open dawai again to start it.").waitFor();
  assert.equal(await away.locator(".notice").count(), 0, "said once");
});
