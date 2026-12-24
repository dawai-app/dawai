// Launching by hand, on a song that a program sends: a clip waits, plays, is stopped, and the track goes back to the song.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

test("launch in Clips, see it waiting and then playing, stop it, and go back to the song", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend"), tile = page.locator(".tile", { hasText: "Reply" }), stop = page.getByRole("button", { name: /Bass$/ }).and(page.locator(".stop"));
  const back = page.getByRole("button", { name: "Back to the song" });
  const land = async () => { await page.waitForFunction(() => (window as unknown as Its).pretend.waiting.length > 0); await pretend(page, (p) => p.land()); };
  await tile.waitFor();
  assert.equal(await back.count(), 0);
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  await tile.click();
  await page.getByRole("button", { name: /^Reply, Bass, Next bar, asked for by You/ }).waitFor();
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => p.land());
  await page.getByRole("button", { name: /^Reply, Bass, playing/ }).waitFor();
  await back.waitFor();
  await stop.click();
  await page.getByRole("button", { name: "Stops next bar: Bass, asked for by You" }).waitFor();
  await pretend(page, (p) => p.land());
  await page.getByRole("button", { name: "Stopped Bass" }).waitFor();
  assert.deepEqual(await problems(page), []);
  await back.click(); // nothing on a track says it's on its way, so the program is asked
  await land();
  await back.waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Stop Bass" }).waitFor();
  await page.getByRole("button", { name: "Launch row 1" }).click();
  await land();
  await page.getByRole("button", { name: /^Answer, Bass, playing/ }).waitFor();
  // Song draws the same: the button on the track's head, and the label over its lane.
  await page.keyboard.press("1");
  await page.getByRole("button", { name: "Launch Answer, playing" }).waitFor();
  await page.getByRole("button", { name: "Launch Reply" }).click();
  await page.getByRole("button", { name: "Launch Reply, waiting" }).waitFor();
  await pretend(page, (p) => p.land());
  await page.getByRole("button", { name: "Launch Reply, playing" }).waitFor();
  await settled(page);
  await page.screenshot({ path: "/tmp/launched-song.png" });
  await page.keyboard.press("2");
  await page.getByRole("button", { name: "Stop Drums" }).click();
  await page.getByRole("button", { name: "Stops next bar: Drums, asked for by You" }).waitFor();
  await settled(page);
  await page.screenshot({ path: "/tmp/launched-clips.png" });
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
