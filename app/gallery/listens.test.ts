// Choosing what a compressor listens to, on a song that a program sends the window. The program knows no loops: what's
// refused is said in `refusal`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const steps = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));

/** The "Sidechain: …" rows that show, by the device each is of. */
const rows = (page: Page) => page.locator("[data-listens] button").evaluateAll((all) => all.map((b) => (b as HTMLElement).innerText));
const bar = (page: Page) => page.locator(".about-bar.ask [role=status] b");
const name = (page: Page, track: string) => page.locator(".graph-rail").getByRole("button", { name: track, exact: true });
/** Picks "Change…" on a device's sidechain. */
const change = async (page: Page, device: string) => {
  await page.getByRole("button", { name: new RegExp(`^Sidechain: .*, ${device}$`) }).click();
  await page.getByRole("menuitem", { name: "Change…" }).click();
  await bar(page).getByText(`Sidechain of ${device}: click a track.`).waitFor();
};

test("a device that follows a track says which, and Change…, Remove and Sidechain… change only that one", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  await page.getByRole("button", { name: "Sidechain: Drums, Compressor" }).waitFor();
  assert.deepEqual(await rows(page), ["Sidechain: Drums"]);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("button", { name: "Sidechain: Drums, Compressor" }).click();
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await answered(page);
  assert.deepEqual([await rows(page), (await steps(page)).at(-1)!.map((s) => Object.keys(s))], [[], [["remove"]]]);
  // With none, it's in the device's menu. Drums has three Notes boxes, so its name asks which.
  await page.locator(".patch .node > [data-item]", { hasText: "compressor" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Sidechain…" }).click();
  await bar(page).getByText("Sidechain of Compressor: click a track.").waitFor();
  assert.equal(await name(page, "Bass").getAttribute("data-can"), null, "it has one Notes box, so it can't follow itself");
  await name(page, "Drums").hover();
  await bar(page).getByText("Compressor sidechain: Drums").waitFor();
  assert.deepEqual(await problems(page), []);
  await name(page, "Drums").click();
  const which = page.getByRole("menu", { name: "Compressor sidechain" });
  await which.waitFor();
  assert.deepEqual(await which.getByRole("menuitem").allInnerTexts().then((all) => all.map((x) => x.trim())), ["All of Drums", "Kick", "Hats", "Clap"]);
  assert.deepEqual(await problems(page), []);
  // Escape goes back to the picking.
  await page.keyboard.press("Escape");
  await which.waitFor({ state: "hidden" });
  await bar(page).getByText("Sidechain of Compressor: click a track.").waitFor();
  await name(page, "Drums").click();
  await which.getByRole("menuitem", { name: "Kick" }).click();
  await page.getByRole("button", { name: "Sidechain: Drums: Kick, Compressor" }).waitFor();
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  // All of Drums, and then what dawai refuses is said in the bar, and the picking goes on.
  await change(page, "Compressor");
  await name(page, "Drums").click();
  await page.getByRole("menuitem", { name: "All of Drums" }).click();
  await page.getByRole("button", { name: "Sidechain: Drums, Compressor" }).waitFor();
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await change(page, "Compressor");
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle: Bass > Drums > Bass" }; });
  await name(page, "Drums").click();
  await page.getByRole("menuitem", { name: "Hats" }).click();
  await bar(page).getByText("That goes round in a circle: Bass > Drums > Bass.").waitFor();
  await page.keyboard.press("Escape");
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Sidechain: Drums, Compressor" }).waitFor();
  assert.deepEqual(await problems(page), []);
  // An agent adds a second one, and connects two things to the first.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], duck = all.flatMap((x) => (x.kind === "cable" && x.into === "trigger" ? [x.to] : []))[0]!;
    const node = all.find((x) => x.id === duck) as unknown as { in: never }, drums = all.find((x) => x.kind === "track" && x.name === "Drums")!, kick = all.find((x) => x.kind === "node" && x.in === drums.id && x.is === "notes")!;
    p.by("a2", { make: { id: "?c", kind: "node", in: node.in, is: "compressor", name: "Squash", on: true, x: 0, y: 0 } },
      { make: { id: "?w", kind: "cable", from: duck, to: "?c" } }, { make: { id: "?t", kind: "cable", from: kick.id as never, to: duck, into: "trigger", tap: "before" } });
  });
  await page.getByRole("button", { name: /^Sidechain: Drums and .+, Compressor$/ }).waitFor();
  assert.deepEqual(await problems(page), []);
  await page.locator(".patch .node > [data-item]", { hasText: "Squash" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Sidechain…" }).click();
  await name(page, "Drums").click();
  await page.getByRole("menuitem", { name: "All of Drums" }).click();
  await page.getByRole("button", { name: "Sidechain: Drums, Squash" }).waitFor();
  // In its panel, where the track's sound is taken, and that a muted one is still heard.
  await page.getByRole("button", { name: /^Squash(?! on$)/ }).dblclick();
  const panel = page.getByRole("group", { name: "Squash" }), taps = panel.getByRole("radiogroup");
  assert.deepEqual(await taps.getByRole("radio").allTextContents(), ["Ignore mute", "Post-fader"]);
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, mute = [...p.song.values()].find((x) => x.kind === "node" && x.is === "mute" && (p.song.get(x.in as never) as { name?: string }).name === "Drums")!;
    p.by("a2", { set: mute.id as never, field: "set.mute", now: true });
  });
  await panel.getByText("Drums is muted, but this still hears it.").waitFor();
  assert.deepEqual(await problems(page), []);
  await taps.getByRole("radio", { name: "Post-fader" }).click();
  await answered(page);
  assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "Post-fader");
  assert.equal(await panel.getByText("still hears it").count(), 0);
  assert.deepEqual(faults, []);
});

