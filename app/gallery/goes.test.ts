// "To Master" and the panel it opens: each amount is its own send's, Remove comes back with Undo, and an agent can take a
// send or the track it goes to from under it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { sending } from "../link/songs.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend, type Its } from "./pretending.ts";
import { graphOf, wholeSong } from "./wholesong.ts";

const gallery = theGallery(), ids = sending();
/** What has been asked to change: each step's thing, field and value. */
const changed = (page: Page) => pretend(page, (p) => p.changes.flatMap((m) => (m.is === "let_go" ? ("back" in m ? [] : m.all.map((s) => [s.set, s.field, s.now])) : "steps" in m ? m.steps.map((s) => ("remove" in s ? [s.remove, "removed"] : "set" in s ? [s.set, s.field, s.now] : [])) : []))) as Promise<unknown[][]>;
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const panel = (page: Page, track: string) => page.getByRole("dialog", { name: `Output of ${track}` });
// The ones in the output panel: behind it the strips have knobs of the same names.
const slider = (page: Page, name: string) => page.getByRole("dialog").getByRole("slider", { name, exact: true });
const reads = (page: Page, name: string) => slider(page, name).getAttribute("aria-valuetext");
const focused = (page: Page) => page.evaluate(() => document.activeElement!.getAttribute("aria-label") ?? document.activeElement!.textContent);

test("by keyboard: it opens on the first control, an amount changes its own send, and Escape goes back to the button", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends"), bass = button(page, "Output of Bass: Master");
  await button(page, "Output of Hats: No output").waitFor();
  await button(page, "Output of Perc: No output").waitFor();
  await bass.focus();
  await page.keyboard.press("Enter");
  await panel(page, "Bass").waitFor();
  await page.waitForFunction(() => document.activeElement!.getAttribute("aria-label") === "Remove: stop sending Bass to Master"); // the first control
  assert.equal(await panel(page, "Bass").getByRole("slider").count(), 1, "a plain connection has no amount");
  assert.deepEqual(await problems(page), []);
  await slider(page, "Bass to Room").focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  await panel(page, "Bass").getByRole("radio", { name: "Post-fader" }).click();
  await answered(page);
  const all = await changed(page);
  assert.deepEqual(all.map((c) => c.slice(0, 2)), [[ids.low.feed, "set.level"], [ids.low.in, "tap"]]);
  assert.ok((all[0]![2] as number) > -20 && all[1]![2] === "after", String(all));
  await page.keyboard.press("Escape");
  await panel(page, "Bass").waitFor({ state: "hidden" });
  assert.equal(await focused(page), "Output of Bass: Master");
  await button(page, "Output of Room: Master").click();
  await panel(page, "Room").getByText("Coming in: Bass, Perc").waitFor();
  assert.deepEqual(faults, []);
});

test("Remove takes that one cable, and Undo brings back the same amount", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=sends");
  await graphOf(page, "Perc");
  await button(page, "Output of Perc: Room +1").click();
  const was = await reads(page, "Perc to Echo");
  await button(page, "Remove: stop sending Perc to Echo").click();
  await button(page, "Output of Perc: Room").waitFor();
  assert.deepEqual(await changed(page), [[ids.second.out, "removed"]]);
  assert.ok(await panel(page, "Perc").evaluate((e) => e.contains(document.activeElement)), "the keyboard stays in the panel");
  await page.keyboard.press("Control+z");
  await button(page, "Output of Perc: Room +1").waitFor();
  assert.equal(await reads(page, "Perc to Echo"), was);
  assert.match((await reads(page, "Perc to Room"))!, /mapped: Energy/);
  await panel(page, "Perc").getByText("Mapped: Energy", { exact: true }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("an agent removes a send that's being dragged: nothing else changes", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await button(page, "Output of Perc: No output").click();
  const other = await reads(page, "Perc to Echo"), box = (await slider(page, "Perc to Room").boundingBox())!, y = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width / 2, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 20, y, { steps: 3 });
  await answered(page); // only then does the pretended dawai know which send is held
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "cable" && x.from !== undefined && p.song.get(x.from)?.kind === "node" && p.moved.some((m) => m.set === x.from) ? [{ remove: x.id }] : []))));
  await slider(page, "Perc to Room").waitFor({ state: "detached" });
  await page.mouse.move(box.x + box.width / 2 + 60, y, { steps: 3 });
  await page.mouse.up();
  await answered(page);
  assert.equal(await reads(page, "Perc to Echo"), other);
  assert.ok((await changed(page)).every((c) => c[0] === ids.first.feed), "only the one that was held was asked about");
  assert.deepEqual(faults, []);
});

test("an agent deletes a track it goes to: the panel says who, with Undo", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await button(page, "Output of Bass: Master").click();
  await slider(page, "Bass to Room").waitFor();
  await page.evaluate(({ room, low }) => (window as unknown as Its).pretend.by("a2", { remove: low.out }, { remove: low.in }, { remove: low.feed }, { remove: room }), ids);
  const said = panel(page, "Bass").getByRole("alert");
  await said.getByText("Moss removed Room, so Bass doesn’t go there any more.").waitFor();
  await settled(page);
  assert.deepEqual(await problems(page), []);
  await said.getByRole("button", { name: "Undo" }).click();
  await answered(page);
  assert.equal(await pretend(page, (p) => p.heard.filter((m) => m.is === "undo").length), 1);
  assert.deepEqual(faults, []);
});

