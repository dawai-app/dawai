// The panel's small things: the note tools stay one row, a clip's name with no room goes, and notes that wait for their bar.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
/** How the row of tools stands: how many lines, what's left in it and what's under "More…". */
const row = (page: Page) => page.locator(".tools.one-row").evaluate((e) => {
  const all = [...e.querySelectorAll<HTMLElement>(":scope > :not(.gap, [popover])")].filter((x) => !x.matches("[data-over], .more:not(.there)")).map((x) => (x.matches("button") ? x : x.querySelector("button")!));
  return { tops: all.map((x) => Math.round(x.getBoundingClientRect().top)), past: Math.max(...all.map((x) => x.getBoundingClientRect().right)) - e.getBoundingClientRect().right,
    over: [...e.querySelectorAll(":scope > [data-over]")].map((x) => (x.matches("button") ? x : x.querySelector("button")!).textContent!.replace(/ ▾$/, "")) };
});

test("at 1080 wide the tools stay one row, and “More…” has the rest under the same words", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&tab=notes&pretend");
  await page.addStyleTag({ content: ".frame { min-width: 0; }" }); // as wide as the view was at 1080 beside the left column
  await page.setViewportSize({ width: 956, height: 720 });
  await page.locator(".tools.one-row .more.there").waitFor();
  await settled(page);
  const { tops, past, over } = await row(page);
  // On one line, give or take how a button sits in its own box.
  assert.ok(Math.max(...tops) - Math.min(...tops) < 8 && past <= 0.5 && over.length, `${tops} ${past} ${over}`);
  await page.getByRole("button", { name: "More…" }).click();
  const menu = page.getByRole("menu", { name: "More tools" });
  assert.deepEqual(await menu.getByRole("menuitem").evaluateAll((all) => all.map((x) => x.querySelectorAll("span")[1]!.textContent)), over);
  await page.keyboard.press("Escape");
  assert.deepEqual(await problems(page), []);
  // The last one opens what it did in the row: its own menu.
  assert.equal(over.at(-1), "Bounce to sample");
  await page.getByRole("button", { name: "More…" }).click();
  await menu.getByRole("menuitem", { name: "Bounce to sample", exact: true }).click();
  await page.locator(".tools.one-row > [data-over] .popover:popover-open").waitFor();
  await page.keyboard.press("Escape");
  // With room for all of them there's no "More…".
  await page.setViewportSize({ width: 1800, height: 900 });
  await page.waitForFunction(() => !document.querySelector(".tools.one-row [data-over]"));
  assert.equal(await page.getByRole("button", { name: "More…" }).count(), 0);
  assert.deepEqual(faults, []);
});

test("notes an agent has waiting are counted as waiting until they land", async () => {
  const { page, faults } = await gallery.open("view=Clips&tab=notes&pretend");
  const picture = page.locator(".notes .area canvas");
  await picture.waitFor();
  await answered(page);
  await pretend(page, (p) => {
    const all = [...p.song.values()] as { id: `n${number}`; kind: string; name?: string; in?: string }[], bass = all.find((x) => x.kind === "track" && x.name === "Bass")!;
    const clip = all.find((x) => x.kind === "clip" && x.in === bass.id && x.name === "Answer")!, had = new Set(p.song.keys());
    p.by("a2", { make: { id: "?a", kind: "note", in: clip.id, at: 0.5, pitch: 40, len: 1, vel: 100 } }, { make: { id: "?b", kind: "note", in: clip.id, at: 2.5, pitch: 43, len: 1, vel: 100 } });
    const makes = [...p.song.keys()].filter((id) => !had.has(id));
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "added notes", tracks: [bass.id], cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [], makes: makes as never }]) });
  });
  await page.getByRole("img", { name: /^Answer: \d+ notes, 2 waiting$/ }).waitFor();
  await pretend(page, (p) => p.lands());
  await page.getByRole("img", { name: /^Answer: \d+ notes$/ }).waitFor();
  assert.deepEqual(faults, []);
});
