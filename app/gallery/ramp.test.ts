// A ramp from the window on a song that a program sends it: started from a knob, taken by keyboard, and given back.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { frames, knob, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();

test("Ramp in a knob's menu fills the box, the ramp is stopped from Upcoming changes, and a hand's knob is given back", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend");
  const asked = () => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "ramp" || m.is === "stop_ramp" || m.is === "give_back" ? [(({ ask: _, ...rest }) => rest)(m)] : [])));
  const answered = async () => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
  await knob(page).press("ControlOrMeta+Enter");
  await page.getByRole("menuitem", { name: "Fade to…" }).click();
  const box = page.locator(".ramp-box"), to = box.getByRole("textbox", { name: "to" });
  await page.waitForFunction(() => document.activeElement?.closest(".ramp-box") !== null);
  await page.keyboard.type("140");
  await page.keyboard.press("Enter");
  await box.getByText("Use 0 to 100.").waitFor();
  assert.deepEqual(await problems(page), []);
  await to.fill("90");
  await to.press("Enter");
  await answered();
  const coming = page.getByRole("list", { name: "Upcoming changes" });
  await coming.getByRole("button", { name: /^Cancel: Fade/ }).waitFor();
  // It begins, and is under way for four bars.
  await pretend(page, (p) => p.land());
  const stop = coming.getByRole("button", { name: "Stop: Fade on Energy" });
  await stop.waitFor();
  await coming.getByText("4 bars left").waitFor();
  assert.deepEqual(await problems(page), []);
  await stop.press("Enter");
  await answered();
  await coming.getByRole("button", { name: "Stop: Fade on Energy" }).waitFor({ state: "detached" });
  // A hand takes the knob. As dawai would with automation on it, the program then says that it's taken.
  await knob(page).press("ArrowUp");
  await answered();
  await pretend(page, (p) => p.say({ is: "taken", taken: (p.taken = p.taken.map((t) => ({ set: t.set, field: t.field, by: "p1", back: "curve" as const, does: "hand" as const, on: false }))) }));
  const back = page.locator(".macros").getByRole("button", { name: "Turn back on: Energy" });
  await back.press("Enter");
  await answered();
  await back.waitFor({ state: "detached" });
  const all = await asked(), set = (all[0] as { set: string }).set;
  assert.deepEqual(all, [{ is: "ramp", set, field: "set.value", to: 90, bars: 4 }, { is: "stop_ramp", set, field: "set.value" }, { is: "give_back", set, field: "set.value" }]);
  assert.deepEqual(faults, []);
});
