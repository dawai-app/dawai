// Over 0 dB, on a song that a program sends: Master says "Clipped" until it's cleared, its tab says so in every view, and
// a track only says how far over.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();

test("Master over 0 dB says Clipped until it's pressed, and a track over 0 dB only says how far", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=");
  const mark = page.getByRole("button", { name: "Clipped: Master level. Clear the mark" }), bass = page.getByRole("slider", { name: "Bass level" });
  await bass.waitFor();
  const clips = (count: number) => page.evaluate((count) => {
    const p = (window as unknown as Its).pretend, bass = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.clipped = count;
    p.place(0, 0, undefined, { [bass]: [1.274, 0.5], main: [1.2, 1.2] });
  }, count);
  assert.equal(await mark.count(), 0);
  await clips(1);
  await mark.waitFor();
  assert.equal(await mark.innerText(), "Clipped");
  assert.match((await bass.getAttribute("aria-valuetext"))!, /, peaks at \+2\.1 dB$/);
  assert.equal(await page.getByRole("button", { name: /clipped/i }).count(), 2, "a track has no mark: Master's level and the top bar");
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // While the song plays, the number is shown and not read out.
  const playing = (on: boolean) => page.evaluate((on) => { const p = (window as unknown as Its).pretend; p.playback = { ...p.playback, playing: on }; p.say({ is: "playback", playback: p.playback }); }, on);
  await playing(true);
  await clips(1);
  await page.waitForFunction(() => document.querySelector(".level .bubble") && [...document.querySelectorAll(".level .bubble")].some((e) => e.textContent!.includes("peaks at")));
  assert.doesNotMatch((await bass.getAttribute("aria-valuetext"))!, /peaks/);
  await playing(false);
  await page.waitForFunction(() => [...document.querySelectorAll("[role=slider]")].some((e) => e.getAttribute("aria-valuetext")!.includes("peaks at +2.1 dB")));
  await mark.click();
  await mark.waitFor({ state: "detached" });
  await clips(1);
  await frames(page);
  assert.equal(await mark.count(), 0);
  await clips(2);
  await mark.waitFor();
  assert.deepEqual(faults, []);
});

test("in Song and Sound the Master tab says it has clipped, and Clear there or Clipped in Clips takes both marks away", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height: 700 });
  const marked = page.getByRole("tab", { name: "Master clipped" }), plain = page.getByRole("tab", { name: "Master", exact: true }), clear = page.getByRole("button", { name: "Clear", exact: true });
  const clips = (count: number) => page.evaluate((count) => { const p = (window as unknown as Its).pretend; p.clipped = count; p.place(0, 0, undefined, { main: [1.2, 1.2] }); }, count);
  await plain.waitFor();
  await clips(1);
  await marked.waitFor();
  assert.equal(await page.getByRole("tab", { name: "Agents" }).getAttribute("aria-selected"), "true", "it never opens by itself");
  // By keyboard: along the tabs, into the panel, and Clear.
  await page.getByRole("tab", { name: "Agents" }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.getByText("Master has been over 0 dB, so the loudest moments may crackle.").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await marked.focus(); // the screen check takes the keyboard away
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Loudness" }).waitFor();
  assert.equal(await marked.count(), 0);
  assert.equal(await plain.evaluate((e) => e === document.activeElement), true, "the keyboard is on its tab");
  // It comes back with the next clip, in Sound too, and Clipped in Clips takes it away.
  await clips(2);
  await marked.waitFor();
  await page.getByRole("tab", { name: "Sound", exact: true }).click();
  await clear.waitFor();
  await marked.waitFor();
  await page.getByRole("tab", { name: "Clips" }).click();
  await page.locator(".clips.gave").waitFor();
  await page.keyboard.press("x"); // the mixer has given way to the panel: X brings it back
  await page.getByRole("button", { name: "Clipped: Master level. Clear the mark" }).click();
  await plain.waitFor();
  assert.equal(await clear.count(), 0);
  assert.deepEqual(faults, []);
});
