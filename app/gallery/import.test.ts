// Sound files dropped on the window, or chosen with "Import…", on a program that stands in for dawai.
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import type { Page } from "playwright";
import { settled, theGallery } from "./open.ts";
import { problems } from "../look/check-screen.ts";
import { frames, half, pretend, says, type Its } from "./pretending.ts";

const gallery = theGallery();
const panel = (page: Page) => page.getByRole("complementary", { name: "Browser" });
const rows = (page: Page) => panel(page).locator(".arriving");
const over = (page: Page) => page.locator(".drop-over");
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const answered = async (page: Page) => { await frames(page); await page.waitForFunction(() => !(window as unknown as Its).pretend.unanswered); await settled(page); };
const edits = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? [{ group: m.group, steps: m.steps.map((s) => ("do" in s ? s.do : "?")) }] : [])));
/** Holds files over what `at` finds, or with `drop` lets go of them. Answers whether the page took it from the browser. */
const drag = (page: Page, at: string, names: string[], drop = false) => page.evaluate(({ at, names, drop }) => {
  const data = new DataTransfer();
  for (const name of names) data.items.add(new File(["sound"], name));
  return !document.querySelector(at)!.dispatchEvent(new DragEvent(drop ? "drop" : "dragover", { bubbles: true, cancelable: true, dataTransfer: data }));
}, { at, names, drop });
const emptyTrack = async (page: Page) => {
  await pretend(page, (p) => p.by("a2", { make: { id: "?t", kind: "track", name: "Track 3", colour: 3, order: 9 } }));
  await page.locator('section[aria-label="Track 3"]').waitFor();
};
const EMPTY = 'section[aria-label="Track 3"] .lane-of', BASS = 'section[aria-label="Bass"] .lane-of';

test("held over a track it says where the file goes, and it comes in, or says why not", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await emptyTrack(page);
  assert.ok(await drag(page, EMPTY, ["rain.wav"]));
  await over(page).getByText("Add a Sampler with it", { exact: true }).waitFor();
  await clean(page);
  await drag(page, BASS, ["rain.wav"]);
  await over(page).getByText("Import", { exact: true }).waitFor();
  await clean(page);

  await pretend(page, (p) => { p.keepsFiles = true; });
  await drag(page, EMPTY, ["rain.wav", "hat.wav"], true);
  await over(page).waitFor({ state: "detached" });
  await rows(page).nth(1).waitFor();
  assert.match(await rows(page).nth(0).innerText(), /rain\.wav/);
  assert.match(await rows(page).nth(1).innerText(), /hat\.wav\s*Waiting/);
  await clean(page);
  // Cancel takes the row, and the next one's turn has come. The keyboard goes on to it.
  await pretend(page, (p) => { p.keepsFiles = false; p.aboutFile = { is: "no", why: "not_sound", wrong: "hat.wav: This isn't a sound file dawai can read", fix: "Use a WAV file" } as never; });
  await panel(page).getByRole("button", { name: "Cancel: rain.wav" }).press("Enter");
  await panel(page).getByRole("alert").waitFor();
  assert.match(await panel(page).getByRole("alert").innerText(), /^Not imported\. This isn’t a sound file dawai can read\. Use a WAV file\./);
  assert.equal((await rows(page).innerText()).match(/hat\.wav/g)?.length, 1, "the name is on the row once");
  assert.equal(await rows(page).count(), 1);
  assert.deepEqual(await edits(page), [], "nothing came in, so nothing was changed");
  await clean(page);
  await panel(page).getByRole("alert").getByRole("button", { name: "Close" }).press("Enter");
  await rows(page).waitFor({ state: "detached" });
  await page.waitForFunction(() => document.activeElement?.textContent === "Import…");
  assert.deepEqual(faults, []);
});

