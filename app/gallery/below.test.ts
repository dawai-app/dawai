// The panel below in Song and Clips: what opens and shuts it, where the keyboard is then, what each view remembers, and what
// gives way to it in a low window.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { boxed } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const SMALL = { width: 1080, height: 600 }, LARGE = { width: 1440, height: 900 };
/** The page as when dawai is first opened, in a window of that size. */
const first = async (ask: string, size = LARGE) => {
  const at = await gallery.open(`layout=first&${ask}`);
  if (size !== LARGE) {
    await at.page.setViewportSize(size);
    await at.page.reload();
    await at.page.locator("main").waitFor();
    await settled(at.page);
  }
  return at;
};
const view = async (page: Page, name: "Song" | "Clips") => { await page.getByRole("tab", { name, exact: true }).first().click(); await settled(page); };
const isOpen = async (page: Page) => { await settled(page); return (await page.locator(".editor").count()) === 1; };
/** Where the keyboard is: the words that are read for it, and whether it's in the bar. */
const keyboard = async (page: Page) => {
  await settled(page);
  return page.evaluate(() => {
    const at = document.activeElement as HTMLElement;
    return `${at.closest(".editor, .panel-shut") ? "bar" : "view"}: ${at.getAttribute("aria-label") ?? at.textContent}`;
  });
};
const bar = (page: Page) => page.locator(".editor .bar, .panel-shut");
const name = (page: Page) => bar(page).locator("[data-panel=name]");
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };

