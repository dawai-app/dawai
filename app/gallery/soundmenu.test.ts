// A recording's menu in the Sounds tab: its name, and taking it out of the song.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { answered, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
/** A row's buttons stand on it once it has the keyboard. */
const onto = (page: Page, name: string) => panel(page).locator("li[id^='sound-']").filter({ has: page.locator(".name").getByText(name, { exact: true }) }).focus();
const names = (page: Page) => panel(page).locator(".what .name").allInnerTexts();
const sent = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : [])));
const focused = (page: Page) => page.evaluate(() => document.activeElement?.querySelector(".what .name")?.textContent ?? document.activeElement?.textContent);
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const long = "Rain on a tin roof, recorded from the kitchen window";

test("a recording can be renamed and removed, and one that's played says why it stays", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await page.setViewportSize({ width: 1080, height: 700 });
  await pretend(page, (p) => p.by("a2", ...["Rain on a tin roof, recorded from the kitchen window", "Chop", "Clang"].map((name, i) => ({ make: { id: `?s${i}` as const, kind: "sample" as const, name, file: `${i}.wav`, rate: 48000, frames: 48000, channels: 2 } }))));
  await page.getByRole("button", { name: "Browser", exact: true }).click();
  await panel(page).locator(".day", { hasText: "This song" }).waitFor();
  await panel(page).locator(".what .name", { hasText: "Clang" }).scrollIntoViewIfNeeded();

  // Its own button, which only a wide window has, and the name is typed where it stood. Enter adds nothing.
  await page.setViewportSize({ width: 1440, height: 700 });
  await onto(page, "Chop");
  await panel(page).getByRole("button", { name: "Chop menu" }).click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  const box = panel(page).getByRole("textbox", { name: "Name of Chop" });
  await box.fill("Break");
  await box.press("Enter");
  await answered(page);
  assert.deepEqual((await names(page)).slice(-3), [long, "Break", "Clang"]);
  assert.equal(await focused(page), "Break", "the keyboard is back on the row");
  assert.deepEqual((await sent(page)).map((s) => "field" in s && [s.field, s.now]), [["name", "Break"]]);
  await page.setViewportSize({ width: 1080, height: 700 });

  // Cmd Enter opens the menu of the row that has the keyboard, and Escape in the field leaves the name.
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await panel(page).getByRole("textbox", { name: "Name of Break" }).press("Escape");
  await answered(page);
  assert.equal((await sent(page)).length, 1, "nothing more was asked for");
  assert.equal(await focused(page), "Break");

  // What dawai refuses stands at the row and in sight, also under the last one, and the recording stays.
  await pretend(page, (p) => { p.refusal = { wrong: "\"Break\" can't be removed while Sampler on Bass plays it", fix: "Remove or change those too", why: "in_use" }; });
  await panel(page).locator(".what .name", { hasText: "Break" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await answered(page);
  assert.equal((await panel(page).getByRole("alert").innerText()).split("\n")[0], "“Break” can’t be removed while Sampler on Bass plays it.");
  const said = (await panel(page).getByRole("alert").boundingBox())!;
  assert.ok(said.y + said.height <= 700, `it ends at ${said.y + said.height}`);
  // Only the recordings from here, so that nothing lies under the panel's top while it's looked over.
  await panel(page).getByRole("radio", { name: "This song" }).click();
  assert.deepEqual(await names(page), [long, "Break", "Clang"]);
  await clean(page);

  // A right click. It goes, the keyboard goes to the next row, and the notice brings it back.
  await panel(page).locator(".what .name", { hasText: "Break" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await answered(page);
  await says(page, "Removed “Break”.");
  await page.waitForFunction(() => document.activeElement?.querySelector(".what .name")?.textContent === "Clang");
  assert.deepEqual(await names(page), [long, "Clang"]);
  await clean(page);
  assert.deepEqual(faults, []);
});
