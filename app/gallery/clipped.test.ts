// Over 0 dB, on a song that a program sends: Master says "Clipped" until it's cleared, and a track only says how far over.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, type Its } from "./pretending.ts";

const gallery = theGallery();

test("Master over 0 dB says Clipped until it's pressed, and a track over 0 dB only says how far", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=");
  const mark = page.getByRole("button", { name: "Master level clipped. Clear the mark" }), bass = page.getByRole("slider", { name: "Bass level" });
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
  assert.equal(await page.getByRole("button", { name: /clipped/ }).count(), 1, "a track has no mark");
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