test("30 files: the first goes on the empty track, all are one group and one notice", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  await emptyTrack(page);
  await drag(page, EMPTY, Array.from({ length: 30 }, (_, i) => `take ${i + 1} of the rain on the tin roof by the kitchen window.wav`), true);
  await says(page, "Imported 30 files.");
  await answered(page);
  const made = await edits(page);
  assert.equal(made.length, 30);
  assert.deepEqual(made[0]!.steps, ["add_sample", "add_sound"]);
  assert.ok(made.slice(1).every((e) => e.steps.join() === "add_sample"));
  assert.equal(new Set(made.map((e) => e.group)).size, 1);
  assert.equal(await rows(page).count(), 0);
  // Before the notice has had its ten seconds.
  await page.locator(".notice").getByRole("button", { name: "Undo" }).click();
  await page.waitForFunction(() => (window as unknown as Its).pretend.heard.some((m) => m.is === "undo"));
  await panel(page).getByText("No samples in this song yet.").waitFor();
  await clean(page);
  assert.deepEqual(faults, []);
});

test("a file that there's no memory for stays out, and its row says what it needs, how much there is, and what to do", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=");
  // With the bar's 28 px less, the browser scrolls to where a line stands half under its head, which axe can't read through.
  await page.setViewportSize({ width: 1440, height: 928 });
  // As dawai says it: crates/tools/src/edit/from_file.rs.
  await pretend(page, (p) => { p.aboutFile = { is: "no", why: "memory", wrong: "Long rain needs 350 MB, and there's room for 120 MB more. Recordings can take 4 GB on this Mac", fix: "Use a shorter file" } as never; });
  await drag(page, BASS, ["Long rain.wav"], true);
  await panel(page).getByRole("alert").waitFor();
  assert.match(await panel(page).getByRole("alert").innerText(), /^Not imported\. It needs 350 MB, and there’s room for 120 MB more\. Recordings can take 4 GB on this Mac\. Use a shorter file\./);
  assert.match(await rows(page).innerText(), /Long rain\.wav/);
  assert.deepEqual(await edits(page), []);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("Import… brings it into the song from the keyboard, and a folder can't come in", async () => {
  const dir = mkdtempSync(join(tmpdir(), "dawai-import-"));
  try {
    writeFileSync(join(dir, "made up.wav"), "sound");
    mkdirSync(join(dir, "a folder"));
    const { page, faults } = await gallery.open("view=Song&pretend=");
    await page.getByRole("button", { name: "Browser", exact: true }).click();
    await half(page, "Files").click();
    const chooser = page.waitForEvent("filechooser");
    await panel(page).getByRole("button", { name: "Import…" }).press("Enter");
    await (await chooser).setFiles(join(dir, "made up.wav"));
    await says(page, "Imported made up.");
    assert.deepEqual((await edits(page)).map((e) => e.steps), [["add_sample"]]);
    // A real drag from outside, as the browser does it.
    const cdp = await page.context().newCDPSession(page), box = (await page.locator(".song").boundingBox())!;
    for (const type of ["dragEnter", "dragOver", "drop"] as const) await cdp.send("Input.dispatchDragEvent", { type, x: box.x + 300, y: box.y + 20, data: { items: [], files: [join(dir, "a folder")], dragOperationsMask: 1 } });
    await panel(page).getByRole("alert").waitFor();
    assert.match(await panel(page).getByRole("alert").innerText(), /Drop the files in it, not the folder\./);
    assert.equal(page.context().pages().length, 1);
    await cdp.detach();
    assert.deepEqual(faults, []);
  } finally {
    rmSync(dir, { recursive: true });
  }
});

test("whatever the window shows, a dropped file never opens in its place", async () => {
  for (const scene of ["never", "slow", "cant-newer", "nostart", "lost", "away", "stopped", "fault", "other", ""]) {
    const { page, faults } = await gallery.open(`view=Song&pretend=${scene}`);
    if (["lost", "away", "stopped", "fault"].includes(scene)) await page.waitForFunction((s) => (window as unknown as Its).dawai.known().state === s, scene);
    for (const what of ["dragover", "drop"]) assert.ok(await drag(page, "main", ["rain.wav"], what === "drop"), `${scene}: ${what}`);
    assert.deepEqual(faults, [], scene);
    await gallery.done(page);
  }
});
