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
  await back.click();
  const coming = page.getByRole("button", { name: "Back next bar" });
  await coming.and(page.locator(".waiting")).waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await page.screenshot({ path: "/tmp/back-waiting.png" });
  await land();
  await coming.waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Stop Bass" }).waitFor();
  await page.getByRole("button", { name: "Launch scene 1" }).click();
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

test("Enter held down on an empty slot makes one clip and launches nothing", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.map((m) => m.is));
  const slot = page.locator(".tile.empty").first(), slots = await page.locator(".tile.empty").count();
  await page.evaluate(() => { // the program only does as it's told: the first empty slot gets a clip
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], tracks = all.filter((t) => t.kind === "track").filter((t) => t.id !== "main").sort((a, b) => Number(a.order) - Number(b.order));
    const rows = all.filter((r) => r.kind === "row").sort((a, b) => Number(a.order) - Number(b.order));
    const [row, track] = rows.flatMap((r) => tracks.map((t) => [r.id, t.id] as const)).find(([r, t]) => !all.some((c) => c.kind === "clip" && c.row === r && c.in === t))!;
    p.acts = { did: [{ made: { id: "c900" as never, kind: "clip", in: track as never, row: row as never, name: "Clip", loop: 4, from: 0, notes: [] } as never }], ids: { "?clip": "c900" as never } };
  });
  await slot.focus();
  await page.keyboard.down("Enter");
  await page.waitForFunction(() => document.activeElement?.matches(".tile.open:not(.empty)"));
  await page.keyboard.down("Enter"); // a second press without a release is a repeat
  await page.keyboard.down("Enter");
  await page.keyboard.up("Enter");
  await settled(page);
  assert.equal(await page.locator(".tile.empty").count(), slots - 1);
  assert.ok(!(await asked()).includes("launch"));
  await page.keyboard.press("Enter"); // pressed again, it launches
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "launch"));
  assert.deepEqual(faults, []);
  await gallery.done(page);
});
