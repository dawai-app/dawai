// What a track says when it has no box of its own or no clip in sight, and how one that can't be heard looks.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";
import { graphOf } from "./wholesong.ts";

const gallery = theGallery();
const open = async (view: string, more = "") => { const it = await gallery.open(`view=${view}&pretend=${more}`); await it.page.locator(".song-track, .graph-rail, .strip").first().waitFor(); await answered(it.page); return it; };

test("a track that others play through says who, and one that nothing goes into has no sound yet", async () => {
  const { page, faults } = await open("Song");
  await pretend(page, (p) => {
    const tracks = () => [...p.song.values()].filter((x) => x.kind === "track") as unknown as { id: never; name: string }[];
    // A track as dawai makes one: its own four nodes, joined up.
    const add = (name: string, order: number) => {
      const own = ["in", "mute", "level", "out"].map((is) => ({ make: { id: `?${is}`, kind: "node", in: "?t", is, own: true, name: is, on: true, x: 0, y: 0 } }));
      const wires = [["in", "mute"], ["mute", "level"], ["level", "out"]].map(([from, to]) => ({ make: { id: `?${from}-${to}`, kind: "cable", from: `?${from}`, to: `?${to}`, into: "sound" } }));
      p.by("a2", ...([{ make: { id: "?t", kind: "track", name, colour: 7, order } }, ...own, ...wires] as never[]));
      return tracks().at(-1)!.id;
    };
    const one = add("Bus", 20), all = add("Room", 21);
    add("Spare", 22);
    const [drums, bass, chords] = ["Drums", "Bass", "Chords"].map((name) => tracks().find((t) => t.name === name)!.id);
    for (const [from, to] of [[drums, one], [drums, all], [bass, all], [chords, all], [one, all]]) p.by("a2", { make: { id: "?c", kind: "cable", from: from!, to: to! } });
  });
  const row = (name: string) => page.locator(".song-track", { has: page.locator(".track-name", { hasText: new RegExp(`^${name}$`) }) });
  await row("Bus").getByText("Drums plays through this track.").waitFor();
  await row("Room").getByText("Drums and 3 more play through this track.").waitFor();
  await row("Spare").getByText("No sound yet.").waitFor();
  // The cables have no `into`, as dawai's own to a track have none. Nothing reaches the spare one's level, so it's dim. The others are not.
  assert.deepEqual([await row("Spare").locator(".level.muted").count(), await row("Room").locator(".level.muted").count()], [1, 0]);
  await row("Bus").locator(".track-name").click();
  // A bus without a clip of its own has no notes to show: the panel is on its sound.
  await page.locator(".editor").getByRole("tab", { name: "Sound", selected: true }).waitFor();
  assert.deepEqual(await page.locator(".editor").getByRole("tab").allTextContents(), ["Sound", "Automation"]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a track whose only clip still waits for its bar shows that clip in the panel", async () => {
  const { page, faults } = await open("Song");
  await pretend(page, (p) => {
    const all = [...p.song.values()] as unknown as { id: never; kind: string; name?: string; in?: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id;
    p.by("a2", ...all.filter((x) => x.kind === "clip" && x.in === bass).map((c) => ({ remove: c.id })));
    const had = new Set(p.song.keys());
    p.by("a2", { make: { id: "?c", kind: "clip", in: bass, name: "Soon", loop: 16, from: 0, at: 80, for: 16 } });
    const made = [...p.song.keys()].filter((id) => !had.has(id));
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "added Soon", tracks: [bass], makes: made as never, cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
  });
  await page.getByRole("img", { name: /^Bass on the timeline: Soon: waiting to land/ }).waitFor();
  await page.locator(".song-track .track-name", { hasText: /^Bass$/ }).click();
  await page.locator(".editor .clip-name", { hasText: "Soon" }).waitFor();
  assert.equal(await page.locator(".editor").getByText("No clip yet").count(), 0);
  assert.deepEqual(faults, []);
});

test("a track whose sound reaches nothing is dim in all three views, as a muted one is", async () => {
  for (const view of ["Song", "Clips", "Sound"]) {
    const { page, faults } = await open(view);
    if (view === "Sound") await graphOf(page, "Bass");
    // Bass's level gets nothing any more.
    await pretend(page, (p) => {
      const all = [...p.song.values()] as unknown as { id: never; kind: string; name?: string; in?: string; is?: string; to?: string }[];
      const bass = all.find((x) => x.kind === "track" && x.name === "Bass")!.id, mute = all.find((x) => x.kind === "node" && x.in === bass && x.is === "mute")!.id;
      p.by("a2", ...all.filter((x) => x.kind === "cable" && x.to === mute).map((c) => ({ remove: c.id })));
    });
    await page.locator(".level.muted").first().waitFor();
    assert.equal(await page.locator(".level.muted").count(), 1, view);
    if (view === "Sound") assert.equal(await page.locator(".graph-end .level.muted").count(), 1);
    else assert.equal(await page.getByRole("slider", { name: "Bass level" }).locator("xpath=ancestor::*[contains(@class,'muted')]").count(), 1, view);
    assert.deepEqual(await problems(page), [], view);
    assert.deepEqual(faults, [], view);
    await gallery.done(page);
  }
});
