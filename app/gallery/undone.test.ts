// A change that's undone but still waits stays in Upcoming changes, dim, and nothing marks where it or its undo would land.
import assert from "node:assert/strict";
import { test } from "node:test";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, pretend } from "./pretending.ts";

const gallery = theGallery();

test("undone and waiting, it says by whom and has no Cancel or flag, and its undo gets the flag once it has landed", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const lane = page.locator(".song-track", { has: page.getByRole("button", { name: "Mute Bass" }) }), list = page.getByRole("list", { name: "Upcoming changes" });
  const marks = page.getByRole("group", { name: "The next 8 bars" }).getByRole("button"), heading = page.getByRole("heading", { name: /^Upcoming changes/ });
  await lane.waitFor();
  await settled(page);
  const unmarked = await lane.screenshot();

  await pretend(page, (p) => {
    const track = [...p.song.values()].find((x) => x.kind === "track" && x.name === "Bass")!.id as never;
    const both = { tracks: [track], cue: false, asked: "4 bars", lands: { at: 56, running: p.playback.place.running + 15.5 }, held: false, needs: [], loading: [] };
    p.say({ is: "waiting", waiting: (p.waiting = [{ ...both, number: 900, who: "p1", title: "a lower cutoff", undone_by: { number: 901, who: "a2" } }, { ...both, number: 901, who: "a2", title: "undid: a lower cutoff" }]) });
  });
  const [undone, undo] = [0, 1].map((i) => list.getByRole("listitem").nth(i)) as [ReturnType<typeof list.getByRole>, ReturnType<typeof list.getByRole>];
  await undone.getByText("undone by Moss").waitFor();
  await frames(page); // the lane is drawn on the next one
  await settled(page);
  assert.equal(await undone.getByRole("button").count(), 0, "nothing left to cancel");
  assert.equal(await undone.getByText(/bar/).count(), 0, "no bar, so it doesn't look as if it's coming");
  assert.equal(await undone.getAttribute("data-hint"), "You, on Bass. It stays here until its undo lands too. You may hear it before that.");
  assert.ok(await undone.evaluate((e) => e.classList.contains("past")), "dim");
  await undo.getByText("in 4 bars").waitFor();
  await undo.getByRole("button", { name: /^Cancel/ }).waitFor();
  assert.equal(await heading.innerText(), "Upcoming changes1");
  assert.equal(await marks.count(), 0, "neither is in the next 8 bars");
  assert.ok((await lane.screenshot()).equals(unmarked), "no flag and no dashes in the lane");
  assert.deepEqual(await problems(page), []);

  await pretend(page, (p) => p.say({ is: "waiting", waiting: (p.waiting = p.waiting.slice(1)) }));
  await marks.first().waitFor();
  await frames(page);
  await settled(page);
  assert.equal(await marks.count(), 1);
  assert.ok(!(await lane.screenshot()).equals(unmarked), "the undo has its flag");
  assert.deepEqual(faults, []);
});