test("at first it's open in Clips and shut in Song, and each view keeps what was pressed", async () => {
  const { page, faults } = await first("view=Clips");
  assert.equal(await isOpen(page), true);
  await view(page, "Song");
  assert.equal(await isOpen(page), false);
  assert.equal(await name(page).textContent(), "Bass", "the chosen track's");
  await clean(page);
  await bar(page).getByRole("button", { name: "Show" }).click();
  assert.equal(await isOpen(page), true);
  assert.equal(await keyboard(page), "bar: Hide");
  await view(page, "Clips");
  await bar(page).getByRole("button", { name: "Hide" }).click();
  assert.equal(await isOpen(page), false);
  await view(page, "Song");
  assert.equal(await isOpen(page), true, "Song kept its own");
  await page.reload();
  await page.locator("main").waitFor();
  await view(page, "Song");
  assert.equal(await isOpen(page), true, "after a reload");
  await view(page, "Clips");
  assert.equal(await isOpen(page), false);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("in a narrow window it's shut in both", async () => {
  const { page } = await first("view=Clips", { width: 1180, height: 800 });
  assert.equal(await isOpen(page), false);
  await view(page, "Song");
  assert.equal(await isOpen(page), false);
});

test("a track's name opens it with that track, and the same name, Hide or Escape shuts it", async () => {
  for (const at of ["Clips", "Song"] as const) {
    const { page, faults } = await gallery.open(`view=${at}`);
    if (at === "Clips") await page.keyboard.press("Escape");
    assert.equal(await isOpen(page), false, at);
    const track = (of: string) => page.locator(`main [data-track-name="${of}"]`);
    await track("bass").press("Enter");
    assert.equal(await isOpen(page), true, at);
    assert.equal(await name(page).textContent(), "Bass", at);
    assert.equal(await track("bass").getAttribute("aria-expanded"), "true", at);
    await track("kick").press("Enter");
    assert.equal(await name(page).textContent(), "Kick", "another name shows that track");
    await track("kick").press("Enter");
    assert.equal(await isOpen(page), false, "the same name again");
    assert.equal(await keyboard(page), "view: Kick", at);

    await track("bass").press("Enter");
    await bar(page).getByRole("tab", { name: "Sound" }).focus();
    await page.keyboard.press("Escape");
    assert.equal(await isOpen(page), false, `${at}: Escape`);
    assert.equal(await keyboard(page), "view: Bass", at);

    await track("bass").press("Enter");
    await bar(page).getByRole("button", { name: "Hide" }).press("Enter");
    assert.equal(await isOpen(page), false, `${at}: Hide`);
    assert.equal(await keyboard(page), "view: Bass", at);

    await name(page).press("Enter");
    assert.equal(await isOpen(page), true, "the bar's name opens it");
    assert.equal(await keyboard(page), "bar: Bass: panel", at);
    await name(page).press("Enter");
    assert.equal(await isOpen(page), false, "and shuts it");
    assert.equal(await keyboard(page), "bar: Bass: panel", at);
    await clean(page);
    assert.deepEqual(faults, []);
  }
});

test("“+ Add” stands after the tabs of the panel", async () => {
  const { page } = await gallery.open(`view=Clips&pretend=boxes&selected=${boxed().bass}&tab=sound`);
  await bar(page).getByRole("button", { name: "+ Add" }).waitFor();
  const words = (await bar(page).locator("button:visible").allInnerTexts()).map((w) => w.split("\n")[0]!.trim());
  assert.deepEqual(words.slice(1, words.indexOf("+ Add") + 1), ["Notes", "Sound", "Automation", "Stutter", "+ Add"]);
  assert.equal(words.at(-1), "Hide");
});

test("in a low window the Stop buttons stay whole above it, every clip scrolls into sight, and “Mixer” brings the mixer back", async () => {
  const { page, faults } = await gallery.open("view=Clips");
  await page.keyboard.press("Escape");
  await page.setViewportSize(SMALL);
  await settled(page);
  const mixer = page.locator(".clips .strips"), button = bar(page).getByRole("button", { name: "Mixer" });
  assert.equal(await mixer.isVisible(), true);
  assert.equal(await button.count(), 0, "nothing to bring back");
  await page.locator('main [data-track-name="bass"]').press("Enter");
  await settled(page);
  assert.equal(await mixer.isVisible(), false);
  const top = (await page.locator(".editor").boundingBox())!.y;
  const stops = page.locator(".clips .stops .button").first(), over = (await stops.boundingBox())!;
  assert.ok(over.y + over.height <= top, `Stop ends at ${over.y + over.height}, and the panel starts at ${top}`);
  // The panel opens 240 px high, so here the clips scroll above it.
  const hidden = await page.locator(".clips .tile").evaluateAll((all) => all.filter((e) => {
    e.scrollIntoView({ block: "nearest" });
    const at = e.getBoundingClientRect(), under = document.querySelector(".clips .stops .button")!.getBoundingClientRect().top;
    return at.bottom > under || at.top < document.querySelector(".clips .names")!.getBoundingClientRect().bottom;
  }).length);
  assert.equal(hidden, 0);
  assert.equal(await page.locator(".road").isVisible(), false, "the next 8 bars");
  await clean(page);
  await button.press("Enter");
  assert.equal(await isOpen(page), false);
  assert.equal(await mixer.isVisible(), true);
  assert.equal(await keyboard(page), "view: Bass");
  // Master's column doesn't give way, so its name keeps the keyboard.
  await page.getByRole("button", { name: "Master: show its sound" }).press("Enter");
  assert.equal(await mixer.isVisible(), false);
  assert.equal(await keyboard(page), "view: Master: show its sound");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a narrow window brings the browser back when it's widened, also after Agents was opened", async () => {
  const { page } = await first("view=Song", SMALL);
  const button = (of: string) => page.getByRole("button", { name: of, exact: true });
  const open = async () => { await settled(page); return [await page.locator("aside.browser").count(), await page.locator("aside.side").count()].join(""); };
  if (await open() !== "10") await button("Browser").click();
  assert.equal(await open(), "10");
  await button("Agents").click();
  assert.equal(await open(), "01");
  await button("Agents").click();
  assert.equal(await open(), "00", "shutting one brings nothing back");
  await button("Agents").click();
  await page.setViewportSize(LARGE);
  assert.equal(await open(), "11");
  // Shut in the wide window, the other isn't held shut when it's narrow again.
  await button("Browser").click();
  await page.setViewportSize(SMALL);
  assert.equal(await open(), "01");
});

test("it opens high enough to work in, a track is marked from the start, and Hide is last", async () => {
  const { page, faults } = await first("view=Clips&state=full", SMALL);
  await page.locator(".names [data-track-name]").first().press("Enter");
  await settled(page);
  assert.ok((await page.locator(".editor").boundingBox())!.height >= 240);
  const song = await first("view=Song&selected=");
  const one = song.page.locator("main .song-track [data-track-name]").first();
  assert.equal(await name(song.page).textContent(), await one.textContent(), "shut, it names the first track");
  assert.equal(await one.getAttribute("aria-current"), "true", "and that one is marked");
  await name(song.page).click();
  await bar(song.page).getByRole("tab", { name: "Sound" }).click();
  await settled(song.page);
  const right = async (of: string) => (await song.page.locator(of).boundingBox())!.x;
  assert.ok((await right(".editor .bar [data-panel=toggle]")) > (await right(".editor .bar .graph-zoom")));
  assert.deepEqual(faults, []);
});