test("a control that listens, a Follow or a Random, has a panel with the same choices, and nothing said in it carries over", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=boxes&open=bass");
  // An agent puts one of each on the bass's filter, listening to the drums.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()], drums = all.find((x) => x.kind === "track" && x.name === "Drums")!;
    const duck = all.flatMap((x) => (x.kind === "cable" && x.into === "trigger" ? [x.to] : []))[0]!, box = (all.find((x) => x.id === duck) as unknown as { in: never }).in;
    const notes = all.find((x) => x.kind === "node" && x.in === box && x.is === "notes")!, filter = all.find((x) => x.kind === "node" && x.in === notes.id && x.is === "filter")!;
    for (const [is, name, into] of [["follow", "Pump", "cutoff"], ["random", "Jitter", "cutoff"]] as const) p.by("a2", { make: { id: "?c", kind: "node", in: notes.id as never, is, name, on: true, x: 0, y: 0 } },
      { make: { id: "?w", kind: "cable", from: "?c", to: filter.id as never, into, amount: 6 } }, { make: { id: "?t", kind: "cable", from: drums.id as never, to: "?c", into: "trigger", tap: "raw" } });
  });
  await settled(page);
  const editor = page.locator(".graph-view");
  for (const name of ["Pump", "Jitter"]) {
    const box = editor.getByRole("button", { name: new RegExp(`^${name}, ${name === "Pump" ? "Follow" : "Random"}(, |$)`) }), panel = page.getByRole("group", { name, exact: true }), taps = panel.getByRole("radiogroup");
    await box.dblclick();
    await panel.getByRole("button", { name: `Sidechain: Drums, ${name}` }).waitFor();
    assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "Ignore mute");
    assert.ok((await panel.getByRole("slider").count()) > 0);
    assert.deepEqual(await problems(page), []);
    await taps.getByRole("radio", { name: "Post-fader" }).click();
    await answered(page);
    assert.equal(await taps.getByRole("radio", { checked: true }).textContent(), "Post-fader");
    // Escape goes back to the patch, with the keyboard on the box it came from.
    await taps.getByRole("radio", { name: "Post-fader" }).press("Escape");
    await settled(page);
    assert.equal(await panel.count(), 0);
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")?.split(", ")[0]), name);
  }
  // Refused in one's panel, then straight on to the other's: the other says nothing of it.
  const row = page.getByRole("group", { name: "Bass: sound" }); // its card, in the whole song
  await editor.getByRole("button", { name: /^Pump, Follow(, in |$)/ }).dblclick();
  await pretend(page, (p) => { p.refusal = { wrong: "That goes round in a circle" }; });
  await page.getByRole("group", { name: "Pump" }).getByRole("button", { name: "Sidechain: Drums, Pump" }).click();
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await page.getByRole("alert").getByText("That goes round in a circle.").waitFor();
  await wholeSong(page);
  await row.getByRole("button", { name: /^Compressor/ }).press("Enter");
  await page.getByRole("group", { name: "Compressor" }).waitFor();
  assert.equal(await page.getByText("That goes round in a circle.").count(), 0);
  assert.deepEqual(faults, []);
});
