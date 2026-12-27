// A sound that goes back through a Delay, in the Sound tab: the cable above the boxes, and taking it away.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const focused = (page: Page) => page.evaluate(() => document.activeElement!.closest("[data-box-id]")?.getAttribute("aria-label") ?? document.activeElement!.closest("[data-box-id]")?.textContent);
const labels = (page: Page) => page.locator(".back-label");
/** How far down the first box of the tab starts. */
const down = async (page: Page) => (await page.locator('.patch [data-part="chain"]').first().boundingBox())!.y;

test("in each state the screen is fine, and each cable back says where it's from", async () => {
  for (const [state, says] of [["back", ["Return from Filter"]], ["back-two", ["Return from Drive", "Return from Filter"]], ["back-off", ["Return from Filter"]]] as const) {
    const { page, faults } = await gallery.open(`view=Sound&state=${state}&open=bass&tab=Sound`);
    await page.setViewportSize({ width: 1080, height: 900 });
    await settled(page);
    assert.deepEqual(await labels(page).evaluateAll((all) => all.sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top).map((e) => e.firstChild!.textContent)), says, state);
    assert.equal(await labels(page).first().getAttribute("title"), state === "back-off" ? "Delay is off, so nothing goes back." : null);
    assert.equal(await page.locator(".patch .cable.silent").count(), state === "back-off" ? 1 : 0);
    // The row's mark for the chosen track is a pseudo element, which stops axe reading a box's state there (gallery/AGENTS.md).
    await page.locator(".sound-row.selected").evaluate((e) => e.classList.remove("selected"));
    assert.deepEqual(await problems(page), [], state);
    assert.deepEqual(faults, []);
  }
});

test("a new cable back waits for a held knob, and Remove takes exactly it away, with the keyboard on the Delay", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend&open=bass&tab=Sound");
  const tab = page.locator(".patch");
  await tab.waitFor();
  // A Delay after the Filter, which an agent then feeds back into.
  await pretend(page, (p) => {
    const all = [...p.song.values()], filter = all.find((x) => x.kind === "node" && x.name === "Filter")!;
    const out = all.find((x) => x.kind === "cable" && x.from === filter.id)!;
    p.by("a2", { make: { id: "?d", kind: "node", in: (filter as unknown as { in: never }).in, is: "delay", name: "Delay", on: true, x: 0, y: 0 } },
      { set: out.id, field: "from", now: "?d" }, { make: { id: "?w", kind: "cable", from: filter.id as never, to: "?d", into: "sound" } });
  });
  await tab.getByText("Delay", { exact: true }).waitFor();
  const before = await down(page), knob = (await tab.getByRole("slider").first().boundingBox())!;
  await page.mouse.move(knob.x + knob.width / 2, knob.y + knob.height / 2);
  await page.mouse.down();
  await pretend(page, (p) => {
    const all = [...p.song.values()], named = (name: string) => all.find((x) => x.kind === "node" && x.name === name)!.id as never;
    p.by("a2", { make: { id: "?b", kind: "cable", from: named("Delay"), to: named("Filter"), into: "sound" } });
  });
  await page.waitForFunction(() => [...(window as unknown as Its).pretend.song.values()].filter((x) => x.kind === "cable" && x.into === "sound").length > 0);
  await frames(page);
  assert.deepEqual([await labels(page).count(), await down(page)], [0, before], "held");
  await page.mouse.up();
  await labels(page).waitFor();
  assert.equal(await down(page), before + 28);
  const cable = await pretend(page, (p) => [...p.song.values()].find((x) => x.kind === "cable" && x.from !== undefined && p.song.get(x.to as never)?.kind === "node" && (p.song.get(x.from as never) as { name?: string } | undefined)?.name === "Delay" && (p.song.get(x.to as never) as { name?: string } | undefined)?.name === "Filter")!.id);
  await page.getByRole("button", { name: "Remove: Delay back into Filter" }).press("Enter");
  await answered(page);
  await labels(page).waitFor({ state: "detached" });
  const asked = await pretend(page, (p) => p.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
  assert.deepEqual(asked, [[{ remove: cable }]]);
  assert.match((await focused(page))!, /^Filter/);
  assert.deepEqual(faults, []);
});
