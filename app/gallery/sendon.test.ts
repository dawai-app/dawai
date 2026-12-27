// "Add send…": what's asked for and at what amount, what would go round, and what's said when someone else was quicker.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { sending } from "../link/songs.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = sending();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const item = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
const focused = (page: Page) => page.evaluate(() => document.activeElement!.getAttribute("aria-label") ?? document.activeElement!.textContent);
const steps = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => ("steps" in m ? [m.steps] : [])));
const open = async (page: Page, row: string, track: string) => {
  await button(page, row).click();
  await page.getByRole("dialog", { name: `Output of ${track}` }).getByRole("button", { name: "Add send…" }).click();
  await page.getByRole("menu", { name: `Send ${track} to` }).waitFor();
};
/** A send as dawai makes it: what comes of the person's next action, or without `mine` made by Moss at once, which answers
 *  with the cable to where it goes. */
const made = (page: Page, from: string, to: string, level: number, mine = true) => page.evaluate(({ from, to, level, mine }) => {
  const p = (window as unknown as Its).pretend;
  const did = [{ made: { id: "n900", kind: "node", in: from, is: "feed", name: "Sent", on: true, set: { level } } }, { made: { id: "w900", kind: "cable", from, to: "n900", into: "sound", tap: "after" } }, { made: { id: "w901", kind: "cable", from: "n900", to, into: "sound" } }];
  if (mine) p.acts = { did: did as never };
  else p.by("a2", ...did.map(({ made }) => ({ make: made }) as never));
  return [...p.song.values()].reverse().find((x) => x.kind === "cable" && x.to === to)?.id as string;
}, { from, to, level, mine });

/** dawai refuses what's waiting. */
const quicker = async (page: Page, why: object) => {
  await page.evaluate((why) => { const p = (window as unknown as Its).pretend; p.holding = false; p.refusal = why as never; p.answer(); }, why);
  await answered(page);
};

test("on top of another way out a send starts at −12 dB, and the keyboard is on its amount", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await open(page, "Output of Bass: Master +1", "Bass");
  assert.equal(await item(page, "Master").count(), 0, "where it goes already isn't listed");
  assert.equal(await item(page, "Room").count(), 0);
  assert.deepEqual(await problems(page), []);
  await made(page, ids.bass, ids.echo, -12);
  await item(page, "Echo").click();
  await answered(page);
  assert.deepEqual(await steps(page), [[{ do: "send", from: ids.bass, to: ids.echo, level: -12 }]]);
  await page.waitForFunction(() => document.activeElement!.getAttribute("aria-label") === "Bass to Echo");
  assert.deepEqual(faults, []);
});

test("from a track that goes nowhere it starts at 0 dB, Master is a plain connection, and a new track comes in the same edit", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await open(page, "Output of Hats: No output", "Hats");
  await made(page, ids.hats, ids.room, 0);
  await item(page, "Room").click();
  await answered(page);
  await page.getByRole("dialog", { name: "Output of Hats" }).getByRole("button", { name: "Add send…" }).click();
  await pretend(page, (p) => void (p.acts = { did: [] }));
  await item(page, "Master").click();
  await answered(page);
  await page.getByRole("dialog", { name: "Output of Hats" }).getByRole("button", { name: "Add send…" }).click();
  await pretend(page, (p) => void (p.acts = { did: [], ids: { "?track": "t900" } }));
  await item(page, "New track").click();
  await answered(page);
  const all = await steps(page);
  assert.deepEqual(all[0], [{ do: "send", from: ids.hats, to: ids.room, level: 0 }]);
  assert.deepEqual(all[1], [{ do: "send", from: ids.hats, to: "main" }]);
  assert.deepEqual(all[2], [{ do: "add_track", as: "?track" }, { do: "send", from: ids.hats, to: "?track", level: -12 }]);
  assert.deepEqual(faults, []);
});

