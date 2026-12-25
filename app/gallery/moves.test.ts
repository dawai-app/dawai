// What a macro moves, on a song that a program sends the window. The program removes only what it's told to, not the cables.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const steps = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [m.steps] : [])));
const focused = (page: Page) => page.evaluate(() => document.activeElement!.getAttribute("aria-label") ?? document.activeElement!.textContent);
/** An agent makes another macro, Dirt, has Energy move it, and has Energy move `more` other things too. */
const agentAdds = (page: Page, more: number) => page.evaluate((more) => {
  const p = (window as unknown as Its).pretend, all = [...p.song.values()], energy = all.find((x) => x.kind === "node" && x.name === "Energy")!.id as never;
  const filter = all.find((x) => x.kind === "node" && x.is === "filter")!.id as never;
  p.by("a2", { make: { id: "?m", kind: "node", in: "song" as never, is: "macro", name: "Dirt", on: true, x: 9999, y: 0 } },
    { make: { id: "?w", kind: "cable", from: energy, to: "?m" as never, into: "value", amount: 45 } },
    ...Array.from({ length: more }, (_, i) => ({ make: { id: `?${i}` as const, kind: "cable" as const, from: energy, to: filter, into: "cutoff", amount: i } })));
}, more);

test("a macro's list: each amount is dragged or typed, each connection removed, and the macro deleted", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const list = page.getByRole("dialog", { name: "What Energy moves" }), amount = list.getByRole("slider");
  await page.getByRole("button", { name: "Energy: moves 1 thing" }).click();
  await amount.waitFor();
  assert.equal(await focused(page), "How far Energy moves Bass: Filter cutoff", "the keyboard goes to the amount, not to Delete");
  await list.getByText("up to +24 semitones").waitFor();
  assert.deepEqual(await problems(page), []);
  // Typed: a plain number may mean Hz, so it's asked for again.
  await amount.focus(); // the check of the screen takes the keyboard away
  await page.keyboard.press("Enter");
  await page.keyboard.type("300");
  await page.keyboard.press("Enter");
  await list.getByRole("alert").getByText("Type a value such as +12 semitones").waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await list.count(), 1, "Escape closes the field, and not the list");
  await page.keyboard.press("Enter");
  await page.keyboard.type("+12 st");
  await page.keyboard.press("Enter");
  await list.getByText("up to +12 semitones").waitFor();
  await answered(page);
  assert.deepEqual((await steps(page)).map((s) => s.map((x) => ["field" in x && x.field, "now" in x && x.now])), [[["amount", 12]]]);
  // Dragged: only the number moves, until it's let go.
  const box = (await amount.boundingBox())!, x = box.x + box.width / 2, y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 20, y, { steps: 4 });
  await settled(page);
  assert.equal(await list.getByText("up to +12 semitones").count(), 0);
  assert.equal((await steps(page)).length, 1);
  await page.mouse.up();
  await answered(page);
  assert.equal((await steps(page)).length, 2);
  // What dawai won't have stands under the row, and the amount is as it was.
  const was = await amount.getAttribute("aria-valuetext");
  await pretend(page, (p) => { p.refusal = { wrong: "That's too much" }; });
  await amount.focus();
  await page.keyboard.press("ArrowRight");
  await list.getByRole("alert").getByText("That’s too much.").waitFor();
  assert.equal(await amount.getAttribute("aria-valuetext"), was);
  assert.deepEqual(await problems(page), []);
  // Thirty things, one of them another macro, which says what moves it.
  await page.keyboard.press("Escape");
  await agentAdds(page, 28);
  await page.getByRole("button", { name: "Energy: moves 30 things" }).click();
  await amount.nth(29).waitFor();
  assert.deepEqual(await problems(page), []);
  await list.getByRole("button", { name: "Remove: Energy moves Bass: Filter cutoff" }).first().click();
  await amount.nth(29).waitFor({ state: "detached" });
  assert.equal(await focused(page), "Remove: Energy moves Dirt", "the keyboard goes to the next one");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Dirt: moves nothing yet" }).click();
  const dirt = page.getByRole("dialog", { name: "What Dirt moves" });
  await dirt.getByRole("slider", { name: "How far Energy moves Dirt" }).waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  // It's being dragged while an agent removes it: the row goes, and nothing is asked.
  const asked = (await steps(page)).length, there = (await dirt.getByRole("slider").boundingBox())!;
  await page.mouse.move(there.x + there.width / 2, there.y + there.height / 2);
  await page.mouse.down();
  await page.mouse.move(there.x + there.width, there.y + there.height / 2, { steps: 3 });
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, cable = [...p.song.values()].find((x) => x.kind === "cable" && x.into === "value")!;
    p.by("a2", { remove: cable.id as never });
  });
  await dirt.getByRole("slider").waitFor({ state: "detached" });
  await page.mouse.up();
  await answered(page);
  assert.equal((await steps(page)).length, asked);
  // And the macro itself, while its list is open.
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, macro = [...p.song.values()].find((x) => x.kind === "node" && x.name === "Dirt")!;
    p.by("a2", { remove: macro.id as never });
  });
  await says(page, "Moss removed “Dirt”.");
  assert.equal(await dirt.count(), 0);
  // Delete, from the knob's menu: the keyboard goes to the next macro.
  await agentAdds(page, 0);
  await page.getByRole("slider", { name: "Energy" }).click({ button: "right" });
  await page.getByRole("button", { name: "What it moves" }).or(page.getByRole("menuitem", { name: "What it moves" })).click();
  await amount.first().waitFor();
  assert.match((await focused(page))!, /^How far Energy moves/);
  await list.getByRole("button", { name: "Delete Energy" }).click();
  await says(page, /Deleted Energy\. It moved \d+ things\./);
  await answered(page);
  assert.equal(await focused(page), "Dirt");
  assert.equal(await page.locator(".notice", { hasText: "Deleted Energy" }).getByRole("button", { name: "Undo" }).count(), 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});
