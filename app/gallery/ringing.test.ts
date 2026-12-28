// What still rings after a stop: the notice about it, and Shift Space.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { frames, knob, pretend, says, turn, type Its } from "./pretending.ts";

const gallery = theGallery();
const URL = "view=Song&pretend=";
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is).filter((is) => ["play", "pause", "silence"].includes(is)));
const notices = (page: Page) => page.locator(".notice", { hasText: "still ringing" });
const playing = (page: Page, on: boolean) => pretend(page, on
  ? (p) => { p.playback = { ...p.playback, playing: true, turn: p.playback.turn + 1 }; p.say({ is: "playback", playback: p.playback }); }
  : (p) => { p.playback = { ...p.playback, playing: false, turn: p.playback.turn + 1 }; p.say({ is: "playback", playback: p.playback }); });
/** How loud Master is, and the first track, from now on. */
const loud = (page: Page, master: number, track = 0) => page.evaluate(([master, track]) => {
  const { pretend, dawai } = window as unknown as Its, first = dawai.known().music!.tracks[0]!.id;
  pretend.place(0, 0, pretend.playback.turn, { main: [master!, master!], [first]: [track!, 0] });
}, [master, track]);
/** The page's clock stands still from here, and goes on only as far as it's told. */
async function still() {
  const made = await gallery.own(URL, (page) => page.clock.install());
  await made.page.clock.pauseAt(Date.now() + 60_000);
  return made;
}
const later = async (page: Page, ms: number) => { await page.clock.runFor(ms); };
const stopAfterPlaying = async (page: Page) => { await playing(page, true); await later(page, 100); await playing(page, false); await later(page, 100); };

