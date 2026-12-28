// Delete and double-click put levels and device knobs back, and never make a track suddenly loud.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery();
/** The values of each change that's been asked for. */
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m): unknown[] => (m.is === "edit" ? [m.steps.map((s) => ("set" in s ? s.now : s))] : m.is === "turn" || m.is === "let_go" ? [m.all.map((s) => ("now" in s ? s.now : s))] : []))) as Promise<unknown[][]>;
/** An agent sets the level of each of these tracks, in dB. */
const levels = async (page: Page, set: Record<string, number>) => {
  await page.evaluate((set) => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()] as { id: string; kind: string; name?: string; in?: string; is?: string }[];
    const level = (name: string) => all.find((n) => n.is === "level" && all.some((t) => t.kind === "track" && t.name === name && t.id === n.in))!.id;
    p.by("a2", ...Object.entries(set).map(([name, db]) => ({ set: level(name) as never, field: "set.level", now: db })));
  }, set);
  await answered(page);
};

test("a level goes back to 0 dB on Delete or a double-click, one or several, and never jumps up", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend");
  const sliders = page.getByRole("slider", { name: / level$/ });
  await sliders.first().waitFor();
  const [one, two] = (await sliders.evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")!.replace(/ level$/, "")))).filter((n) => n !== "Master") as [string, string];
  const level = (name: string) => page.getByRole("slider", { name: `${name} level` }).first(), reads = (name: string) => level(name).getAttribute("data-value");

  await levels(page, { [one]: -20 });
  let before = (await asked(page)).length;
  await level(one).dblclick();
  await says(page, `Not reset: ${one} would be 20 dB louder. Type a value instead.`);
  // A key after a refusal still steps from where the level is.
  await level(one).press("Delete");
  await answered(page);
  assert.deepEqual([(await asked(page)).length, await reads(one)], [before, "−20 dB"]);
  await level(one).press("ArrowDown");
  await answered(page);
  assert.ok(Number((await reads(one))!.replace("−", "-").replace(" dB", "")) < -20, (await reads(one))!);

  await levels(page, { [one]: -4 });
  await level(one).press("Delete");
  await answered(page);
  assert.equal(await reads(one), "0 dB");

  // Two selected: both or neither, as one change.
  await levels(page, { [one]: -5, [two]: -20 });
  await level(one).click({ modifiers: ["Shift"] });
  await level(two).click({ modifiers: ["Shift"] });
  before = (await asked(page)).length;
  await level(one).press("Delete");
  await says(page, `Not reset: ${two} would be 20 dB louder.`);
  await answered(page);
  assert.equal((await asked(page)).length, before);

  await levels(page, { [two]: -3 });
  await level(one).press("Delete");
  await answered(page);
  assert.deepEqual((await asked(page)).slice(before), [[0, 0]]);
  assert.deepEqual([await reads(one), await reads(two)], ["0 dB", "0 dB"]);
  // Last, because it presses Escape, which lets the selection go.
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a device's knob goes back to the value the device starts with", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend&open=bass&tab=sound");
  const cutoff = page.getByRole("slider", { name: "Cutoff" }).first();
  await cutoff.waitFor();
  const reads = () => cutoff.getAttribute("data-value");
  await cutoff.press("PageDown");
  await answered(page);
  const turned = await reads();
  await cutoff.press("Delete");
  await answered(page);
  assert.equal(await reads(), "1 kHz", `was ${turned}`);
  assert.deepEqual(faults, []);
});
