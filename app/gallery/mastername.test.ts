// Master's name and its menu, a rack on Master with a device waiting, and Mute and Solo stepping back in the mixer below.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Locator, Page } from "playwright";
import { mixing } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { type Its } from "./pretending.ts";

const gallery = theGallery(), ids = mixing();
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };

/** Its menu by the keyboard, or with `right` by a right-click: what's in it. */
async function menu(page: Page, name: Locator, right = false) {
  if (right) await name.click({ button: "right" }); else await name.press("Meta+Enter");
  const open = page.getByRole("menu", { name: "Master", exact: true });
  await open.waitFor();
  return open;
}

test("Master’s name has Loudness… and Export…, in Clips, in Song and in the mixer", async () => {
  for (const view of ["view=Clips", "view=Song", "view=Song&mixer"]) {
    const { page, faults } = await gallery.open(`${view.replace("&mixer", "")}&pretend=master`);
    if (view.endsWith("mixer")) await button(page, "Mixer").click();
    const name = button(page, "Master: open its panel"), panel = page.getByRole("dialog", { name: "Loudness" });
    await name.waitFor();
    let open = await menu(page, name);
    assert.deepEqual(await open.getByRole("menuitem").allTextContents(), ["Loudness…", "Export…"], view);
    await clean(page);
    await open.getByRole("menuitem", { name: "Loudness…" }).press("Enter");
    await panel.getByRole("heading", { name: "Loudness" }).waitFor();
    await page.keyboard.press("Escape");
    await panel.waitFor({ state: "hidden" });
    open = await menu(page, name, true);
    await open.getByRole("menuitem", { name: "Export…" }).click();
    await panel.getByRole("button", { name: "Export WAV…" }).waitFor();
    await page.waitForFunction(() => document.activeElement?.textContent === "Export WAV…");
    assert.deepEqual(faults, []);
  }
});

test("Mute and Solo in the mixer below step back until their track is pointed at, chosen or reached by keyboard", async () => {
  const { page, faults } = await gallery.open(`view=Song&pretend=mixing&selected=${ids.bass}`);
  await button(page, "Mixer").click();
  const mute = (track: string) => page.locator(`.mx-strip[data-drop-track="${track}"] .mx-two > .mute`);
  /** It's in the dim colour that the rows' names at the left have. */
  const quiet = async (track: string) => (await mute(track).evaluate((e) => getComputedStyle(e).color)) === (await page.locator(".mx-names .dim").first().evaluate((e) => getComputedStyle(e).color));
  const until = async (track: string, is: boolean) => { await settled(page); assert.equal(await quiet(track), is, track); };
  await mute(ids.kick).waitFor();
  await page.mouse.move(0, 0);
  await until(ids.kick, true);
  await until(ids.bass, false);
  await mute(ids.kick).hover();
  await until(ids.kick, false);
  await page.mouse.move(0, 0);
  await until(ids.kick, true);
  await mute(ids.snare).focus();
  await until(ids.snare, false);
  // Muted, as by an agent.
  await page.evaluate((snare) => {
    const p = (window as unknown as Its).pretend, own = [...p.song.values()].find((t) => t.kind === "node" && t.in === snare && t.is === "mute")!;
    p.by("a2", { set: own.id, field: "set.mute", now: true });
  }, ids.snare);
  await page.locator(`.mx-strip[data-drop-track="${ids.snare}"] .mx-two > .mute[aria-pressed="true"]`).waitFor();
  await mute(ids.bass).focus();
  await until(ids.snare, false); // one that's on never steps back
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a track whose only way out is a send is named by it, not “No output”", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=mixing");
  await button(page, "Mixer").click();
  await button(page, "Output of Snare: Drum bus").waitFor();
  await page.evaluate((snare) => {
    const p = (window as unknown as Its).pretend, out = [...p.song.values()].find((t) => t.kind === "cable" && t.from === snare && t.to !== undefined && p.song.get(t.to as never)?.kind === "track")!;
    p.by("a2", { remove: out.id as never });
  }, ids.snare);
  await button(page, "Output of Snare: Big hall +1").waitFor();
  assert.equal(await button(page, "Output of Snare: Big hall +1").innerText(), "→ Big hall +1");
  assert.equal(await page.locator(".mx").getByText("No output").count(), 0);
  assert.deepEqual(faults, []);
});

test("in the output panel a send’s letter stands as far from its knob as under the track", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=mixing");
  // A fifth track that's sent to: not all fit under the track then.
  await page.evaluate((kick) => {
    (window as unknown as Its).pretend.by("a2", { make: { id: "?t", kind: "track", name: "Tape", colour: 9, order: 20 } }, { make: { id: "?f", kind: "node", in: kick, is: "feed", name: "Feed", on: true, x: 0, y: 0, set: { level: -12 } } },
      { make: { id: "?a", kind: "cable", from: kick, to: "?f", into: "sound", tap: "after" } }, { make: { id: "?b", kind: "cable", from: "?f", to: "?t", into: "sound" } });
  }, ids.kick);
  await button(page, "+2 more sends of Kick").waitFor();
  await button(page, "Output of Kick: Drum bus").click();
  const dialog = page.getByRole("dialog", { name: "Output of Kick" });
  await dialog.getByRole("group", { name: "Sends of Kick" }).waitFor();
  /** From the knob to the first letter after it. */
  const gap = (cell: Locator) => cell.evaluate((e) => {
    const letter = e.querySelector("button.send-letter")!, text = document.createRange();
    text.setStart(letter.firstChild!, 0);
    text.setEnd(letter.firstChild!, 1);
    return text.getBoundingClientRect().left - letter.previousElementSibling!.getBoundingClientRect().right;
  });
  const under = await gap(page.locator(`.strip[data-drop-track="${ids.kick}"] .track-sends > .send-knobs > .send`).first());
  const inPanel = await gap(dialog.locator(".send-knobs.all > .send").first());
  assert.ok(Math.abs(under - inPanel) <= 1, `${under} under the track, ${inPanel} in the panel`);
  await clean(page);
  assert.deepEqual(faults, []);
});