test("a notice for what's still loud 2 seconds after a stop, also on Master alone, and not for a tail that falls away", async () => {
  const { page, faults } = await still(), name = await page.evaluate(() => (window as unknown as Its).dawai.known().music!.tracks[0]!.name);
  // An ordinary echo: loud, then less than −30 dB before the 2 seconds are over.
  await stopAfterPlaying(page);
  await loud(page, 0.5);
  await later(page, 1500);
  await loud(page, 0.02);
  await later(page, 2000);
  assert.equal(await notices(page).count(), 0);
  // An echo on Master: no track sounds at all.
  await stopAfterPlaying(page);
  await loud(page, 0.9);
  await later(page, 1500);
  assert.equal(await notices(page).count(), 0, "not before 2 seconds");
  await later(page, 800);
  await says(page, "Master is still ringing.");
  await loud(page, 0.9, 0.8); // it keeps the name it came with
  await later(page, 500);
  await says(page, "Master is still ringing.");
  await loud(page, 0.0005);
  await later(page, 800);
  assert.equal(await notices(page).count(), 1, "quiet, but not yet for a second");
  await later(page, 500);
  await notices(page).waitFor({ state: "detached" });
  // A track that rings is named. After Close it stays away, until the next stop.
  await stopAfterPlaying(page);
  await loud(page, 0.9, 0.6);
  await later(page, 2300);
  await says(page, `${name} is still ringing.`);
  await notices(page).getByRole("button", { name: "Close" }).click();
  await later(page, 3000);
  assert.equal(await notices(page).count(), 0);
  await stopAfterPlaying(page);
  await later(page, 2300);
  await says(page, `${name} is still ringing.`);
  await notices(page).getByRole("button", { name: "Silence it" }).click();
  await notices(page).waitFor({ state: "detached" });
  assert.deepEqual(await asked(page), ["silence"]);
  // What an agent played with the sound off was never heard.
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: true, silent: true, turn: p.playback.turn + 1 }; p.say({ is: "playback", playback: p.playback }); });
  await later(page, 100);
  await pretend(page, (p) => { p.playback = { ...p.playback, playing: false, silent: false, turn: p.playback.turn + 1 }; p.say({ is: "playback", playback: p.playback }); });
  await later(page, 2500);
  assert.equal(await notices(page).count(), 0);
  // With the longest name, in the narrowest window.
  await page.setViewportSize({ width: 1080, height: 700 });
  await page.evaluate(() => {
    const { pretend, dawai } = window as unknown as Its;
    pretend.by("a2", { set: dawai.known().music!.tracks[0]!.id as never, field: "name", now: "A very long name for a track that goes on and on" });
  });
  await stopAfterPlaying(page);
  await loud(page, 0.9, 0.8);
  await later(page, 2300);
  await says(page, "A very long name for a track that goes on and on is still ringing.");
  await page.clock.resume();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("the same after a key that was tried is let go, with the song stopped, and not while it's down", async () => {
  const { page, faults } = await still();
  const key = (is: "try_note" | "let_go_note", note: number) => page.evaluate(([is, note]) => {
    const { dawai } = window as unknown as Its, track = dawai.known().music!.tracks[0]!.id as never;
    void (is === "try_note" ? dawai.ask(is, { track, pitch: 60, velocity: 100, note }) : dawai.ask(is, { note }));
  }, [is, note] as const);
  await key("try_note", 1);
  await key("try_note", 2);
  await loud(page, 0.9);
  await later(page, 3000);
  await key("let_go_note", 1);
  await later(page, 3000);
  assert.equal(await notices(page).count(), 0, "one is still down");
  await key("let_go_note", 2);
  await later(page, 1500);
  assert.equal(await notices(page).count(), 0, "not before 2 seconds");
  await later(page, 800);
  await says(page, "Master is still ringing.");
  await loud(page, 0.0005);
  await later(page, 1500);
  await notices(page).waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("Shift Space silences, playing or not, whatever has the keyboard, and never plays. While typing it types", async () => {
  const { page, faults } = await gallery.open(URL), press = async (where: string) => {
    const before = (await asked(page)).length;
    await page.keyboard.press("Shift+Space");
    await frames(page);
    assert.deepEqual((await asked(page)).slice(before), ["silence"], where);
  };
  await press("nothing, paused");
  await knob(page).focus();
  await press("a knob");
  // No control keeps Space for itself today. One that does still doesn't keep this from dawai.
  await knob(page).evaluate((e) => e.addEventListener("keydown", (k) => { if ((k as KeyboardEvent).shiftKey) { k.preventDefault(); k.stopPropagation(); } }));
  await press("a control that keeps its keys");
  await page.getByRole("button", { name: "Play", exact: true }).focus();
  await press("the Play button");
  await page.getByRole("button", { name: /: tempo, signature and key$/ }).click();
  // The panel takes the keyboard to its first field a moment after it's open. Before that, it would take it back from here.
  await page.locator(":popover-open input:focus").waitFor();
  await page.locator(":popover-open").getByRole("button").first().focus();
  await press("a panel that's open");
  await page.keyboard.press("Escape");
  await turn(page, 20);
  await press("a knob that's being dragged");
  await page.mouse.up();
  await page.keyboard.press("Space"); // and Space is as it was
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  assert.equal(await page.getByRole("button", { name: "Pause", exact: true }).getAttribute("data-hint"), "Pause (Space). Shift Space also silences what rings.");
  await press("playing");
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  const n = (await asked(page)).length;
  await page.keyboard.down("Shift");
  await page.keyboard.down("Space"); await page.keyboard.down("Space"); // held down counts once
  await page.keyboard.up("Space"); await page.keyboard.up("Shift");
  await frames(page);
  assert.deepEqual((await asked(page)).slice(n), ["silence"]);
  await page.getByRole("button", { name: /: tempo, signature and key$/ }).click();
  const field = page.locator(":popover-open input").first();
  await field.fill("9");
  await field.press("Shift+Space");
  await frames(page);
  assert.equal(await field.inputValue(), "9 ");
  assert.equal((await asked(page)).length, n + 1);
  assert.deepEqual(faults, []);
});