test("while something moves a send, its number beside the place runs, and the line under it says where it was left", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await button(page, "Output of Perc: No output").click();
  await slider(page, "Perc to Echo").waitFor();
  const places = panel(page, "Perc").locator(".place"), room = places.first(), echo = places.last();
  const shows = (number: string, line: string) => page.waitForFunction(([number, line]) => {
    const e = [...document.querySelectorAll(".goes .place")].at(-1)!, under = e.querySelector<HTMLElement>(":scope > span.dim:not([hidden])");
    return e.querySelector(".heard-number")!.textContent === number && (under?.textContent ?? "") === line;
  }, [number, line] as const);
  const move = (to?: { room: number; echo: number }) => page.evaluate(({ to, first, second }) => (window as unknown as Its).pretend.place(0, 0, undefined, {}, to && { [first]: { level: to.room }, [second]: { level: to.echo } }), { to, first: ids.first.feed, second: ids.second.feed });
  const stored = (await echo.locator(".heard-number").textContent())!;
  await move({ room: -3, echo: -20 });
  await shows("−20 dB", `Moved by automation, left at ${stored}`);
  assert.equal(await room.locator(".heard-number").textContent(), "−3 dB");
  await room.getByText("Mapped: Energy, left at −12 dB", { exact: true }).waitFor();
  await move({ room: -3, echo: -30 });
  await shows("−30 dB", `Moved by automation, left at ${stored}`);
  assert.deepEqual(await problems(page), []);
  await move();
  await shows(stored, "Moved by automation");
  await room.getByText("Mapped: Energy", { exact: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("a send's amount is connected to a macro from its menu, a new one and one there is, and nothing jumps", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  const cables = () => page.evaluate((feed) => [...(window as unknown as Its).pretend.song.values()].flatMap((x) => (x.kind === "cable" && x.to === feed ? [[x.into, "amount" in x && x.amount]] : [])).filter(([into]) => into === "level"), ids.second.feed);
  const move = async (from: string) => {
    await button(page, "Output of Perc: No output").click();
    await slider(page, "Perc to Echo").click({ button: "right" });
    await page.getByRole("menuitem", { name: "Map to macro…" }).click();
    // The other way round: the macro is pressed in Pinned, or "+ Macro".
    await (from === "+ Macro" ? page.getByRole("button", { name: "Add a macro", exact: true }) : page.locator(".pinned").getByRole("slider", { name: from })).click();
  };
  await move("+ Macro");
  await page.getByRole("textbox", { name: "Name of Macro 1" }).waitFor();
  await answered(page);
  assert.deepEqual(await cables(), [["level", 6]], "a level by 6 dB at most");
  await page.keyboard.press("Enter");
  await answered(page);
  await page.keyboard.press("Meta+z"); // the macro and its connection, as one
  await answered(page);
  assert.deepEqual(await cables(), []);
  await move("Energy");
  await page.locator(".about-bar.ask").waitFor({ state: "detached" });
  await answered(page);
  assert.deepEqual(await cables(), [["level", 6]]);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in Sound's rows a plain send has no box, unless it's off or a macro moves it", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=sends");
  const feeds = (track: string) => page.getByRole("group", { name: `${track}: sound` }).locator("[data-box]", { hasText: "Send to " });
  await wholeSong(page);
  await feeds("Perc").first().waitFor();
  assert.equal(await feeds("Perc").count(), 1, "Energy moves the one to Room");
  assert.equal(await feeds("Bass").count(), 0);
  await pretend(page, (p) => p.by("a2", ...[...p.song.values()].flatMap((x) => (x.kind === "node" && x.is === "feed" ? [{ set: x.id, field: "on", now: false }] : []))));
  await feeds("Bass").waitFor();
  await page.waitForFunction(() => document.querySelectorAll('[aria-label="Perc: sound"] [data-box]').length === 2);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("nowhere says so, and thirty tracks fit", async () => {
  const { page, faults } = await gallery.open("view=Clips&pretend=sends");
  await button(page, "Output of Hats: No output").click();
  await panel(page, "Hats").getByText("No output, so nobody hears it. Other tracks can still use it as a sidechain.").waitFor();
  assert.deepEqual(await problems(page), []);
  for (const view of ["Clips", "Sound"]) {
    const full = await gallery.open(`view=${view}&state=full`);
    // In Clips the mixer gives way only in a window this low: in a higher one the next 8 bars give way first.
    await full.page.setViewportSize({ width: 1080, height: view === "Clips" ? 600 : 720 });
    if (view === "Sound") await full.page.getByRole("button", { name: "Mixer", exact: true }).click(); // there a track’s output is in the mixer
    if (view === "Clips") {
      await full.page.locator(".clips.gave").waitFor();
      await full.page.keyboard.press("x"); // the mixer has given way to the panel
    }
    await button(full.page, "Output of Hats: Master").click();
    await settled(full.page);
    assert.deepEqual(await problems(full.page), []);
    assert.deepEqual(full.faults, []);
  }
  assert.deepEqual(faults, []);
});
