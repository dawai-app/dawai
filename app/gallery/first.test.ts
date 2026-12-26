// What the panel under Clips shows before anything's selected, and what a low window and an empty lane show.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

test("Clips shows the first track unasked, and the next when that's removed, and agents are told only of the person's own", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend&selected=");
  await page.getByRole("region", { name: "Drums editor" }).waitFor();
  await page.locator(".names").getByRole("button", { name: "Drums", pressed: true }).waitFor();
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((x) => x.kind === "track" && x.name === "Drums")!.id as never }));
  await page.getByRole("region", { name: "Bass editor" }).waitFor();
  assert.equal(await pretend(page, (p) => p.chosen.length), 0);
  await page.locator(".names").getByRole("button", { name: "Bass" }).click(); // shown already: now it's the person's
  await page.waitForFunction(() => (window as unknown as Its).pretend.chosen.at(-1)?.ids.length === 1);
  assert.deepEqual(faults, []);
});

test("at 1080 × 720 one row of clips is whole and half of the next shows", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=full");
  await page.setViewportSize({ width: 1080, height: 720 });
  await settled(page);
  const stop = (await page.locator(".clips .corner.stop").boundingBox())!.y;
  const tile = async (row: number) => (await page.locator(`.clips [data-slot="0:${row}"]`).boundingBox())!;
  const first = await tile(0), next = await tile(1);
  assert.ok(first.y + first.height <= stop, `${first.y + first.height} is under ${stop}`);
  assert.ok(next.y + next.height / 2 <= stop, `${next.y + next.height / 2} is under ${stop}`);
  assert.deepEqual(faults, []);
});

test("in Song a track with a sound and no clips says so, and how to add one", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const bass = page.locator(".song-track", { hasText: "Bass" });
  await bass.waitFor();
  assert.equal(await bass.getByText("No clips yet.").count(), 0);
  await pretend(page, (p) => {
    const track = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.by("a2", ...[...p.song.values()].filter((x) => x.kind === "clip" && x.in === track).map((c) => ({ remove: c.id as never })));
  });
  await bass.getByText("No clips yet. Double-click to add one.").waitFor();
  assert.deepEqual(faults, []);
});
