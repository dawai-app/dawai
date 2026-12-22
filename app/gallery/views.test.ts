// Song, Clips and Sound in every state: readable, reached by keyboard, and their keys.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { openGallery } from "./open.ts";

let gallery: Awaited<ReturnType<typeof openGallery>>;
before(async () => { gallery = await openGallery(); });
after(() => gallery.close());

async function open(ask: string) {
  const page = await gallery.browser.newPage({ viewport: { width: 1440, height: 900 } }), faults: string[] = [];
  page.setDefaultTimeout(3000);
  page.on("pageerror", (e) => faults.push(e.message));
  page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
  await page.goto(`${gallery.url}?still&${ask}`);
  await page.getByRole("tab", { name: /^Song/ }).waitFor();
  return { page, faults };
}

const states = ["usual", "clips", "trouble", "full", "empty"].flatMap((s) => ["Song", "Clips", "Sound"].map((v) => `view=${v}&state=${s}`));
// Three at a time: they don't depend on each other.
test("every view, in every state", { concurrency: 3 }, async (t) => {
  await Promise.all([...states, "view=Song&open=bass", "view=Song&open=perc", ...["Sound", "Automation", "Fills"].map((tab) => `view=Clips&tab=${tab}`)].map((ask) => t.test(ask, async () => {
    const { page, faults } = await open(ask);
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await page.close();
  })));
});

const shows = (page: Page) => page.getByRole("tab", { selected: true }).first().textContent();

test("keys: 1, 2, 3 change the view, Space plays, M and S act on the selected track", async () => {
  const { page, faults } = await open("view=Clips");
  await page.keyboard.press("3");
  assert.match((await shows(page))!, /^Sound/);
  await page.keyboard.press("1");
  assert.match((await shows(page))!, /^Song/);
  await page.keyboard.press("2");
  const play = page.getByRole("button", { name: /^(Play|Pause)/ }), was = await play.textContent();
  await page.keyboard.press("Space");
  assert.notEqual(await play.textContent(), was);
  const mute = page.getByRole("button", { name: "Mute Bass" }), solo = page.getByRole("button", { name: "Solo Bass" });
  await page.keyboard.press("m");
  assert.equal(await mute.getAttribute("aria-pressed"), "true");
  await page.keyboard.press("s");
  assert.equal(await solo.getAttribute("aria-pressed"), "true");
  await page.getByText("Only Bass is heard").waitFor();
  await page.getByRole("button", { name: "Clear solo" }).click();
  assert.equal(await solo.getAttribute("aria-pressed"), "false");
  assert.deepEqual(faults, []);
});

test("a clip: Enter launches it, and it says when", async () => {
  const { page } = await open("view=Clips");
  await page.getByRole("button", { name: /^Rolling/ }).focus();
  await page.keyboard.press("Enter");
  await page.getByText("Next bar").first().waitFor();
});

test("only edits can be undone", async () => {
  const { page } = await open("view=Song");
  const rows = page.getByRole("list", { name: "What’s happened" }).getByRole("listitem");
  assert.equal(await rows.filter({ hasText: "launched row 1" }).getByRole("button").count(), 0);
  await page.getByRole("button", { name: /^Undo: made the bass/ }).click();
  await page.getByRole("button", { name: /^Redo: made the bass/ }).waitFor();
});
