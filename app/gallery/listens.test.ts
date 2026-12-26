// Choosing what a compressor listens to, on a song that a program sends the window. The program knows no loops: what's
// refused is said in `refusal`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const steps = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));

test("a box with a trigger says what it listens to, and its menu changes only that one", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await page.getByRole("tab", { name: "Sound", exact: true }).last().click();
  const menus = page.getByRole("combobox", { name: /listens to$/ }), chosen = () => menus.evaluateAll((all) => all.map((m) => (m as HTMLSelectElement).value));
  const choose = async (at: number, what: string) => { await menus.nth(at).selectOption(what); await answered(page); };
  assert.deepEqual(await chosen(), ["Drums"]);
  assert.deepEqual(await menus.locator("option").allTextContents(), ["Its own sound", "Drums", "Drums: Kick", "Drums: Hats", "Drums: Clap"]);
  assert.deepEqual(await problems(page), []);
  await choose(0, "Its own sound");
  assert.deepEqual([await chosen(), (await steps(page)).at(-1)!.map((s) => Object.keys(s))], [["Its own sound"], [["remove"]]]);
  assert.deepEqual(await problems(page), []);
  await choose(0, "Drums: Kick");
  assert.deepEqual(await chosen(), ["Drums: Kick"]);
  assert.deepEqual(await problems(page), []);
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle: Bass > Drums > Bass" }; });
  await choose(0, "Drums");
  await page.getByRole("alert").getByText("That goes round in a circle: Bass > Drums > Bass.").waitFor();
  assert.deepEqual(await chosen(), ["Drums: Kick"]);
  assert.deepEqual(await problems(page), []);
  // An agent adds a second one, and connects two things to the first.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], duck = all.flatMap((x) => (x.kind === "cable" && x.into === "trigger" ? [x.to] : []))[0]!;
    const node = all.find((x) => x.id === duck) as unknown as { in: never }, drums = all.find((x) => x.kind === "track" && x.name === "Drums")!;
    p.by("a2", { make: { id: "?c", kind: "node", in: node.in, is: "compressor", name: "Squash", on: true, x: 0, y: 0 } },
      { make: { id: "?w", kind: "cable", from: duck, to: "?c" } }, { make: { id: "?t", kind: "cable", from: drums.id as never, to: duck, into: "trigger", tap: "before" } });
  });
  await settled(page);
  assert.deepEqual(await chosen(), ["Drums: Kick and Drums", "Its own sound"]);
  assert.deepEqual(await problems(page), []);
  await choose(1, "Drums");
  assert.deepEqual(await chosen(), ["Drums: Kick and Drums", "Drums"]);
  await choose(0, "Drums: Clap");
  assert.deepEqual(await chosen(), ["Drums: Clap", "Drums"]);
  // In its panel, where the track's sound is taken, and that a muted one is still heard.
  await page.getByRole("button", { name: /^Squash/ }).dblclick();
  const panel = page.getByRole("group", { name: "Squash" }), taps = panel.getByRole("radiogroup");
  assert.deepEqual(await taps.getByRole("radio").allTextContents(), ["Even when it’s muted", "After its level"]);
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, mute = [...p.song.values()].find((x) => x.kind === "node" && x.is === "mute" && (p.song.get(x.in as never) as { name?: string }).name === "Drums")!;
    p.by("a2", { set: mute.id as never, field: "set.mute", now: true });
  });
  await panel.getByText("Drums is muted, but this still hears it.").waitFor();
  assert.deepEqual(await problems(page), []);
  await taps.getByRole("radio", { name: "After its level" }).click();
  await answered(page);
  assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "After its level");
  assert.equal(await panel.getByText("still hears it").count(), 0);
  assert.deepEqual(faults, []);
});

test("a control that listens, a Follow or a Random, has a panel with the same choices, and nothing said in it carries over", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await page.getByRole("tab", { name: "Sound", exact: true }).last().click();
  // An agent puts one of each on the bass's filter, listening to the drums.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], drums = all.find((x) => x.kind === "track" && x.name === "Drums")!;
    const duck = all.flatMap((x) => (x.kind === "cable" && x.into === "trigger" ? [x.to] : []))[0]!, box = (all.find((x) => x.id === duck) as unknown as { in: never }).in;
    const notes = all.find((x) => x.kind === "node" && x.in === box && x.is === "notes")!, filter = all.find((x) => x.kind === "node" && x.in === notes.id && x.is === "filter")!;
    for (const [is, name, into] of [["follow", "Pump", "cutoff"], ["random", "Jitter", "cutoff"]] as const) p.by("a2", { make: { id: "?c", kind: "node", in: notes.id as never, is, name, on: true, x: 0, y: 0 } },
      { make: { id: "?w", kind: "cable", from: "?c", to: filter.id as never, into, amount: 6 } }, { make: { id: "?t", kind: "cable", from: drums.id as never, to: "?c", into: "trigger", tap: "raw" } });
  });
  await settled(page);
  const editor = page.getByRole("region", { name: "Bass editor" });
  for (const name of ["Pump", "Jitter"]) {
    const box = editor.getByRole("button", { name: new RegExp(`^${name}(, |$)`) }), panel = page.getByRole("group", { name, exact: true }), taps = panel.getByRole("radiogroup");
    await box.dblclick();
    assert.equal(await panel.getByRole("combobox", { name: `What ${name} listens to` }).inputValue(), "Drums");
    assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "Even when it’s muted");
    assert.ok((await panel.getByRole("slider").count()) > 0);
    assert.deepEqual(await problems(page), []);
    await taps.getByRole("radio", { name: "After its level" }).click();
    await answered(page);
    assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "After its level");
    // Escape goes back to the patch, with the keyboard on the box it came from.
    await taps.getByRole("radio", { name: "After its level" }).press("Escape");
    await settled(page);
    assert.equal(await panel.count(), 0);
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")?.split(", ")[0]), name);
  }
  // Refused in one's panel, then straight on to the other's: the other says nothing of it.
  const row = page.getByRole("group", { name: "Bass: sound" });
  await editor.getByRole("button", { name: /^Pump(, in |$)/ }).dblclick();
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle" }; });
  await page.getByRole("group", { name: "Pump" }).getByRole("combobox").selectOption("Drums: Kick");
  await page.getByRole("alert").getByText("That goes round in a circle.").waitFor();
  await row.getByRole("button", { name: /^Compressor/ }).press("Enter"); // a click first would show the patch in between
  await page.getByRole("group", { name: "Compressor" }).waitFor();
  assert.equal(await page.getByText("That goes round in a circle.").count(), 0);
  assert.deepEqual(faults, []);
});