test("what would go round is greyed with the way, and someone quicker is named, with the keyboard on theirs", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  // Room is sent on to Echo, so from Echo, Bass would be fine and Room wouldn't.
  await made(page, ids.room, ids.echo, -6, false);
  await open(page, "Output of Echo: Master", "Echo");
  for (const name of ["Bass: already goes to Room, then Echo", "Room: already goes to Echo"]) assert.ok(await item(page, name).isDisabled(), name);
  assert.ok(await item(page, "Hats").isEnabled());
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  // Moss sends Hats to Room while the list is open. dawai refuses, and there's still one send.
  await open(page, "Output of Hats: No output", "Hats");
  // It's still listed when it's picked: Moss is quicker than dawai's answer.
  await pretend(page, (p) => void (p.holding = true));
  await item(page, "Room").click();
  await frames(page);
  const cable = await made(page, ids.hats, ids.room, -6, false);
  await quicker(page, { wrong: "Hats already goes to Room", why: "in_the_way", id: cable });
  await page.getByRole("alert").getByText("Hats already goes to Room. Moss just sent it there.").waitFor();
  assert.equal(await page.getByRole("dialog", { name: "Output of Hats" }).getByRole("slider").count(), 1);
  assert.equal(await focused(page), "Hats to Room");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a way round that someone else has just made is refused with it", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await open(page, "Output of Echo: Master", "Echo");
  await pretend(page, (p) => void (p.holding = true));
  await item(page, "Room").click();
  await frames(page);
  const cable = await made(page, ids.room, ids.echo, -6, false);
  await quicker(page, { wrong: "this would feed back into itself", why: "loop", causes: [{ id: cable }], causes_in_all: 1 });
  await page.getByRole("alert").getByText("Echo can’t go to Room. Moss just sent Room to Echo, and sound can’t go in a circle.").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a new track with Room takes one click, and the keyboard is on its amount", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await open(page, "Output of Bass: Master +1", "Bass");
  for (const name of ["New track", "New track with Room", "New track with Echo"]) assert.equal(await item(page, name).count(), 1, name);
  assert.deepEqual(await problems(page), []);
  await page.evaluate((bass) => {
    const p = (window as unknown as Its).pretend;
    p.acts = { ids: { "?track": "t900" }, did: [{ made: { id: "t900", kind: "track", name: "Room 2", colour: 3, order: 9 } }, { made: { id: "n900", kind: "node", in: bass, is: "feed", name: "Room 2", on: true, set: { level: -12 } } }, { made: { id: "w900", kind: "cable", from: bass, to: "n900", into: "sound", tap: "after" } }, { made: { id: "w901", kind: "cable", from: "n900", to: "t900", into: "sound" } }] as never };
  }, ids.bass);
  await item(page, "New track with Room").click();
  await answered(page);
  assert.deepEqual(await steps(page), [[{ do: "add_track", as: "?track", name: "Room" }, { do: "add_node", as: "?effect", is: "room", in: "?track" }, { set: "?effect", field: "set.mix", now: 100 }, { do: "send", from: ids.bass, to: "?track", level: -12 }]]);
  await page.waitForFunction(() => document.activeElement!.getAttribute("aria-label") === "Bass to Room 2");
  assert.deepEqual(faults, []);
});

test("Move it to… takes the track off Master in one step, says so, and the keyboard is on Remove", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await button(page, "Output of Bass: Master +1").click();
  const panel = page.getByRole("dialog", { name: "Output of Bass" });
  await panel.getByRole("button", { name: "Change output from Master to another track: Bass", exact: true }).click();
  await page.getByRole("menu", { name: "Move Bass to" }).waitFor();
  assert.ok(await item(page, "Room").isEnabled(), "a track it sends to already is offered too");
  assert.deepEqual(await problems(page), []);
  const master = await page.evaluate((bass) => {
    const p = (window as unknown as Its).pretend, id = [...p.song.values()].find((x) => x.kind === "cable" && x.from === bass && x.to === "main")!.id;
    p.acts = { did: [{ set: id, field: "to", was: "main", now: "t900" }] as never, ids: { "?track": "t900" } };
    p.acts.did.unshift({ made: { id: "t900", kind: "track", name: "Track 9", colour: 3, order: 9 } } as never);
    return id;
  }, ids.bass);
  await item(page, "New track").click();
  await answered(page);
  assert.deepEqual(await steps(page), [[{ do: "add_track", as: "?track" }, { set: master, field: "to", now: "?track" }]]);
  await page.locator(".notice", { hasText: "Bass now goes to Track 9, not straight to Master." }).waitFor();
  await page.waitForFunction(() => document.activeElement!.getAttribute("aria-label") === "Remove: stop sending Bass to Track 9");
  assert.equal(await panel.getByRole("button", { name: "Change output from Master to another track: Bass" }).count(), 0, "it isn't on Master any more");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
