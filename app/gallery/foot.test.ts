// The browser's foot: the sound that was last listened to, on the window with a program that stands in for dawai. That
// program draws no waveforms, so the test says them.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, pretend, type Its } from "./pretending.ts";

const gallery = theGallery();
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const foot = (page: Page) => panel(page).locator(".sounds-foot");
const row = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) });
const press = async (page: Page, name: string) => { await row(page, name).locator(".name").click(); await answered(page); };
const push = async (page: Page, name: string) => { await foot(page).getByRole("button", { name, exact: true }).click(); await answered(page); };
const says = (page: Page) => panel(page).locator(".says").allInnerTexts();
const tried = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "try_sound" ? [m.sound ?? m.sample] : m.is === "let_go_note" ? ["up"] : [])));
/** dawai's waveform for the `nth` press, the last one if not said. */
const wave = async (page: Page, seconds: number, nth = -1) => {
  await page.evaluate(([seconds, nth]) => {
    const p = (window as unknown as Its).pretend, note = p.heard.flatMap((m) => (m.is === "try_sound" ? [m.note] : [])).at(nth!)!;
    p.say({ is: "waveform", note, seconds: seconds!, parts: Array.from({ length: 120 }, (_, i) => 1 - i / 130) });
  }, [seconds, nth]);
  await frames(page);
};
const drawn = (page: Page) => foot(page).locator("canvas").count();
/** Where the line is, from 0 to 1. */
const at = (page: Page) => foot(page).locator(".heard-wave i").evaluate((e) => Number(e.dataset.at));
const along = (page: Page, more: number) => page.waitForFunction((more) => Number((document.querySelector(".sounds-foot .heard-wave i") as HTMLElement | null)?.dataset.at) > more, more);
const high = async (page: Page) => (await foot(page).boundingBox())!.height;
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const open = async () => {
  const got = await gallery.open("view=Song&pretend=");
  await got.page.getByRole("button", { name: "Browser", exact: true }).click();
  return got;
};

test("the foot plays and stops what was last listened to, with its waveform and a moving line", async () => {
  const { page, faults } = await open();
  assert.match(await foot(page).innerText(), /Click to preview\. Drag to a track\.\s+Import…/);
  const before = await high(page);
  await clean(page);
  await press(page, "Saw");
  assert.equal(await high(page), before, "as high as before anything was");
  assert.equal(await foot(page).locator("b").innerText(), "Saw");
  assert.equal(await drawn(page), 0, "nothing until the waveform is there");
  await wave(page, 30);
  assert.equal(await drawn(page), 1);
  const middles = await foot(page).locator(".first").evaluate((e) => [...e.querySelectorAll(".icon-button, b, .import button")].map((c) => { const r = c.getBoundingClientRect(); return r.y + r.height / 2; }));
  assert.equal(middles.length, 3);
  assert.ok(Math.max(...middles) - Math.min(...middles) <= 1, `the button, the name and Import stand on one line: ${middles}`);
  await along(page, 0.01);
  assert.equal(await high(page), before);
  const [whole, shown] = [(await foot(page).boundingBox())!, (await foot(page).locator("canvas").boundingBox())!];
  assert.ok(shown.y + shown.height <= whole.y + whole.height - 4 && shown.height > 20, "the waveform is inside the foot");
  const bring = (await foot(page).getByRole("button", { name: "Import…" }).boundingBox())!;
  assert.ok(shown.width > whole.width - 24 && bring.x + bring.width > whole.x + whole.width - 14, "the wave and Import reach the right side, also with a short name");
  await clean(page);
  // Stopping in the foot stops the row too, and the line goes back to the start.
  await push(page, "Stop preview");
  assert.deepEqual(await says(page), []);
  await frames(page);
  assert.equal(await at(page), 0);
  assert.equal(await drawn(page), 1, "its shape stays");
  await clean(page);
  await push(page, "Preview Saw");
  assert.deepEqual(await says(page), ["Playing"]);
  assert.deepEqual(await tried(page), ["saw", "up", "saw"]);
  // Short, and it sounds on: the line stops at the end.
  await wave(page, 0.2);
  await along(page, 0.999);
  assert.equal(await at(page), 1);
  assert.deepEqual(await says(page), ["Playing"]);
  // Stopping on the row shows in the foot.
  await press(page, "Saw");
  await foot(page).getByRole("button", { name: "Preview Saw" }).waitFor();
  // Another one: the first one's waveform, come late, isn't shown.
  await press(page, "Saw");
  await press(page, "Tone");
  await wave(page, 1, -2);
  assert.equal(await foot(page).locator("b").innerText(), "Tone");
  assert.equal(await drawn(page), 0);
  // An effect leaves it as it was, and so do a category and a search.
  await press(page, "Echo");
  assert.equal(await foot(page).locator("b").innerText(), "Tone");
  await panel(page).getByRole("radio", { name: "Effects", exact: true }).click();
  await push(page, "Preview Tone");
  assert.equal(await panel(page).getByRole("status").getByText("Tone: Playing").count(), 1, "read aloud, also with no row for it");
  await frames(page);
  await foot(page).getByRole("button", { name: "Stop preview" }).waitFor();
  await push(page, "Stop preview");
  // By keyboard: Return presses it, and Space stays the song's Play.
  await foot(page).getByRole("button", { name: "Preview Tone" }).focus();
  await page.keyboard.press("Enter");
  await answered(page);
  await foot(page).getByRole("button", { name: "Stop preview" }).waitFor();
  const asked = (await tried(page)).length;
  await page.keyboard.press("Space");
  await answered(page);
  assert.equal(await page.evaluate(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "play")), true);
  assert.equal((await tried(page)).slice(asked).includes("tone"), false, "Space didn't press it");
  // Shut and opened again, it shows the same, and nothing plays.
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  assert.equal(await foot(page).locator("b").innerText(), "Tone");
  await foot(page).getByRole("button", { name: "Preview Tone" }).waitFor();
  assert.deepEqual(faults, []);
});

test("a long name is cut, and a removed recording leaves the foot as in the beginning", async () => {
  const { page, faults } = await open();
  const name = "Rain on the tin roof of the shed behind the house, early in the morning";
  await page.evaluate((name) => (window as unknown as Its).pretend.by("a2", { make: { id: "?s", kind: "sample", name, file: "0.wav", rate: 48000, frames: 96000, channels: 1 } }), name);
  await press(page, name);
  await wave(page, 2);
  const [b, button, bring] = [await foot(page).locator("b").boundingBox(), await foot(page).getByRole("button", { name: "Stop preview" }).boundingBox(), await foot(page).getByRole("button", { name: "Import…" }).boundingBox()];
  assert.ok(button!.x + button!.width <= b!.x && b!.x + b!.width <= bring!.x && Math.abs(b!.y + b!.height / 2 - bring!.y - bring!.height / 2) < 4, "button, name and Import on one line");
  assert.equal(await foot(page).locator("b").evaluate((e) => e.scrollWidth > e.clientWidth), true);
  await clean(page);
  await pretend(page, (p) => p.by("a2", { remove: [...p.song.values()].find((x) => x.kind === "sample")!.id as never }));
  await foot(page).getByText("Click to preview. Drag to a track.").waitFor();
  assert.equal((await tried(page)).at(-1), "up");
  assert.deepEqual(faults, []);
});
