// The top bar: what stands in it and in which order, the icons that are bright or dim, and Capture's panel.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

test("from Play to the panels, in order, with the words beside icons only in a wide window", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend&agents=0");
  const bar = page.locator(".topbar");
  await bar.getByRole("button", { name: "Agents", exact: true }).waitFor();
  const lefts = await Promise.all([".button.main", ".position", ".record button", ".keeps button", ".tempo .bpm", ".choices", ".volume", ".people", ".connect button", ".autoback button", ".stop-agents button", ".sides button"]
    .map(async (at) => (await bar.locator(at).first().boundingBox())!.x));
  assert.deepEqual(lefts, [...lefts].sort((a, b) => a - b));
  assert.match((await bar.locator(".tempo .facts").innerText()).trim(), /^\d+(\.\d+)? bpm$/, "only the tempo: the signature and the key are in its panel");
  const words = () => Promise.all([".record .word", ".keeps .word"].map((at) => bar.locator(at).isVisible()));
  assert.deepEqual(await words(), [true, true]);
  await page.setViewportSize({ width: 1080, height: 600 });
  await settled(page);
  assert.deepEqual(await words(), [false, false]);
  assert.equal(await bar.evaluate((e) => e.scrollWidth <= e.clientWidth), true);
  await bar.locator(".record button").press("Enter");
  await bar.getByRole("button", { name: "Recording" }).waitFor();
  await settled(page);
  assert.deepEqual(await words(), [true, false], "red means recording, so the word stays beside the dot");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("Re-enable automation and Stop agents are dim with nothing to do, and bright when there is", async () => {
  const { page: quiet } = await gallery.open("view=Song&state=empty");
  const enable = (page: typeof quiet) => page.getByRole("button", { name: "Re-enable automation", exact: true }), stop = (page: typeof quiet) => page.getByRole("button", { name: "Stop agents" });
  await enable(quiet).waitFor();
  assert.equal(await enable(quiet).getAttribute("aria-disabled"), "true");
  assert.match((await stop(quiet).getAttribute("title"))!, /Nothing is waiting or running/);
  assert.equal(await stop(quiet).getAttribute("aria-disabled"), null, "it can still be pressed");
  assert.deepEqual(await problems(quiet), []);
  await gallery.done(quiet);
  const { page } = await gallery.open("view=Song&state=off");
  await enable(page).waitFor();
  assert.equal(await enable(page).getAttribute("aria-disabled"), null);
  assert.match((await enable(page).getAttribute("title"))!, /^Re-enable automation\. Off for .+\.$/);
  assert.match(await enable(page).innerText(), /^[1-9]\d*$/, "how many are off");
  assert.equal((await stop(page).getAttribute("title"))!, "Stop agents (⌘.)");
  assert.deepEqual(await problems(page), []);
  await gallery.done(page);
});

test("Capture asks how many bars, says what they replace, and its own button does it", async () => {
  const { page, faults } = await gallery.open("view=Clips&state=live");
  const panel = page.getByRole("dialog", { name: "Capture" });
  await page.locator(".topbar .keeps button").press("Enter");
  await panel.getByText(/^Bars 15–22\./).waitFor();
  assert.equal(await panel.getByRole("radio", { name: "8 bars" }).getAttribute("aria-checked"), "true");
  await panel.getByRole("radio", { name: "4 bars" }).press("Enter");
  await panel.getByText(/^Bars 19–22\./).waitFor();
  assert.deepEqual(await problems(page), []);
  await panel.getByRole("button", { name: "Capture" }).press("Enter");
  await page.locator(".notice", { hasText: "Captured the last 4 bars" }).waitFor();
  assert.equal(await panel.count(), 0);
  assert.deepEqual(faults, []);
});

test("with all that can stand in it at once, at 1080, the bar doesn't run over and what matters stays", async () => {
  const { page, faults } = await gallery.open("view=Song&state=tempo-agent&loop=on&soloed=bass&launched&unheard&unsaved=failing&connect&songs");
  await page.setViewportSize({ width: 1080, height: 600 });
  const bar = page.locator(".topbar");
  await bar.locator(".not-heard button").waitFor();
  await page.evaluate(() => (window as unknown as { agent: (f: (s: { master: object }) => object) => void }).agent((s) => ({ master: { ...s.master, clipped: true } })));
  await bar.locator(".master-clipped").waitFor();
  await settled(page);
  assert.equal(await bar.evaluate((e) => e.scrollWidth <= e.clientWidth), true);
  const stays = [".button.main", ".position", ".not-saved", ".solo-note .button", ".loops button", ".tempo .bpm", ".tempo-back button", ".back-to-song button", ".not-heard button", ".connect button", ".pins-button button", ".master-clipped"];
  assert.deepEqual(await Promise.all(stays.map((at) => bar.locator(at).isVisible())), stays.map(() => true));
  // What had to give way last: the buttons keep their whole names, and the speaker opens the level.
  for (const name of ["Back to Song", "Back to 122", "Restart to hear"]) assert.equal(await bar.getByRole("button", { name, exact: true }).count(), 1, name);
  await bar.getByRole("button", { name: "Volume", exact: true }).press("Enter");
  await page.getByRole("dialog", { name: "Volume" }).getByRole("slider", { name: "Volume" }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("\"Not saved\" stands the bar's gap from \"Clear solo\"", async () => {
  const { page } = await gallery.open("view=Song&loop=on&soloed=bass&unsaved=failing&songs");
  const bar = page.locator(".topbar");
  await bar.locator(".not-saved").waitFor();
  await settled(page);
  const clear = (await bar.locator(".solo-note .button").boundingBox())!, saved = (await bar.getByRole("button", { name: /Not saved/ }).boundingBox())!;
  assert.ok(saved.x - clear.x - clear.width >= 6, `${saved.x - clear.x - clear.width}`);
  await gallery.done(page);
});
